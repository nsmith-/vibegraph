//! `vibegraph integrate` on a `[QCD]` process card: a fixed-order
//! next-to-leading-order cross section.
//!
//! The run reads the same cards as a leading-order one, enumerates the same Born
//! diagrams, and then integrates `σ_NLO` in its [`Part`]s. It has no events: the
//! real-emission points and their dipole counter-terms have weights of either sign on
//! different kinematics, which nothing here unweights. What it saves is therefore the
//! [`NloRecord`], a JSON file of the numbers and the cards, and not a grid artifact
//! `generate` could be pointed at.
//!
//! There are two integrands. Protons that make partons beside a colourless system go
//! through the FKS sectors ([`sectors`]); everything else through the dipoles, which
//! have no coloured final state at proton beams. The record says which it was.
//!
//! Refusals come in the order the inputs are needed: options that only a leading-order
//! run reads, the process, the run card with every setting it has to change, and last
//! the parton densities, the only input that can need the network.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tracing::{info, warn};
use vibegraph::artifact::PdfInput;
use vibegraph::budget::{ConvergenceReport, StopReason, StopSignal};
use vibegraph::coupling::alphas::AlphaSSource;
use vibegraph::diagrams::DiagramSet;
use vibegraph::hadronic::{process_external_legs, FixedBeams, Observable};
use vibegraph::multiplicity::{refuse_exchanged_beam_orderings, refuse_one_body_final_state};
use vibegraph::nlo::integrand::process::{NloProcess, Renormalisation, VirtualPoints};
use vibegraph::nlo::integrand::proton::{ProtonNlo, ProtonNloError};
use vibegraph::nlo::integrand::run_card::{fixed_scales, FixedScales};
use vibegraph::nlo::integrand::{Estimate, FixedBeamError, FixedBeamNlo, NloCrossSection, Part};
use vibegraph::nlo::virtuals::left_out::Recorded;
use vibegraph::nlo::virtuals::{QuarkLineProvider, VirtualProvider};
use vibegraph::oneloop::amplitude::provider::{OneLoopProvider, QuarkLoops};
use vibegraph::pdf::select::{load_for_run_card, LoadedPdf};
use vibegraph::phasespace::DEFAULT_ALPHA_FLOOR;
use vibegraph::proton::ProtonBeams;
use vibegraph::runcard::{BeamMode, RunCard};
use vibegraph::support::MIN_EFFECTIVE_POINTS;
use vibegraph::ufo::loop_model::LoopModel;
use vibegraph::ufo::{EvaluatedModel, UFOModel};
use vibegraph::unweight::ChannelIntegrand;
use vibegraph::vegas::LaneWidth;

mod sectors;

use sectors::SectorRun;

use super::choice::{ModeObject, Source};
use super::{
    end_vegas, measurement, Allocation, FactorizationScale, IntegrateArgs, PairOrderArg,
    RungOrderArg, SplitAngleArg, TauMapArg, DEFAULT_LANES,
};
use crate::assets;
use crate::error::{err, pdf_error_kind, CliError, ErrorKind};
use crate::network::NetworkPolicy;
use crate::output::{self, CheckResult, ModelRef, MuF, ObservableName, StopReasonName};
use crate::phase::{self, PhaseName};
use crate::signals;
use crate::tui;

/// Name of the record written inside the output directory.
pub(super) const RECORD_FILENAME: &str = "nlo.json";

/// [`NloRecord::record`], by which a reader recognises the file.
const RECORD_NAME: &str = "vibegraph fixed-order NLO cross section";

/// Raised when a field of [`NloRecord`] is removed, renamed or re-meant.
const RECORD_VERSION: u32 = 1;

/// The largest fraction without a one-loop amplitude: of the points that asked for one by
/// dipoles, of `σ_LO` over sectors ([`Outcome::lost`]).
///
/// What is missing from the cross section is of the order of that fraction of the one-loop
/// part, and unlike the statistical error no larger budget reduces it.
const MAX_LOST: f64 = 0.01;

