//! `vibegraph generate` — turn a converged `vibegraph integrate` run into an
//! unweighted event sample, serialised as a Les Houches Event File.
//!
//! The grid artifact is the run, like a gridpack: it carries the trained
//! per-channel VEGAS grids, the channel selection weights they were trained
//! under, the proc card and run card the integration read, the restricted
//! model itself, the diagram sets, and the PDF set it convolved with. So
//! `generate` takes no card and no UFO directory: it re-parses the recorded
//! proc card, rebuilds the model from the embedded bytes, reads the diagrams
//! instead of enumerating, and reads only the PDF set as an asset. What it
//! cannot take on trust it checks: a recorded card that this build parses to
//! another process, or a build that no longer computes the matrix element the
//! artifact banked at its amplitude probe points, would sample a
//! plausible-looking wrong distribution, so each is refused.
//!
//! The parameter point is the artifact's too: `generate` takes no param card,
//! and evaluates the model at the parameters `integrate --param-card` recorded
//! as moved, every other one at the model's default. A reweight card's
//! hypotheses are taken against that point.
//!
//! What `generate` does take is what only generation introduces: the event
//! count, the generation seed, the output, the weight strategy and its
//! options, the event normalisation, and a reweight card.
//!
//! The sampling itself is [`vibegraph::generate::generate`]; this command
//! gathers its inputs: the artifact, the model and PDF assets, the generation
//! settings the artifact recorded with `--nevents` and `--event-norm` applied,
//! and the options of how many events to write, where, and under which weight
//! strategy.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use clap::{Args, ValueEnum};
use vibegraph::artifact::IntegrateArtifact;
use vibegraph::diagrams::{parse_proc_card, ParsingOptions, SupportedCard};
use vibegraph::generate::{
    check_collider_energy, check_process, generate, reads_parton_densities, sample_pull,
    GenerateAssets, GenerateError, GenerateOptions, MaximaSource, OutputEncoding,
    Strategy as SampleStrategy,
};
use vibegraph::lhef::write::InputsRead;
use vibegraph::pdf::select::{load_recorded, LoadedPdf};
use vibegraph::reweight::card::ReweightCard;
use vibegraph::reweight::engine::{HelicityRatio, ReweightOptions};
use vibegraph::reweight::{resolve, resolve_couplings, Launch};
use vibegraph::runcard::EventNorm;
use vibegraph::systematics::plan::resolve as resolve_systematics;
use vibegraph::systematics::request::VariationRequest;
use vibegraph::ufo::bind::bind_recorded;
use vibegraph::ufo::{EvaluatedModel, UFOModel};
use vibegraph::unweight::{MaxRule, ScanBudget};

use crate::assets;
use crate::error::{err, pdf_error_kind, systematics_error_kind, CliError, ErrorKind};
use crate::integrate::{forbidden_onshell, observable_of, process_string};
use crate::network::NetworkPolicy;
use crate::output::{self, GenerateResult, PartResult};
use crate::parallel::ThreadArgs;
use crate::phase::{self, PhaseName};
use crate::tui;

/// Default output file.
const DEFAULT_OUTPUT: &str = "events.lhe";

/// How the accept/reject weights become the file's events.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum Strategy {
    /// Hold the sample, write the weights (`IDWTUP = -4`, or `-3` under
    /// `event_norm = sum` or `unity`).
    Buffer,
    /// Retired: refused with a pointer to `quota`, which writes the same unit
    /// weights and copies on cards of several parts too.
    #[value(hide = true)]
    StochasticRounding,
    /// One weight for every event across all parts and processes, under the
    /// `IDWTUP` `--event-norm` names (`average`: `-4`, every weight the cross
    /// section), each overweight event written `floor(w) + Bernoulli(frac(w))`
    /// times, each part's share of the file left to the realised sample.
    Unit,
    /// `unit`'s one weight and copies, with each part's events (final-state
    /// multiplicity, or set of outgoing masses) fixed to its share of the
    /// integrated cross section, each part drawn on a pass of its own.
    Quota,
}

impl Strategy {
    /// The name `--strategy` spells it with, as the result records it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Strategy::Buffer => "buffer",
            Strategy::StochasticRounding => "stochastic-rounding",
            Strategy::Unit => "unit",
            Strategy::Quota => "quota",
        }
    }
}

