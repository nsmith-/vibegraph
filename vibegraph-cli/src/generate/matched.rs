//! `vibegraph generate` on the artifact of a matched next-to-leading-order
//! integration: S and H events of either sign, for a shower that is matched to
//! them.
//!
//! The integrand is the one of `integrate --matched`
//! ([`crate::integrate::matched::integrand`]), of a process enumerated again from the
//! artifact's card. That it is the same one is checked by the values the artifact
//! banked.

use std::sync::Arc;

use vibegraph::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use vibegraph::generate::matched::{generate, MatchedAssets};
use vibegraph::generate::{GenerateSummary, MaximaSource};
use vibegraph::lhef::write::InputsRead;
use vibegraph::nlo::events::artifact::MatchedArtifact;
use vibegraph::nlo::events::EventIntegrand;
use vibegraph::nlo::fks::point::FksProcess;
use vibegraph::pdf::select::load_recorded;
use vibegraph::ufo::bind::bind_recorded;
use vibegraph::ufo::{EvaluatedModel, UFOModel};

use super::{cli_error, sample_options, GenerateArgs, OutputEncoding};
use crate::assets;
use crate::error::{err, pdf_error_kind, CliError, ErrorKind};
use crate::network::NetworkPolicy;
use crate::output::{self, GenerateResult, ObservableName, PartResult, PartSigns, SignsResult};
use crate::phase::{self, PhaseName};

/// The processes of `artifact`, enumerated again from its card.
fn processes(
    artifact: &MatchedArtifact,
    model: &Arc<UFOModel>,
    evaluated: &EvaluatedModel,
) -> Result<Vec<FksProcess>, CliError> {
    let setup = &artifact.setup;
    let refused = |e: String| {
        err(
            ErrorKind::Process,
            format!(
                "this build cannot evaluate the matched cross section of {}: {e}",
                setup.process
            ),
        )
    };
    let parsed = parse_proc_card(&setup.proc_card, &ParsingOptions::default())
        .map_err(|e| refused(format!("cannot parse its process card: {e}")))?;
    let sets = generate_from_proc_card(&parsed, model)
        .map_err(|e| refused(format!("cannot enumerate it: {e}")))?;
    let provider = (setup.virtuals.provider(model))
        .map_err(|e| refused(format!("cannot build its one-loop amplitudes: {e}")))?;
    crate::integrate::matched::processes(&sets, evaluated, provider.as_ref(), &setup.run_card)
}

pub(super) fn run(
    args: &GenerateArgs,
    seed: u64,
    encoding: OutputEncoding,
    network: NetworkPolicy,
) -> Result<(), CliError> {
    refuse_flags(args)?;
    phase::plan(&phase::generate_phases());
    let input_phase = phase::start(PhaseName::Input);
    let unusable = |e: String| {
        err(
            ErrorKind::Artifact,
            format!("cannot read {}: {e}", args.artifact.display()),
        )
    };
    let (artifact, grid_sha256) =
        MatchedArtifact::read_hashed(&args.artifact).map_err(|e| unusable(e.to_string()))?;
    let model = artifact
        .loaded_model()
        .map_err(|e| unusable(e.to_string()))?;
    let recorded = &artifact.setup.inputs;
    let evaluated = bind_recorded(model.model.clone(), &recorded.params, &recorded.decays)
        .map_err(|e| unusable(e.to_string()))?;
    input_phase.end();

    let pdf_phase = phase::start(PhaseName::Pdf);
    let pdf = load_recorded(
        &recorded.pdf,
        &assets::pdf_tiers(),
        &assets::pdf_fetch(network),
    )
    .map_err(|e| err(pdf_error_kind(&e), e.to_string()))?;
    pdf_phase.end();
    let inputs = InputsRead {
        pdf: pdf.as_ref().map(|p| (p.input.clone(), p.tier)),
        grid_sha256,
        systematics: Vec::new(),
    };
    let processes = processes(&artifact, &model.model, &evaluated)?;
    let pdf = pdf.as_ref().ok_or_else(|| {
        unusable(
            "it records no parton densities, which every matched integration reads".to_string(),
        )
    })?;
    let rc = &artifact.setup.run_card;
    let mut integrand =
        crate::integrate::matched::integrand(&processes, &pdf.set, &pdf.member, rc)?;
    integrand
        .restore(&artifact.setup.trained)
        .map_err(|e| unusable(e.to_string()))?;
    let assets = MatchedAssets {
        evaluated: &evaluated,
        inputs: &inputs,
    };
    let result = draw(args, seed, encoding, &artifact, &integrand, &assets)?;
    output::text_line(format_args!("wrote {}", args.out.display()));
    output::result(&result);
    Ok(())
}