/// Refuse the options that steer the sampler of tree-level processes or its evaluation and
/// have no counterpart for a card marked `brackets`, all of them at once.
///
/// An option left at its default cannot be told from one given at it, and asks for
/// nothing this run does not do. `--no-maxima-scan` holds trivially.
pub(super) fn refuse_lo_options(args: &IntegrateArgs, brackets: &str) -> Result<(), CliError> {
    let maps = &args.maps;
    let grid = &args.grid;
    let given: Vec<&str> = [
        (
            "--allocate by-alpha",
            args.allocate == Some(Allocation::ByAlpha),
        ),
        (
            "--alpha-floor",
            args.alpha_floor.0 != Some(DEFAULT_ALPHA_FLOOR),
        ),
        (
            "--lanes",
            args.lanes.0 != LaneWidth::One && args.lanes.0 != DEFAULT_LANES,
        ),
        ("--map-split-angle", maps.split_angle != SplitAngleArg::Auto),
        ("--map-tau", maps.tau != TauMapArg::Auto),
        ("--map-rung-order", maps.rung_order != RungOrderArg::Auto),
        ("--map-pair-order", maps.pair_order != PairOrderArg::Auto),
        (
            "--grid-bin-weight, --grid-acceptance-rescale or --grid-max-bin-width",
            !grid.rule()?.is_default(),
        ),
        (
            "--min-refine-accepted",
            grid.min_refine_accepted != vibegraph::budget::MIN_REFINE_ACCEPTED,
        ),
    ]
    .into_iter()
    .filter_map(|(option, given)| given.then_some(option))
    .collect();
    if given.is_empty() {
        return Ok(());
    }
    Err(err(
        ErrorKind::Usage,
        format!(
            "{} cannot be used with a {brackets} process card: its integrand has its own \
             channels and splits its budget by their variance; drop the option",
            given.join(", ")
        ),
    ))
}

/// What the run reads, resolved by the caller as for a leading-order run.
pub(super) struct NloInputs<'a> {
    pub(super) mode: ModeObject,
    /// Where the one-loop amplitudes come from: the closed form without `loops`.
    pub(super) source: Source,
    pub(super) process: String,
    pub(super) proc_card: String,
    /// The param card's text, with computed widths written in.
    pub(super) param_card: Option<String>,
    pub(super) model: ModelRef,
    pub(super) ufo: &'a UFOModel,
    pub(super) sets: &'a [DiagramSet],
    pub(super) evaluated: &'a EvaluatedModel,
    /// The counterterms over `ufo` to compute the one-loop amplitudes with; `None` for the
    /// analytic ones.
    pub(super) loops: Option<LoopModel>,
    /// The quarks in the closed loops of those.
    pub(super) quarks: QuarkLoops,
    pub(super) rc: &'a RunCard,
    pub(super) seed: u64,
}

/// A cross section and its error, pb.
#[derive(Clone, Copy, Debug, Serialize)]
pub(super) struct SigmaObject {
    sigma: f64,
    sigma_err: f64,
}

impl From<Estimate> for SigmaObject {
    fn from(e: Estimate) -> Self {
        Self {
            sigma: e.value,
            sigma_err: e.error,
        }
    }
}

/// One part of the cross section, integrated on its own points.
#[derive(Clone, Debug, Serialize)]
struct PartObject {
    /// `born`, and by dipoles `virtual_plus_insertion`, `real_minus_dipoles` and
    /// `collinear`; over sectors `virtual`, `integrated`, `real_minus_counterevents` and
    /// `remnants`.
    part: &'static str,
    #[serde(flatten)]
    sigma: SigmaObject,
    /// The integral of the weight's modulus; `null` over sectors, whose parts share
    /// their points.
    sigma_abs: Option<f64>,
    chi2_per_dof: Option<f64>,
}

/// What one Born and the radiation off it add to `σ_NLO`.
#[derive(Clone, Debug, Serialize)]
struct BornObject {
    /// The PDG codes of every subprocess it is the sum of, the two incoming partons first.
    subprocesses: Vec<Vec<i64>>,
    #[serde(flatten)]
    sigma: SigmaObject,
    /// Without the correction; of the same points.
    lo: SigmaObject,
    /// What the correction is made of, by the names of [`PartObject::part`].
    parts: BTreeMap<&'static str, SigmaObject>,
}

/// A part with the name it is printed under.
struct PartRow {
    label: String,
    object: PartObject,
}

/// What an integration came to, by either subtraction.
struct Outcome {
    lo: Estimate,
    nlo: Estimate,
    k_factor: Estimate,
    modulus: f64,
    parts: Vec<PartRow>,
    /// Over sectors only.
    borns: Option<Vec<BornObject>>,
    virtual_points: VirtualPoints,
    /// How much has no one-loop amplitude. The points without one can lie where there is
    /// next to no cross section, so over sectors it is their part of `σ_LO`; the dipole
    /// integrand only counts them.
    lost: f64,
    report: ConvergenceReport,
}