impl From<Strategy> for SampleStrategy {
    fn from(strategy: Strategy) -> Self {
        match strategy {
            Strategy::Buffer => SampleStrategy::Buffer,
            Strategy::StochasticRounding => SampleStrategy::StochasticRounding,
            Strategy::Unit => SampleStrategy::Unit,
            Strategy::Quota => SampleStrategy::Quota,
        }
    }
}

/// How the written event weights are normalised, as the run card's
/// `event_norm` spells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum EventNormArg {
    /// The weights' mean is the cross section (`IDWTUP = -4`).
    Average,
    /// The weights' sum is the cross section (`IDWTUP = -3`).
    Sum,
    /// Every weight is one (`IDWTUP = -3`).
    Unity,
}

/// The ratio a reweighting weight carries, as `--reweight-helicity` spells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum HelicityArg {
    /// `|M_hyp|² / |M_card|²` summed over helicities (`change helicity False`).
    Summed,
    /// `|M_hyp(λ)|² / |M_card(λ)|²` in the helicities the event records
    /// (`change helicity True`, MadGraph's default).
    Event,
}

impl From<HelicityArg> for HelicityRatio {
    fn from(arg: HelicityArg) -> Self {
        match arg {
            HelicityArg::Summed => HelicityRatio::Summed,
            HelicityArg::Event => HelicityRatio::Event,
        }
    }
}

impl From<EventNormArg> for EventNorm {
    fn from(norm: EventNormArg) -> Self {
        match norm {
            EventNormArg::Average => EventNorm::Average,
            EventNormArg::Sum => EventNorm::Sum,
            EventNormArg::Unity => EventNorm::Unity,
        }
    }
}

#[derive(Args, Debug)]
pub(crate) struct GenerateArgs {
    /// Grid artifact from a completed `vibegraph integrate` run.
    pub(crate) artifact: PathBuf,

    /// RNG seed for the generation; required. Same artifact, settings and seed,
    /// same sample, so each generation job from one grid needs its own seed.
    #[arg(long)]
    pub(crate) seed: Option<u64>,

    /// Events to write; defaults to the `nevents` the artifact recorded.
    #[arg(long)]
    pub(crate) nevents: Option<usize>,

    /// Output Les Houches file. A name ending in `.gz` or `.zst` is written
    /// compressed (gzip, zstd); any other name is plain text, and a name ending
    /// in another compression extension (`.xz`, `.bz2`, ...) is refused. The
    /// file appears under its name only once complete: it is written under a
    /// hidden temporary name beside it and renamed.
    #[arg(short, long, default_value = DEFAULT_OUTPUT)]
    pub(crate) out: PathBuf,

    /// Overwrite an existing event file.
    #[arg(long)]
    pub(crate) force: bool,

    /// Weight strategy.
    #[arg(long, value_enum, default_value_t = Strategy::Quota)]
    pub(crate) strategy: Strategy,

    /// How the written weights are normalised; defaults to the `event_norm` the
    /// artifact recorded. It moves the weights and the `<init>` block, not the
    /// events drawn.
    #[arg(long, value_enum)]
    pub(crate) event_norm: Option<EventNormArg>,

    /// Refused: the artifact embeds the model it was integrated against, and
    /// `generate` reads no UFO directory.
    #[arg(long, hide = true)]
    pub(crate) ufo_dir: Option<PathBuf>,

