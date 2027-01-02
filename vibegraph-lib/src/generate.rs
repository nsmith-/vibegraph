//! Event generation from a completed integration: the trained per-channel VEGAS
//! grids of an [`IntegrateArtifact`], unweighted into a Les Houches Event File.
//!
//! [`generate`] takes the artifact, the assets it was integrated against (the
//! parsed proc card, the model, and on proton beams the PDF set), the
//! [`GenerateSettings`] of this generation and the [`GenerateOptions`] of how to
//! draw it. It reads no run card: every integration setting comes from the
//! artifact's own record of the card, the same one the integrand read at
//! integration, so the integrand rebuilt here is the one the grids were trained
//! on. A caller that keeps a grid and draws from it several times changes only
//! the settings and the options between calls.
//!
//! A reweighting request adds, to every event, its weight under each of the
//! card's alternative parameter hypotheses (see [`crate::reweight`]); the sample
//! itself, drawn under the model's own parameters, is unchanged by it.

mod audit;
#[cfg(test)]
mod resonance_replay;
mod source;

use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use tracing::{info, warn};

use crate::amplitude_probe::{self, ProbeError, PROBE_REL_TOL};
use crate::artifact::{
    channel_map_digest, partial_path, IntegrateArtifact, MaximaScanRecord, ScanOrigin,
    StoredMaxima, WRITER_VERSION,
};
use crate::budget::StopSignal;
use crate::cuts::{Cuts, ForcedResonances};
use crate::diagrams::{forbidden_onshell_lists, DiagramSet, OnShellLists, SupportedCard};
use crate::hadronic::{
    compile_classes, compile_subprocesses_with, initial_spin_color_average, process_external_legs,
    refuse_polarized_frame, subprocess_diagrams, FixedBeamIntegrand, HadronicError, InitialState,
    Observable,
};
use crate::helas::eval::{AmplitudeEvaluator, BoundAmplitude};
use crate::lhef::build::SubprocessRecord;
use crate::lhef::emit::{
    Buffer, EmitPlan, EmitSummary, EventSource, PartSigma, Quota, StochasticRounding, UnitWeight,
    UnweightStrategy,
};
use crate::lhef::resonance::{LineCode, MemberCode, MemberLines, SubprocessResonances};
use crate::lhef::write::{generator_element, mg_run_card, slha_block, InputsRead};
use crate::multiplicity::{
    multiplicity_groups_of_with, multiplicity_maps, refuse_exchanged_beam_orderings,
    refuse_mixed_multiplicity, refuse_one_body_final_state, MultiplicityGroups, MultiplicitySum,
};
use crate::onshell::{subprocess_vetoes, with_pairing_vetoes};
use crate::pairing::subprocess_pairing_splits;
use crate::pdf::{PdfMember, PdfSet};
use crate::phasespace::maps::MapOptions;
use crate::proton::{BeamOrdering, FlavorGroups, ProtonBeams, ProtonIntegrand, SampledPointFault};
use crate::reweight::engine::{HelicityRatio, ReweightOptions, ReweightPlan, SubprocessSummary};
use crate::reweight::Launch;
use crate::runcard::{BeamMode, EventNorm};
use crate::systematics::plan::{ResolvedPdfs, Writer as SystematicsWriter};
use crate::systematics::request::{DynScale, VariationRequest};
use crate::ufo::{EvaluatedModel, UFOModel};
use crate::unweight::{
    ChannelIntegrand, MaxRule, NoUsableWeight, ScanBudget, UnweightStats, Unweighter,
    DEFAULT_EXCESS_SHARE, UNIT_EXCESS_SHARE,
};

use source::{
    ordering_slot, report_resonances, FlavorRecords, MemberCodes, PartRecords, ProtonSampleSource,
    RecordFill, SampleSource,
};

/// Seed offsets, so the weight scan, the event generation and a strategy's own
/// draws never share a stream with each other or with the integration.
const SCAN_SEED_OFFSET: u64 = 0x5CA7_0000;

/// The seed a generation at `seed` scans its frozen grids on. The map is its
/// own inverse, so `scan_seed(stored.seed)` is the generation seed whose scan
/// reproduces stored maxima ([`StoredMaxima::seed`]).
pub fn scan_seed(seed: u64) -> u64 {
    seed ^ SCAN_SEED_OFFSET
}
const GEN_SEED_OFFSET: u64 = 0xE7E7_0000;
const ROUNDING_SEED_OFFSET: u64 = 0x524E_4400;
/// Trials one event may cost before the source gives up. Sized well above the
/// reciprocal of the worst unweighting efficiency measured on any gated process
/// (~3e-2), so only a genuinely stuck sampler reaches it.
const MAX_TRIALS_PER_EVENT: usize = 5_000_000;

/// What a generation writes, as opposed to what the grids were integrated
/// under: the run-card fields that reach only the event budget or the written
/// record ([`crate::runcard::RunCard::split`]).
///
/// An integration records these for replay, and nothing in it reads them, so a
/// generation may change any of them without re-integrating.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GenerateSettings {
    /// Events to write.
    pub nevents: u64,
    /// How the written event weights are normalised.
    pub event_norm: EventNorm,
    /// The systematics weights asked for.
    pub systematics: Systematics,
    /// Whether a matched event carries its clustering record (`clusinfo`). No
    /// such block is written yet, so it reaches only the `<MGRunCard>` record.
    pub clustering_info: bool,
}

/// The systematics weights a run writes: MadGraph's `use_syst` and the
/// variation request its systematics module would read, typed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Systematics {
    /// `use_syst`: every proton event, matched or not, carries its `<mgrwt>`
    /// record, and the file its `<MGRunCard>`.
    pub enabled: bool,
    /// The variations each event carries a weight for; `None` under
    /// `systematics_program = none` or `use_syst = F`.
    pub request: Option<VariationRequest>,
    /// The systematics fields as the card wrote them, each as its name and
    /// text, for the `<MGRunCard>` record only.
    pub card_fields: Vec<(String, String)>,
}

/// How the accept/reject weights become the file's events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strategy {
    /// Hold the sample, write the weights (`IDWTUP = -4`, or `-3` under
    /// `event_norm = sum` or `unity`).
    Buffer,
    /// Stream, writing each event `floor(w) + Bernoulli(frac(w))` times at unit
    /// weight (`IDWTUP = +3`).
    StochasticRounding,
    /// One `XWGTUP` for every event across all parts and processes, under the
    /// `IDWTUP` the card's `event_norm` names, the overweight tail written as
    /// copies ([`UnitWeight`]).
    Unit,
    /// [`Strategy::Unit`]'s one weight and copies, with each part's events
    /// fixed to its share of the integration and drawn on a pass of its own
    /// ([`Quota`]). The default.
    Quota,
}

/// The maximum rule a generation uses under `strategy` when none is named:
/// MadGraph's truncation, or [`UNIT_EXCESS_SHARE`] for [`Strategy::Unit`],
/// whose overweight tail becomes copies.
pub fn default_max_rule(strategy: Strategy) -> MaxRule {
    let share = match strategy {
        Strategy::Unit | Strategy::Quota => UNIT_EXCESS_SHARE,
        Strategy::Buffer | Strategy::StochasticRounding => DEFAULT_EXCESS_SHARE,
    };
    MaxRule::truncated(share).expect("a share below one")
}

/// How the event file is encoded on disk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OutputEncoding {
    /// Plain Les Houches text.
    #[default]
    Plain,
    /// The text, gzip-compressed.
    Gzip,
    /// The text, zstd-compressed.
    Zstd,
}

impl OutputEncoding {
    /// The encoding a file name asks for: `.gz` and `.zst` (any case) are
    /// compressed, every other name is plain text.
    pub fn of_path(path: &std::path::Path) -> Self {
        match path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("gz") => OutputEncoding::Gzip,
            Some("zst") => OutputEncoding::Zstd,
            _ => OutputEncoding::Plain,
        }
    }
}

/// How one generation draws its sample.
pub struct GenerateOptions<'a> {
    /// The generation seed. Same artifact, settings and seed, same sample.
    pub seed: u64,
    /// How the accepted points become the file's events.
    pub strategy: Strategy,
    /// Points the frozen `w_max` scan spends on each channel; `None` takes the
    /// budget of a scan somebody chose for the artifact
    /// ([`ScanOrigin::Command`]), and [`ScanBudget::IntegrationShare`] where
    /// there is none.
    pub scan_points: Option<ScanBudget>,
    /// The rule each channel's maximum is read off its scan with; `None` takes
    /// the chosen scan's likewise, and [`default_max_rule`] where there is none.
    pub max_rule: Option<MaxRule>,
    /// Scan for the maxima even where the artifact stores some under the same
    /// budget and rule ([`IntegrateArtifact::stored_maxima`]).
    pub rescan: bool,
    /// A safety factor `≥ 1` every channel's maximum is multiplied by, stored
    /// or scanned ([`Unweighter::scale_maxima`]); `1` leaves them as they are.
    pub max_scale: f64,
    /// The reweighting hypotheses, resolved against the model, and how to
    /// evaluate them; `None` writes no `<rwgt>` block.
    pub reweight: Option<(Vec<Launch>, ReweightOptions)>,
    /// The event file to write. It is written under a temporary name in the same
    /// directory and renamed to `out` once complete, so `out` never holds a
    /// partial file, and one whose reweighting fails its audit or whose sampling
    /// met a refusal is removed.
    pub out: PathBuf,
    /// How `out` is encoded.
    pub encoding: OutputEncoding,
    /// How the file's provenance header names the artifact.
    pub artifact_label: String,
    /// Told the unweighting efficiency the frozen scan predicts, before any
    /// event is drawn.
    pub on_scan: Option<&'a (dyn Fn(f64) + Sync)>,
    /// A request that abandons the weight scan, read every few draws of every
    /// channel; the run then ends in [`GenerateError::ScanStopped`]. `None`
    /// scans to the end.
    pub stop: Option<&'a StopSignal>,
}

/// What a generation rebuilds from an artifact, or reads besides it: the parsed
/// proc card, the model, and on proton beams the parton densities. The diagram
/// sets are the artifact's own ([`IntegrateArtifact::sets`]).
#[derive(Clone, Copy)]
pub struct GenerateAssets<'a> {
    /// The artifact's recorded proc card, as this build parses it.
    pub card: &'a SupportedCard,
    /// The model the artifact embeds ([`IntegrateArtifact::loaded_model`]).
    pub model: &'a UFOModel,
    /// `model` evaluated at the parameters the artifact records
    /// (`ufo::bind::bind_recorded`).
    pub evaluated: &'a EvaluatedModel,
    /// The PDF set and the member the artifact was integrated with; required
    /// where [`reads_parton_densities`], unread otherwise.
    pub pdf: Option<(&'a PdfSet, &'a PdfMember)>,
    /// What was read to build these, written to the event file's header.
    pub inputs: &'a InputsRead,
    /// The PDF members the systematics request reads, resolved and loaded;
    /// required where the settings ask for variation weights on a proton
    /// scattering, unread otherwise.
    pub systematics: Option<&'a ResolvedPdfs>,
}

/// Why a generation stopped.
///
/// The refusals a front end may want to phrase in its own terms (a flag name,
/// say) are variants of their own; everything else is a message for whoever ran
/// the generation.
#[derive(Debug, Error)]
pub enum GenerateError {
    /// The stochastic-rounding strategy was asked for an `event_norm` other than
    /// `average`: it writes unit weights under `IDWTUP = +3`, which honours no
    /// other normalisation.
    #[error(
        "the stochastic-rounding strategy writes unit weights (IDWTUP = +3) and cannot honour \
         event_norm = {}; use the buffer strategy",
        .norm.as_str()
    )]
    RoundingOffAverage { norm: EventNorm },
    /// The stochastic-rounding strategy was asked to write a sum over several
    /// phase spaces (final-state multiplicities, or sets of outgoing masses),
    /// whose parts it cannot each normalise to their own integrated cross section.
    #[error(
        "the stochastic-rounding strategy cannot normalise a sum over {parts} final-state \
         phase spaces (multiplicities or sets of outgoing masses) to each one's integrated \
         cross section; use the buffer strategy"
    )]
    RoundingOnMixedMultiplicity { parts: usize },
    /// The artifact's recorded proc card, parsed by this build, does not spell
    /// the process the artifact records.
    #[error(
        "the artifact's proc card parses to `{reparsed}`, but the artifact records the process \
         `{recorded}`: this build reads the card differently from the one that integrated it; \
         re-integrate"
    )]
    ProcessReparsed { recorded: String, reparsed: String },
    /// This build does not reproduce the matrix element the artifact banked at
    /// its amplitude probe points, or cannot recompute it.
    #[error(transparent)]
    AmplitudeProbe(#[from] ProbeError),
    /// A proton artifact's recorded collider energy is not the `2√(E₁E₂)` its
    /// recorded beams give: its grids were trained on the frames of another
    /// collision energy.
    #[error(
        "this artifact records a collider energy sqrt(s) = {recorded} GeV, and its run card's \
         proton beams of {} and {} GeV collide at sqrt(s) = 2*sqrt(ebeam1*ebeam2) = {rebuilt} \
         GeV; its grids were trained at a different collision energy. Re-integrate with the \
         current build",
        .beams[0],
        .beams[1]
    )]
    ColliderEnergyChanged {
        recorded: f64,
        rebuilt: f64,
        beams: [f64; 2],
    },
    /// The weight scan of the artifact's grids found no point carrying weight.
    #[error(transparent)]
    NoUsableWeight(#[from] NoUsableWeight),
    /// A subprocess whose squared-order selection keeps an interference term
    /// without the squares that bound it: its |M|² is signed, and an unweighted
    /// sample of a signed integrand needs negative-weight events, which this
    /// generator does not write.
    #[error(
        "'{process}': the squared-order constraints {selection} keep interference terms whose \
         sign follows the kinematics, so events would carry negative weights, which the \
         unweighting does not produce; the cross section from `integrate` is complete"
    )]
    SignedMatrixElement { process: String, selection: String },
    /// The weight scan was abandoned at a stop request
    /// ([`GenerateOptions::stop`]) before every channel was scanned.
    #[error("the weight scan was stopped before every channel was scanned")]
    ScanStopped,
    /// Any other refusal, as a message for whoever ran the generation.
    #[error("{0}")]
    Other(String),
}

fn err(msg: impl Into<String>) -> GenerateError {
    GenerateError::Other(msg.into())
}

/// The refusal a sampled point of an integrand ran into, if any: the points it
/// weighted zero were ones the reference stops on, so nothing drawn from it
/// stands.
fn refuse_sampled_fault(fault: Option<&SampledPointFault>) -> Result<(), GenerateError> {
    match fault {
        Some(fault) => Err(err(format!("{fault}; the run is refused"))),
        None => Ok(()),
    }
}

/// Refuse an artifact whose recorded proc card no longer parses, in this build,
/// to the process the artifact records. `reparsed` is the process string of the
/// recorded card as this build parses it.
pub fn check_process(artifact: &IntegrateArtifact, reparsed: &str) -> Result<(), GenerateError> {
    if artifact.process == reparsed {
        return Ok(());
    }
    Err(GenerateError::ProcessReparsed {
        recorded: artifact.process.clone(),
        reparsed: reparsed.to_string(),
    })
}

/// Refuse a build that no longer computes the matrix element `artifact` was
/// integrated with: every banked amplitude probe point is recomputed under
/// `evaluated` and must agree to [`PROBE_REL_TOL`] ([`crate::amplitude_probe`]).
/// `compiled[k]` is what [`compile_class`](crate::hadronic::compile_class) made
/// of the artifact's set `k`, the evaluators the integrand then reuses.
fn check_amplitude_probe(
    artifact: &IntegrateArtifact,
    compiled: &[Result<AmplitudeEvaluator, HadronicError>],
    evaluated: &EvaluatedModel,
) -> Result<(), GenerateError> {
    amplitude_probe::check_compiled(
        &artifact.amplitude_probe,
        &artifact.sets,
        compiled,
        evaluated,
    )?;
    let points: usize = artifact
        .amplitude_probe
        .iter()
        .map(|p| p.points.len())
        .sum();
    info!(
        "amplitude probe: {points} points over {} diagram sets reproduce the banked |M|² to \
         {PROBE_REL_TOL:e}",
        artifact.sets.len()
    );
    Ok(())
}

