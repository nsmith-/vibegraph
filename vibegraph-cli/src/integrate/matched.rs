//! `vibegraph integrate --matched`: the S and H events of a `[QCD]` process card, as an
//! artifact `generate` draws from.

use std::path::Path;

use serde::Serialize;
use vibegraph::artifact::{EmbeddedModel, MovedParam, RunInputs};
use vibegraph::coupling::alphas::AlphaSSource;
use vibegraph::diagrams::DiagramSet;
use vibegraph::generate::GenerateSettings;
use vibegraph::hadronic::Observable;
use vibegraph::nlo::events::artifact::{MatchedArtifact, MatchedSetup, Virtuals};
use vibegraph::nlo::events::integrate::{integrate, MatchedIntegrationError};
use vibegraph::nlo::fks::point::FksProcess;
use vibegraph::nlo::mcatnlo::integrand::MatchedIntegrand;
use vibegraph::nlo::mcatnlo::run_card::{matched_scales, MatchedRunError};
use vibegraph::nlo::virtuals::VirtualProvider;
use vibegraph::pdf::select::{load_for_run_card, LoadedPdf};
use vibegraph::pdf::{PdfMember, PdfSet};
use vibegraph::runcard::RunCard;
use vibegraph::ufo::loaded::LoadedModel;
use vibegraph::ufo::loop_model::LoopModel;
use vibegraph::ufo::EvaluatedModel;
use vibegraph::unweight::ChannelIntegrand;

use super::nlo::{model_alpha_s, refuse_lost_points, warn_of_lost_points, VirtualObject};
use super::{measurement, IntegrateArgs};
use crate::assets;
use crate::error::{err, pdf_error_kind, CliError, ErrorKind};
use crate::network::NetworkPolicy;
use crate::output::{self, CheckResult, ModelRef, ObservableName};
use crate::phase::{self, PhaseName};
use crate::{signals, tui};

/// Name of the artifact written inside the output directory.
pub(super) const ARTIFACT_FILENAME: &str = "matched.bin.zst";

/// Refuse what a matched run has no use for or cannot reproduce from its artifact.
pub(super) fn refuse_options(args: &IntegrateArgs, next_to_leading: bool) -> Result<(), CliError> {
    if !next_to_leading {
        return Err(err(
            ErrorKind::Usage,
            "--matched needs a next-to-leading-order process card, and this one is at leading \
             order; write the process with [QCD], or drop the option",
        ));
    }
    if args.no_maxima_scan {
        return Err(err(
            ErrorKind::Usage,
            "--no-maxima-scan cannot be used with --matched: generate reads the maxima of a \
             matched run from its artifact",
        ));
    }
    Ok(())
}

/// The Born and real processes of `sets`, with the one-loop amplitudes of `provider`.
pub(crate) fn process(
    sets: &[DiagramSet],
    evaluated: &EvaluatedModel,
    provider: &dyn VirtualProvider,
) -> Result<FksProcess, CliError> {
    FksProcess::new(sets, evaluated, provider)
        .map_err(|e| err(ErrorKind::Process, format!("no matched cross section: {e}")))
}

/// The integrand of `process` with the settings of `rc`.
pub(crate) fn integrand<'a>(
    process: &'a FksProcess,
    set: &PdfSet,
    member: &'a PdfMember,
    rc: &RunCard,
) -> Result<MatchedIntegrand<'a>, CliError> {
    let info = member.alpha_s_info().unwrap_or(&set.info.alpha_s);
    let alpha_s = AlphaSSource::from_run_card(rc, model_alpha_s(process.evaluated())?, Some(info))
        .map_err(|e| err(ErrorKind::Card, format!("run card scale prescription: {e}")))?;
    MatchedIntegrand::from_run_card(process, member, alpha_s, rc).map_err(refused)
}

fn refused(e: MatchedRunError) -> CliError {
    let kind = match e {
        MatchedRunError::Card(_)
        | MatchedRunError::Beams
        | MatchedRunError::FactorisationScales(..) => ErrorKind::Card,
        MatchedRunError::Integrand(_) | MatchedRunError::Events(_) => ErrorKind::Process,
    };
    err(kind, e.to_string())
}

/// What the run reads, resolved by the caller as for a leading-order run.
pub(super) struct Setup<'a> {
    pub(super) process: String,
    pub(super) proc_card: String,
    pub(super) param_card: Option<String>,
    pub(super) loaded: &'a LoadedModel,
    /// The counterterms over the same model, for `--virtual loops`.
    pub(super) loops: Option<LoopModel>,
    pub(super) sets: &'a [DiagramSet],
    pub(super) evaluated: &'a EvaluatedModel,
    pub(super) moved: Vec<MovedParam>,
    pub(super) run_card: RunCard,
    pub(super) generate: GenerateSettings,
    pub(super) seed: u64,
}

/// The events of one kind.
#[derive(Clone, Debug, Serialize)]
struct EventsObject {
    /// `S` or `H`.
    events: String,
    sigma: f64,
    sigma_err: f64,
    sigma_abs: f64,
}

/// The result object of a matched run. The fields it shares with the leading-order one
/// have the same names and meanings.
#[derive(Clone, Debug, Serialize)]
struct MatchedResult {
    /// Always `NLO QCD`. A leading-order result has no such field.
    perturbative_order: &'static str,
    /// The shower the events are for.
    matched: &'static str,
    process: String,
    model: ModelRef,
    observable: ObservableName,
    unit: &'static str,
    sigma: f64,
    sigma_err: f64,
    sigma_abs: f64,
    /// Of the events `generate` writes.
    negative_fraction: f64,
    parts: Vec<EventsObject>,
    #[serde(rename = "virtual")]
    virtuals: VirtualObject,
    seed: u64,
    iterations: usize,
    artifact: String,
    vibegraph_version: &'static str,
}