/// The process as one of the two integrands takes it.
enum Calculation {
    Dipoles(NloProcess),
    Sectors(SectorRun),
}

impl Calculation {
    /// `subtraction` of the record.
    fn name(&self) -> &'static str {
        match self {
            Self::Dipoles(_) => "dipoles",
            Self::Sectors(_) => "fks_sectors",
        }
    }

    /// What [`Outcome::lost`] is a fraction of.
    fn lost_of(&self) -> &'static str {
        match self {
            Self::Dipoles(_) => "the points",
            Self::Sectors(_) => "σ_LO",
        }
    }

    fn n_f(&self) -> u32 {
        match self {
            Self::Dipoles(process) => process.n_f(),
            Self::Sectors(run) => run.process().n_f(),
        }
    }

    fn born_count(&self) -> usize {
        match self {
            Self::Dipoles(process) => process.born().len(),
            Self::Sectors(run) => run.process().borns().len(),
        }
    }

    fn real_count(&self) -> usize {
        match self {
            Self::Dipoles(process) => process.real().len(),
            Self::Sectors(run) => run.process().real_count(),
        }
    }
}

/// The parton densities of both beams.
#[derive(Clone, Debug, Serialize)]
pub(super) struct PdfObject {
    pub(super) lhaid: i64,
    pub(super) set: String,
    pub(super) member: u32,
}

impl PdfObject {
    pub(super) fn of(input: &PdfInput) -> Option<Self> {
        match input {
            PdfInput::None => None,
            PdfInput::Lhapdf {
                lhaid, set, member, ..
            } => Some(Self {
                lhaid: *lhaid,
                set: set.clone(),
                member: *member,
            }),
        }
    }
}

/// Where the one-loop amplitudes came from, and how often there was none.
#[derive(Clone, Debug, Serialize)]
pub(super) struct VirtualObject {
    #[serde(flatten)]
    source: Source,
    /// The points an amplitude was asked for at, over every iteration of the run, those
    /// not kept included.
    points: u64,
    /// How many of them had none. By dipoles they count as zero; over sectors as the
    /// estimate that the points not asked have too.
    points_without_value: u64,
    /// What they are a fraction of: the points by dipoles, `σ_LO` over sectors.
    fraction_without_value: f64,
}

impl VirtualObject {
    pub(super) fn new(source: Source, points: VirtualPoints) -> Self {
        VirtualObject {
            source,
            points: points.evaluated,
            points_without_value: points.without_value,
            fraction_without_value: points.lost(),
        }
    }
}

/// The result object of a next-to-leading-order run. The fields it shares with the
/// leading-order one have the same names and meanings; `sigma` is `σ_NLO`.
#[derive(Clone, Debug, Serialize)]
struct NloResult {
    /// Always `NLO QCD`. A leading-order result has no such field.
    perturbative_order: &'static str,
    mode: ModeObject,
    process: String,
    model: ModelRef,
    observable: ObservableName,
    unit: &'static str,
    sigma: f64,
    sigma_err: f64,
    sigma_abs: f64,
    lo: SigmaObject,
    /// `σ_NLO/σ_LO`, whose error leaves out what the two have in common.
    k_factor: f64,
    k_factor_err: f64,
    /// `dipoles` or `fks_sectors`.
    subtraction: &'static str,
    /// They sum to `sigma`. By dipoles they are independent samples; over sectors they
    /// are read off the same points.
    parts: Vec<PartObject>,
    /// They sum to `sigma`, and are independent of each other. `null` by dipoles.
    by_born: Option<Vec<BornObject>>,
    #[serde(rename = "virtual")]
    virtuals: VirtualObject,
    mu_r: f64,
    mu_f: MuF,
    /// `αs(μR)`, the coupling of every part.
    alpha_s: f64,
    /// Massless quark flavours in the real emission and the initial state.
    n_f: u32,
    sqrt_s: f64,
    /// `null` for fixed-energy beams.
    pdf: Option<PdfObject>,
    seed: u64,
    stop_reason: StopReasonName,
    target_rel: Option<f64>,
    /// `σ_NLO`'s error relative to it.
    rel_err_quoted: f64,
    iterations: usize,
    points: u64,
    /// The record's path, as the command was given it.
    artifact: String,
    vibegraph_version: &'static str,
}