    /// Points the frozen `w_max` scan spends on *each* channel, or `share` to give
    /// every channel the integration's own per-channel budget instead, or
    /// `share*K` for `K` times that budget. What the budget buys depends on
    /// `--max-truncation`: at zero a larger budget raises the maxima, trading
    /// acceptance for fewer events above them; under a truncation it sharpens the
    /// quantile the maxima converge to. Defaults to `share`, or to what
    /// `scan-maxima` stored.
    #[arg(
        long,
        value_name = "N|share|share*K",
        value_parser = parse_scan_budget
    )]
    pub(crate) scan_points: Option<ScanBudget>,

    /// Share of each channel's scanned cross section its maximum may leave above
    /// itself. `0` takes the largest weight the scan saw instead; a larger share
    /// lowers the maxima, accepting more trials and giving more of the accepted
    /// events a weight above one. Defaults to what `scan-maxima` stored; on an
    /// artifact it was not run on, to 0.003 under `--strategy quota` and `unit`,
    /// which write those events as copies, and to MadGraph's 0.01 under `buffer`.
    /// `integrate` stores maxima at 0.003, so a `buffer` run on its artifact scans
    /// again unless this names 0.003.
    #[arg(long, value_name = "SHARE", value_parser = parse_excess_share)]
    pub(crate) max_truncation: Option<f64>,

    /// Scan for the maxima even where the artifact stores some scanned under the
    /// same `--scan-points` and `--max-truncation`. Without it those stored maxima
    /// are read and no scan runs; a different budget or truncation scans anyway,
    /// and the log says which.
    #[arg(long)]
    pub(crate) rescan: bool,

    /// Multiply every channel's maximum, stored or scanned, by this safety
    /// factor. A factor `s` divides the acceptance by `s` and leaves fewer
    /// events above the maxima, the alternative to writing them as copies.
    #[arg(long, value_name = "S", default_value_t = 1.0, value_parser = parse_max_scale)]
    pub(crate) max_scale: f64,

    /// MadGraph reweight card: every event also carries its weight under each
    /// `launch` block's parameters, as an LHEF `<rwgt>` block.
    #[arg(long)]
    pub(crate) reweight_card: Option<PathBuf>,

    /// Evaluate every reweighting hypothesis directly, never through a
    /// polynomial in the couplings. Slower; for cross-checking.
    #[arg(
        long,
        requires = "reweight_card",
        conflicts_with = "reweight_couplings"
    )]
    pub(crate) reweight_exact: bool,

    /// Track the amplitude as a polynomial jointly in these external parameters
    /// (comma-separated names), so every hypothesis costs a quadratic form rather
    /// than an amplitude evaluation: an event costs one evaluation per monomial of
    /// the amplitude — `1 + n` for `n` couplings entering at most once per
    /// diagram — whatever the number of hypotheses. The card may then move only
    /// these, and each must enter every subprocess polynomially.
    #[arg(
        long,
        value_delimiter = ',',
        value_name = "NAME,...",
        requires = "reweight_card"
    )]
    pub(crate) reweight_couplings: Option<Vec<String>>,

    /// The ratio each reweighting weight carries: `event`, the ratio in the
    /// helicities the event records (MadGraph's `change helicity True`), or
    /// `summed`, the helicity-summed one (`change helicity False`). Without the
    /// flag the card's `change helicity` line decides, and without that line
    /// MadGraph's default, `event`. A flag the card's line contradicts is
    /// refused.
    #[arg(long, value_enum, value_name = "RATIO", requires = "reweight_card")]
    pub(crate) reweight_helicity: Option<HelicityArg>,

    /// MadGraph systematics arguments, as one string, replacing the request
    /// the artifact recorded (`--mur=0.5,1,2 --pdf=errorset`, or CMS's
    /// `--start_id=1001 --pdf=... --together=muf,mur,dyn`): every event carries
    /// a weight per scale, PDF and αs variation, as MadGraph's systematics
    /// module writes them. Needs an artifact integrated with `use_syst = T`.
    #[arg(long, value_name = "ARGUMENTS", allow_hyphen_values = true)]
    pub(crate) systematics: Option<String>,

    #[command(flatten)]
    pub(crate) parallel: ThreadArgs,
}

/// `--max-scale` takes a factor of at least one.
fn parse_max_scale(raw: &str) -> Result<f64, String> {
    match raw.parse::<f64>() {
        Ok(s) if s >= 1.0 && s.is_finite() => Ok(s),
        _ => Err(format!(
            "--max-scale needs a finite factor of at least 1, not {raw}"
        )),
    }
}