/// Refuse a proton artifact whose recorded collider energy is not the one its
/// recorded run card's beams give, `2√(E₁E₂)`, to the bit.
///
/// An artifact that recorded `E₁ + E₂` at unequal beams had its grids trained
/// on the frames that energy implies, and replaying them under the current
/// frames would sample a plausible-looking wrong distribution. At equal beams
/// the two expressions agree to the bit, so such an artifact passes. A
/// generation that convolves with no parton densities (fixed beams, a decay)
/// is not checked: its frames never read the recorded `sqrt_s_had`.
pub fn check_collider_energy(
    artifact: &IntegrateArtifact,
    card: &SupportedCard,
) -> Result<(), GenerateError> {
    if !reads_parton_densities(artifact, card) {
        return Ok(());
    }
    let beams = ProtonBeams::from_run_card(&artifact.run_card);
    let rebuilt = beams.sqrt_s();
    if artifact.sqrt_s_had.to_bits() == rebuilt.to_bits() {
        return Ok(());
    }
    Err(GenerateError::ColliderEnergyChanged {
        recorded: artifact.sqrt_s_had,
        rebuilt,
        beams: beams.energies(),
    })
}

/// Draw the sample `settings` and `options` describe from `artifact`'s grids
/// and write it to [`GenerateOptions::out`].
///
/// The integrand is rebuilt from `assets` under the artifact's recorded run card
/// and phase-space maps, and the artifact's channel selection weights are
/// installed rather than re-surveyed; a process whose channels do not match the
/// banked grids, position by position, is refused, and so is a proton artifact
/// whose recorded collider energy its recorded beams no longer give
/// ([`check_collider_energy`]), and a build that no longer reproduces the
/// artifact's amplitude probe ([`check_amplitude_probe`]). The diagram sets are
/// the artifact's; nothing is enumerated.
pub fn generate(
    artifact: &IntegrateArtifact,
    assets: &GenerateAssets<'_>,
    settings: &GenerateSettings,
    options: &GenerateOptions<'_>,
) -> Result<GenerateSummary, GenerateError> {
    match run(artifact, assets, settings, options, Stage::Sample)? {
        Generated::Sample(summary) => Ok(summary),
        Generated::Maxima(_) => unreachable!("a sampling run returns its sample"),
    }
}

/// Every channel's unweighting maximum, scanned on `artifact`'s frozen grids
/// exactly as [`generate`] scans them: the same integrand built from the
/// artifact, the same budget and rule, on `seed` itself.
///
/// What `integrate` and `scan-maxima` store
/// ([`IntegrateArtifact::stored_maxima`]). A generation whose scan seed is
/// `seed`, under the same budget and rule, reproduces these maxima bit for bit,
/// whatever its thread count: each channel's scan is a function of its own
/// streams alone.
///
/// A raised `stop` abandons the scan ([`GenerateError::ScanStopped`]); one that
/// is never raised changes nothing the scan draws.
pub fn scan_maxima(
    artifact: &IntegrateArtifact,
    assets: &GenerateAssets<'_>,
    settings: &GenerateSettings,
    budget: ScanBudget,
    rule: MaxRule,
    seed: u64,
    stop: Option<&StopSignal>,
) -> Result<StoredMaxima, GenerateError> {
    // The scan reads no systematics, reweighting or output setting; switching
    // them off keeps the run from building what only a sample needs.
    let mut settings = settings.clone();
    settings.systematics.enabled = false;
    settings.systematics.request = None;
    let options = GenerateOptions {
        seed,
        strategy: Strategy::Buffer,
        scan_points: Some(budget),
        max_rule: Some(rule),
        rescan: true,
        // Stored maxima are the scan's own; a safety factor is generate's.
        max_scale: 1.0,
        reweight: None,
        out: PathBuf::new(),
        encoding: OutputEncoding::Plain,
        artifact_label: String::new(),
        on_scan: None,
        stop,
    };
    match run(artifact, assets, &settings, &options, Stage::ScanOnly)? {
        Generated::Maxima(maxima) => Ok(maxima),
        Generated::Sample(_) => unreachable!("a scan-only run returns its maxima"),
    }
}

/// What a generation wrote, where its unweighting maxima came from, and how
/// much of its sample's cross section sat above them.
#[derive(Debug, Clone)]
pub struct GenerateSummary {
    pub sample: EmitSummary,
    pub maxima: MaximaSource,
    /// The scan the maxima are, before [`GenerateOptions::max_scale`].
    pub scan: ScanSummary,
    /// Accepted events per trial, over every part's trials, against the maxima
    /// as the run used them: [`GenerateOptions::max_scale`] is in it.
    pub acceptance: f64,
    /// The share of the accept/reject cross section carried by overweight
    /// events ([`UnweightStats::overweight_weight_share`]).
    pub overweight_share: f64,
}

impl GenerateSummary {
    /// The share of the written records that are copies of an event already
    /// written ([`EmitSummary::duplicates`]): records that carry no independent
    /// kinematics.
    pub fn duplicate_share(&self) -> f64 {
        if self.sample.written == 0 {
            0.0
        } else {
            self.sample.duplicates as f64 / self.sample.written as f64
        }
    }
}

/// Where a generation's unweighting maxima came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaximaSource {
    /// Read from the artifact ([`IntegrateArtifact::stored_maxima`]).
    Stored,
    /// Scanned on the frozen grids by this run.
    Scanned,
}

/// Which command's scan a set of maxima is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanSource {
    /// `integrate`'s own, under its default recipe.
    Integrate,
    /// `scan-maxima`'s, at a recipe somebody chose.
    ScanMaxima,
    /// The generation's own.
    Generate,
}

/// A maxima scan: the recipe it ran under and what it predicts.
#[derive(Clone, Debug, PartialEq)]
pub struct ScanSummary {
    pub budget: ScanBudget,
    /// The share of each channel's scanned cross section left above its
    /// maximum; `0` where the maximum is the largest weight seen.
    pub excess_share: f64,
    /// The seed the scan ran on.
    pub seed: u64,
    pub source: ScanSource,
    /// The channels' maxima summed, in the artifact's unit.
    pub summed_maximum: f64,
    /// Accepted events per trial the maxima predict: the integral of the
    /// weight's modulus over the summed maximum. A safety factor `S` on the
    /// maxima divides what a run then accepts by `S`, and a run's own
    /// acceptance is lower by the share of the cross section above the maxima,
    /// since a trial accepts at most one event.
    pub expected_acceptance: f64,
}

impl ScanSummary {
    /// The scan `artifact` stores, whose cross section is in `observable`'s
    /// unit, or `None` where it stores none.
    pub fn stored(artifact: &IntegrateArtifact, observable: Observable) -> Option<Self> {
        let stored = artifact.stored_maxima.as_ref()?;
        let record = artifact.maxima_scan.as_ref();
        let summed: f64 = stored.channels.iter().map(|c| c.w_max).sum();
        let summed_maximum = summed * observable.per_natural_unit();
        Some(ScanSummary {
            budget: stored.budget.into(),
            excess_share: stored.excess_share,
            seed: stored.seed,
            source: match record.map(|r| &r.origin) {
                None | Some(ScanOrigin::Integration) => ScanSource::Integrate,
                Some(ScanOrigin::Command { .. }) => ScanSource::ScanMaxima,
            },
            summed_maximum,
            expected_acceptance: record.map_or_else(
                || expected_acceptance(artifact, summed_maximum),
                |r| r.expected_acceptance,
            ),
        })
    }
}

/// Accepted events per trial that maxima summing to `summed_maximum`, in
/// `artifact`'s unit, predict: `Σ|w|` over them. An artifact that records no
/// `Σ|w|` has σ stand for it, which is the same number wherever no weight is
/// negative.
pub fn expected_acceptance(artifact: &IntegrateArtifact, summed_maximum: f64) -> f64 {
    artifact.sigma_abs_pb.unwrap_or(artifact.sigma_pb) / summed_maximum
}

impl MaximaScanRecord {
    /// The record of `maxima`, which `origin` scanned with this build on
    /// `artifact`, whose cross section is in `observable`'s unit.
    pub fn of(
        artifact: &IntegrateArtifact,
        maxima: &StoredMaxima,
        observable: Observable,
        origin: ScanOrigin,
    ) -> Self {
        let summed: f64 = maxima.channels.iter().map(|c| c.w_max).sum();
        MaximaScanRecord {
            origin,
            writer_version: WRITER_VERSION.to_string(),
            expected_acceptance: expected_acceptance(
                artifact,
                summed * observable.per_natural_unit(),
            ),
        }
    }
}

/// How far a run goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// Scan (or read the stored maxima) and write the sample.
    Sample,
    /// Scan on the options' seed itself, and stop with the maxima.
    ScanOnly,
}

/// What a run produced, by [`Stage`].
enum Generated {
    Sample(GenerateSummary),
    Maxima(StoredMaxima),
}

fn run(
    artifact: &IntegrateArtifact,
    assets: &GenerateAssets<'_>,
    settings: &GenerateSettings,
    options: &GenerateOptions<'_>,
    stage: Stage,
) -> Result<Generated, GenerateError> {
    refuse_rounding_off_average(options.strategy, settings.event_norm)?;
    refuse_signed_matrix_elements(&artifact.sets, assets.model)?;
    check_collider_energy(artifact, assets.card)?;
    // Each set is compiled once, for the probe and the integrand alike. One the
    // probe could not compile is compiled again where the integrand needs it, to
    // be refused there as it would be without the probe.
    let compiled = compile_classes(&artifact.sets, assets.model, assets.evaluated);
    check_amplitude_probe(artifact, &compiled, assets.evaluated)?;
    let precompiled: Vec<Option<AmplitudeEvaluator>> =
        compiled.into_iter().map(Result::ok).collect();
    if assets.card.is_decay() && settings.systematics.enabled {
        warn!(
            "use_syst = T on a decay: no <mgrwt> record and no systematics weights are written, \
             as MadGraph bypasses them on a decay"
        );
    }
    if reads_parton_densities(artifact, assets.card) {
        let Some((set, pdf)) = assets.pdf else {
            return Err(err(
                "the artifact was integrated at proton beams, and no PDF set was given to \
                 generate with",
            ));
        };
        generate_proton_sample(
            artifact,
            assets,
            settings,
            options,
            set,
            pdf,
            precompiled,
            stage,
        )
    } else {
        generate_sample(artifact, assets, settings, options, precompiled, stage)
    }
}

/// Refuse a sample of subprocesses whose |M|² can be negative
/// ([`GenerateError::SignedMatrixElement`]).
fn refuse_signed_matrix_elements(
    sets: &[DiagramSet],
    model: &UFOModel,
) -> Result<(), GenerateError> {
    for set in sets {
        if let Some(selection) = &set.squared_orders {
            if selection.is_signed_on(&set.diagrams, model) {
                return Err(GenerateError::SignedMatrixElement {
                    process: set.label(),
                    selection: selection.to_string(),
                });
            }
        }
    }
    Ok(())
}

/// Whether a generation from `artifact`, whose recorded proc card parses to
/// `card`, convolves with parton densities, and so needs
/// [`GenerateAssets::pdf`]: a scattering integrated at proton beams. A decay is
/// at rest whatever the card's beams.
pub fn reads_parton_densities(artifact: &IntegrateArtifact, card: &SupportedCard) -> bool {
    !card.is_decay() && artifact.run_card.beam_mode() == BeamMode::Proton
}

/// Stochastic rounding writes unit weights, so on a sum over several
/// phase spaces each part's share of the file would be the sample's own rather
/// than its integration's. The emitter refuses it too; refusing here does so
/// before the scan and the draw.
fn refuse_rounding_on_mixed_multiplicity(
    strategy: Strategy,
    parts: usize,
) -> Result<(), GenerateError> {
    if parts <= 1 || !matches!(strategy, Strategy::StochasticRounding) {
        return Ok(());
    }
    Err(GenerateError::RoundingOnMixedMultiplicity { parts })
}

/// Stochastic rounding writes unit weights under `IDWTUP = +3`, which is no
/// `event_norm` but its own, so a request for `sum` or `unity` has no file to be
/// written. The emitter refuses it too; refusing here does so before the scan
/// and the draw.
fn refuse_rounding_off_average(strategy: Strategy, norm: EventNorm) -> Result<(), GenerateError> {
    if !matches!(strategy, Strategy::StochasticRounding) || StochasticRounding::honours(norm) {
        return Ok(());
    }
    Err(GenerateError::RoundingOffAverage { norm })
}

/// Drops what this thread logs until the guard drops, where progress is
/// [muted](crate::progress::mute): a command that muted it has decomposed the
/// same card itself, and the warnings of a second decomposition repeat its own.
fn quiet_rebuild() -> Option<tracing::dispatcher::DefaultGuard> {
    crate::progress::muted().then(|| tracing::dispatcher::set_default(&tracing::Dispatch::none()))
}