/// What `generate` does with a leading-order artifact alone.
fn refuse_flags(args: &GenerateArgs) -> Result<(), CliError> {
    let refused = [
        ("--reweight-card", args.reweight_card.is_some()),
        ("--systematics", args.systematics.is_some()),
    ];
    match refused.iter().find(|(_, given)| *given) {
        Some((flag, _)) => Err(err(
            ErrorKind::Usage,
            format!(
                "{flag}: {} holds matched next-to-leading-order events, whose further weights are \
                 not computed; drop {flag}",
                args.artifact.display()
            ),
        )),
        None => Ok(()),
    }
}

/// Write the events and say what they are.
fn draw<I: EventIntegrand>(
    args: &GenerateArgs,
    seed: u64,
    encoding: OutputEncoding,
    artifact: &MatchedArtifact,
    integrand: &I,
    assets: &MatchedAssets<'_>,
) -> Result<GenerateResult, CliError> {
    let mut settings = artifact.setup.generate.clone();
    if let Some(nevents) = args.nevents {
        settings.nevents = nevents as u64;
    }
    if let Some(norm) = args.event_norm {
        settings.event_norm = norm.into();
    }
    if settings.nevents == 0 {
        return Err(err(
            ErrorKind::Usage,
            "no events requested: name their number with --nevents",
        ));
    }
    let mut sample = phase::start(PhaseName::Generate);
    sample.size("channels", artifact.channels.len());
    let options = sample_options(args, seed, encoding, None);
    let summary = generate(artifact, integrand, assets, &settings, &options).map_err(cli_error)?;
    sample.size("events_written", summary.sample.written as usize);
    sample.end();
    Ok(result(args, artifact, &summary))
}

fn result(
    args: &GenerateArgs,
    artifact: &MatchedArtifact,
    summary: &GenerateSummary,
) -> GenerateResult {
    let sample = &summary.sample;
    let (sigma, sigma_err) = artifact.sigma_pb();
    GenerateResult {
        events_written: sample.written,
        events_drawn: sample.drawn,
        output: args.out.display().to_string(),
        artifact: args.artifact.display().to_string(),
        observable: ObservableName::CrossSection,
        unit: "pb",
        sample_sigma: sample.sample_sigma_pb,
        sample_sigma_err: sample.sample_sigma_err_pb,
        integration_sigma: sigma,
        integration_sigma_err: sigma_err,
        pull: (sample.sample_sigma_pb - sigma)
            / sample
                .sample_sigma_err_pb
                .hypot(sigma_err)
                .max(f64::MIN_POSITIVE),
        maxima: match summary.maxima {
            MaximaSource::Stored => "stored",
            MaximaSource::Scanned => "scanned",
        },
        overweight_share: summary.overweight_share,
        strategy: args.strategy.name(),
        duplicate_share: summary.duplicate_share(),
        duplicates: sample.duplicates,
        signs: Some(SignsResult {
            negative_events: sample.negative,
            integration_sigma_abs: artifact.sigma_abs_pb(),
            parts: (artifact.parts.iter().zip(&sample.parts))
                .map(|(part, written)| PartSigns {
                    events: format!("{:?}", part.kind),
                    born_multiplicity: part.born_multiplicity,
                    events_written: written.written,
                    negative_events: written.negative,
                    integration_sigma_abs: part.sigma_abs_pb,
                    integration_negative_fraction: part.negative_fraction(),
                })
                .collect(),
        }),
        parts: sample.parts.iter().map(PartResult::of).collect(),
    }
}

// The library's tests use the rest of it.
#[cfg(test)]
#[allow(dead_code)]
#[path = "../../../vibegraph-lib/tests/common/matched_standin.rs"]
mod matched_standin;