/// `--scan-points` accepts a per-channel count, the word that ties the scan to
/// the integration's own per-channel allocation, or `share*K` for `K` times it.
pub(crate) fn parse_scan_budget(raw: &str) -> Result<ScanBudget, String> {
    if raw == "share" {
        return Ok(ScanBudget::IntegrationShare);
    }
    if let Some(k) = raw.strip_prefix("share*") {
        return match k.parse::<usize>() {
            Ok(1) => Ok(ScanBudget::IntegrationShare),
            Ok(0) | Err(_) => Err(format!(
                "`share*K` needs a whole K of at least 1, got `{raw}`"
            )),
            Ok(k) => Ok(ScanBudget::ScaledShare(k)),
        };
    }
    match raw.parse::<usize>() {
        Ok(0) => Err("--scan-points needs at least one point per channel".to_string()),
        Ok(n) => Ok(ScanBudget::PerChannel(n)),
        Err(_) => Err(format!("expected a point count or `share`, got `{raw}`")),
    }
}

/// `--max-truncation` is a share of a channel's own scanned cross section, so a
/// value of one or more would ask for every scanned point to sit above the
/// maximum and is a refusal rather than a clamp.
pub(crate) fn parse_excess_share(raw: &str) -> Result<f64, String> {
    let share: f64 = raw
        .parse()
        .map_err(|_| format!("expected a share in [0, 1), got `{raw}`"))?;
    match MaxRule::truncated(share) {
        Some(_) => Ok(share),
        None => Err(format!("expected a share in [0, 1), got `{raw}`")),
    }
}

/// The rule a `--max-truncation` names, a share [`parse_excess_share`] took.
pub(crate) fn truncation(share: f64) -> MaxRule {
    MaxRule::truncated(share).expect("--max-truncation is a share below one")
}

/// The reweight card's hypotheses and how to evaluate them, resolved against the
/// model, or `None` when the run has no card. Everything the card cannot honour
/// is refused here, before any subprocess is compiled.
fn reweight_launches(
    args: &GenerateArgs,
    parsed: &SupportedCard,
    model: &UFOModel,
) -> Result<Option<(Vec<Launch>, ReweightOptions)>, CliError> {
    let Some(path) = &args.reweight_card else {
        return Ok(None);
    };
    let text = std::fs::read_to_string(path).map_err(|e| {
        err(
            ErrorKind::Card,
            format!("cannot read {}: {e}", path.display()),
        )
    })?;
    let card: ReweightCard = text
        .parse()
        .map_err(|e| err(ErrorKind::Card, format!("{}: {e}", path.display())))?;
    let forbidden = forbidden_onshell(parsed, model)?;
    if !forbidden.is_empty() {
        return Err(err(
            ErrorKind::Card,
            format!(
                "{}: {}",
                path.display(),
                vibegraph::reweight::ReweightError::ForbiddenSChannel {
                    ids: forbidden.ids()
                }
            ),
        ));
    }
    let launches = resolve(&card, model)
        .map_err(|e| err(ErrorKind::Card, format!("{}: {e}", path.display())))?;
    let couplings = args
        .reweight_couplings
        .as_deref()
        .map(|names| resolve_couplings(model, names))
        .transpose()
        .map_err(|e| err(ErrorKind::Usage, format!("--reweight-couplings: {e}")))?;
    let helicity = match (
        args.reweight_helicity.map(HelicityRatio::from),
        card.stated_helicity(),
    ) {
        (Some(flag), Some(line)) if flag != line => {
            return Err(err(
                ErrorKind::Usage,
                format!(
                    "--reweight-helicity {}: {} says `change helicity {}`",
                    helicity_word(flag),
                    path.display(),
                    if line == HelicityRatio::Event {
                        "True"
                    } else {
                        "False"
                    }
                ),
            ))
        }
        (Some(flag), _) => flag,
        (None, _) => card.helicity(),
    };
    let options = ReweightOptions {
        exact: args.reweight_exact,
        couplings,
        helicity,
    };
    Ok(Some((launches, options)))
}

/// How `--reweight-helicity` spells a ratio.
fn helicity_word(ratio: HelicityRatio) -> &'static str {
    match ratio {
        HelicityRatio::Summed => "summed",
        HelicityRatio::Event => "event",
    }
}

/// `--seed` has no default: two jobs drawing from one grid under one seed write
/// the same events, and a batch of jobs that all fell back to a default would
/// do so without anyone noticing.
fn generation_seed(args: &GenerateArgs) -> Result<u64, CliError> {
    args.seed.ok_or_else(|| {
        err(
            ErrorKind::Usage,
            "generate needs --seed: each generation job needs its own seed, since two jobs \
             drawing from one grid with the same seed write the same events",
        )
    })
}