/// Build the fixed-beam or decay integrand the artifact describes, unweight
/// against its grids, and write the file.
fn generate_sample(
    artifact: &IntegrateArtifact,
    assets: &GenerateAssets<'_>,
    settings: &GenerateSettings,
    options: &GenerateOptions<'_>,
    precompiled: Vec<Option<AmplitudeEvaluator>>,
    stage: Stage,
) -> Result<Generated, GenerateError> {
    let GenerateAssets {
        card: parsed,
        model,
        evaluated,
        ..
    } = *assets;
    let rc = &artifact.run_card;
    let nevents = settings.nevents as usize;
    let launches = options.reweight.clone();
    let quiet = quiet_rebuild();
    let sets = &artifact.sets;
    refuse_mixed_multiplicity(sets).map_err(err)?;
    refuse_one_body_final_state(sets).map_err(err)?;
    refuse_exchanged_beam_orderings(sets).map_err(err)?;
    let evals = {
        let _group = crate::progress::enter_group(crate::multiplicity::sole_group(sets, None));
        compile_subprocesses_with(sets, precompiled, model, evaluated)
    }
    .map_err(|e| err(format!("failed to compile subprocesses: {e}")))?;
    let forbidden = forbidden_onshell(parsed, model)?;
    let vetoes = subprocess_vetoes(sets, &evals, &forbidden, evaluated, rc)
        .map_err(|e| err(e.to_string()))?;
    refuse_polarized_frame(rc, &evals, model).map_err(|e| err(e.to_string()))?;
    let bounds: Vec<_> = evals
        .iter()
        .map(|e| BoundAmplitude::<f64>::bind(e, evaluated))
        .collect();

    let rep = &evals[0];
    let legs = process_external_legs(rep, model, evaluated);
    let initial = InitialState::from_run_card(rc, &legs).map_err(|e| err(e.to_string()))?;
    let diagrams: Vec<_> = sets
        .iter()
        .flat_map(|s| s.diagrams.iter().cloned())
        .collect();
    let cuts = Cuts::compile_with(rc, &legs, &ForcedResonances::of(&diagrams, evaluated))
        .map_err(|e| err(format!("failed to compile cuts: {e}")))?;
    let final_masses: Vec<f64> = rep.external_particles()[rep.n_in()..]
        .iter()
        .map(|&id| evaluated.mass(id))
        .collect();
    let spin_color_avg = initial_spin_color_average(rep, model, evaluated);

    // The subprocesses `compile_subprocesses` kept, in the evaluators' order.
    let compiled_sets: Vec<&DiagramSet> = sets.iter().filter(|s| !s.diagrams.is_empty()).collect();
    let process_of: Vec<i32> = compiled_sets
        .iter()
        .map(|s| s.diagrams[0].provenance.process as i32)
        .collect();
    let reweight_plan = launches
        .map(|l| {
            let filtered: Vec<(&DiagramSet, Option<&Cuts>)> = compiled_sets
                .iter()
                .map(|&set| (set, Some(&cuts)))
                .collect();
            reweight_plan(&filtered, &forbidden.ids(), model, evaluated, l)
        })
        .transpose()?;
    let resonances: Vec<SubprocessResonances> = if has_decay_chains(parsed) {
        compiled_sets
            .iter()
            .zip(&evals)
            .map(|(set, eval)| {
                SubprocessResonances::new(
                    eval,
                    &set.diagrams,
                    model,
                    evaluated,
                    rc.float("bwcutoff"),
                )
            })
            .collect::<Result<_, _>>()
            .map_err(|e| err(format!("cannot resolve the resonances: {e}")))?
    } else {
        Vec::new()
    };

    let pairing_splits = subprocess_pairing_splits(sets, &cuts, model, evaluated)
        .map_err(|e| err(format!("failed to compile the pairing amplitudes: {e}")))?;
    let vetoes = with_pairing_vetoes(vetoes, sets, &pairing_splits, &cuts, &forbidden, evaluated)
        .map_err(|e| err(e.to_string()))?;
    let amps: Vec<&BoundAmplitude<f64>> = bounds.iter().collect();
    let mut integ = FixedBeamIntegrand::new(amps, &cuts, initial, final_masses, spin_color_avg);
    integ.use_onshell_veto(&vetoes, evaluated);
    integ.use_pairing_weights(&pairing_splits, evaluated);
    integ.use_resonances(&resonances);
    // The grids were trained under the artifact's maps; the channels are rebuilt
    // under exactly those, whatever the rule would choose today.
    integ.set_map_options(MapOptions::fixed(artifact.maps));
    integ
        .use_running_coupling(&subprocess_diagrams(sets), model, evaluated, rc)
        .map_err(|e| err(format!("run card scale prescription: {e}")))?;

    let alphas: Vec<f64> = artifact.channels.iter().map(|c| c.alpha).collect();
    check_alphas(&alphas)?;
    match integ.use_multichannel_with_alphas(&diagrams, evaluated, &alphas) {
        Some(Err(built)) => {
            return Err(err(format!(
                "the artifact banks {} channel grids but this process enumerates {built} \
                 diagrams: the grids were trained on a different process",
                alphas.len()
            )))
        }
        Some(Ok(())) => {}
        None => {
            if alphas.len() != 1 {
                return Err(err(
                    "the artifact banks several channel grids but the process enumerates no \
                     diagrams to map them onto",
                ));
            }
        }
    }
    check_channel_maps(artifact, integ.channel_map_keys())?;
    for (j, channel) in artifact.channels.iter().enumerate() {
        if channel.grid.ndim() != integ.channel_grid_ndim() {
            return Err(err(format!(
                "channel {j}'s banked grid is over {} coordinates, this process's channels over \
                 {}: the grids were trained on a different process",
                channel.grid.ndim(),
                integ.channel_grid_ndim()
            )));
        }
    }

    let records: Vec<SubprocessRecord> = evals
        .iter()
        .map(|e| SubprocessRecord::new(e, model, evaluated))
        .collect::<Result<_, _>>()
        .map_err(|e| err(format!("cannot build a subprocess record: {e}")))?;
    let (beam_pdg, beam_energy) = match initial {
        InitialState::Beams(_) => (beam_pdg(&records)?, [rc.ebeam1, rc.ebeam2]),
        InitialState::Decay(decay) => (decay_pdg(&records)?, [decay.mass(), 0.0]),
    };
    let observable = initial.observable();

    let stop = options.stop.cloned().unwrap_or_default();
    integ.stop_at_fault(stop.clone());
    drop(quiet);
    let scanned = maxima_for(&integ, artifact, options, &stop, stage, observable);
    // A fault stops the scan, whose own error would only say that it stopped.
    refuse_sampled_fault(integ.fault())?;
    let maxima = scanned?;
    if stage == Stage::ScanOnly {
        return Ok(Generated::Maxima(stored_maxima(&maxima)));
    }

    let alpha_qed = evaluated
        .param_values
        .get("aEW")
        .map(|v| v.re)
        .unwrap_or(0.0);

    let mut source = SampleSource::new(
        &integ,
        &records,
        maxima.unweighter,
        options.seed ^ GEN_SEED_OFFSET,
        rc,
        alpha_qed,
        &process_of,
        &resonances,
        reweight_plan.as_ref().map(ReweightPlan::bind),
    );

    let strategy = weight_strategy(options);
    let plan = EmitPlan {
        nevents,
        sigma_pb: artifact.sigma_pb,
        sigma_err_pb: artifact.sigma_err_pb,
        // One final-state multiplicity: the whole file is normalised to the
        // integration.
        parts: Vec::new(),
        beam_pdg,
        beam_energy,
        // No parton densities on a fixed-energy or a decay run; `PDFSUP` is
        // still MadEvent's, read off the card's `pdlabel`.
        pdf_group: [0, 0],
        pdf_set: [rc.pdfsup(); 2],
        process_ids: process_ids(parsed),
        trailer: vec![generator_element(
            "vibegraph",
            env!("CARGO_PKG_VERSION"),
            "",
        )],
        header_blocks: vec![slha_block(evaluated), assets.inputs.header_block()],
        header: Some(file_header(
            options,
            artifact,
            strategy.as_ref(),
            &maxima.scan,
            observable,
        )),
        reweights: declared_reweights(reweight_plan.as_ref()),
        event_norm: settings.event_norm,
        systematics: None,
    };

    let summary = emit_to(options, &mut source, &plan, strategy.as_ref(), &|| {
        refuse_sampled_fault(integ.fault())
    })?;
    report_resonances(source.tally, summary.drawn);
    if reweight_plan.is_some() {
        source.audit.finish(&options.out)?;
    }
    report(
        artifact,
        source.stats(),
        source.sigma_pb(),
        &summary,
        strategy.as_ref(),
        settings.event_norm,
        observable,
    );
    Ok(Generated::Sample(GenerateSummary {
        overweight_share: source.stats().overweight_weight_share(),
        acceptance: source.stats().efficiency(),
        sample: summary,
        maxima: maxima.source,
        scan: maxima.scan,
    }))
}

/// Compile and plan the reweighting of `sets`, the run's concrete subprocesses in
/// the indexing its event source reports, and say what each event will cost.
fn reweight_plan(
    sets: &[(&DiagramSet, Option<&Cuts>)],
    forbidden_onshell: &[i64],
    model: &UFOModel,
    evaluated: &EvaluatedModel,
    (launches, options): (Vec<Launch>, ReweightOptions),
) -> Result<ReweightPlan, GenerateError> {
    let n = launches.len();
    let plan = ReweightPlan::with_cut_filters(
        sets,
        forbidden_onshell,
        model,
        evaluated,
        launches,
        options,
    )
    .map_err(|e| err(format!("reweighting: {e}")))?;
    report_reweighting(n, plan.helicity(), &plan.summary());
    Ok(plan)
}

/// One line per distinct subprocess plan: how many subprocesses share it, how
/// many amplitude evaluations an event costs, and what serves the hypotheses.
fn report_reweighting(hypotheses: usize, helicity: HelicityRatio, summary: &[SubprocessSummary]) {
    let mut lines: Vec<(String, usize)> = Vec::new();
    for sub in summary {
        let mut parts: Vec<String> = sub
            .polynomial
            .iter()
            .map(|g| {
                format!(
                    "{} as a polynomial in {} ({} amplitude monomials)",
                    g.hypotheses,
                    g.params.join(","),
                    g.terms
                )
            })
            .collect();
        if sub.exact > 0 {
            parts.push(format!("{} evaluated directly", sub.exact));
        }
        if sub.unchanged > 0 {
            parts.push(format!("{} not moving |M|^2", sub.unchanged));
        }
        let line = format!(
            "{} evaluations per event: {}",
            sub.evaluations(),
            parts.join(", ")
        );
        match lines.iter_mut().find(|(l, _)| *l == line) {
            Some((_, count)) => *count += 1,
            None => lines.push((line, 1)),
        }
    }
    let ratio = match helicity {
        HelicityRatio::Summed => "helicity-summed",
        HelicityRatio::Event => "in each event's own helicity",
    };
    info!("reweight: {hypotheses} hypotheses, each ratio {ratio}");
    for (line, count) in lines {
        info!("reweight: {count} subprocess(es), {line}");
    }
}

/// The `(id, description)` of every hypothesis the file declares.
fn declared_reweights(plan: Option<&ReweightPlan>) -> Vec<(String, String)> {
    plan.map(|p| {
        p.launches()
            .iter()
            .map(|l| (l.id.clone(), l.info.clone()))
            .collect()
    })
    .unwrap_or_default()
}

/// A scan's maxima with the recipe it ran under, as an artifact stores them.
fn stored_maxima(maxima: &RunMaxima) -> StoredMaxima {
    StoredMaxima {
        budget: maxima.scan.budget.into(),
        excess_share: maxima.scan.excess_share,
        seed: maxima.scan.seed,
        channels: maxima.unweighter.stored_channels(),
    }
}

/// How a scan budget reads in the log.
pub fn describe_scan_budget(budget: ScanBudget) -> String {
    match budget {
        ScanBudget::PerChannel(n) => format!("{n} scan points per channel"),
        ScanBudget::IntegrationShare => {
            "each channel's share of the integration budget".to_string()
        }
        ScanBudget::ScaledShare(k) => {
            format!("{k} times each channel's share of the integration budget")
        }
    }
}

/// The budget and rule a run scans or reads its maxima under. Each is the one
/// the options name; else the stored scan's, where somebody chose that scan
/// ([`ScanOrigin::Command`]); else the strategy's default. `stored` is `None`
/// where the artifact stores no scan, or none with a record of its origin.
fn recipe(
    options: &GenerateOptions<'_>,
    stored: Option<(&StoredMaxima, &MaximaScanRecord)>,
) -> (ScanBudget, MaxRule) {
    let chosen = stored
        .filter(|(_, record)| is_chosen(record))
        .map(|(stored, _)| stored);
    let budget = options
        .scan_points
        .or_else(|| chosen.map(|stored| stored.budget.into()))
        .unwrap_or(ScanBudget::IntegrationShare);
    let rule = options
        .max_rule
        .or_else(|| {
            chosen.map(|stored| {
                MaxRule::truncated(stored.excess_share)
                    .expect("a scan is stored under a truncation below one")
            })
        })
        .unwrap_or_else(|| default_max_rule(options.strategy));
    (budget, rule)
}

/// Whether somebody chose the recipe of the scan `record` describes.
fn is_chosen(record: &MaximaScanRecord) -> bool {
    matches!(record.origin, ScanOrigin::Command { .. })
}

/// Why stored maxima cannot stand in for a run's own scan.
#[derive(Debug, PartialEq)]
enum MaximaMismatch {
    Budget {
        asked: ScanBudget,
        stored: ScanBudget,
    },
    Truncation {
        asked: f64,
        stored: f64,
    },
    Channels {
        stored: usize,
        artifact: usize,
    },
}

/// Why `stored` cannot stand in for a scan of `channels` channels under
/// `(budget, rule)`, or `None` where it can: the recipe must be the run's own
/// ([`recipe`]), and the maxima must cover the channels.
fn stored_maxima_mismatch(
    stored: &StoredMaxima,
    channels: usize,
    (budget, rule): (ScanBudget, MaxRule),
) -> Option<MaximaMismatch> {
    if budget != stored.budget.into() {
        return Some(MaximaMismatch::Budget {
            asked: budget,
            stored: stored.budget.into(),
        });
    }
    let asked = rule.excess_share();
    if stored.excess_share != asked {
        return Some(MaximaMismatch::Truncation {
            asked,
            stored: stored.excess_share,
        });
    }
    (stored.channels.len() != channels).then_some(MaximaMismatch::Channels {
        stored: stored.channels.len(),
        artifact: channels,
    })
}

/// Say why this run scans although the artifact stores maxima: a warning where
/// somebody chose them, whose one purpose is that every job reads the same ones.
fn log_mismatch(mismatch: &MaximaMismatch, options: &GenerateOptions<'_>, chosen: bool) {
    let channels = |stored, artifact| {
        format!("the stored maxima cover {stored} channels, the artifact has {artifact}")
    };
    if chosen {
        let why = match *mismatch {
            MaximaMismatch::Budget { asked, stored } => format!(
                "--scan-points asks for {}, they were scanned on {}",
                describe_scan_budget(asked),
                describe_scan_budget(stored)
            ),
            MaximaMismatch::Truncation { asked, stored } => {
                format!("--max-truncation asks for {asked}, they were scanned at {stored}")
            }
            MaximaMismatch::Channels { stored, artifact } => channels(stored, artifact),
        };
        warn!(
            "maxima:   not reading the maxima stored by scan-maxima: {why}. This job scans its \
             own; to give every job the same ones, store them with `vibegraph scan-maxima`."
        );
        return;
    }
    let why = match *mismatch {
        MaximaMismatch::Budget { asked, stored } => format!(
            "--scan-points asks for {}, the stored maxima were scanned on {}",
            describe_scan_budget(asked),
            describe_scan_budget(stored)
        ),
        MaximaMismatch::Truncation { asked, .. } if options.max_rule.is_none() => {
            let name = match options.strategy {
                Strategy::Buffer => "buffer",
                Strategy::StochasticRounding => "stochastic-rounding",
                Strategy::Unit => "unit",
                Strategy::Quota => "quota",
            };
            format!("{name} strategy truncates at {asked}")
        }
        MaximaMismatch::Truncation { asked, stored } => format!(
            "--max-truncation asks for {asked}, the stored maxima were truncated at {stored}"
        ),
        MaximaMismatch::Channels { stored, artifact } => channels(stored, artifact),
    };
    info!("scan:     not reading stored maxima: {why}");
}

/// The unweighter of a run, and the scan its maxima are.
struct RunMaxima {
    unweighter: Unweighter,
    source: MaximaSource,
    scan: ScanSummary,
}

/// The run's unweighter: the artifact's stored maxima where they were scanned
/// under the run's own [`recipe`] and no rescan is asked for, a scan of the
/// frozen grids under that recipe otherwise. Either way the log says which, and
/// on a scan why the stored maxima were not used.
///
/// A [`Stage::ScanOnly`] run always scans, on the options' seed itself; a
/// sampling run scans on a seed derived from the generation seed. A raised
/// `stop` abandons the scan.
fn maxima_for<I: ChannelIntegrand + Sync>(
    integ: &I,
    artifact: &IntegrateArtifact,
    options: &GenerateOptions<'_>,
    stop: &StopSignal,
    stage: Stage,
    observable: Observable,
) -> Result<RunMaxima, GenerateError> {
    let record = artifact.maxima_scan.as_ref();
    let (budget, rule) = recipe(options, artifact.stored_maxima.as_ref().zip(record));
    let chosen = record.is_some_and(is_chosen);
    let seed = match stage {
        Stage::ScanOnly => options.seed,
        Stage::Sample => scan_seed(options.seed),
    };
    if stage == Stage::Sample {
        match &artifact.stored_maxima {
            None => info!(
                "scan:     not reading stored maxima: the artifact stores no maxima (format \
                 version {})",
                artifact.format_version
            ),
            Some(_) if options.rescan => {
                info!("scan:     not reading stored maxima: --rescan asks for a scan")
            }
            Some(stored) => {
                match stored_maxima_mismatch(stored, artifact.channels.len(), (budget, rule)) {
                    Some(mismatch) => log_mismatch(&mismatch, options, chosen),
                    None => {
                        return read_maxima(
                            integ, artifact, stored, options, rule, chosen, seed, observable,
                        )
                    }
                }
            }
        }
    }
    let scan = Unweighter::try_scan_stoppable(
        integ,
        artifact
            .channels
            .iter()
            .map(|c| (&c.grid, budget.draws_for(c.neval))),
        seed,
        rule,
        Some(stop),
    )?
    .ok_or(GenerateError::ScanStopped)?;
    let summed_maximum = scan.total_w_max() * observable.per_natural_unit();
    let summary = ScanSummary {
        budget,
        excess_share: rule.excess_share(),
        seed,
        source: ScanSource::Generate,
        summed_maximum,
        expected_acceptance: expected_acceptance(artifact, summed_maximum),
    };
    let scan = scaled(scan, options.max_scale);
    report_scan(&scan, artifact, budget, rule, observable, options.on_scan);
    Ok(RunMaxima {
        unweighter: scan,
        source: MaximaSource::Scanned,
        scan: summary,
    })
}