/// The file a run saves: its result, and the cards that produced it.
#[derive(Clone, Debug, Serialize)]
struct NloRecord {
    record: &'static str,
    record_version: u32,
    result: NloResult,
    proc_card: String,
    /// The run card's text. `null` for MadGraph's default card.
    run_card: Option<String>,
    param_card: Option<String>,
}

/// The run's own numbers, whichever beams it had.
struct Measured {
    sigma: Outcome,
    sqrt_s: f64,
    mu_f: MuF,
    pdf: Option<PdfObject>,
}

/// Integrate the card, print and save what it comes to.
pub(super) fn run(
    args: &IntegrateArgs,
    inputs: NloInputs<'_>,
    network: NetworkPolicy,
) -> Result<(), CliError> {
    let NloInputs {
        mode,
        mut source,
        process,
        proc_card,
        param_card,
        model,
        ufo,
        sets,
        evaluated,
        loops,
        quarks,
        rc,
        seed,
    } = inputs;
    let budget = args.budget()?;

    let mut compile = phase::start(PhaseName::Compile);
    let amplitudes: Box<dyn VirtualProvider> = match loops {
        None => Box::new(QuarkLineProvider),
        Some(model) => Box::new(OneLoopProvider::with_quark_loops(model, quarks)),
    };
    let amplitudes = Recorded::new(amplitudes.as_ref());
    let nlo = if sectors::takes(rc, sets, ufo) {
        Calculation::Sectors(SectorRun::new(sets, evaluated, &amplitudes)?)
    } else {
        let process = NloProcess::new(sets, evaluated, &amplitudes);
        Calculation::Dipoles(process.map_err(process_error)?)
    };
    source.note_left_out(amplitudes.quarks_left_out());
    if rc.beam_mode() == BeamMode::FixedEnergy {
        refuse_several_beams(sets)?;
        refuse_one_body_final_state(sets).map_err(|e| err(ErrorKind::Process, e))?;
        refuse_exchanged_beam_orderings(sets).map_err(|e| err(ErrorKind::Process, e))?;
    }
    let FixedScales { mu_r, mu_f } = fixed_scales(rc).map_err(|e| {
        let whose = match args.run_card {
            Some(_) => "",
            None => {
                "\nno --run-card was given, so this is MadGraph's leading-order default card; \
                 give one with these settings"
            }
        };
        err(ErrorKind::Card, format!("{e}{whose}"))
    })?;
    let radiates = nlo.real_count() > 0;
    if !radiates {
        warn!(
            "no leg of '{process}' is coloured, so its correction of order αs is zero and \
             σ_NLO is σ_LO"
        );
    }
    compile.size("subprocesses", nlo.born_count());
    compile.size("real_subprocesses", nlo.real_count());
    compile.end();

    let measured = match (rc.beam_mode(), &nlo) {
        (BeamMode::FixedEnergy, Calculation::Sectors(_)) => {
            unreachable!("sectors are taken at proton beams only")
        }
        (BeamMode::FixedEnergy, Calculation::Dipoles(nlo)) => {
            let source = AlphaSSource::from_run_card(rc, model_alpha_s(evaluated)?, None)
                .map_err(|e| err(ErrorKind::Card, format!("run card scale prescription: {e}")))?;
            let renormalisation = Renormalisation::at(&source, mu_r);
            let channels = phase::start(PhaseName::Channels);
            let legs =
                process_external_legs(nlo.born()[0].correlated().evaluator(), ufo, evaluated);
            let beams = FixedBeams::from_run_card(rc, &legs);
            let sqrt_s = beams.sqrt_s();
            let integrand =
                FixedBeamNlo::new(nlo, beams, renormalisation, rc).map_err(fixed_beam_error)?;
            note_channels(channels, &integrand);
            if args.check {
                None
            } else {
                Some((
                    renormalisation,
                    Measured {
                        sigma: sample(|stop| {
                            by_dipoles(integrand.integrate(budget, seed, stop), radiates, false)
                        }),
                        sqrt_s,
                        mu_f: FactorizationScale::NoDensities.object(),
                        pdf: None,
                    },
                ))
            }
        }
        (BeamMode::Proton, nlo) => {
            let pdf_phase = phase::start(PhaseName::Pdf);
            let LoadedPdf {
                set, member, input, ..
            } = load_for_run_card(rc, &assets::pdf_tiers(), &assets::pdf_fetch(network))
                .map_err(|e| err(pdf_error_kind(&e), e.to_string()))?
                .expect("a proton-beam card reads a density or is refused");
            pdf_phase.end();
            // The coupling is the PDF member's own tabulation, which is what the
            // densities were fitted with.
            let source = AlphaSSource::from_run_card(
                rc,
                model_alpha_s(evaluated)?,
                Some(member.alpha_s_info().unwrap_or(&set.info.alpha_s)),
            )
            .map_err(|e| err(ErrorKind::Card, format!("run card scale prescription: {e}")))?;
            let renormalisation = Renormalisation::at(&source, mu_r);
            let channels = phase::start(PhaseName::Channels);
            let beams = ProtonBeams::from_run_card(rc);
            let sqrt_s = beams.sqrt_s();
            let sigma = match nlo {
                Calculation::Dipoles(nlo) => {
                    let integrand = ProtonNlo::new(nlo, &member, beams, renormalisation, mu_f, rc)
                        .map_err(proton_error)?;
                    note_channels(channels, &integrand);
                    (!args.check).then(|| {
                        sample(|stop| {
                            by_dipoles(integrand.integrate(budget, seed, stop), radiates, true)
                        })
                    })
                }
                Calculation::Sectors(run) => {
                    let mut integrand = run.integrand(&member, beams, renormalisation, mu_f, rc)?;
                    note_channels(channels, &integrand);
                    (!args.check)
                        .then(|| sample(|stop| run.sample(&mut integrand, budget, seed, stop)))
                }
            };
            match sigma {
                None => None,
                Some(sigma) => Some((
                    renormalisation,
                    Measured {
                        sigma,
                        sqrt_s,
                        mu_f: FactorizationScale::of(rc)?.object(),
                        pdf: PdfObject::of(&input),
                    },
                )),
            }
        }
    };
    let Some((renormalisation, measured)) = measured else {
        output::text_line(format_args!("check ok: {process}"));
        output::result(&CheckResult {
            check: "ok",
            process,
            model,
            seed,
        });
        return Ok(());
    };
    let Measured {
        sigma,
        sqrt_s,
        mu_f,
        pdf,
    } = measured;
    refuse_unsupported(&sigma, nlo.lost_of())?;
    let points = sigma.virtual_points;
    if points.without_value > 0 {
        warn!(
            "{} of {} points had no one-loop amplitude to two digits: {:.1e} of {}",
            points.without_value,
            points.evaluated,
            sigma.lost,
            nlo.lost_of()
        );
    }

    let (lo, total, k) = (sigma.lo, sigma.nlo, sigma.k_factor);
    let report = &sigma.report;
    info!("process:  {process}");
    info!("model:    {} ({})", model.label, model.digest);
    if let Some(PdfObject { lhaid, set, member }) = &pdf {
        info!("PDF set:  {set} (member {member}, lhaid {lhaid})");
    }
    info!(
        "scales:   √s = {sqrt_s} GeV, μR = {mu_r} GeV, αs(μR) = {}, {} massless flavours",
        renormalisation.alpha_s(),
        nlo.n_f()
    );
    info!(
        "virtual:  {}, at {} points",
        source.provider, points.evaluated
    );
    info!(
        "VEGAS:    {} evals over {} iters, seed {seed}",
        report.points, report.iterations
    );
    if matches!(
        report.stop,
        StopReason::MaxIters | StopReason::MaxPoints | StopReason::Aborted
    ) {
        warn!(
            "the run ended before its target: the error is {:.4}% of Σ|w|",
            100.0 * report.scaled_rel
        );
    }

    let shown = |e: Estimate| measurement(Observable::CrossSection, e.value, e.error);
    output::text_line(format_args!("σ_LO = {}", shown(lo)));
    output::text_line(format_args!("σ_NLO = {}", shown(total)));
    output::text_line(format_args!("K = σ_NLO/σ_LO = {}", ratio(k)));
    for PartRow { label, object } in &sigma.parts {
        let SigmaObject { sigma, sigma_err } = object.sigma;
        let sigma = shown(Estimate {
            value: sigma,
            error: sigma_err,
        });
        output::text_line(format_args!("  {label:<9} = {sigma}"));
    }

    let bank = phase::start(PhaseName::Bank);
    let path = args.out.join(RECORD_FILENAME);
    let result = NloResult {
        perturbative_order: "NLO QCD",
        mode,
        process,
        model,
        observable: Observable::CrossSection.into(),
        unit: Observable::CrossSection.unit(),
        sigma: total.value,
        sigma_err: total.error,
        sigma_abs: sigma.modulus,
        lo: lo.into(),
        k_factor: k.value,
        k_factor_err: k.error,
        subtraction: nlo.name(),
        parts: sigma.parts.iter().map(|p| p.object.clone()).collect(),
        by_born: sigma.borns,
        virtuals: VirtualObject {
            source,
            points: points.evaluated,
            points_without_value: points.without_value,
            fraction_without_value: sigma.lost,
        },
        mu_r,
        mu_f,
        alpha_s: renormalisation.alpha_s(),
        n_f: nlo.n_f(),
        sqrt_s,
        pdf,
        seed,
        stop_reason: report.stop.into(),
        target_rel: report.target_rel,
        rel_err_quoted: (total.error / total.value).abs(),
        iterations: report.iterations,
        points: report.points,
        artifact: path.display().to_string(),
        vibegraph_version: env!("VIBEGRAPH_VERSION"),
    };
    let run_card = args.run_card.as_ref().map(std::fs::read_to_string);
    let record = NloRecord {
        record: RECORD_NAME,
        record_version: RECORD_VERSION,
        result,
        proc_card,
        run_card: run_card.transpose().map_err(|e| {
            err(
                ErrorKind::Io,
                format!("cannot read the run card again to record it: {e}"),
            )
        })?,
        param_card,
    };
    write_record(&args.out, RECORD_FILENAME, &record)?;
    bank.end();
    output::text_line(format_args!("wrote {}", path.display()));
    output::result(&record.result);
    Ok(())
}