/// `stochastic-rounding` is retired: `quota` writes the same unit weights and
/// copies, on cards of several parts as well.
fn refuse_retired_strategy(strategy: Strategy) -> Result<(), CliError> {
    if strategy != Strategy::StochasticRounding {
        return Ok(());
    }
    Err(err(
        ErrorKind::Usage,
        "--strategy stochastic-rounding is retired: use --strategy quota (the default), which \
         writes the same unit weights and copies, on cards of several final-state phase spaces \
         too; --event-norm average gives every event the cross section as its weight",
    ))
}

/// The library's refusal, in this command's terms: a refusal a flag can fix
/// names the flag.
pub(crate) fn cli_error(e: GenerateError) -> CliError {
    match e {
        GenerateError::RoundingOffAverage { norm } => err(
            ErrorKind::Usage,
            format!(
            "--strategy stochastic-rounding writes unit weights (IDWTUP = +3) and cannot honour \
             event_norm = {}; use --strategy buffer, or --event-norm average",
            norm.as_str()
        ),
        ),
        GenerateError::RoundingOnMixedMultiplicity { parts } => err(
            ErrorKind::Usage,
            format!(
                "--strategy stochastic-rounding cannot normalise a sum over {parts} final-state \
             phase spaces (multiplicities or sets of outgoing masses) to each one's integrated \
             cross section; use --strategy buffer"
            ),
        ),
        e @ (GenerateError::ProcessReparsed { .. }
        | GenerateError::AmplitudeProbe(_)
        | GenerateError::ColliderEnergyChanged { .. }) => {
            err(ErrorKind::Artifact, e.to_string()).with_reason(&e)
        }
        // The artifact is sound, and the scan this run drew missed its accepted
        // region: a run failure that a larger scan fixes.
        e @ GenerateError::NoUsableWeight(_) => err(ErrorKind::Run, format!("{e} (--scan-points)")),
        other => err(ErrorKind::Run, other.to_string()),
    }
}

/// An artifact read back, with what its recorded inputs are rebuilt to.
pub(crate) struct SavedRun {
    pub(crate) artifact: IntegrateArtifact,
    /// SHA-256 of the artifact's file.
    pub(crate) sha256: String,
    pub(crate) card: SupportedCard,
    pub(crate) model: Arc<UFOModel>,
    /// `model` at the parameters the artifact records.
    pub(crate) evaluated: EvaluatedModel,
}

impl SavedRun {
    /// Read the artifact at `path` and rebuild the card, model and parameters
    /// it was integrated with. An artifact whose grids cannot be sampled is
    /// refused: one that banks no cross section, one this build reads as
    /// another process, one trained at another collision energy.
    pub(crate) fn read(path: &Path) -> Result<Self, CliError> {
        let (artifact, grid_sha256) = IntegrateArtifact::read_hashed(path).map_err(|e| {
            err(
                ErrorKind::Artifact,
                format!("cannot read {}: {e}", path.display()),
            )
            .with_reason(&e)
        })?;
        // `integrate` refuses to bank a cross section of zero, but an artifact from a
        // build without that refusal can hold one, and a zero σ has no maximum
        // weight to unweight against.
        if artifact.sigma_pb == 0.0 {
            return Err(err(
                ErrorKind::Artifact,
                format!(
                    "{} records σ = 0: no point of that integration carried weight, so there is \
             nothing to sample; re-integrate, and check the cuts and the parameters if it \
             is refused",
                    path.display()
                ),
            ));
        }
        let parsed =
            parse_proc_card(&artifact.proc_card, &ParsingOptions::default()).map_err(|e| {
                err(
                    ErrorKind::Artifact,
                    format!(
                        "cannot parse the proc card recorded in {}: {e}; re-integrate",
                        path.display()
                    ),
                )
            })?;
        check_process(&artifact, &process_string(&parsed)?).map_err(cli_error)?;

        // The embedded model was checked against the recorded digest on read.
        let loaded = artifact.loaded_model().map_err(|e| {
            err(
                ErrorKind::Artifact,
                format!("cannot read {}: {e}", path.display()),
            )
        })?;
        let (model, model_id) = (loaded.model.clone(), loaded.identity.clone());
        // The library refuses a stale collider energy too; checking it here does so
        // before the PDF set is read, which may mean a download.
        check_collider_energy(&artifact, &parsed).map_err(cli_error)?;

        tui::state::describe_model(
            &model_id.label(),
            &model_id.digest,
            model.particles.len(),
            model.vertices.len(),
            model.couplings.len(),
        );
        tui::state::describe_process(&artifact.process, observable_of(&parsed));
        tui::state::note_channels(artifact.channels.len());

        // The parameter point the grid was trained at: the embedded model's
        // restricted defaults with the recorded moves applied.
        let evaluated = bind_recorded(
            model.clone(),
            &artifact.inputs.params,
            &artifact.inputs.decays,
        )
        .map_err(|e| {
            err(
                ErrorKind::Artifact,
                format!(
                    "cannot bind the parameters recorded in {}: {e}; re-integrate",
                    path.display()
                ),
            )
        })?;
        Ok(SavedRun {
            artifact,
            sha256: grid_sha256,
            card: parsed,
            model,
            evaluated,
        })
    }
}

