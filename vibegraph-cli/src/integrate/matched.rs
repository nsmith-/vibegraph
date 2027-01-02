//! `vibegraph integrate --matched`: the S and H events of a `[QCD]` process card, as an
//! artifact `generate` draws from.

use std::path::Path;

use serde::Serialize;
use tracing::warn;
use vibegraph::artifact::{EmbeddedModel, MovedParam, RunInputs};
use vibegraph::coupling::alphas::AlphaSSource;
use vibegraph::diagrams::DiagramSet;
use vibegraph::generate::GenerateSettings;
use vibegraph::hadronic::Observable;
use vibegraph::nlo::events::artifact::{cost_factor, MatchedArtifact, MatchedSetup, Virtuals};
use vibegraph::nlo::events::integrate::{integrate, MatchedIntegrationError};
use vibegraph::nlo::fks::point::FksProcess;
use vibegraph::nlo::fxfx::sample::Multiplicities;
use vibegraph::nlo::integrand::process::VirtualPoints;
use vibegraph::nlo::mcatnlo::integrand::MatchedIntegrand;
use vibegraph::nlo::mcatnlo::run_card::{
    matched_processes, matched_scales, merged_sample, MatchedRunError,
};
use vibegraph::nlo::virtuals::left_out::Recorded;
use vibegraph::nlo::virtuals::VirtualProvider;
use vibegraph::oneloop::amplitude::provider::QuarkLoops;
use vibegraph::pdf::select::{load_for_run_card, LoadedPdf};
use vibegraph::pdf::{PdfMember, PdfSet};
use vibegraph::runcard::RunCard;
use vibegraph::ufo::loaded::LoadedModel;
use vibegraph::ufo::loop_model::LoopModel;
use vibegraph::ufo::EvaluatedModel;
use vibegraph::unweight::ChannelIntegrand;

use super::choice::{ModeObject, Source};
use super::nlo::{model_alpha_s, VirtualObject};
use super::{measurement, IntegrateArgs};
use crate::assets;
use crate::error::{err, pdf_error_kind, CliError, ErrorKind};
use crate::network::NetworkPolicy;
use crate::output::{self, CheckResult, ModelRef, ObservableName};
use crate::phase::{self, PhaseName};
use crate::{signals, tui};

/// Name of the artifact written inside the output directory.
pub(super) const ARTIFACT_FILENAME: &str = "matched.bin.zst";

/// The largest share of the leading-order cross section that may be at points without a
/// one-loop amplitude.
///
/// What such points leave out of the cross section is this share times the size of the
/// one-loop part there, which is below the leading order's: less than half a per cent. The
/// number of points says little about it. Of `p p > e+ e- j` the points in question are a
/// few per cent, far from where the weight is, and a grid moves its points, not their
/// weight.
const MAX_WITHOUT_VIRTUAL: f64 = 0.005;

/// Refuse a run that lacks more than [`MAX_WITHOUT_VIRTUAL`], the share `without`, and
/// warn of a smaller one.
fn check_virtuals(without: f64, points: VirtualPoints) -> Result<(), CliError> {
    let lost = format!(
        "{} of {} points, with {:.2e} of the leading-order cross section, had no one-loop \
         amplitude to two digits",
        points.without_value, points.evaluated, without
    );
    if without > MAX_WITHOUT_VIRTUAL {
        return Err(err(
            ErrorKind::Support,
            format!(
                "{lost}; more than {}% of that cross section, so the result lacks a part its \
                 error does not show; nothing was written",
                100.0 * MAX_WITHOUT_VIRTUAL
            ),
        ));
    }
    if points.without_value > 0 {
        warn!("{lost} and count with the fitted stand-in");
    }
    Ok(())
}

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

/// The Born and real processes of `sets`, one per multiplicity that `rc` merges, with the
/// one-loop amplitudes of `provider`.
pub(crate) fn processes(
    sets: &[DiagramSet],
    evaluated: &EvaluatedModel,
    provider: &dyn VirtualProvider,
    rc: &RunCard,
) -> Result<Vec<FksProcess>, CliError> {
    matched_processes(sets, evaluated, provider, rc).map_err(refused)
}