/// The parts of an integration by dipoles. One the process does not have is left out,
/// not reported as one that came to zero: the collinear one without incoming partons,
/// every correction without a coloured leg.
fn by_dipoles(sigma: NloCrossSection, radiates: bool, densities: bool) -> Outcome {
    let present = |part: Part| match part {
        Part::Born => true,
        Part::OneLoop | Part::Real => radiates,
        Part::Collinear => radiates && densities,
    };
    let parts = (sigma.parts.iter())
        .filter(|p| present(p.part))
        .map(|p| PartRow {
            label: p.part.to_string(),
            object: PartObject {
                part: part_name(p.part),
                sigma: p.sigma.into(),
                sigma_abs: Some(p.modulus),
                chi2_per_dof: p.chi2_per_dof,
            },
        })
        .collect();
    Outcome {
        lo: sigma.lo(),
        nlo: sigma.nlo(),
        k_factor: sigma.k_factor(),
        modulus: sigma.parts.iter().map(|p| p.modulus).sum(),
        parts,
        borns: None,
        virtual_points: sigma.virtual_points,
        lost: sigma.virtual_points.lost(),
        report: sigma.report,
    }
}

fn part_name(part: Part) -> &'static str {
    match part {
        Part::Born => "born",
        Part::OneLoop => "virtual_plus_insertion",
        Part::Real => "real_minus_dipoles",
        Part::Collinear => "collinear",
    }
}