/// The parton densities `artifact` was integrated with, or `None` where a
/// sample of it convolves with none.
pub(crate) fn recorded_pdf(
    artifact: &IntegrateArtifact,
    card: &SupportedCard,
    network: NetworkPolicy,
) -> Result<Option<LoadedPdf>, CliError> {
    if reads_parton_densities(artifact, card) {
        let tiers = assets::pdf_tiers();
        load_recorded(&artifact.inputs.pdf, &tiers, &assets::pdf_fetch(network))
            .map_err(|e| err(pdf_error_kind(&e), e.to_string()))
    } else {
        Ok(None)
    }
}

pub(crate) fn run(args: &GenerateArgs, network: NetworkPolicy) -> Result<(), CliError> {
    refuse_retired_strategy(args.strategy)?;
    let seed = generation_seed(args)?;
    if let Some(dir) = &args.ufo_dir {
        return Err(err(
            ErrorKind::Usage,
            format!(
                "--ufo-dir {}: the artifact embeds the model it was integrated against, and \
                 generate reads no UFO directory; drop --ufo-dir",
                dir.display()
            ),
        ));
    }
    args.parallel
        .install()
        .map_err(|e| err(ErrorKind::Usage, e))?;
    let encoding = output_encoding(&args.out)?;
    if !args.force && args.out.exists() {
        return Err(err(
            ErrorKind::Io,
            format!(
                "{} already exists (pass --force to overwrite)",
                args.out.display()
            ),
        ));
    }

    phase::plan(&phase::generate_phases());
    let input_phase = phase::start(PhaseName::Input);
    let SavedRun {
        artifact,
        sha256: grid_sha256,
        card: parsed,
        model,
        evaluated,
    } = SavedRun::read(&args.artifact)?;

    let mut settings = artifact.generate.clone();
    if let Some(nevents) = args.nevents {
        settings.nevents = nevents as u64;
    }
    if let Some(norm) = args.event_norm {
        settings.event_norm = norm.into();
    }
    if let Some(text) = &args.systematics {
        if parsed.is_decay() {
            return Err(err(
                ErrorKind::Usage,
                "--systematics on a decay: MadGraph's systematics module refuses an explicit \
                 request on a decay, which carries no parton density to vary",
            ));
        }
        if !settings.systematics.enabled {
            return Err(err(
                ErrorKind::Usage,
                format!(
                "--systematics: the events of {} are generated without use_syst = T, so they carry \
                 no <mgrwt> record to reweight (MadGraph: \"The events have not been generated \
                 with use_syst=True\"); re-integrate with use_syst = T",
                args.artifact.display()
            ),
            ));
        }
        let request = VariationRequest::from_command_line(text).map_err(|e| {
            err(
                ErrorKind::Usage,
                format!("systematics request refused at generate: {e}"),
            )
        })?;
        settings.systematics.request = Some(request);
    }
    if settings.nevents == 0 {
        return Err(err(
            ErrorKind::Usage,
            match args.nevents {
                Some(_) => "no events requested: --nevents is 0".to_string(),
                None => format!(
                    "no events requested: --nevents is absent and {} recorded nevents = 0",
                    args.artifact.display(),
                ),
            },
        ));
    }

    let reweight = reweight_launches(args, &parsed, &model)?;
    input_phase.end();

    let pdf_phase = phase::start(PhaseName::Pdf);
    let pdf = recorded_pdf(&artifact, &parsed, network)?;
    let systematics = match (&pdf, &settings.systematics.request) {
        (Some(central), Some(request)) if settings.systematics.enabled => {
            let tiers = assets::pdf_tiers();
            Some(
                resolve_systematics(request, central, &tiers, &assets::pdf_fetch(network))
                    .map_err(|e| {
                        err(
                            systematics_error_kind(&e),
                            format!("systematics request refused at generate: {e}"),
                        )
                    })?,
            )
        }
        _ => None,
    };
    pdf_phase.end();
    let inputs = InputsRead {
        pdf: pdf.as_ref().map(|p| (p.input.clone(), p.tier)),
        grid_sha256,
        systematics: systematics
            .as_ref()
            .map(|s| s.inputs().to_vec())
            .unwrap_or_default(),
    };
    let assets = GenerateAssets {
        card: &parsed,
        model: &model,
        evaluated: &evaluated,
        pdf: pdf.as_ref().map(|p| (&p.set, &p.member)),
        inputs: &inputs,
        systematics: systematics.as_ref(),
    };
    let options = GenerateOptions {
        seed,
        strategy: args.strategy.into(),
        scan_points: args.scan_points,
        max_rule: args.max_truncation.map(truncation),
        rescan: args.rescan,
        max_scale: args.max_scale,
        reweight,
        out: args.out.clone(),
        encoding,
        artifact_label: args.artifact.display().to_string(),
        on_scan: Some(&tui::state::note_unweighting_efficiency),
        stop: None,
    };
    let mut sample = phase::start(PhaseName::Generate);
    sample.size("channels", artifact.channels.len());
    let generated = generate(&artifact, &assets, &settings, &options).map_err(cli_error)?;
    let summary = &generated.sample;
    sample.size("events_written", summary.written as usize);
    sample.end();
    // The command's result: the path a caller pipes this to learn, at any
    // verbosity. Everything else the run had to say went to the notice stream.
    output::text_line(format_args!("wrote {}", args.out.display()));
    let observable = observable_of(&parsed);
    output::result(&GenerateResult {
        events_written: summary.written,
        events_drawn: summary.drawn,
        output: args.out.display().to_string(),
        artifact: args.artifact.display().to_string(),
        observable: observable.into(),
        unit: observable.unit(),
        sample_sigma: summary.sample_sigma_pb,
        sample_sigma_err: summary.sample_sigma_err_pb,
        integration_sigma: artifact.sigma_pb,
        integration_sigma_err: artifact.sigma_err_pb,
        pull: sample_pull(
            summary.sample_sigma_pb,
            summary.sample_sigma_err_pb,
            &artifact,
        ),
        maxima: match generated.maxima {
            MaximaSource::Stored => "stored",
            MaximaSource::Scanned => "scanned",
        },
        maxima_scan: (&generated.scan).into(),
        max_scale: args.max_scale,
        acceptance: generated.acceptance,
        largest_weight_over_maximum: summary.largest_ratio,
        most_copies: summary.most_copies,
        overweight_share: generated.overweight_share,
        strategy: args.strategy.name(),
        duplicate_share: generated.duplicate_share(),
        duplicates: summary.duplicates,
        parts: summary
            .parts
            .iter()
            .map(|part| PartResult {
                integration_sigma: part.integration_sigma_pb,
                quota: part.quota,
                events_drawn: part.drawn,
                events_written: part.written,
                duplicates: part.duplicates,
                sample_sigma: part.sample_sigma_pb,
                sample_sigma_err: part.sample_sigma_err_pb,
            })
            .collect(),
    });
    Ok(())
}