/// The run's unweighter over the artifact's `stored` maxima, which were scanned
/// under `rule`; `seed` is what the streams a scan would draw on are seeded
/// with.
#[allow(clippy::too_many_arguments)]
fn read_maxima<I: ChannelIntegrand + Sync>(
    integ: &I,
    artifact: &IntegrateArtifact,
    stored: &StoredMaxima,
    options: &GenerateOptions<'_>,
    rule: MaxRule,
    chosen: bool,
    seed: u64,
    observable: Observable,
) -> Result<RunMaxima, GenerateError> {
    let scan = Unweighter::from_stored(
        integ,
        artifact.channels.iter().map(|c| &c.grid),
        &stored.channels,
        seed,
    )?;
    info!(
        "maxima:   stored by {}: {}, {}, scan seed {}; not scanned",
        if chosen { "scan-maxima" } else { "integrate" },
        describe_scan_budget(stored.budget.into()),
        describe_rule(rule),
        stored.seed
    );
    let default = default_max_rule(Strategy::Buffer);
    if chosen && options.strategy == Strategy::Buffer && rule != default {
        let share = default.excess_share();
        info!(
            "maxima:   --strategy buffer truncates at {share} by default; this run reads maxima \
             truncated at {}{}, as scan-maxima stored them. Name --max-truncation {share} to \
             scan at the default",
            rule.excess_share(),
            match rule {
                MaxRule::Extremum => " (the largest weight seen)",
                MaxRule::Truncated { .. } => "",
            }
        );
    }
    let scan = scaled(scan, options.max_scale);
    report_efficiency(&scan, artifact, rule, observable, options.on_scan);
    Ok(RunMaxima {
        unweighter: scan,
        source: MaximaSource::Stored,
        scan: ScanSummary::stored(artifact, observable).expect("the maxima just read are stored"),
    })
}

/// `scan` with its maxima multiplied by `factor`, logged when it is not one.
fn scaled(mut scan: Unweighter, factor: f64) -> Unweighter {
    if factor != 1.0 {
        scan.scale_maxima(factor);
        info!("maxima:   every channel's maximum multiplied by a safety factor of {factor}");
    }
    scan
}

/// How a maximum rule reads in the log.
pub fn describe_rule(rule: MaxRule) -> String {
    match rule {
        MaxRule::Extremum => "the largest weight seen".to_string(),
        MaxRule::Truncated { excess_share } => format!("truncated at {excess_share}"),
    }
}

/// The predicted efficiency and the maxima's truncation, for maxima a scan
/// did not produce in this run.
fn report_efficiency(
    scan: &Unweighter,
    artifact: &IntegrateArtifact,
    rule: MaxRule,
    observable: Observable,
    on_scan: Option<&(dyn Fn(f64) + Sync)>,
) {
    let unit = observable.per_natural_unit();
    let efficiency = artifact.sigma_pb / (scan.total_w_max() * unit);
    if let Some(observe) = on_scan {
        observe(efficiency);
    }
    info!(
        "maxima:   sum w_max {:.6e}, predicted efficiency {efficiency:.4e}, \
         summing to {:.4} of the summed largest weight ({})",
        scan.total_w_max() * unit,
        scan.total_w_max() / scan.total_w_peak(),
        describe_rule(rule),
    );
    warn_on_empty_channels(scan, artifact);
}

/// What the frozen scan cost and what it found, then the channels it never
/// reached.
///
/// The draw count and the rule are both printed because between them they set the
/// maxima every overweight number the run goes on to print is measured against.
fn report_scan(
    scan: &Unweighter,
    artifact: &IntegrateArtifact,
    budget: ScanBudget,
    rule: MaxRule,
    observable: Observable,
    on_scan: Option<&(dyn Fn(f64) + Sync)>,
) {
    let draws = budget.total_draws(artifact.channels.iter().map(|c| c.neval));
    let per_channel = describe_scan_budget(budget);
    let unit = observable.per_natural_unit();
    let efficiency = artifact.sigma_pb / (scan.total_w_max() * unit);
    if let Some(observe) = on_scan {
        observe(efficiency);
    }
    info!(
        "scan:     {draws} points over {} channels ({per_channel}), sum w_max {:.6e}, \
         predicted efficiency {efficiency:.4e}",
        artifact.channels.len(),
        scan.total_w_max() * unit,
    );
    match rule {
        MaxRule::Extremum => info!("maxima:   the largest weight each channel's scan saw"),
        MaxRule::Truncated { excess_share } => info!(
            "maxima:   {:.3}% of each channel's scanned cross section left above them, \
             summing to {:.4} of the summed largest weight",
            100.0 * excess_share,
            scan.total_w_max() / scan.total_w_peak()
        ),
    }
    warn_on_empty_channels(scan, artifact);
}

/// `empty`, the channels a scan found no point of, as those the integration
/// banked no cross section for and those it did.
fn split_empty_channels(empty: &[usize], artifact: &IntegrateArtifact) -> (Vec<usize>, Vec<usize>) {
    empty
        .iter()
        .partition(|&&j| artifact.channels[j].sigma_pb == 0.0)
}

/// A channel the frozen scan never reached is never drawn from, so its share of the
/// banked cross section is simply missing from the sample. That is a property of the
/// run worth saying out loud rather than a failure. A channel with no cross section
/// has no share to miss, and is reported apart.
fn warn_on_empty_channels(scan: &Unweighter, artifact: &IntegrateArtifact) {
    let (carrying_none, missed) = split_empty_channels(&scan.empty_channels(), artifact);
    let total = artifact.channels.len();
    if !carrying_none.is_empty() {
        info!(
            "{} of {total} channels carry no cross section in the integration (every point it \
             drew there was cut away or had a zero matrix element) and are never drawn from; the \
             sample misses nothing by them ({carrying_none:?})",
            carrying_none.len(),
        );
    }
    if !missed.is_empty() {
        let share: f64 = missed.iter().map(|&j| artifact.channels[j].sigma_pb).sum();
        warn!(
            "{} of {total} channels produced no point in the weight scan and will never be drawn \
             from ({missed:?}); their share of the banked cross section, {:.3e} of it, is missing \
             from the sample",
            missed.len(),
            share / artifact.sigma_pb,
        );
    }
}

fn weight_strategy(options: &GenerateOptions<'_>) -> Box<dyn UnweightStrategy> {
    match options.strategy {
        Strategy::Buffer => Box::new(Buffer),
        Strategy::StochasticRounding => {
            Box::new(StochasticRounding::new(options.seed ^ ROUNDING_SEED_OFFSET))
        }
        Strategy::Unit => Box::new(UnitWeight::new(options.seed ^ ROUNDING_SEED_OFFSET)),
        Strategy::Quota => Box::new(Quota::new(options.seed ^ ROUNDING_SEED_OFFSET)),
    }
}

/// The provenance block the file carries in its `<header>`. It names the scan
/// the maxima came from and not whether this run read or ran it: the same scan
/// either way gives the same file.
fn file_header(
    options: &GenerateOptions<'_>,
    artifact: &IntegrateArtifact,
    strategy: &dyn UnweightStrategy,
    scan: &ScanSummary,
    observable: Observable,
) -> String {
    let quantity = match observable {
        Observable::CrossSection => "sigma",
        // MadEvent's decay-run convention: `XSECUP` and `XWGTUP` carry the
        // width, in GeV, where a scattering run's carry picobarns.
        Observable::PartialWidth => "width (XSECUP and XWGTUP in GeV)",
    };
    format!(
        "process {}\nartifact {}\nintegration {quantity} {:.6e} +- {:.6e} {}\nseed {}\n\
         maxima {} truncation {} scan seed {}\n{}",
        artifact.process,
        options.artifact_label,
        artifact.sigma_pb,
        artifact.sigma_err_pb,
        observable.unit(),
        options.seed,
        scan.budget,
        scan.excess_share,
        scan.seed,
        strategy.describe(),
    )
}

fn emit_to(
    options: &GenerateOptions<'_>,
    source: &mut dyn EventSource,
    plan: &EmitPlan,
    strategy: &dyn UnweightStrategy,
    refusal: &dyn Fn() -> Result<(), GenerateError>,
) -> Result<EmitSummary, GenerateError> {
    let partial = partial_path(&options.out);
    let written = write_events(options, &partial, source, plan, strategy);
    // Before the strategy's own error, which for a source that ended at the
    // refusal would only say the sample could not be filled.
    let written = refusal().and(written);
    match written {
        Ok(summary) => {
            std::fs::rename(&partial, &options.out).map_err(|e| {
                let _ = std::fs::remove_file(&partial);
                err(format!(
                    "cannot move {} to {}: {e}",
                    partial.display(),
                    options.out.display()
                ))
            })?;
            Ok(summary)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&partial);
            Err(e)
        }
    }
}

fn write_events(
    options: &GenerateOptions<'_>,
    partial: &std::path::Path,
    source: &mut dyn EventSource,
    plan: &EmitPlan,
    strategy: &dyn UnweightStrategy,
) -> Result<EmitSummary, GenerateError> {
    use std::io::Write;

    let io = |e: std::io::Error| err(format!("cannot write {}: {e}", partial.display()));
    let file = std::fs::File::create(partial)
        .map_err(|e| err(format!("cannot create {}: {e}", partial.display())))?;
    let sink = std::io::BufWriter::new(file);
    let mut emit = |sink: &mut dyn Write| {
        strategy
            .emit(source, plan, sink)
            .map_err(|e| err(e.to_string()))
    };
    let (summary, mut file) = match options.encoding {
        OutputEncoding::Plain => {
            let mut sink = sink;
            let summary = emit(&mut sink)?;
            (summary, sink)
        }
        OutputEncoding::Gzip => {
            let mut sink = flate2::write::GzEncoder::new(sink, flate2::Compression::default());
            let summary = emit(&mut sink)?;
            (summary, sink.finish().map_err(io)?)
        }
        OutputEncoding::Zstd => {
            let mut sink = zstd::stream::write::Encoder::new(sink, 3).map_err(io)?;
            let summary = emit(&mut sink)?;
            (summary, sink.finish().map_err(io)?)
        }
    };
    file.flush().map_err(io)?;
    Ok(summary)
}

/// Resolve the record layer's view of every flavour a group's events can be
/// labelled with.
///
/// One compiled amplitude serves the whole group, so each member is that
/// amplitude's record relabelled: the PDG codes, the colour reps and the colour-flow
/// table are the member's own — a group may join subprocesses that route their colour
/// lines between different pairs of legs — and an exchanged beam ordering additionally
/// trades the two incoming legs of every per-leg field.
fn flavor_records(
    groups: &FlavorGroups,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
) -> Result<FlavorRecords, GenerateError> {
    let mut out = Vec::with_capacity(groups.groups().len());
    for group in groups.groups() {
        let base = SubprocessRecord::new(group.evaluator(), model, evaluated)
            .map_err(|e| err(format!("cannot build a subprocess record: {e}")))?;
        let mut members = Vec::with_capacity(group.members().len());
        for (i, member) in group.members().iter().enumerate() {
            let mut slots = [None, None];
            for ordering in [BeamOrdering::Direct, BeamOrdering::Exchanged] {
                if ordering == BeamOrdering::Exchanged && !member.has_mirror() {
                    continue;
                }
                let (pdg, order) = group.event_legs(i, ordering);
                let legs = group.event_leg_colors(i, ordering);
                slots[ordering_slot(ordering)] = Some(
                    base.relabelled(&order, &pdg, &legs, &member.flows)
                        .map_err(|e| err(format!("cannot relabel {pdg:?}: {e}")))?,
                );
            }
            members.push(slots);
        }
        out.push(members);
    }
    Ok(out)
}

/// The artifact's channels, matched to this process's **position by position**.
///
/// A hadronic channel is a `(group, diagram)` pair, or the pairs sharing one map
/// — of one multiplicity, on a card of several — and the grids are banked in the integrand's own channel
/// order, so the same set of keys in another order would install every grid on
/// the wrong channel — a run that samples a perfectly plausible wrong
/// distribution with nothing else to show for it. Comparing counts, or comparing
/// the keys as a set, would not see it.
fn check_channel_keys(
    artifact: &IntegrateArtifact,
    integ: &MultiplicitySum<'_>,
) -> Result<(), GenerateError> {
    let derived = integ.channel_keys();
    if artifact.channels.len() != derived.len() {
        return Err(err(format!(
            "the artifact banks {} channel grids but this process has {} (group, diagram) \
             channels: the grids were trained on a different process",
            artifact.channels.len(),
            derived.len()
        )));
    }
    for (j, (banked, want)) in artifact.channels.iter().zip(&derived).enumerate() {
        if banked.key != *want {
            return Err(err(format!(
                "the artifact's channel {j} is {:?} but this process's channel {j} is {want:?}: \
                 the grids were trained on a different process, or on the same one in a \
                 different channel order",
                banked.key
            )));
        }
        if banked.grid.ndim() != integ.channel_grid_ndim(j) {
            return Err(err(format!(
                "channel {j}'s banked grid is over {} coordinates, this process's channel over \
                 {}: the grids were trained on a different process",
                banked.grid.ndim(),
                integ.channel_grid_ndim(j)
            )));
        }
    }
    Ok(())
}

/// The rebuilt channels' maps against the ones the artifact's grids were
/// trained through, compared by [`channel_map_digest`]. Equal keys and grid
/// dimensions say the channels are the same diagrams; they do not say the
/// diagrams got the same maps, and a grid replayed through another map samples
/// a plausible wrong distribution.
fn check_channel_maps(artifact: &IntegrateArtifact, keys: &[String]) -> Result<(), GenerateError> {
    let rebuilt = channel_map_digest(keys);
    if rebuilt != artifact.channel_map_digest {
        return Err(err(format!(
            "the artifact's channel-map digest is {} but this build's channels give {rebuilt}: \
             the phase-space maps changed since this grid was trained, so re-integrate with \
             `vibegraph integrate`",
            artifact.channel_map_digest
        )));
    }
    Ok(())
}