pub(super) fn model_alpha_s(evaluated: &EvaluatedModel) -> Result<f64, CliError> {
    evaluated.alpha_s().ok_or_else(|| {
        err(
            ErrorKind::Model,
            "the model has no strong coupling 'aS', which a correction in QCD is proportional to",
        )
    })
}

fn process_error(e: impl std::fmt::Display) -> CliError {
    err(
        ErrorKind::Process,
        format!("no next-to-leading-order cross section: {e}"),
    )
}

fn fixed_beam_error(e: FixedBeamError) -> CliError {
    match e {
        FixedBeamError::Observable(e) => err(ErrorKind::Card, e.to_string()),
        other => process_error(other),
    }
}

fn proton_error(e: ProtonNloError) -> CliError {
    match e {
        ProtonNloError::Observable(_)
        | ProtonNloError::NoMassFloor(_)
        | ProtonNloError::OutOfReach { .. } => err(ErrorKind::Card, e.to_string()),
        other => process_error(other),
    }
}

/// Refuse, at fixed-energy beams, subprocesses of different incoming particles
/// (`l+ l- > j j`): each beam is of one kind, and their sum is no collision's rate.
fn refuse_several_beams(sets: &[DiagramSet]) -> Result<(), CliError> {
    let sorted = |set: &DiagramSet| {
        let mut names = set.particles_in.clone();
        names.sort();
        names
    };
    let mut populated = sets.iter().filter(|s| !s.diagrams.is_empty());
    let Some(first) = populated.next() else {
        return Ok(());
    };
    match populated.find(|set| sorted(set) != sorted(first)) {
        Some(other) => Err(process_error(format!(
            "'{}' and '{}' have different incoming particles, and a fixed-energy beam (lpp = 0) \
             is of one kind; name one initial state in the process line",
            first.label(),
            other.label()
        ))),
        None => Ok(()),
    }
}