/// Extensions of compression formats this build does not write. A file named
/// with one would hold plain text under a name that says otherwise.
const UNSUPPORTED_COMPRESSION: [&str; 8] = ["bz2", "xz", "lz4", "zip", "7z", "lzma", "zstd", "z"];

/// The encoding the output name asks for, or a refusal for a compression
/// extension that is not one of the two written.
fn output_encoding(out: &std::path::Path) -> Result<OutputEncoding, CliError> {
    let extension = out
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    if let Some(e) = extension.as_deref() {
        if UNSUPPORTED_COMPRESSION.contains(&e) {
            return Err(err(
                ErrorKind::Usage,
                format!(
                    "--out {}: `.{e}` names a compression format this build does not write; use \
                     `.gz` or `.zst`, or a name with no compression extension for plain text",
                    out.display()
                ),
            ));
        }
    }
    Ok(OutputEncoding::of_path(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ArtifactReason;

    /// A collider energy the cards no longer give, and a recorded card that parses
    /// to another process, are `artifact` refusals that name their reason with the
    /// numbers. The first needs proton beams and a parton-density set to reach from
    /// the command line, so the mapping is pinned where the error is converted.
    #[test]
    fn generate_errors_about_the_artifact_carry_their_reason() {
        let e = cli_error(GenerateError::ColliderEnergyChanged {
            recorded: 13000.0,
            rebuilt: 14000.0,
            beams: [7000.0, 7000.0],
        });
        assert_eq!(e.kind(), ErrorKind::Artifact);
        assert_eq!(
            e.reason(),
            Some(&ArtifactReason::ColliderEnergy {
                recorded: 13000.0,
                rebuilt: 14000.0,
                beams: [7000.0, 7000.0]
            })
        );
        let e = cli_error(GenerateError::ProcessReparsed {
            recorded: "a".into(),
            reparsed: "b".into(),
        });
        assert_eq!(
            e.reason(),
            Some(&ArtifactReason::ProcessReparsed {
                recorded: "a".into(),
                reparsed: "b".into()
            })
        );
    }

    #[test]
    fn the_output_extension_picks_the_encoding_or_is_refused() {
        use std::path::Path;
        for (name, want) in [
            ("ev.lhe", OutputEncoding::Plain),
            ("cmsgrid_final.lhe", OutputEncoding::Plain),
            ("ev", OutputEncoding::Plain),
            ("ev.lhe.gz", OutputEncoding::Gzip),
            ("EV.LHE.GZ", OutputEncoding::Gzip),
            ("ev.lhe.zst", OutputEncoding::Zstd),
        ] {
            assert_eq!(output_encoding(Path::new(name)).unwrap(), want, "{name}");
        }
        for name in ["ev.lhe.xz", "ev.lhe.bz2", "ev.zip", "ev.lhe.zstd"] {
            let why = output_encoding(Path::new(name)).unwrap_err().to_string();
            assert!(why.contains("does not write"), "{name}: {why}");
        }
    }

    /// `--scan-points share*K` is `K` times the integration's share, `share*1`
    /// the share itself; `--max-scale` takes a factor of at least one.
    #[test]
    fn a_scaled_share_and_a_safety_factor_parse() {
        assert_eq!(parse_scan_budget("share*4"), Ok(ScanBudget::ScaledShare(4)));
        assert_eq!(
            parse_scan_budget("share*1"),
            Ok(ScanBudget::IntegrationShare)
        );
        assert_eq!(parse_scan_budget("share"), Ok(ScanBudget::IntegrationShare));
        assert!(parse_scan_budget("share*0").is_err());
        assert!(parse_scan_budget("share*x").is_err());
        assert_eq!(parse_max_scale("1.5"), Ok(1.5));
        assert!(parse_max_scale("0.9").is_err());
        assert!(parse_max_scale("inf").is_err());
    }

    /// The CLI names the flag that fixes a rounding refusal; the library's own
    /// text names none.
    #[test]
    fn a_rounding_refusal_names_the_strategy_flag() {
        let why = cli_error(GenerateError::RoundingOffAverage {
            norm: EventNorm::Sum,
        })
        .to_string();
        assert!(
            why.starts_with("--strategy stochastic-rounding writes unit weights")
                && why.contains("event_norm = sum")
                && why.contains("--event-norm average"),
            "{why}"
        );
        let why = cli_error(GenerateError::RoundingOnMixedMultiplicity { parts: 2 }).to_string();
        assert!(
            why.starts_with("--strategy stochastic-rounding cannot normalise a sum over 2"),
            "{why}"
        );
    }
}