/// Rebuild the hadronic integrand the artifact describes, unweight against its
/// frozen grids, and write the file.
///
/// Every physics input is taken from the artifact's recorded run card and the
/// assets it was integrated against; the channel selection weights are
/// *installed* from the artifact rather than re-surveyed, because a survey
/// reproduces them only by accident and `alpha_j` enters every channel's weight.
// The settings, options and parsed densities are each the caller's, and the
// stage says how far to run; bundling them would only move the list one level
// out.
#[allow(clippy::too_many_arguments)]
fn generate_proton_sample(
    artifact: &IntegrateArtifact,
    assets: &GenerateAssets<'_>,
    settings: &GenerateSettings,
    options: &GenerateOptions<'_>,
    set: &PdfSet,
    pdf: &PdfMember,
    precompiled: Vec<Option<AmplitudeEvaluator>>,
    stage: Stage,
) -> Result<Generated, GenerateError> {
    let GenerateAssets {
        card: parsed,
        model,
        evaluated,
        ..
    } = *assets;
    let rc = &artifact.run_card;
    let nevents = settings.nevents as usize;
    let launches = options.reweight.clone();
    let beams = ProtonBeams::from_run_card(rc);
    let sqrt_s_had = beams.sqrt_s();

    let quiet = quiet_rebuild();
    let MultiplicityGroups { groups, vetoes, .. } = multiplicity_groups_of_with(
        artifact.sets.clone(),
        precompiled,
        &forbidden_onshell(parsed, model)?,
        model,
        evaluated,
        rc,
    )
    .map_err(|e| err(e.to_string()))?;
    refuse_rounding_on_mixed_multiplicity(options.strategy, groups.len())?;
    let mut parts_records = Vec::with_capacity(groups.len());
    // Under matching every record lists the resonances the clustering found on
    // their Breit–Wigner, whatever the card's decays.
    let matched = rc.int("ickkw") > 0;
    for part_groups in &groups {
        let (resonances, member_codes) = if has_decay_chains(parsed) || matched {
            group_resonances(part_groups, model, evaluated, rc.float("bwcutoff"))?
        } else {
            (Vec::new(), Vec::new())
        };
        parts_records.push(PartRecords {
            records: flavor_records(part_groups, model, evaluated)?,
            resonances,
            member_codes,
        });
    }
    let amps: Vec<Vec<BoundAmplitude<f64>>> = groups
        .iter()
        .map(|part| {
            part.groups()
                .iter()
                .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), evaluated))
                .collect()
        })
        .collect();

    // The grids were trained under the artifact's maps; the channels and the `τ`
    // draw are rebuilt under exactly those, whatever the rule would choose today.
    let maps = multiplicity_maps(
        &groups,
        evaluated,
        sqrt_s_had,
        MapOptions::fixed(artifact.maps),
    );
    let mut parts = Vec::with_capacity(groups.len());
    for (((part_groups, part_amps), part_vetoes), records) in
        groups.iter().zip(&amps).zip(&vetoes).zip(&parts_records)
    {
        let mut integ = ProtonIntegrand::new_with_maps(
            part_groups,
            part_amps,
            evaluated,
            pdf,
            beams,
            rc.dsqrt_q2fact1,
            maps,
        )
        .map_err(|e| err(format!("failed to build the hadronic integrand: {e}")))?;
        integ.use_onshell_veto(part_vetoes, evaluated);
        integ
            .use_run_card_scales(
                model,
                evaluated,
                rc,
                Some(pdf.alpha_s_info().unwrap_or(&set.info.alpha_s)),
            )
            .map_err(|e| err(format!("run card scale prescription: {e}")))?;
        if has_decay_chains(parsed) {
            integ.use_resonances(&records.resonances);
        }
        parts.push(integ);
    }
    let mut integ = MultiplicitySum::new(parts);

    check_channel_keys(artifact, &integ)?;
    check_channel_maps(artifact, &integ.channel_map_keys())?;
    let alphas: Vec<f64> = artifact.channels.iter().map(|c| c.alpha).collect();
    for k in 0..groups.len() {
        check_alphas(&alphas[integ.offsets()[k]..integ.offsets()[k + 1]])?;
    }
    integ.set_channel_alphas(alphas);

    // Every member of every part, in the order `member_offsets` indexes them.
    let reweight_plan = launches
        .map(|l| {
            // Each member is cut by its group's filter, whose pairing weight its
            // events carry.
            let members: Vec<(&DiagramSet, Option<&Cuts>)> = groups
                .iter()
                .flat_map(FlavorGroups::groups)
                .flat_map(|g| {
                    (0..g.members().len()).map(move |i| (g.member_diagram_set(i), Some(g.cuts())))
                })
                .collect();
            reweight_plan(
                &members,
                &forbidden_onshell(parsed, model)?.ids(),
                model,
                evaluated,
                l,
            )
        })
        .transpose()?;
    let beam_pdg = PROTON_BEAM_PDG;

    let systematics = systematics_writer(
        settings,
        assets.systematics,
        &groups,
        &declared_reweights(reweight_plan.as_ref()),
    )?;
    let record_fill = settings
        .systematics
        .enabled
        .then(|| RecordFill::new(&groups, model, pdf));

    let stop = options.stop.cloned().unwrap_or_default();
    integ.stop_at_fault(&stop);
    drop(quiet);
    let scanned = maxima_for(
        &integ,
        artifact,
        options,
        &stop,
        stage,
        Observable::CrossSection,
    );
    // A fault stops the scan, whose own error would only say that it stopped.
    refuse_sampled_fault(integ.fault())?;
    let maxima = scanned?;
    if stage == Stage::ScanOnly {
        return Ok(Generated::Maxima(stored_maxima(&maxima)));
    }

    let alpha_qed = evaluated
        .param_values
        .get("aEW")
        .map(|v| v.re)
        .unwrap_or(0.0);
    let mut source = ProtonSampleSource::new(
        &integ,
        &parts_records,
        maxima.unweighter,
        options.seed ^ GEN_SEED_OFFSET,
        alpha_qed,
        reweight_plan.as_ref().map(ReweightPlan::bind),
        record_fill,
        options.strategy == Strategy::Quota,
    );

    let strategy = weight_strategy(options);
    let plan = EmitPlan {
        nevents,
        sigma_pb: artifact.sigma_pb,
        sigma_err_pb: artifact.sigma_err_pb,
        parts: part_sigmas(artifact, integ.offsets()),
        beam_pdg,
        beam_energy: [rc.ebeam1, rc.ebeam2],
        // MadGraph writes the LHAPDF id in `PDFSUP` and leaves `PDFGUP` at zero,
        // the accord's "the set is named by its LHAPDF id alone" spelling.
        pdf_group: [0, 0],
        pdf_set: [rc.pdfsup(); 2],
        process_ids: process_ids(parsed),
        trailer: vec![generator_element(
            "vibegraph",
            env!("CARGO_PKG_VERSION"),
            "",
        )],
        // The card a shower's MLM matching reads its parameters from, and
        // MadGraph's systematics module its beams and PDF, the parameter card
        // it reads masses and widths from, then what the weights were
        // computed from.
        header_blocks: if matched || settings.systematics.enabled {
            vec![
                mg_run_card(rc, settings, options.seed),
                slha_block(evaluated),
                assets.inputs.header_block(),
            ]
        } else {
            vec![slha_block(evaluated), assets.inputs.header_block()]
        },
        header: Some(file_header(
            options,
            artifact,
            strategy.as_ref(),
            &maxima.scan,
            Observable::CrossSection,
        )),
        reweights: declared_reweights(reweight_plan.as_ref()),
        event_norm: settings.event_norm,
        systematics,
    };

    let summary = emit_to(options, &mut source, &plan, strategy.as_ref(), &|| {
        refuse_sampled_fault(integ.fault())
    })?;
    report_resonances(source.tally, summary.drawn);
    if reweight_plan.is_some() {
        source.audit.finish(&options.out)?;
    }
    let stats = source.stats();
    report(
        artifact,
        &stats,
        source.sigma_pb(),
        &summary,
        strategy.as_ref(),
        settings.event_norm,
        Observable::CrossSection,
    );
    report_heaviest(artifact, &integ, &stats);
    Ok(Generated::Sample(GenerateSummary {
        overweight_share: stats.overweight_weight_share(),
        acceptance: stats.efficiency(),
        sample: summary,
        maxima: maxima.source,
        scan: maxima.scan,
    }))
}

/// Name the channel the heaviest overweight trial was drawn in and, at debug
/// level, take each kept heavy trial apart: the frozen grid's Jacobian per
/// coordinate, the channel's `αⱼ`, the integrand `f`, the mixture density `g` and
/// the channels carrying the most of it, and the point's momenta.
///
/// The weight is `jacobian · αⱼ f/g`, so the dump says which factor made it
/// large: a grid that thinned its sampling there, a channel with too small a
/// selection weight, or a point no channel's density follows.
fn report_heaviest(
    artifact: &IntegrateArtifact,
    integ: &MultiplicitySum<'_>,
    stats: &UnweightStats,
) {
    let Some(top) = stats.heaviest.first() else {
        return;
    };
    info!(
        "heaviest: w/w_max {:.3} in channel {} {:?}",
        top.ratio, top.channel, artifact.channels[top.channel].key
    );
    if !tracing::enabled!(tracing::Level::DEBUG) {
        return;
    }
    let unit = Observable::CrossSection.per_natural_unit();
    let map_keys = integ.channel_map_keys();
    for (rank, trial) in stats.heaviest.iter().enumerate() {
        let banked = &artifact.channels[trial.channel];
        let ndim = banked.grid.ndim();
        let factors = banked.grid.jacobian_factors(&trial.u[..ndim]);
        let w_max = trial.jacobian * trial.value / trial.ratio;
        tracing::debug!(
            "heavy {rank}: w/w_max {:.4e} in channel {} {:?} (σⱼ {:.4e} pb, α {:.4e}), \
             w_max {:.4e}, Jacobian {:.4e} = {:.3?}, value {:.4e}, u {:.6?}",
            trial.ratio,
            trial.channel,
            banked.key,
            banked.sigma_pb,
            banked.alpha,
            w_max * unit,
            trial.jacobian,
            factors,
            trial.value * unit,
            trial.u,
        );
        let Some((part, anatomy)) = integ.point_anatomy(trial.channel, &trial.u) else {
            tracing::debug!("heavy {rank}: the point carries no weight when rebuilt");
            continue;
        };
        let offset = integ.offsets()[part];
        let g = anatomy.mixture_density();
        let j = anatomy.channel;
        let mut shares: Vec<(usize, f64)> = anatomy
            .alphas
            .iter()
            .zip(&anatomy.densities)
            .map(|(a, gk)| a * gk / g)
            .enumerate()
            .collect();
        shares.sort_by(|a, b| b.1.total_cmp(&a.1));
        let leaders: Vec<String> = shares
            .iter()
            .take(5)
            .map(|&(k, share)| {
                format!(
                    "{} (α {:.3e}, g {:.3e}, share {share:.3e})",
                    offset + k,
                    anatomy.alphas[k],
                    anatomy.densities[k]
                )
            })
            .collect();
        tracing::debug!(
            "heavy {rank}: part {part}, x {:.6e} {:.6e}, √ŝ {:.6e}, f {:.4e}, g {:.4e}, \
             own αⱼgⱼ/g {:.4e}, own gⱼ {:.4e}; leading channels {}",
            anatomy.event.x[0],
            anatomy.event.x[1],
            anatomy.sqrt_shat,
            anatomy.integrand() * unit,
            g,
            anatomy.alphas[j] * anatomy.densities[j] / g,
            anatomy.densities[j],
            leaders.join(", "),
        );
        let cm: Vec<[f64; 4]> = anatomy
            .event
            .cm
            .iter()
            .map(|p| [p.e(), p.px(), p.py(), p.pz()])
            .collect();
        tracing::debug!("heavy {rank}: partonic-CM momenta {cm:?}");
        tracing::debug!(
            "heavy {rank}: channel {} map {}",
            trial.channel,
            map_keys[trial.channel]
        );
    }
}

/// The writer of the run's systematics weights: `None` unless the settings ask
/// for them. Refused before any event is drawn: a request with no resolved
/// PDFs, a weight id the reweighting also writes, and `--dyn=1` on a process
/// whose written final state is one particle, where `Σ E_T` is zero.
fn systematics_writer(
    settings: &GenerateSettings,
    resolved: Option<&ResolvedPdfs>,
    groups: &[FlavorGroups],
    reweights: &[(String, String)],
) -> Result<Option<Arc<SystematicsWriter>>, GenerateError> {
    let Some(request) = settings
        .systematics
        .request
        .as_ref()
        .filter(|_| settings.systematics.enabled)
    else {
        return Ok(None);
    };
    let Some(resolved) = resolved else {
        return Err(err(
            "the settings ask for systematics weights, and no PDF members were resolved for \
             them",
        ));
    };
    refuse_single_particle_et(request, groups)?;
    let writer =
        SystematicsWriter::new(request, resolved).map_err(|e| err(format!("systematics: {e}")))?;
    refuse_id_collision(writer.ids(), reweights)?;
    info!(
        "systematics: {} weights per event over {} PDF member(s)",
        writer.ids().len(),
        resolved.members_loaded()
    );
    Ok(Some(Arc::new(writer)))
}

/// A reweighting hypothesis whose id is also a systematics weight id: the
/// file would carry two weights under one name. MadGraph cannot reach it,
/// since it writes a numeric `--rwgt_name` as `rwgt_N`; this crate writes it as
/// given.
fn refuse_id_collision(
    ids: &[String],
    reweights: &[(String, String)],
) -> Result<(), GenerateError> {
    if let Some((id, _)) = reweights.iter().find(|(id, _)| ids.contains(id)) {
        return Err(err(format!(
            "the reweighting hypothesis id '{id}' is also a systematics weight id (ids {} to {}); \
             name the launch with a non-numeric --rwgt_name, or move the systematics ids with \
             --start_id",
            ids.first().map_or("", String::as_str),
            ids.last().map_or("", String::as_str),
        )));
    }
    Ok(())
}

/// `--dyn=1` on a process whose written final state is one particle: its
/// transverse energy is zero, the scale MadGraph divides by, and MadGraph
/// writes `NaN`. Integrate refuses it too, before anything is integrated.
pub fn refuse_single_particle_et(
    request: &VariationRequest,
    groups: &[FlavorGroups],
) -> Result<(), GenerateError> {
    let finals: Vec<usize> = groups
        .iter()
        .flat_map(FlavorGroups::groups)
        .map(|g| {
            let e = g.evaluator();
            e.external_particles().len() - e.n_in()
        })
        .collect();
    refuse_sum_et_on_one_particle(request, &finals)
}

/// [`refuse_single_particle_et`] over each subprocess's final-state
/// particle count.
fn refuse_sum_et_on_one_particle(
    request: &VariationRequest,
    final_counts: &[usize],
) -> Result<(), GenerateError> {
    if request.dynamical.contains(&DynScale::SumEt) && final_counts.contains(&1) {
        return Err(err(
            "the systematics request holds --dyn=1 (sum of E_T) on a process whose written \
             final state is one particle, where it is zero; drop it: --dyn=-1,2,3,4",
        ));
    }
    Ok(())
}

/// Each part's integrated cross section, from its channels'
/// banked terms (`offsets[k]..offsets[k + 1]` in the artifact's channel order),
/// for a sum over several; empty for one, whose part is the whole integration.
fn part_sigmas(artifact: &IntegrateArtifact, offsets: &[usize]) -> Vec<PartSigma> {
    if offsets.len() <= 2 {
        return Vec::new();
    }
    offsets
        .windows(2)
        .map(|range| {
            let channels = &artifact.channels[range[0]..range[1]];
            PartSigma {
                sigma_pb: channels.iter().map(|c| c.sigma_pb).sum(),
                sigma_err_pb: channels
                    .iter()
                    .map(|c| c.sigma_err_pb * c.sigma_err_pb)
                    .sum::<f64>()
                    .sqrt(),
            }
        })
        .collect()
}

/// Every flavour group's resonance lines, and the PDG code and colour each line
/// carries in each of the group's members (`[group][member][config][line]`).
///
/// A group's lines are its representative's; a member's line carries the code
/// the member's own diagrams put on it ([`MemberLines::resolve`]), resolved here
/// once, before any event is drawn. A member none of whose lines sits on a
/// line's legs with its mass and width does not have that line's pole in its
/// matrix element; it holds [`LineCode::NONE`] for the line, as MadGraph's
/// `sprop` does for a matrix element without it, and an event that would list
/// the line is written without it. A line with a width whose
/// member's diagrams carry it under several codes, none of which its legs name,
/// refuses the run: it can be written on its Breit–Wigner, and no one code for it
/// is right. A group whose matrix element vanishes at the card is never drawn, so
/// its members resolve nothing and hold no codes.
fn group_resonances(
    groups: &FlavorGroups,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
    bwcutoff: f64,
) -> Result<(Vec<SubprocessResonances>, MemberCodes), GenerateError> {
    let mut tables = Vec::with_capacity(groups.groups().len());
    let mut codes = Vec::with_capacity(groups.groups().len());
    for group in groups.groups() {
        let table = SubprocessResonances::new(
            group.evaluator(),
            group.diagrams(),
            model,
            evaluated,
            bwcutoff,
        )
        .map_err(|e| err(format!("cannot resolve the resonances: {e}")))?;
        if group.vanishes() {
            tables.push(table);
            codes.push(vec![Vec::new(); group.members().len()]);
            continue;
        }
        let mut members = Vec::with_capacity(group.members().len());
        for (m, member) in group.members().iter().enumerate() {
            let own = MemberLines::new(&group.member_diagram_set(m).diagrams, model, evaluated)
                .map_err(|e| err(format!("cannot resolve the resonances: {e}")))?;
            let mut configs = Vec::with_capacity(group.evaluator().n_configs());
            for config in 0..group.evaluator().n_configs() {
                configs.push(member_line_codes(
                    &own,
                    &table,
                    config,
                    &member.outgoing,
                    model,
                    &group.diagram_set().label(),
                )?);
            }
            members.push(configs);
        }
        tables.push(table);
        codes.push(members);
    }
    Ok((tables, codes))
}