/// Integrate the card, print and save what it comes to.
pub(super) fn run(
    args: &IntegrateArgs,
    setup: Setup<'_>,
    path: &Path,
    network: NetworkPolicy,
) -> Result<(), CliError> {
    let Setup {
        process: name,
        proc_card,
        param_card,
        loaded,
        loops,
        sets,
        evaluated,
        moved,
        run_card,
        generate,
        seed,
    } = setup;
    let budget = args.budget()?;
    let mut compile = phase::start(PhaseName::Compile);
    let (source, virtuals) = match loops {
        None => ("analytic", Virtuals::Analytic),
        Some(model) => ("loops", Virtuals::Loops(model.content().clone())),
    };
    let provider = virtuals
        .provider(&loaded.model)
        .map_err(|e| err(ErrorKind::Model, format!("failed to load model: {e}")))?;
    let process = process(sets, evaluated, provider.as_ref())?;
    matched_scales(&run_card).map_err(refused)?;
    compile.size("subprocesses", process.borns().len());
    compile.end();

    let pdf_phase = phase::start(PhaseName::Pdf);
    let LoadedPdf {
        set, member, input, ..
    } = load_for_run_card(&run_card, &assets::pdf_tiers(), &assets::pdf_fetch(network))
        .map_err(|e| err(pdf_error_kind(&e), e.to_string()))?
        .expect("a proton-beam card reads a density or is refused");
    pdf_phase.end();

    let mut channels = phase::start(PhaseName::Channels);
    let integrand = integrand(&process, &set, &member, &run_card)?;
    let count = integrand.channel_count();
    tui::state::note_channels(count);
    channels.size("channels", count);
    channels.end();
    let model = ModelRef {
        label: loaded.identity.label(),
        digest: loaded.identity.digest.clone(),
    };
    if args.check {
        output::text_line(format_args!("check ok: {name}"));
        output::result(&CheckResult {
            check: "ok",
            process: name,
            model,
            seed,
        });
        return Ok(());
    }

    let inputs = RunInputs {
        pdf: input,
        params: moved,
        decays: evaluated.decay_tables().to_vec(),
    };
    let setup = MatchedSetup {
        process: name,
        proc_card,
        beam_pdg: [run_card.lpp1, run_card.lpp2].map(|lpp| 2212 * lpp.signum() as i32),
        model: loaded.identity.clone(),
        embedded: EmbeddedModel::of(loaded),
        virtuals,
        param_card,
        inputs,
        run_card,
        generate,
        merging: None,
    };
    signals::sampling_started();
    let mut vegas = phase::start(PhaseName::Vegas);
    let artifact =
        integrate(&integrand, setup, budget, seed, &tui::stop_signal()).map_err(|e| match e {
            MatchedIntegrationError::Layout(_) => err(ErrorKind::Process, e.to_string()),
            _ => err(ErrorKind::Support, format!("{e}; nothing was written")),
        })?;
    vegas.size("iterations", artifact.niter);
    vegas.end();
    let points = integrand.virtual_points();
    refuse_lost_points(points)?;
    warn_of_lost_points(points);

    let (sigma, sigma_err) = artifact.sigma_pb();
    let shown = |value, error| measurement(Observable::CrossSection, value, error);
    output::text_line(format_args!("σ = {}", shown(sigma, sigma_err)));
    for part in &artifact.parts {
        let sigma = shown(part.sigma_pb, part.sigma_err_pb);
        output::text_line(format_args!(
            "  {:<9} = {sigma}",
            format!("{:?}", part.kind)
        ));
    }
    output::text_line(format_args!(
        "negative events: {:.2}%",
        100.0 * artifact.negative_fraction()
    ));
    let bank = phase::start(PhaseName::Bank);
    write(&args.out, path, args.force, &artifact)?;
    bank.end();
    output::text_line(format_args!("wrote {}", path.display()));
    output::result(&MatchedResult {
        perturbative_order: "NLO QCD",
        matched: "pythia8",
        process: artifact.setup.process.clone(),
        model,
        observable: Observable::CrossSection.into(),
        unit: Observable::CrossSection.unit(),
        sigma,
        sigma_err,
        sigma_abs: artifact.sigma_abs_pb(),
        negative_fraction: artifact.negative_fraction(),
        parts: artifact
            .parts
            .iter()
            .map(|part| EventsObject {
                events: format!("{:?}", part.kind),
                sigma: part.sigma_pb,
                sigma_err: part.sigma_err_pb,
                sigma_abs: part.sigma_abs_pb,
            })
            .collect(),
        virtuals: VirtualObject::new(source, points),
        seed,
        iterations: artifact.niter,
        artifact: path.display().to_string(),
        vibegraph_version: env!("VIBEGRAPH_VERSION"),
    });
    Ok(())
}

fn write(out: &Path, path: &Path, force: bool, artifact: &MatchedArtifact) -> Result<(), CliError> {
    std::fs::create_dir_all(out).map_err(|e| {
        err(
            ErrorKind::Io,
            format!("cannot create {}: {e}", out.display()),
        )
    })?;
    artifact.write_to_path(path, force).map_err(|e| {
        err(
            ErrorKind::Io,
            format!("cannot write {}: {e}", path.display()),
        )
    })
}