/// The integrand of `processes` with the settings of `rc`.
pub(crate) fn integrand<'a>(
    processes: &'a [FksProcess],
    set: &PdfSet,
    member: &'a PdfMember,
    rc: &RunCard,
) -> Result<Multiplicities<MatchedIntegrand<'a>>, CliError> {
    let info = member.alpha_s_info().unwrap_or(&set.info.alpha_s);
    let alpha_s =
        AlphaSSource::from_run_card(rc, model_alpha_s(processes[0].evaluated())?, Some(info))
            .map_err(|e| err(ErrorKind::Card, format!("run card scale prescription: {e}")))?;
    Multiplicities::from_run_card(processes, member, alpha_s, rc).map_err(refused)
}

fn refused(e: MatchedRunError) -> CliError {
    let kind = match e {
        MatchedRunError::Card(_)
        | MatchedRunError::Beams
        | MatchedRunError::FactorisationScales(..) => ErrorKind::Card,
        MatchedRunError::Integrand(_)
        | MatchedRunError::Events(_)
        | MatchedRunError::Process(_)
        | MatchedRunError::Merging(_)
        | MatchedRunError::Multiplicities(_)
        | MatchedRunError::Unmerged(_)
        | MatchedRunError::NotConsecutive(_) => ErrorKind::Process,
    };
    err(kind, format!("no matched cross section: {e}"))
}

/// What the run reads, resolved by the caller as for a leading-order run.
pub(super) struct Setup<'a> {
    pub(super) mode: ModeObject,
    /// Where the one-loop amplitudes come from: the closed form without `loops`.
    pub(super) source: Source,
    pub(super) process: String,
    pub(super) proc_card: String,
    pub(super) param_card: Option<String>,
    pub(super) loaded: &'a LoadedModel,
    /// The counterterms over the same model, for the loop diagrams.
    pub(super) loops: Option<LoopModel>,
    /// The quarks in the closed loops of those diagrams.
    pub(super) quarks: QuarkLoops,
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
    /// Partons in the Born process.
    born_multiplicity: u32,
    sigma: f64,
    sigma_err: f64,
    sigma_abs: f64,
    /// Of these events, and how many times more of them that takes than without.
    negative_fraction: f64,
    cost_factor: f64,
}