/// One member's code and colour on each line of configuration `config` of
/// `table`, its outgoing legs `member`, as [`group_resonances`] stores them:
/// [`LineCode::NONE`] for a line the member does not carry, or carries under
/// several codes its legs cannot tell apart when the line has no width; a
/// refusal naming `label` when such a line has one.
fn member_line_codes(
    own: &MemberLines,
    table: &SubprocessResonances,
    config: usize,
    member: &[i32],
    model: &UFOModel,
    label: &str,
) -> Result<Vec<LineCode>, GenerateError> {
    let lines = table.lines(config);
    own.resolve(lines, table.outgoing(), member, model)
        .into_iter()
        .zip(lines)
        .map(|(code, line)| match code {
            MemberCode::Code(code) => Ok(code),
            MemberCode::Absent => Ok(LineCode::NONE),
            MemberCode::Ambiguous if !(line.width > 0.0) => Ok(LineCode::NONE),
            MemberCode::Ambiguous => Err(err(format!(
                "the resonance {} of {label} has no single flavour in the subprocess with \
                 outgoing {member:?} that shares its matrix element: that subprocess's \
                 diagrams carry the line under several codes, and its legs name none of them",
                line.pdg
            ))),
        })
        .collect()
}

/// `IDBMUP` for a hadron-collider run: a proton on each side, the one hadron
/// beam pair [`BeamMode::Proton`] stands for (the run card admits it only as
/// `lpp1 = lpp2 = 1`).
const PROTON_BEAM_PDG: [i32; 2] = [2212, 2212];

/// `IDBMUP` for a fixed-beam run: the incoming legs' PDG codes, which every
/// subprocess sharing one `<init>` block has to agree on.
fn beam_pdg(records: &[SubprocessRecord]) -> Result<[i32; 2], GenerateError> {
    let first = &records[0];
    if first.n_in() != 2 {
        return Err(err(format!(
            "a Les Houches beam pair needs two incoming legs, this process has {}",
            first.n_in()
        )));
    }
    let beams = [first.pdg()[0], first.pdg()[1]];
    for record in records {
        if record.pdg()[..2] != beams {
            return Err(err(
                "the subprocesses do not share an initial state, so one <init> block cannot \
                 describe them",
            ));
        }
    }
    Ok(beams)
}

/// `IDBMUP` for a decay run: the decaying particle's PDG code and `0`, as MadEvent
/// writes it — the second beam slot is empty, since there is no second incoming
/// particle.
fn decay_pdg(records: &[SubprocessRecord]) -> Result<[i32; 2], GenerateError> {
    let mother = records[0].pdg()[0];
    if records
        .iter()
        .any(|r| r.n_in() != 1 || r.pdg()[0] != mother)
    {
        return Err(err(
            "the subprocesses do not share one decaying particle, so one <init> block cannot \
             describe them",
        ));
    }
    Ok([mother, 0])
}

/// The banked channel weights have to be a usable selection distribution before
/// they are installed, since the combiner asserts rather than reports.
fn check_alphas(alphas: &[f64]) -> Result<(), GenerateError> {
    if alphas.is_empty() {
        return Err(err("the artifact banks no channel grids"));
    }
    let sum: f64 = alphas.iter().sum();
    if !alphas.iter().all(|&a| a > 0.0) || (sum - 1.0).abs() >= 1e-9 {
        return Err(err(format!(
            "the artifact's channel weights are not a normalised selection distribution \
             (sum {sum}); regenerate it with `vibegraph integrate`"
        )));
    }
    Ok(())
}

/// The pull of a sample's own cross section `sample ± sample_err` against the
/// integration `artifact` records: their difference over the two errors in
/// quadrature.
pub fn sample_pull(sample: f64, sample_err: f64, artifact: &IntegrateArtifact) -> f64 {
    (sample - artifact.sigma_pb)
        / sample_err
            .hypot(artifact.sigma_err_pb)
            .max(f64::MIN_POSITIVE)
}

fn report(
    artifact: &IntegrateArtifact,
    stats: &UnweightStats,
    sample_sigma: f64,
    summary: &EmitSummary,
    strategy: &dyn UnweightStrategy,
    norm: EventNorm,
    observable: Observable,
) {
    let (symbol, unit) = (observable.symbol(), observable.unit());
    info!("process:  {}", artifact.process);
    info!("strategy: {}", strategy.describe());
    if let Some(n) = artifact.lanes {
        // Generation evaluates its trials one at a time whatever width the
        // integration ran at; the record is provenance only.
        info!("lanes:    the integration evaluated its points {n} at a time");
    }
    info!(
        "sampling: {} events from {} accepted points in {} trials (efficiency {:.4e})",
        summary.written,
        summary.drawn,
        stats.trials,
        stats.efficiency()
    );
    info!(
        "overweight: rate {:.3e}, cross-section share {:.3e}, largest w/w_max {:.3}",
        stats.overweight_fraction(),
        stats.overweight_weight_share(),
        stats.ratio_max
    );
    if summary.duplicates > 0 {
        info!(
            "copies:   {} of the {} records written repeat an event already written \
             (duplicate share {:.3e})",
            summary.duplicates,
            summary.written,
            summary.duplicates as f64 / summary.written as f64
        );
    }
    info!(
        "maxima:   largest weight {:.3} times its maximum; at most {} {} of one event",
        summary.largest_ratio,
        summary.most_copies,
        if summary.most_copies == 1 {
            "copy"
        } else {
            "copies"
        }
    );
    info!(
        "{symbol}:        {sample_sigma:.6} ± {:.6} {unit} from the sample vs {:.6} ± {:.6} \
         {unit} from the integration ({:+.3}%, pull {:+.2})",
        summary.sample_sigma_err_pb,
        artifact.sigma_pb,
        artifact.sigma_err_pb,
        100.0 * (sample_sigma / artifact.sigma_pb - 1.0),
        sample_pull(sample_sigma, summary.sample_sigma_err_pb, artifact)
    );
    info!(
        "file:     IDWTUP = {}, XSECUP = {:.6e} {unit}, XMAXUP = {:.6e}",
        strategy.weight_strategy(norm).as_i32(),
        summary.xsec_pb,
        summary.xmax
    );
}

/// The card's forbidden on-shell s-channels (`$`) per process line, empty for a
/// card without them.
fn forbidden_onshell(
    parsed: &SupportedCard,
    model: &UFOModel,
) -> Result<OnShellLists, GenerateError> {
    forbidden_onshell_lists(parsed, model).map_err(|e| err(e.to_string()))
}

/// Whether any process line of the card carries decays, which is when an event
/// record lists its resonances.
fn has_decay_chains(parsed: &SupportedCard) -> bool {
    parsed.processes.iter().any(|p| !p.decays.is_empty())
}