#[cfg(test)]
mod tests {
    use clap::Parser;
    use vibegraph::budget::{Budget, StopSignal};
    use vibegraph::nlo::events::integrate::integrate;

    use super::matched_standin::{setup, StandIn};
    use super::*;
    use crate::network::Denial;

    #[derive(Parser)]
    struct Line {
        #[command(flatten)]
        args: GenerateArgs,
    }

    fn args(line: &[&str]) -> GenerateArgs {
        Line::parse_from(std::iter::once("generate").chain(line.iter().copied())).args
    }

    fn artifact(standin: &StandIn) -> MatchedArtifact {
        integrate(
            standin,
            setup(standin),
            Budget::Fixed {
                neval: 5000,
                niter: 4,
            },
            1,
            &StopSignal::default(),
        )
        .unwrap()
    }

    /// The command's flags reach a matched generation, and its result gives the
    /// signs beside the cross sections. Blind to the integrand a process would
    /// have, which is a stand-in here.
    #[test]
    fn the_flags_and_the_result_of_a_matched_generation() {
        let standin = StandIn::merged();
        let artifact = artifact(&standin);
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("events.lhe");
        let args = args(&[
            "matched.bin.zst",
            "--nevents",
            "700",
            "--event-norm",
            "sum",
            "--out",
            out.to_str().unwrap(),
        ]);
        let model = artifact.loaded_model().unwrap();
        let evaluated = bind_recorded(model.model, &[], &[]).unwrap();
        let inputs = InputsRead {
            pdf: None,
            grid_sha256: String::new(),
            systematics: Vec::new(),
        };
        let assets = MatchedAssets {
            evaluated: &evaluated,
            inputs: &inputs,
        };
        let result = draw(
            &args,
            5,
            OutputEncoding::Plain,
            &artifact,
            &standin,
            &assets,
        )
        .unwrap();
        assert!((700..710).contains(&result.events_written));
        assert_eq!(result.integration_sigma, artifact.sigma_pb().0);
        assert_eq!(result.parts.len(), 4);
        assert_eq!(result.maxima, "stored");
        let signs = result.signs.unwrap();
        assert_eq!(signs.integration_sigma_abs, artifact.sigma_abs_pb());
        let text = std::fs::read_to_string(&out).unwrap();
        let file = vibegraph::lhef::parse::LheFile::parse(&text).unwrap();
        assert_eq!(file.init.weight_strategy.as_i32(), -3);
        let negative = file.events.iter().filter(|e| e.weight < 0.0).count();
        assert_eq!(signs.negative_events, negative as u64);
        assert!(negative > 0);
        for (number, part) in signs.parts.iter().enumerate() {
            let partons = part.born_multiplicity as usize + usize::from(part.events == "H");
            let of_part = file.events.iter().filter(|e| {
                let outgoing = e.particles.iter().filter(|p| p.status == 1);
                let coloured = |pdg: i32| pdg.abs() < 6 || pdg == 21;
                e.process_id == part.born_multiplicity as i32
                    && outgoing.filter(|p| coloured(p.pdg)).count() == partons
            });
            let weights: Vec<f64> = of_part.map(|e| e.weight).collect();
            assert_eq!(part.events_written, weights.len() as u64, "{number}");
            let negative = weights.iter().filter(|w| **w < 0.0).count();
            assert_eq!(part.negative_events, negative as u64, "{number}");
        }
    }

    /// An artifact of a run this command cannot repeat is refused in words, and what only
    /// a leading-order sample can carry by its flag.
    #[test]
    fn what_this_build_cannot_do_is_refused_in_words() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("matched.bin.zst");
        artifact(&StandIn::unmerged())
            .write_to_path(&path, false)
            .unwrap();
        let refusal = |more: &[&str]| {
            let line = [&[path.to_str().unwrap()], more].concat();
            let error = run(
                &args(&line),
                1,
                OutputEncoding::Plain,
                NetworkPolicy::Deny(Denial::Flag),
            )
            .unwrap_err();
            error.message().to_string()
        };
        let said = refusal(&[]);
        assert!(said.contains("records no parton densities"), "{said}");
        assert!(refusal(&["--systematics", "--mur=1"]).starts_with("--systematics: "));
        assert!(refusal(&["--reweight-card", "card"]).starts_with("--reweight-card: "));
    }
}
