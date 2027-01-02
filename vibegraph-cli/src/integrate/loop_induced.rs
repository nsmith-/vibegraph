//! `vibegraph integrate` on a `[noborn=QCD]` process card: the leading-order cross section
//! of a process whose first diagrams have a loop.
//!
//! What it saves is the [`Record`], a JSON file of the numbers and the cards, as a
//! next-to-leading-order run does. The weights are of one sign and could be unweighted, and
//! nothing here does.

use std::path::Path;

use serde::Serialize;
use tracing::{info, warn};
use vibegraph::budget::StopReason;
use vibegraph::coupling::alphas::AlphaSSource;
use vibegraph::coupling::scales::{ClosedForms, ScaleChoice};
use vibegraph::diagrams::check::SupportedCard;
use vibegraph::hadronic::Observable;
use vibegraph::loop_induced::integrand::{InducedCrossSection, InducedIntegrand};
use vibegraph::loop_induced::process::InducedProcess;
use vibegraph::nlo::integrand::process::VirtualPoints;
use vibegraph::oneloop::LoopContent;
use vibegraph::pdf::select::{load_for_run_card, LoadedPdf};
use vibegraph::proton::ProtonBeams;
use vibegraph::runcard::{BeamMode, RunCard};
use vibegraph::support::MIN_EFFECTIVE_POINTS;
use vibegraph::ufo::loop_model::LoopModel;
use vibegraph::ufo::EvaluatedModel;

use super::nlo::{
    model_alpha_s, note_channels, record_at, refuse_lost, sample_with, write_record, PdfObject,
    SigmaObject,
};
use super::{measurement, FactorizationScale, IntegrateArgs};
use crate::assets;
use crate::error::{err, pdf_error_kind, CliError, ErrorKind};
use crate::network::NetworkPolicy;
use crate::output::{self, CheckResult, ModelRef, MuF, ObservableName, StopReasonName};
use crate::phase::{self, PhaseName};

/// Name of the record written inside the output directory.
pub(super) const RECORD_FILENAME: &str = "loop_induced.json";

/// [`Record::record`], by which a reader recognises the file.
const RECORD_NAME: &str = "vibegraph loop-induced cross section";

/// Raised when a field of [`Record`] is removed, renamed or re-meant.
const RECORD_VERSION: u32 = 1;

/// What the run reads, resolved by the caller as for a tree-level run.
pub(super) struct Inputs<'a> {
    pub(super) process: String,
    pub(super) card: &'a SupportedCard,
    pub(super) proc_card: String,
    pub(super) param_card: Option<String>,
    pub(super) model: ModelRef,
    pub(super) evaluated: &'a EvaluatedModel,
    pub(super) loops: &'a LoopModel,
    pub(super) rc: &'a RunCard,
    pub(super) seed: u64,
}

/// What one subprocess adds, both beam orderings together.
#[derive(Clone, Debug, Serialize)]
struct SubprocessObject {
    label: String,
    /// The PDG codes of the legs, the two incoming first.
    pdg: Vec<i64>,
    #[serde(flatten)]
    sigma: SigmaObject,
}

/// The amplitudes: what is in them, and how often there was none.
#[derive(Clone, Debug, Serialize)]
struct AmplitudeObject {
    /// One-loop diagrams of the amplitudes evaluated.
    diagrams: usize,
    /// The massive quarks whose loops were left out. Empty if every quark the process
    /// card allows is in the loops.
    quarks_left_out: Vec<String>,
    /// The subprocesses left out because they have a tree diagram at leading order.
    subprocesses_with_tree: Vec<String>,
    /// The points an amplitude was asked for at, over every iteration of the run.
    points: u64,
    /// How many of them had none of two digits, and count as zero.
    points_without_value: u64,
}

/// The result object of a loop-induced run. The fields it shares with the one of a
/// tree-level run have the same names and meanings.
#[derive(Clone, Debug, Serialize)]
struct LoopInducedResult {
    /// Always `LO loop-induced`. The result of a tree-level run has no such field.
    perturbative_order: &'static str,
    process: String,
    model: ModelRef,
    observable: ObservableName,
    unit: &'static str,
    sigma: f64,
    sigma_err: f64,
    sigma_abs: f64,
    chi2_per_dof: Option<f64>,
    /// They sum to `sigma`.
    subprocesses: Vec<SubprocessObject>,
    /// The power of `αs` in the cross section of each subprocess, without repetition.
    alpha_s_powers: Vec<i64>,
    amplitudes: AmplitudeObject,
    /// `null` if it is chosen per event, by `dynamical_scale_choice`.
    mu_r: Option<f64>,
    dynamical_scale_choice: Option<i64>,
    mu_f: MuF,
    /// `αs(μR)`, where `μR` is fixed.
    alpha_s: Option<f64>,
    sqrt_s: f64,
    pdf: Option<PdfObject>,
    seed: u64,
    stop_reason: StopReasonName,
    target_rel: Option<f64>,
    rel_err_quoted: f64,
    iterations: usize,
    points: u64,
    /// The record's path, as the command was given it.
    artifact: String,
    vibegraph_version: &'static str,
}