/// The `LPRUP` of every process the card declares: its process numbers, each
/// once, in increasing order.
fn process_ids(parsed: &SupportedCard) -> Vec<i32> {
    let mut ids: Vec<i32> = parsed.processes.iter().map(|p| p.id as i32).collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

#[cfg(test)]
mod tests {
    use super::audit::ReweightAudit;
    use super::*;
    use crate::reweight::engine::CardPoint;

    /// A channel the scan found no point of is a share the sample lacks only
    /// where the integration banked a cross section for it.
    #[test]
    fn an_empty_channel_misses_a_share_only_where_one_was_banked() {
        let mut artifact = proton_artifact();
        artifact.channels = [0.0, 2.0, 1e-9]
            .map(|sigma_pb| ChannelGrid {
                sigma_pb,
                ..artifact.channels[0].clone()
            })
            .to_vec();
        assert_eq!(split_empty_channels(&[0, 2], &artifact), (vec![0], vec![2]));
    }

    /// A selection that keeps the QCD-electroweak interference alone has a
    /// signed |M|² and is refused by name; the pure-QCD square and a card with
    /// no squared order are not.
    #[test]
    fn a_signed_squared_order_selection_is_refused() {
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::ufo::sm::{sm_model, SMRestrict};

        let model = sm_model(SMRestrict::Default);
        let sets = |card: &str| {
            let parsed = parse_proc_card(card, &ParsingOptions::default()).unwrap();
            generate_from_proc_card(&parsed, &model).unwrap()
        };
        let signed = refuse_signed_matrix_elements(&sets("generate u u~ > u u~ QCD^2==2"), &model);
        assert!(
            matches!(signed, Err(GenerateError::SignedMatrixElement { .. })),
            "{signed:?}"
        );
        for card in ["generate u u~ > u u~ QCD^2==4", "generate u u~ > u u~"] {
            assert!(
                refuse_signed_matrix_elements(&sets(card), &model).is_ok(),
                "{card}"
            );
        }
    }

    use crate::artifact::{ChannelGrid, ChannelKey, FORMAT_VERSION};
    use crate::hadronic::FixedBeams;
    use crate::phasespace::maps::MapChoices;
    use crate::reweight::resolve;
    use crate::runcard::RunCard;
    use crate::ufo::identity::ModelIdentity;
    use crate::vegas::{GridRule, VegasGrid};

    const BASE_CARD: &str = "  0 = lpp1\n  0 = lpp2\n  45.6 = ebeam1\n  45.6 = ebeam2\n";

    /// A file the reweighting audit refuses is removed, and a clean audit leaves
    /// it in place.
    #[test]
    fn a_refused_reweighting_removes_its_file() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("events.lhe");
        let launches = vec![Launch {
            id: "zero".to_string(),
            info: String::new(),
            values: vec![("aEWM1".to_string(), 0.0)],
        }];
        let record = crate::lhef::record::LheEvent {
            process_id: 1,
            weight: 1.0,
            scale: 0.0,
            alpha_qed: 0.0,
            alpha_qcd: 0.0,
            particles: Vec::new(),
            trailer: Vec::new(),
            source: None,
        };

        std::fs::write(&out, "<LesHouchesEvents>").unwrap();
        let mut clean = ReweightAudit::default();
        clean.check(
            (0, BeamOrdering::Direct),
            Ok(CardPoint {
                m2: 1.0,
                helicity_m2: None,
                pairing_share: None,
            }),
            (1.0, 1.0, 1.0),
            &[],
            &record,
            (&[2.0], &launches, HelicityRatio::Summed, false),
        );
        clean.finish(&out).unwrap();
        assert!(out.exists());

        let mut refused = ReweightAudit::default();
        refused.check(
            (0, BeamOrdering::Direct),
            Ok(CardPoint {
                m2: 1.0,
                helicity_m2: None,
                pairing_share: None,
            }),
            (1.0, 1.0, 1.0),
            &[],
            &record,
            (&[f64::NAN], &launches, HelicityRatio::Summed, false),
        );
        let why = refused.finish(&out).unwrap_err().to_string();
        assert!(
            why.contains("non-finite") && why.contains("`zero`"),
            "{why}"
        );
        assert!(!out.exists(), "{why}");
    }

    /// Both ways back to the helicity-summed ratio.
    fn assert_remedies(why: &str) {
        assert!(
            why.contains("`change helicity False`") && why.contains("`--reweight-helicity summed`"),
            "{why}"
        );
    }

    /// Under the per-event-helicity ratio, an event the reweighter refuses and
    /// an event whose record MadGraph would read in more than one leg order
    /// each refuse the file, by name.
    #[test]
    fn a_refused_helicity_removes_its_file() {
        use crate::lhef::record::{LheParticle, STATUS_INCOMING, STATUS_OUTGOING};
        use crate::reweight::engine::HelicityRefusal;
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("events.lhe");
        let launches = vec![Launch {
            id: "a".to_string(),
            info: String::new(),
            values: Vec::new(),
        }];
        let particle = |pdg, status, mothers| LheParticle {
            pdg,
            status,
            mothers,
            color: [0, 0],
            momentum: [1.0, 0.0, 0.0, 1.0],
            mass: 0.0,
            lifetime: 0.0,
            spin: 1.0,
        };
        let record = |mothers: [[i32; 2]; 2]| crate::lhef::record::LheEvent {
            process_id: 1,
            weight: 1.0,
            scale: 0.0,
            alpha_qed: 0.0,
            alpha_qcd: 0.0,
            particles: vec![
                particle(11, STATUS_INCOMING, [0, 0]),
                particle(-11, STATUS_INCOMING, [0, 0]),
                particle(1, STATUS_OUTGOING, mothers[0]),
                particle(1, STATUS_OUTGOING, mothers[1]),
            ],
            trailer: Vec::new(),
            source: None,
        };
        let event = HelicityRatio::Event;
        let card = |helicity_m2| {
            Ok(CardPoint {
                m2: 2.0,
                helicity_m2: Some(helicity_m2),
                pairing_share: None,
            })
        };
        let check_in = |audit: &mut ReweightAudit, m0, mothers, single_pairing| {
            audit.check(
                (0, BeamOrdering::Direct),
                m0,
                (2.0, 1.0, 1.0),
                &[11, -11, 1, 1],
                &record(mothers),
                (&[1.0], &launches, event, single_pairing),
            )
        };
        let check = |audit: &mut ReweightAudit, m0, mothers| check_in(audit, m0, mothers, false);

        std::fs::write(&out, "<LesHouchesEvents>").unwrap();
        let mut clean = ReweightAudit::default();
        check(&mut clean, card(1.0), [[1, 2], [1, 2]]);
        clean.finish(&out).unwrap();

        let mut refused = ReweightAudit::default();
        check(
            &mut refused,
            Err(HelicityRefusal::Unrecorded),
            [[1, 2], [1, 2]],
        );
        let why = refused.finish(&out).unwrap_err().to_string();
        assert!(
            why.contains("in their own helicity") && why.contains("SPINUP 9"),
            "{why}"
        );
        assert_remedies(&why);
        assert!(!out.exists(), "{why}");

        std::fs::write(&out, "<LesHouchesEvents>").unwrap();
        let mut ambiguous = ReweightAudit::default();
        check(&mut ambiguous, card(1.0), [[1, 2], [5, 5]]);
        let why = ambiguous.finish(&out).unwrap_err().to_string();
        assert!(why.contains("different mothers"), "{why}");
        assert_remedies(&why);
        assert!(!out.exists(), "{why}");

        // Under MadGraph's single pairing the same event is accepted: its amplitude
        // is built on the assignment the record gives.
        std::fs::write(&out, "<LesHouchesEvents>").unwrap();
        let mut single = ReweightAudit::default();
        check_in(&mut single, card(1.0), [[1, 2], [5, 5]], true);
        single.finish(&out).unwrap();

        // The card point's |M|^2 in the event's helicity is the integrand's.
        std::fs::write(&out, "<LesHouchesEvents>").unwrap();
        let mut other = ReweightAudit::default();
        check(&mut other, card(0.5), [[1, 2], [1, 2]]);
        let why = other.finish(&out).unwrap_err().to_string();
        assert!(why.contains("another helicity"), "{why}");
        assert_remedies(&why);
        assert!(!out.exists(), "{why}");
    }

    /// The unit strategy truncates at its own share unless one is named; the
    /// others keep MadGraph's, the share `integrate` stores maxima at.
    #[test]
    fn the_unit_strategy_truncates_deeper_by_default() {
        assert_eq!(
            default_max_rule(Strategy::Unit).excess_share(),
            UNIT_EXCESS_SHARE
        );
        for strategy in [Strategy::Buffer, Strategy::StochasticRounding] {
            assert_eq!(
                default_max_rule(strategy).excess_share(),
                DEFAULT_EXCESS_SHARE
            );
        }
    }

    /// Stochastic rounding is refused on a sum over multiplicities and only there.
    #[test]
    fn stochastic_rounding_is_refused_on_a_sum_over_multiplicities() {
        assert!(refuse_rounding_on_mixed_multiplicity(Strategy::StochasticRounding, 1).is_ok());
        assert!(refuse_rounding_on_mixed_multiplicity(Strategy::Buffer, 3).is_ok());
        assert!(refuse_rounding_on_mixed_multiplicity(Strategy::StochasticRounding, 3).is_err());
    }

    #[test]
    fn channel_weights_must_be_a_selection_distribution() {
        assert!(check_alphas(&[0.25, 0.75]).is_ok());
        assert!(check_alphas(&[]).is_err());
        assert!(check_alphas(&[0.25, 0.25]).is_err());
        assert!(check_alphas(&[-0.5, 1.5]).is_err());
    }

    /// `p p > t t~ j` with a quark-only `j` groups `g u > t t~ u` with
    /// `g d > t t~ d`, since a QCD matrix element does not see quark flavour. A
    /// quark line of such a group continues into the outgoing quark, so in each
    /// member it carries that member's own quark, up- or down-type; a gluon line
    /// stays a gluon.
    #[test]
    fn a_quark_line_of_a_mixed_flavour_group_carries_each_members_quark() {
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::proton::derive_flavor_groups;
        use crate::ufo::sm::{sm_model, SMRestrict};

        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let card = parse_proc_card(
            "define p = g u c d s u~ c~ d~ s~\n\
             define j = u c d s u~ c~ d~ s~\n\
             generate p p > t t~ j",
            &ParsingOptions::default(),
        )
        .unwrap();
        let sets = generate_from_proc_card(&card, &model).unwrap();
        let groups = derive_flavor_groups(sets, &model, &evaluated, &RunCard::default()).unwrap();
        let (tables, pdgs) = group_resonances(&groups, &model, &evaluated, 15.0)
            .expect("every member names its resonance lines");

        let is_quark = |pdg: i32| (1..=4).contains(&pdg.abs());
        let (mut mixed, mut quark_lines) = (0, 0);
        for ((group, table), members) in groups.groups().iter().zip(&tables).zip(&pdgs) {
            let quarks: Vec<i32> = group.members().iter().map(|m| m.outgoing[2]).collect();
            assert!(quarks.iter().all(|&q| is_quark(q)), "{quarks:?}");
            if quarks.iter().any(|q| q.abs() % 2 == 0) && quarks.iter().any(|q| q.abs() % 2 == 1) {
                mixed += 1;
            }
            for (member, configs) in group.members().iter().zip(members) {
                for (config, member_lines) in configs.iter().enumerate() {
                    for (line, code) in table.lines(config).iter().zip(member_lines) {
                        if is_quark(line.pdg) {
                            quark_lines += 1;
                            let quark = member.outgoing[2];
                            assert_eq!(
                                (code.pdg, code.color),
                                (quark, 3 * quark.signum()),
                                "{member:?} config {config}"
                            );
                        } else {
                            assert_eq!(
                                (line.pdg, code.pdg),
                                (21, 21),
                                "{member:?} config {config}"
                            );
                        }
                    }
                }
            }
        }
        assert!(mixed > 0, "no group joins up- and down-type quarks");
        assert!(quark_lines > 0, "no quark line reached");
    }

    /// The flavour groups of a card at the SM's defaults or under `restrict`
    /// with `param_card`, every group's resonance lines and each member's codes.
    #[allow(clippy::type_complexity)]
    fn resolved_groups(
        restrict: crate::ufo::sm::SMRestrict,
        param_card: Option<&str>,
        card: &str,
    ) -> (
        Arc<UFOModel>,
        FlavorGroups,
        Result<(Vec<SubprocessResonances>, MemberCodes), GenerateError>,
    ) {
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::proton::derive_flavor_groups;
        use crate::ufo::slha::ParamCard;
        use crate::ufo::sm::sm_model;

        let model = sm_model(restrict);
        let evaluated = match param_card {
            Some(text) => {
                EvaluatedModel::from_model_card(model.clone(), &text.parse::<ParamCard>().unwrap())
                    .unwrap()
            }
            None => EvaluatedModel::from_model(model.clone()),
        };
        let parsed = parse_proc_card(card, &ParsingOptions::default()).unwrap();
        let sets = generate_from_proc_card(&parsed, &model).unwrap();
        let groups = derive_flavor_groups(sets, &model, &evaluated, &RunCard::default()).unwrap();
        let resolved = group_resonances(&groups, &model, &evaluated, 15.0);
        (model, groups, resolved)
    }

    /// `g u > w+ d` and `g d~ > w+ u~` share one matrix element (the second is
    /// the CP image of `g d > w- u`, and the polarization sum hides the
    /// chirality), so they form one live group whose `s`-channel quark is `u` in
    /// one member and `d~` in the other. Their legs below the line carry charge
    /// `+2/3` and `+1/3`, so the legs alone name no flavour for the second
    /// member; each member's own diagram carries its incoming quark there, in
    /// its own colour representation (the `d~` line an anti-triplet).
    ///
    /// MadGraph 3.5.7 `output madevent` of the same two lines writes `SPROP = 2`
    /// on that line in `g u > w+ d`'s `configs.inc` and `SPROP = -1` in
    /// `g d~ > w+ u~`'s.
    #[test]
    fn a_live_groups_quark_line_carries_each_members_own_flavour() {
        use crate::lhef::resonance::member_line_pdg;
        use crate::ufo::sm::SMRestrict;

        let (model, groups, resolved) = resolved_groups(
            SMRestrict::Default,
            None,
            "generate g u > w+ d\nadd process g d~ > w+ u~",
        );
        assert_eq!(
            groups.groups().len(),
            1,
            "the two subprocesses form one group"
        );
        let group = &groups.groups()[0];
        assert!(!group.vanishes());
        let (tables, pdgs) = resolved.expect("every member names its resonance lines");
        let table = &tables[0];
        let mut quark_lines = 0;
        let mut legs_alone_fail = 0;
        for (member, configs) in group.members().iter().zip(&pdgs[0]) {
            for (config, member_lines) in configs.iter().enumerate() {
                for (line, code) in table.lines(config).iter().zip(member_lines) {
                    if line.pdg.abs() <= 4 {
                        quark_lines += 1;
                        let quark = member.incoming[1];
                        assert_eq!(
                            (code.pdg, code.color),
                            (quark, 3 * quark.signum()),
                            "{member:?} config {config}"
                        );
                        if member_line_pdg(line, table.outgoing(), &member.outgoing, &model)
                            .is_none()
                        {
                            legs_alone_fail += 1;
                        }
                    } else {
                        assert_eq!((line.pdg, code.pdg), (24, 24), "{member:?} config {config}");
                    }
                }
            }
        }
        assert_eq!(quark_lines, 2, "one s-channel quark line per member");
        assert_eq!(
            legs_alone_fail, 1,
            "the legs alone name no flavour for g d~ > w+ u~"
        );
    }

    /// With the Cabibbo angle at zero (`restrict_ckm`, `lamWS = 0`),
    /// `g u > w+ s` and `g s~ > w+ u~` vanish at the card and form one group on
    /// `0 = 0`, whose `s`-channel quark is `u` in one and `s~` in the other: the
    /// shape of g2HDM's `g u > h+ d` with `g d~ > h+ u~` where H± has no `u d`
    /// coupling. Such a group is never drawn, so it resolves no codes, and the
    /// run's live group resolves as usual.
    #[test]
    fn a_group_that_vanishes_at_the_card_resolves_no_resonance_codes() {
        use crate::ufo::sm::SMRestrict;

        let (_, groups, resolved) = resolved_groups(
            SMRestrict::Ckm,
            Some("Block Wolfenstein\n    1 0.000000e+00 # lamWS\n"),
            "define q = u s~\ndefine qq = s u~\n\
             generate g q > w+ qq, w+ > e+ ve\n\
             add process g u > w+ d, w+ > e+ ve",
        );
        let (_, pdgs) = resolved.expect("a vanishing group never blocks generation");
        let vanishing: Vec<usize> = (0..groups.groups().len())
            .filter(|&g| groups.groups()[g].vanishes())
            .collect();
        assert_eq!(vanishing.len(), 1, "one group vanishes at the card");
        let dead = &groups.groups()[vanishing[0]];
        assert_eq!(dead.members().len(), 2, "{:?}", dead.members());
        assert!(pdgs[vanishing[0]].iter().all(Vec::is_empty));
        for (g, group) in groups.groups().iter().enumerate() {
            if !group.vanishes() {
                assert!(pdgs[g].iter().all(|configs| !configs.is_empty()));
            }
        }
    }

    /// `e+ e- > b e+ ve b~ mu- vm~` through two decaying tops: its compiled
    /// record, its resonance table, its own lines as a member, and a point with
    /// every top and `W` inside its window.
    fn top_pair_chain() -> (
        Arc<UFOModel>,
        SubprocessRecord,
        SubprocessResonances,
        MemberLines,
        Vec<[f64; 4]>,
    ) {
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::hadronic::compile_class;
        use crate::ufo::sm::{sm_model, SMRestrict};

        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let parsed = parse_proc_card(
            "import model sm\ngenerate e+ e- > t t~, t > b e+ ve, t~ > b~ mu- vm~\n",
            &ParsingOptions::default(),
        )
        .unwrap();
        let set = generate_from_proc_card(&parsed, &model)
            .unwrap()
            .into_iter()
            .find(|s| !s.diagrams.is_empty())
            .unwrap();
        let eval = compile_class(&set, &model, &evaluated).unwrap();
        let record = SubprocessRecord::new(&eval, &model, &evaluated).unwrap();
        let table =
            SubprocessResonances::new(&eval, &set.diagrams, &model, &evaluated, 15.0).unwrap();
        let own = MemberLines::new(&set.diagrams, &model, &evaluated).unwrap();
        let mut externals = vec![[250.0, 0.0, 0.0, 250.0], [250.0, 0.0, 0.0, -250.0]];
        externals.extend(crate::lhef::resonance::tests::top_pair(80.0));
        (model, record, table, own, externals)
    }

    /// The record `event_record` writes for configuration 0 with `codes` as the
    /// member's table, and the warnings its tally gives.
    fn top_pair_record(
        record: &SubprocessRecord,
        table: &SubprocessResonances,
        codes: &[Vec<LineCode>],
        externals: &[[f64; 4]],
    ) -> (crate::lhef::record::LheEvent, Vec<String>) {
        let mut tally = source::ResonanceTally::default();
        let header = crate::lhef::build::EventHeader {
            process_id: 1,
            weight: 1.0,
            scale: 250.0,
            alpha_qed: 0.0078,
            alpha_qcd: 0.118,
        };
        let event = source::event_record(
            record,
            externals,
            &[1; 8],
            0,
            header,
            Some((table, Some(codes))),
            (Some(0), true),
            &mut tally,
        )
        .expect("the event is written");
        (event, source::resonance_warnings(tally, 1))
    }

    /// The codes of the intermediates an event lists, sorted.
    fn intermediates(event: &crate::lhef::record::LheEvent) -> Vec<i32> {
        let mut out: Vec<i32> = event
            .particles
            .iter()
            .filter(|p| p.status == crate::lhef::record::STATUS_INTERMEDIATE)
            .map(|p| p.pdg)
            .collect();
        out.sort_unstable();
        out
    }

    /// A member that does not carry a line with a width the representative
    /// carries (here the top: a member whose diagrams have every line of
    /// `e+ e- > t t~, t > b e+ ve, …` but that one) holds no code for it, and
    /// an event of it inside the top's window is written without that line,
    /// neither with the representative's top nor with any other code there, and
    /// counted in the warning. The other lines are written, the `W` below the
    /// absent top descending from the initial state. The representative itself, at
    /// the same point, lists the top: the line would be written.
    #[test]
    fn a_member_without_a_widthful_line_leaves_it_out_and_counts_it() {
        let (model, record, table, own, externals) = top_pair_chain();
        let label = "e+ e- > b e+ ve b~ mu- vm~";
        let outgoing = table.outgoing().to_vec();
        assert_eq!(
            outgoing,
            [5, -11, 12, -5, 13, -14],
            "the order `top_pair` builds"
        );

        let rep_codes = member_line_codes(&own, &table, 0, &outgoing, &model, label).unwrap();
        let (rep_event, rep_warnings) = top_pair_record(&record, &table, &[rep_codes], &externals);
        assert_eq!(intermediates(&rep_event), [-24, -6, 6, 24]);
        assert!(rep_warnings.is_empty(), "{rep_warnings:?}");

        let top = table
            .lines(0)
            .iter()
            .position(|l| l.pdg == 6)
            .expect("a top line");
        assert!(table.lines(0)[top].width > 0.0);
        let without_top = MemberLines::from_diagram_lines(
            own.diagram_lines()
                .iter()
                .map(|d| d.iter().copied().filter(|l| l.pdg != 6).collect())
                .collect(),
        );
        let codes = member_line_codes(&without_top, &table, 0, &outgoing, &model, label)
            .expect("a line the member does not carry does not refuse the run");
        assert_eq!(codes[top], LineCode::NONE);
        let (event, warnings) = top_pair_record(&record, &table, &[codes], &externals);
        assert_eq!(
            intermediates(&event),
            [-24, -6, 24],
            "every line but the top, and no substitute for it"
        );
        let w = event.particles.iter().find(|p| p.pdg == 24).expect("a W+");
        assert_eq!(w.mothers, [1, 2]);
        assert_eq!(
            event
                .particles
                .iter()
                .filter(|p| p.status == crate::lhef::record::STATUS_OUTGOING)
                .count(),
            6
        );
        assert_eq!(
            warnings,
            [
                "resonances: 1 of 1 events leave out the intermediate record of a resonance their \
                 subprocess names no code for"
            ]
        );
    }

    /// A line whose daughters' colours do not fit it is left out alone: here the
    /// `t~` listed as an octet, which a `b~` and two leptons cannot make. The `t`,
    /// its `W+` and the `W-` are written as they are when every line fits, the
    /// `W-` descending from the initial state in the `t~`'s place.
    #[test]
    fn a_resonance_that_does_not_fit_does_not_remove_the_others() {
        let (model, record, table, own, externals) = top_pair_chain();
        let outgoing = table.outgoing().to_vec();
        let label = "e+ e- > b e+ ve b~ mu- vm~";
        let mut codes = member_line_codes(&own, &table, 0, &outgoing, &model, label).unwrap();
        let (whole, _) = top_pair_record(&record, &table, &[codes.clone()], &externals);
        let antitop = codes.iter().position(|c| c.pdg == -6).expect("a t~ line");
        codes[antitop].color = 8;
        let (event, warnings) = top_pair_record(&record, &table, &[codes], &externals);
        let listed = |event: &crate::lhef::record::LheEvent| -> Vec<(i32, [i32; 2], [f64; 4])> {
            event
                .particles
                .iter()
                .filter(|p| p.status == crate::lhef::record::STATUS_INTERMEDIATE && p.pdg != -6)
                .map(|p| (p.pdg, p.color, p.momentum))
                .collect()
        };
        assert_eq!(intermediates(&event), [-24, 6, 24]);
        assert_eq!(listed(&event), listed(&whole));
        let w = event.particles.iter().find(|p| p.pdg == -24).expect("a W-");
        assert_eq!(w.mothers, [1, 2]);
        assert_eq!(
            warnings,
            [
                "resonances: 1 of 1 events leave out the intermediate record of a resonance whose \
                 daughters leave colour lines that do not fit it"
            ]
        );
    }

    /// Two lines over the same legs, neither of which is the other's mother, are
    /// both left out, and the event keeps the others.
    #[test]
    fn two_resonances_on_the_same_legs_do_not_remove_the_others() {
        let (model, record, table, own, externals) = top_pair_chain();
        let outgoing = table.outgoing().to_vec();
        let label = "e+ e- > b e+ ve b~ mu- vm~";
        let mut codes = member_line_codes(&own, &table, 0, &outgoing, &model, label).unwrap();
        let w = codes.iter().position(|c| c.pdg == 24).expect("a W+ line");
        codes.insert(w, codes[w]);
        let table = table.with_line_twice(0, w);
        let (event, warnings) = top_pair_record(&record, &table, &[codes], &externals);
        assert_eq!(intermediates(&event), [-24, -6, 6]);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
    }

    /// A member whose diagrams carry a line with a width under several codes,
    /// none of which its legs name, refuses the run by name; where the legs name
    /// one of them, that one is taken; and a line without a width in the same
    /// case holds no code rather than refusing.
    #[test]
    fn a_widthful_line_under_several_codes_the_legs_cannot_tell_apart_is_refused() {
        let (model, _, table, own, _) = top_pair_chain();
        let label = "e+ e- > b e+ ve b~ mu- vm~";
        let outgoing = table.outgoing().to_vec();
        let relabel = |code: i32| -> Vec<Vec<crate::lhef::resonance::ResonanceLine>> {
            own.diagram_lines()
                .iter()
                .map(|d| {
                    d.iter()
                        .map(|l| {
                            let mut l = *l;
                            if l.pdg == 6 {
                                l.pdg = code;
                            }
                            l
                        })
                        .collect()
                })
                .collect()
        };
        // The legs below the top (`b e+ ve`) name the top itself, which neither
        // of the member's codes is.
        let mut split = relabel(2);
        split.extend(relabel(4));
        let why = member_line_codes(
            &MemberLines::from_diagram_lines(split.clone()),
            &table,
            0,
            &outgoing,
            &model,
            label,
        )
        .unwrap_err()
        .to_string();
        assert!(
            why.contains("the resonance 6 of e+ e- > b e+ ve b~ mu- vm~ has no single flavour"),
            "{why}"
        );
        // Where the legs' code is one of them, it is taken.
        let mut named = relabel(2);
        named.extend(relabel(6));
        let codes = member_line_codes(
            &MemberLines::from_diagram_lines(named),
            &table,
            0,
            &outgoing,
            &model,
            label,
        )
        .unwrap();
        let top = table.lines(0).iter().position(|l| l.pdg == 6).unwrap();
        assert_eq!(codes[top].pdg, 6);

        // A line without a width under several codes its legs name none of holds
        // no code instead: it is never written as an intermediate. Here the
        // `s`-channel boson, carried as `2` in one copy of the member's
        // diagrams and `4` in the other.
        let (at, boson) = table
            .lines(0)
            .iter()
            .enumerate()
            .find(|(_, l)| !(l.width > 0.0))
            .map(|(i, l)| (i, l.pdg))
            .expect("a line without a width");
        let relabel_boson = |code: i32| -> Vec<Vec<crate::lhef::resonance::ResonanceLine>> {
            own.diagram_lines()
                .iter()
                .map(|d| {
                    d.iter()
                        .map(|l| {
                            let mut l = *l;
                            if l.pdg == boson && !(l.width > 0.0) {
                                l.pdg = code;
                            }
                            l
                        })
                        .collect()
                })
                .collect()
        };
        let mut widthless = relabel_boson(2);
        widthless.extend(relabel_boson(4));
        let codes = member_line_codes(
            &MemberLines::from_diagram_lines(widthless),
            &table,
            0,
            &outgoing,
            &model,
            label,
        )
        .expect("a line without a width under several codes does not refuse the run");
        assert_eq!(codes[at], LineCode::NONE);
        assert_eq!(codes[top].pdg, 6);
    }

    /// [`EventSource::restart`] promises the identical sequence follows, and a
    /// two-pass strategy would be silently wrong if it did not. Nothing here
    /// consumes it yet, so this is where the promise is kept honest: the sequence
    /// is drawn, the source restarted, and the sequence drawn again — records and
    /// weights, not just counts, since a restart that reseeded only the accept
    /// stream would still produce the right number of events.
    #[test]
    fn restarting_the_source_replays_the_same_events() {
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::ufo::sm::{sm_model, SMRestrict};
        use crate::vegas::VegasGrid;

        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let opts = ParsingOptions::default();
        let parsed = parse_proc_card("generate e+ e- > mu+ mu-", &opts).unwrap();
        let sets = generate_from_proc_card(&parsed, &model).unwrap();
        let evals = crate::hadronic::compile_subprocesses(&sets, &model, &evaluated).unwrap();
        let bounds: Vec<_> = evals
            .iter()
            .map(|e| BoundAmplitude::<f64>::bind(e, &evaluated))
            .collect();
        let rep = &evals[0];
        let rc = RunCard::parse(BASE_CARD).unwrap();
        let cuts = Cuts::compile(&rc, &process_external_legs(rep, &model, &evaluated)).unwrap();
        let masses: Vec<f64> = rep.external_particles()[rep.n_in()..]
            .iter()
            .map(|&id| evaluated.mass(id))
            .collect();
        let avg = initial_spin_color_average(rep, &model, &evaluated);
        let diagrams: Vec<_> = sets
            .iter()
            .flat_map(|s| s.diagrams.iter().cloned())
            .collect();

        let legs = process_external_legs(rep, &model, &evaluated);
        let mut integ = FixedBeamIntegrand::new(
            bounds.iter().collect(),
            &cuts,
            FixedBeams::from_run_card(&rc, &legs),
            masses,
            avg,
        );
        let n = diagrams.len();
        let alphas = vec![1.0 / n as f64; n];
        integ
            .use_multichannel_with_alphas(&diagrams, &evaluated, &alphas)
            .unwrap()
            .unwrap();

        let records: Vec<SubprocessRecord> = evals
            .iter()
            .map(|e| SubprocessRecord::new(e, &model, &evaluated).unwrap())
            .collect();
        let grids: Vec<VegasGrid> = (0..n)
            .map(|_| VegasGrid::new(integ.channel_grid_ndim(), 16, 0.0))
            .collect();
        let scan = Unweighter::scan(&integ, grids.iter().map(|g| (g, 2_000)), 3);

        let process_of = vec![1; records.len()];
        let launches = resolve(
            &"launch\n set MZ 90.0\nlaunch\n set DECAY 23 3.0\nlaunch\n"
                .parse()
                .unwrap(),
            &model,
        )
        .unwrap();
        let compiled: Vec<&DiagramSet> = sets.iter().filter(|s| !s.diagrams.is_empty()).collect();
        let plan = ReweightPlan::new(
            &compiled,
            &[],
            &model,
            &evaluated,
            launches,
            ReweightOptions::default(),
        )
        .unwrap();
        let mut source = SampleSource::new(
            &integ,
            &records,
            scan,
            11,
            &rc,
            0.0075,
            &process_of,
            &[],
            Some(plan.bind()),
        );
        let first: Vec<_> = (0..40)
            .map(|_| source.next_event().expect("an event"))
            .map(|e| (e.record, e.weight, e.reweights))
            .collect();
        for (_, _, reweights) in &first {
            assert_eq!(reweights.len(), 3);
            assert!(reweights[0] > 0.0 && reweights[0] != 1.0, "{reweights:?}");
            assert!(reweights[1] > 0.0 && reweights[1] != 1.0, "{reweights:?}");
            assert_eq!(
                reweights[2], 1.0,
                "a launch changing nothing is the event itself"
            );
        }
        let trials = source.stats().trials;
        let sigma = source.sigma_pb();
        assert!(trials > 40 && sigma > 0.0, "the pass produced nothing");

        source.restart();
        assert_eq!(source.stats().trials, 0, "the accumulators did not reset");
        let again: Vec<_> = (0..40)
            .map(|_| source.next_event().expect("an event"))
            .map(|e| (e.record, e.weight, e.reweights))
            .collect();
        assert_eq!(first, again, "a restarted source drew a different sample");
        // The accumulators went back with the stream, so a second pass reports the
        // sample it produced rather than both passes at once.
        assert_eq!(source.stats().trials, trials);
        assert_eq!(source.sigma_pb().to_bits(), sigma.to_bits());
    }

    const UUBAR_EE: &str = "import model sm\ngenerate u u~ > e+ e-\n";

    /// A one-channel artifact of `u u~ > e+ e-` on the default (proton) card,
    /// against the interned default-restriction SM.
    fn proton_artifact() -> IntegrateArtifact {
        use crate::ufo::sm::SMRestrict;
        let text = UUBAR_EE;
        let (run_card, settings) = RunCard::default().split().expect("the default card splits");
        IntegrateArtifact {
            format_version: FORMAT_VERSION,
            enumeration_version: crate::diagrams::artifact::ENUMERATION_VERSION,
            model_reader_version: crate::ufo::reader_version::MODEL_READER_VERSION,
            writer_version: Some(crate::artifact::WRITER_VERSION.to_string()),
            stored_maxima: None,
            min_refine_accepted: None,
            lanes: None,
            sigma_abs_pb: None,
            maxima_scan: None,
            process_lines: None,
            process: "u u~ > e+ e-".to_string(),
            proc_card: text.to_string(),
            model: ModelIdentity::interned_sm(SMRestrict::Default),
            inputs: crate::artifact::RunInputs::with_pdf(crate::artifact::PdfInput::Lhapdf {
                lhaid: 247000,
                set: "NNPDF23_lo_as_0130_qed".to_string(),
                member: 0,
                files: Vec::new(),
            }),
            mu_f: None,
            sqrt_s_had: 13000.0,
            neval: 1000,
            niter: 1,
            seed: 1,
            run_card,
            generate: settings.clone(),
            channels: vec![ChannelGrid {
                key: ChannelKey::GroupChannel {
                    group: 0,
                    channel: 0,
                },
                alpha: 1.0,
                neval: 1000,
                grid: VegasGrid::new(4, 16, 1.5),
                sigma_pb: 1.0,
                sigma_err_pb: 0.01,
                chi2_per_dof: Some(1.0),
                sampler: None,
                members: Vec::new(),
            }],
            sigma_pb: 1.0,
            sigma_err_pb: 0.01,
            chi2_per_dof: Some(1.0),
            multiplicities: Vec::new(),
            maps: MapChoices::LEGACY,
            grid_rule: Some(GridRule::UNBOUNDED),
            channel_map_digest: String::new(),
            alpha_floor: None,
            embedded: crate::artifact::EmbeddedModel::of(
                &crate::ufo::loaded::LoadedModel::interned_sm(SMRestrict::Default),
            ),
            param_card: None,
            sets: Vec::new(),
            diagram_set_digest: crate::diagrams::artifact::diagram_set_digest(&[]),
            amplitude_probe: Vec::new(),
            configurations: Vec::new(),
        }
    }

    /// `--dyn=1` is refused where a subprocess's written final state is one
    /// particle, and nowhere else.
    #[test]
    fn the_sum_et_scale_is_refused_on_a_one_particle_final_state() {
        let default = VariationRequest::madgraph_default();
        let e = refuse_sum_et_on_one_particle(&default, &[2, 1]).unwrap_err();
        assert!(e.to_string().contains("--dyn=-1,2,3,4"), "{e}");
        assert!(refuse_sum_et_on_one_particle(&default, &[2, 3]).is_ok());
        let mut without = default;
        without.dynamical.retain(|d| *d != DynScale::SumEt);
        assert!(refuse_sum_et_on_one_particle(&without, &[1]).is_ok());
    }

    /// A reweighting id that is also a systematics id is refused, naming it;
    /// MadGraph's own `rwgt_N` spelling passes.
    #[test]
    fn a_reweighting_id_colliding_with_a_systematics_id_is_refused() {
        let ids: Vec<String> = (1..=145).map(|i| i.to_string()).collect();
        let hypothesis = |id: &str| vec![(id.to_string(), String::new())];
        let e = refuse_id_collision(&ids, &hypothesis("5")).unwrap_err();
        assert!(
            e.to_string()
                .contains("'5' is also a systematics weight id"),
            "{e}"
        );
        assert!(refuse_id_collision(&ids, &hypothesis("rwgt_5")).is_ok());
        assert!(refuse_id_collision(&ids, &hypothesis("146")).is_ok());
    }

    /// The two stochastic-rounding refusals are phrased in the library's terms:
    /// they name the strategy and the setting, and no command-line flag.
    #[test]
    fn the_rounding_refusals_name_no_flag() {
        let off_average = refuse_rounding_off_average(Strategy::StochasticRounding, EventNorm::Sum)
            .unwrap_err()
            .to_string();
        assert!(
            off_average.contains("stochastic-rounding strategy")
                && off_average.contains("event_norm = sum")
                && off_average.contains("use the buffer strategy"),
            "{off_average}"
        );
        let mixed = refuse_rounding_on_mixed_multiplicity(Strategy::StochasticRounding, 2)
            .unwrap_err()
            .to_string();
        assert!(
            mixed.contains("a sum over 2 final-state phase spaces"),
            "{mixed}"
        );
        for why in [&off_average, &mixed] {
            assert!(!why.contains("--"), "a flag name in the library: {why}");
        }
    }

    /// The recorded process is checked against the recorded proc card as this
    /// build parses it: the same string passes, any other is refused naming both.
    #[test]
    fn a_proc_card_that_reparses_to_another_process_is_refused() {
        let artifact = proton_artifact();
        assert!(check_process(&artifact, "u u~ > e+ e-").is_ok());
        let why = check_process(&artifact, "u u~ > mu+ mu-")
            .unwrap_err()
            .to_string();
        assert!(
            why.contains("`u u~ > mu+ mu-`")
                && why.contains("`u u~ > e+ e-`")
                && why.contains("re-integrate"),
            "{why}"
        );
    }

    /// A proton artifact that recorded `E₁ + E₂` at unequal beams is refused,
    /// naming both energies; one that recorded `2√(E₁E₂)` passes, and so does an
    /// equal-beam artifact that recorded `E₁ + E₂`, which is the same number. A
    /// decay of the same artifact is not checked.
    #[test]
    fn a_proton_artifact_at_a_stale_collider_energy_is_refused() {
        use crate::diagrams::{parse_proc_card, ParsingOptions};

        let parsed = parse_proc_card(UUBAR_EE, &ParsingOptions::default()).unwrap();
        let mut unequal = proton_artifact();
        unequal.run_card.ebeam1 = 6500.0;
        unequal.run_card.ebeam2 = 4000.0;

        unequal.sqrt_s_had = 6500.0 + 4000.0;
        let why = check_collider_energy(&unequal, &parsed)
            .unwrap_err()
            .to_string();
        assert!(
            why.contains("sqrt(s) = 10500 GeV")
                && why.contains("beams of 6500 and 4000 GeV")
                && why.contains("= 10198.03902718557 GeV"),
            "{why}"
        );
        let decay = parse_proc_card(
            "import model sm\ngenerate t > w+ b\n",
            &ParsingOptions::default(),
        )
        .unwrap();
        assert!(check_collider_energy(&unequal, &decay).is_ok());

        unequal.sqrt_s_had = 2.0 * (6500.0_f64 * 4000.0).sqrt();
        assert!(check_collider_energy(&unequal, &parsed).is_ok());

        let mut equal = proton_artifact();
        equal.run_card.ebeam1 = 6500.0;
        equal.run_card.ebeam2 = 6500.0;
        equal.sqrt_s_had = 6500.0 + 6500.0;
        assert!(check_collider_energy(&equal, &parsed).is_ok());
    }

    /// An artifact integrated at proton beams cannot be replayed without the
    /// parton densities it was integrated with, nor at a collider energy its
    /// beams no longer give: the entry point refuses each before anything is
    /// enumerated, and writes no file.
    #[test]
    fn a_proton_artifact_without_a_pdf_set_is_refused() {
        use crate::diagrams::{parse_proc_card, ParsingOptions};
        use crate::ufo::sm::{sm_model, SMRestrict};

        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let parsed = parse_proc_card(UUBAR_EE, &ParsingOptions::default()).unwrap();
        let artifact = proton_artifact();
        let settings = artifact.generate.clone();
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("events.lhe");
        let inputs = InputsRead {
            pdf: None,
            grid_sha256: String::new(),
            systematics: Vec::new(),
        };
        let assets = GenerateAssets {
            card: &parsed,
            model: &model,
            evaluated: &evaluated,
            pdf: None,
            inputs: &inputs,
            systematics: None,
        };
        let options = GenerateOptions {
            seed: 1,
            strategy: Strategy::Buffer,
            scan_points: Some(ScanBudget::PerChannel(10)),
            max_rule: Some(MaxRule::Extremum),
            rescan: false,
            max_scale: 1.0,
            reweight: None,
            out: out.clone(),
            encoding: OutputEncoding::Plain,
            artifact_label: "grid.bin.zst".to_string(),
            on_scan: None,
            stop: None,
        };
        let why = generate(&artifact, &assets, &settings, &options)
            .expect_err("no parton densities")
            .to_string();
        assert!(why.contains("no PDF set"), "{why}");
        assert!(!out.exists());

        // The entry point checks the recorded collider energy itself, whatever
        // its caller checked, and before it asks for the parton densities.
        let mut stale = artifact.clone();
        stale.run_card.ebeam1 = 6500.0;
        stale.run_card.ebeam2 = 4000.0;
        stale.sqrt_s_had = 6500.0 + 4000.0;
        let why = generate(&stale, &assets, &settings, &options).expect_err("a stale sqrt(s)");
        assert!(
            matches!(why, GenerateError::ColliderEnergyChanged { .. }),
            "{why}"
        );
        assert!(!out.exists());
    }
}