/// The result object of a matched run. The fields it shares with the leading-order one
/// have the same names and meanings.
#[derive(Clone, Debug, Serialize)]
struct MatchedResult {
    /// Always `NLO QCD`. A leading-order result has no such field.
    perturbative_order: &'static str,
    /// The shower the events are for.
    matched: &'static str,
    mode: ModeObject,
    process: String,
    model: ModelRef,
    observable: ObservableName,
    unit: &'static str,
    sigma: f64,
    sigma_err: f64,
    sigma_abs: f64,
    /// Of the events `generate` writes.
    negative_fraction: f64,
    /// `(1 − 2f)⁻²` at that fraction `f`: how many times more events a sample needs for
    /// the same relative error than one without negative weights.
    cost_factor: f64,
    /// Of the leading-order cross section, at points that had no one-loop amplitude.
    leading_order_without_virtual: f64,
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
        mode,
        mut source,
        process: name,
        proc_card,
        param_card,
        loaded,
        loops,
        quarks,
        sets,
        evaluated,
        moved,
        run_card,
        generate,
        seed,
    } = setup;
    let budget = args.budget()?;
    let mut compile = phase::start(PhaseName::Compile);
    let virtuals = match loops {
        None => Virtuals::Analytic,
        Some(model) => Virtuals::Loops {
            content: model.content().clone(),
            quarks,
        },
    };
    let provider = virtuals
        .provider(&loaded.model)
        .map_err(|e| err(ErrorKind::Model, format!("failed to load model: {e}")))?;
    matched_scales(&run_card).map_err(refused)?;
    let provider = Recorded::new(provider.as_ref());
    let processes = processes(sets, evaluated, &provider, &run_card)?;
    source.note_left_out(provider.quarks_left_out());
    let borns = processes.iter().map(|process| process.borns().len());
    compile.size("subprocesses", borns.sum());
    compile.end();

    let pdf_phase = phase::start(PhaseName::Pdf);
    let LoadedPdf {
        set, member, input, ..
    } = load_for_run_card(&run_card, &assets::pdf_tiers(), &assets::pdf_fetch(network))
        .map_err(|e| err(pdf_error_kind(&e), e.to_string()))?
        .expect("a proton-beam card reads a density or is refused");
    pdf_phase.end();

    let mut channels = phase::start(PhaseName::Channels);
    let mut integrand = integrand(&processes, &set, &member, &run_card)?;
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

    integrand.train(seed);
    let inputs = RunInputs {
        pdf: input,
        params: moved,
        decays: evaluated.decay_tables().to_vec(),
    };
    let setup = MatchedSetup {
        trained: integrand.trained(),
        process: name,
        proc_card,
        beam_pdg: [run_card.lpp1, run_card.lpp2].map(|lpp| 2212 * lpp.signum() as i32),
        model: loaded.identity.clone(),
        embedded: EmbeddedModel::of(loaded),
        virtuals,
        param_card,
        inputs,
        merging: merged_sample(&processes, &run_card),
        run_card,
        generate,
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
    let members = integrand.members().iter();
    let points: VirtualPoints = members.map(MatchedIntegrand::virtual_points).sum();
    check_virtuals(artifact.without_virtual(), points)?;

    let (sigma, sigma_err) = artifact.sigma_pb();
    let shown = |value, error| measurement(Observable::CrossSection, value, error);
    output::text_line(format_args!("σ = {}", shown(sigma, sigma_err)));
    for part in &artifact.parts {
        let sigma = shown(part.sigma_pb, part.sigma_err_pb);
        output::text_line(format_args!(
            "  {:<9} = {sigma} ({:.2}% negative)",
            match (artifact.setup.merging, part.born_multiplicity) {
                (Some(_), n) => format!("{:?} {n}j", part.kind),
                (None, _) => format!("{:?}", part.kind),
            },
            100.0 * part.negative_fraction()
        ));
    }
    output::text_line(format_args!(
        "negative events: {:.2}%, cost factor {:.3}",
        100.0 * artifact.negative_fraction(),
        cost_factor(artifact.negative_fraction())
    ));
    let bank = phase::start(PhaseName::Bank);
    write(&args.out, path, args.force, &artifact)?;
    bank.end();
    output::text_line(format_args!("wrote {}", path.display()));
    output::result(&MatchedResult {
        perturbative_order: "NLO QCD",
        matched: "pythia8",
        mode,
        process: artifact.setup.process.clone(),
        model,
        observable: Observable::CrossSection.into(),
        unit: Observable::CrossSection.unit(),
        sigma,
        sigma_err,
        sigma_abs: artifact.sigma_abs_pb(),
        negative_fraction: artifact.negative_fraction(),
        cost_factor: cost_factor(artifact.negative_fraction()),
        leading_order_without_virtual: artifact.without_virtual(),
        parts: artifact
            .parts
            .iter()
            .map(|part| EventsObject {
                events: format!("{:?}", part.kind),
                born_multiplicity: part.born_multiplicity,
                sigma: part.sigma_pb,
                sigma_err: part.sigma_err_pb,
                sigma_abs: part.sigma_abs_pb,
                negative_fraction: part.negative_fraction(),
                cost_factor: cost_factor(part.negative_fraction()),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The weight decides, whatever the number of points.
    #[test]
    fn a_run_is_refused_by_the_weight_it_lacks() {
        let points = |without_value| VirtualPoints {
            evaluated: 1000,
            without_value,
        };
        check_virtuals(0.0, points(0)).unwrap();
        check_virtuals(0.0004, points(200)).unwrap();
        check_virtuals(MAX_WITHOUT_VIRTUAL, points(1)).unwrap();
        let refused = check_virtuals(0.006, points(1)).unwrap_err().to_string();
        assert!(refused.contains("1 of 1000 points"), "{refused}");
        assert!(refused.contains("more than 0.5%"), "{refused}");
    }
}