pub(super) fn note_channels(mut phase: phase::Phase, integrand: &impl ChannelIntegrand) {
    let channels = integrand.channel_count();
    tui::state::note_channels(channels);
    phase.size("channels", channels);
    phase.end();
}

fn sample(integrate: impl FnOnce(&StopSignal) -> Outcome) -> Outcome {
    sample_with(integrate, |sigma| &sigma.report)
}

/// Run an integration as the phase it is, under the stop signal of the command.
pub(super) fn sample_with<T>(
    integrate: impl FnOnce(&StopSignal) -> T,
    report: impl Fn(&T) -> &ConvergenceReport,
) -> T {
    signals::sampling_started();
    let vegas = phase::start(PhaseName::Vegas);
    let sigma = integrate(&tui::stop_signal());
    end_vegas(vegas, report(&sigma));
    sigma
}

/// Refuse a run that had no one-loop amplitude for more than [`MAX_LOST`].
pub(super) fn refuse_lost(points: VirtualPoints, lost: f64, of: &str) -> Result<(), CliError> {
    if lost <= MAX_LOST {
        return Ok(());
    }
    Err(err(
        ErrorKind::Support,
        format!(
            "{} of {} points had no one-loop amplitude to two digits, {:.1}% of {of} and more \
             than {}%, so the cross section lacks a part its error does not show; nothing was \
             written",
            points.without_value,
            points.evaluated,
            100.0 * lost,
            100.0 * MAX_LOST
        ),
    ))
}

/// Refuse a run whose points do not support a ratio to `σ_LO`.
///
/// The leading-order part is the one with weights of one sign, so its relative error is
/// a count of the points that carry it: `1/√n` for `n` of equal weight.
fn refuse_unsupported(sigma: &Outcome, lost_of: &str) -> Result<(), CliError> {
    refuse_lost(sigma.virtual_points, sigma.lost, lost_of)?;
    let refuse = |why: String| {
        Err(err(
            ErrorKind::Support,
            format!("{why}; nothing was written"),
        ))
    };
    if sigma.report.kept_iterations == 0 {
        return refuse("stopped before any iteration was kept: nothing was measured".to_owned());
    }
    let lo = sigma.lo;
    if lo.value == 0.0 {
        return refuse(
            "no point of the leading-order part has weight: the cuts reject everything the \
             sampler reaches, or the matrix element is zero at these parameters"
                .to_owned(),
        );
    }
    let total = sigma.nlo;
    if ![lo.value, lo.error, total.value, total.error]
        .iter()
        .all(|x| x.is_finite())
    {
        return refuse("the cross section is not a finite number".to_owned());
    }
    let relative = (lo.error / lo.value).abs();
    if relative > MIN_EFFECTIVE_POINTS.sqrt().recip() {
        return refuse(format!(
            "the leading-order part is known to {:.0}% only: a few points carry it, so its \
             estimate and its error are set by those draws; raise --neval",
            100.0 * relative
        ));
    }
    Ok(())
}

/// `value ± error` of a ratio, the error to two significant figures and the value to
/// the same decimal place. An error below the value's rounding is none, and leaves the
/// value in full.
fn ratio(e: Estimate) -> String {
    if !(e.error > f64::EPSILON * e.value.abs()) {
        return format!("{} ± 0", e.value);
    }
    let rounded = format!("{:.1e}", e.error);
    let exponent: i32 = rounded
        .rsplit_once('e')
        .and_then(|(_, exponent)| exponent.parse().ok())
        .expect("a number formatted with {:e} carries its exponent");
    let decimals = (1 - exponent).clamp(0, 15) as usize;
    format!("{:.decimals$} ± {:.decimals$}", e.value, e.error)
}