/// The file a run saves: its result, and the cards that produced it.
#[derive(Clone, Debug, Serialize)]
struct Record {
    record: &'static str,
    record_version: u32,
    result: LoopInducedResult,
    proc_card: String,
    run_card: Option<String>,
    param_card: Option<String>,
}

/// Refuse a run without a run card: MadGraph's default takes the scales from a clustering
/// along tree diagrams, which there are none of.
pub(super) fn require_run_card(args: &IntegrateArgs) -> Result<(), CliError> {
    if args.run_card.is_some() {
        return Ok(());
    }
    Err(err(
        ErrorKind::Card,
        "a [noborn=QCD] process needs a --run-card: the default one chooses the scales by \
         clustering tree diagrams (dynamical_scale_choice = -1), which the process has none of. \
         Give one with dynamical_scale_choice = 3 or fixed scales",
    ))
}

/// Integrate the card, print and save what it comes to.
pub(super) fn run(
    args: &IntegrateArgs,
    inputs: Inputs<'_>,
    network: NetworkPolicy,
) -> Result<(), CliError> {
    let Inputs {
        process,
        card,
        proc_card,
        param_card,
        model,
        evaluated,
        loops,
        rc,
        seed,
    } = inputs;
    let budget = args.budget()?;
    if rc.beam_mode() == BeamMode::FixedEnergy {
        return Err(err(
            ErrorKind::Card,
            "a [noborn=QCD] process is integrated at proton beams only (lpp1 = lpp2 = 1)",
        ));
    }

    let mut compile = phase::start(PhaseName::Compile);
    let content = LoopContent::massless_coloured(evaluated);
    let induced = InducedProcess::new(card, loops, evaluated, &content).map_err(|e| {
        err(
            ErrorKind::Process,
            format!("no loop-induced cross section: {e}"),
        )
    })?;
    if !induced.with_tree().is_empty() {
        warn!(
            "{} left out of '{process}': each has a tree diagram, so its leading order is not \
             loop-induced; integrate it without the brackets",
            induced.with_tree().join(", ")
        );
    }
    if !induced.quarks_left_out().is_empty() {
        warn!(
            "only massless quarks are in the loops; those of {} are left out. Exclude them in \
             the process ('/ {}') for a cross section that says so",
            induced.quarks_left_out().join(", "),
            induced.quarks_left_out().join(" ")
        );
    }
    let groups = induced.groups();
    compile.size(
        "subprocesses",
        groups.iter().map(|g| g.subprocesses().len()).sum(),
    );
    compile.end();

    let pdf_phase = phase::start(PhaseName::Pdf);
    let LoadedPdf {
        set, member, input, ..
    } = load_for_run_card(rc, &assets::pdf_tiers(), &assets::pdf_fetch(network))
        .map_err(|e| err(pdf_error_kind(&e), e.to_string()))?
        .expect("a proton-beam card reads a density or is refused");
    pdf_phase.end();
    let scale_error = |e: &dyn std::fmt::Display| {
        err(ErrorKind::Card, format!("run card scale prescription: {e}"))
    };
    let source = AlphaSSource::from_run_card(
        rc,
        model_alpha_s(evaluated)?,
        Some(member.alpha_s_info().unwrap_or(&set.info.alpha_s)),
    )
    .map_err(|e| scale_error(&e))?;
    let channels = phase::start(PhaseName::Channels);
    let integrand = InducedIntegrand::new(&induced, &member, &source, rc)
        .map_err(|e| err(ErrorKind::Card, e.to_string()))?;
    note_channels(channels, &integrand);
    if args.check {
        output::text_line(format_args!("check ok: {process}"));
        output::result(&CheckResult {
            check: "ok",
            process,
            model,
            seed,
        });
        return Ok(());
    }
    let sigma = sample_with(
        |stop| integrand.integrate(budget, seed, stop),
        |sigma: &InducedCrossSection| &sigma.report,
    );
    refuse_unsupported(&sigma)?;
    if sigma.without_value > 0 {
        warn!(
            "{} of {} points had no one-loop amplitude to two digits",
            sigma.without_value, sigma.points
        );
    }

    let scales = ScaleChoice::from_run_card_for(rc, ClosedForms::HadronBeams)
        .map_err(|e| scale_error(&e))?;
    let mu_r = scales.fixed_renormalisation_scale();
    let choice = (!scales.is_fully_fixed()).then(|| scales.choice().as_i64());
    let pdf = PdfObject::of(&input);
    let sqrt_s = ProtonBeams::from_run_card(rc).sqrt_s();
    let report = &sigma.report;
    info!("process:  {process}");
    info!("model:    {} ({})", model.label, model.digest);
    if let Some(PdfObject { lhaid, set, member }) = &pdf {
        info!("PDF set:  {set} (member {member}, lhaid {lhaid})");
    }
    match mu_r {
        Some(mu_r) => info!("scales:   √s = {sqrt_s} GeV, μR = {mu_r} GeV"),
        None => info!("scales:   √s = {sqrt_s} GeV, μR of each event"),
    }
    info!(
        "VEGAS:    {} evals over {} iters, seed {seed}; {} one-loop amplitudes",
        report.points, report.iterations, sigma.points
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
    let shown = |value, error| measurement(Observable::CrossSection, value, error);
    output::text_line(format_args!(
        "σ = {} (loop-induced)",
        shown(sigma.sigma.value, sigma.sigma.error)
    ));
    if let [_, _, ..] = &sigma.subprocesses[..] {
        for part in &sigma.subprocesses {
            output::text_line(format_args!(
                "  {} = {}",
                part.subprocess.label,
                shown(part.sigma.value, part.sigma.error)
            ));
        }
    }

    let bank = phase::start(PhaseName::Bank);
    let mut alpha_s_powers: Vec<i64> = groups
        .iter()
        .map(|g| g.amplitude().alpha_s_power())
        .collect();
    alpha_s_powers.sort_unstable();
    alpha_s_powers.dedup();
    let path = args.out.join(RECORD_FILENAME);
    let result = LoopInducedResult {
        perturbative_order: "LO loop-induced",
        process,
        model,
        observable: Observable::CrossSection.into(),
        unit: Observable::CrossSection.unit(),
        sigma: sigma.sigma.value,
        sigma_err: sigma.sigma.error,
        sigma_abs: report.sigma_abs * Observable::CrossSection.per_natural_unit(),
        chi2_per_dof: sigma.chi2_per_dof,
        subprocesses: (sigma.subprocesses.iter())
            .map(|part| SubprocessObject {
                label: part.subprocess.label.clone(),
                pdg: part.subprocess.pdg.clone(),
                sigma: part.sigma.into(),
            })
            .collect(),
        alpha_s_powers,
        amplitudes: AmplitudeObject {
            diagrams: groups.iter().map(|g| g.amplitude().n_diagrams()).sum(),
            quarks_left_out: induced.quarks_left_out().to_vec(),
            subprocesses_with_tree: induced.with_tree().to_vec(),
            points: sigma.points,
            points_without_value: sigma.without_value,
        },
        mu_r,
        dynamical_scale_choice: choice,
        mu_f: FactorizationScale::of(rc)?.object(),
        alpha_s: mu_r.map(|mu_r| source.eval(mu_r)),
        sqrt_s,
        pdf,
        seed,
        stop_reason: report.stop.into(),
        target_rel: report.target_rel,
        rel_err_quoted: (sigma.sigma.error / sigma.sigma.value).abs(),
        iterations: report.iterations,
        points: report.points,
        artifact: path.display().to_string(),
        vibegraph_version: env!("VIBEGRAPH_VERSION"),
    };
    let run_card = args.run_card.as_ref().map(std::fs::read_to_string);
    let record = Record {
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

/// Refuse a run that lacks a part of the cross section or whose points do not support one.
fn refuse_unsupported(sigma: &InducedCrossSection) -> Result<(), CliError> {
    let points = VirtualPoints {
        evaluated: sigma.points,
        without_value: sigma.without_value,
    };
    refuse_lost(points, points.lost(), "the points")?;
    let refuse = |why: &str| {
        Err(err(
            ErrorKind::Support,
            format!("{why}; nothing was written"),
        ))
    };
    if sigma.report.kept_iterations == 0 {
        return refuse("stopped before any iteration was kept: nothing was measured");
    }
    let total = sigma.sigma;
    if total.value == 0.0 {
        return refuse(
            "no point has weight: the cuts reject everything the sampler reaches, or the \
             amplitude is zero at these parameters",
        );
    }
    if !(total.value.is_finite() && total.error.is_finite()) {
        return refuse("the cross section is not a finite number");
    }
    let relative = (total.error / total.value).abs();
    if relative > MIN_EFFECTIVE_POINTS.sqrt().recip() {
        return refuse(&format!(
            "the cross section is known to {:.0}% only: a few points carry it, so its estimate \
             and its error are set by those draws; raise --neval",
            100.0 * relative
        ));
    }
    Ok(())
}

/// Refuse to sample a loop-induced record.
pub(crate) fn refuse_events(artifact: &Path) -> Result<(), CliError> {
    match record_at(artifact, RECORD_FILENAME, RECORD_NAME) {
        Some(record) => Err(err(
            ErrorKind::Artifact,
            format!(
                "{} is a loop-induced cross section, whose run saves no grids: events of \
                 [noborn=QCD] processes are not supported",
                record.display()
            ),
        )),
        None => Ok(()),
    }
}

/// Refuse to inspect a loop-induced record, which is its own report.
pub(crate) fn refuse_inspection(artifact: &Path) -> Result<(), CliError> {
    match record_at(artifact, RECORD_FILENAME, RECORD_NAME) {
        Some(record) => Err(err(
            ErrorKind::Artifact,
            format!(
                "{} is the JSON record of a loop-induced cross section, with no grids to \
                 inspect; its numbers are under \"result\" and can be read directly",
                record.display()
            ),
        )),
        None => Ok(()),
    }
}