/// Write `record` as the file `name` of `out`: under a temporary name first, which is then
/// changed, so an interrupted write leaves no partial record.
pub(super) fn write_record(
    out: &Path,
    name: &str,
    record: &impl Serialize,
) -> Result<(), CliError> {
    let failed = |what: &Path, e: std::io::Error| {
        err(
            ErrorKind::Io,
            format!("cannot write {}: {e}", what.display()),
        )
    };
    let path = &out.join(name);
    std::fs::create_dir_all(out).map_err(|e| failed(out, e))?;
    let mut text = serde_json::to_string_pretty(record).expect("a record always serializes");
    text.push('\n');
    let partial = out.join(format!(".{name}.{}", std::process::id()));
    std::fs::write(&partial, text)
        .and_then(|()| std::fs::rename(&partial, path))
        .map_err(|e| {
            let _ = std::fs::remove_file(&partial);
            failed(path, e)
        })
}

/// The record of the kind `record`, saved as `filename`, that a reader of integration
/// artifacts was pointed at: `path` itself, or, where there is no `path`, the record beside
/// it, since `<out>/grid.bin.zst` is what a tree-level run would have left there.
pub(super) fn record_at(path: &Path, filename: &str, record: &str) -> Option<PathBuf> {
    if !path.exists() {
        let beside = path.with_file_name(filename);
        return is_record(&beside, record).then_some(beside);
    }
    is_record(path, record).then(|| path.to_owned())
}

fn is_record(path: &Path, record: &str) -> bool {
    let read = || -> std::io::Result<bool> {
        let mut file = std::fs::File::open(path)?;
        let mut first = [0];
        file.read_exact(&mut first)?;
        if first != *b"{" {
            return Ok(false);
        }
        let mut text = String::from("{");
        file.read_to_string(&mut text)?;
        let value: serde_json::Value = serde_json::from_str(&text)?;
        Ok(value["record"] == record)
    };
    read().unwrap_or(false)
}

/// Refuse to sample a next-to-leading-order record.
pub(crate) fn refuse_events(artifact: &Path) -> Result<(), CliError> {
    match record_at(artifact, RECORD_FILENAME, RECORD_NAME) {
        Some(record) => Err(err(
            ErrorKind::Artifact,
            format!(
                "{} is a fixed-order next-to-leading-order cross section, which has no events: \
                 its real-emission and subtraction weights have either sign and are not \
                 unweighted. Integrate the process with --matched pythia8 for the events of a \
                 shower matched to it, or without [QCD] for leading-order events",
                record.display()
            ),
        )),
        None => Ok(()),
    }
}

/// Refuse to inspect a next-to-leading-order record, which is its own report.
pub(crate) fn refuse_inspection(artifact: &Path) -> Result<(), CliError> {
    match record_at(artifact, RECORD_FILENAME, RECORD_NAME) {
        Some(record) => Err(err(
            ErrorKind::Artifact,
            format!(
                "{} is the JSON record of a next-to-leading-order cross section, with no grids \
                 to inspect; its numbers are under \"result\" and can be read directly",
                record.display()
            ),
        )),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run stands with a hundredth of its points lost, or of `σ_LO`, and not with more;
    /// one that asked for no amplitude has lost none.
    #[test]
    fn a_run_that_lost_too_much_is_refused() {
        let points = |without_value, evaluated| VirtualPoints {
            evaluated,
            without_value,
        };
        let counted = |points: VirtualPoints| refuse_lost(points, points.lost(), "the points");
        for (without_value, evaluated) in [(0, 0), (0, 1000), (10, 1000)] {
            counted(points(without_value, evaluated)).unwrap();
        }
        let refused = counted(points(11, 1000)).unwrap_err().to_string();
        assert!(refused.contains("11 of 1000 points"), "{refused}");
        assert!(refused.contains("1.1% of the points"), "{refused}");
        assert!(refused.contains("more than 1%"), "{refused}");

        refuse_lost(points(300, 1000), 1e-5, "σ_LO").unwrap();
        let refused = refuse_lost(points(3, 1000), 0.02, "σ_LO").unwrap_err();
        assert!(refused.to_string().contains("2.0% of σ_LO"), "{refused}");
    }

    /// The value is cut where its error is, a ratio below one keeps its leading zero,
    /// and one that is exact is printed as it is.
    #[test]
    fn a_ratio_is_printed_to_its_error() {
        for (value, error, printed) in [
            (1.037_561_2, 0.000_123, "1.03756 ± 0.00012"),
            (0.951_234, 0.0101, "0.951 ± 0.010"),
            (1.134_951, 0.000_996, "1.1350 ± 0.0010"),
            (1.0, 0.0, "1 ± 0"),
            (1.0, 4e-166, "1 ± 0"),
            (123.4, 34.0, "123 ± 34"),
        ] {
            assert_eq!(ratio(Estimate { value, error }), printed);
        }
    }
}
