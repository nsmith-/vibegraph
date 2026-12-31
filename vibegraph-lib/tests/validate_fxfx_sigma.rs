//! Extended validation: the FxFx-merged S and H events of `p p > e+ e- + 0, 1 j` at
//! next-to-leading order against five aMC@NLO runs
//! (`validation/nlo/fxfx/bank/dy4f_fxfx01/combined.qcut20.json`), before any shower: at
//! 13 TeV in four flavours with `60 < m(ee) < 120` GeV and `ptj = 10` GeV.
//!
//! The cross section of the zero-jet process does not depend on the counterterm. That of
//! the one-jet process does, through the difference of the Sudakov factors of S and H;
//! and both depend on every scale, cut and factor of the merging. The virtual is the
//! one-loop engine's.
//!
//! What it cannot see: how the starting scales written into events are drawn, colour
//! flows, and two errors that compensate in the sum over initial states.
//!
//! Needs the fetched PDF set (`pixi run fetch-pdf-4f`):
//!
//!     cargo test -p vibegraph-lib --profile release-debug --features extended-validation \
//!                --test validate_fxfx_sigma -- --nocapture

#[path = "common/loop_provider.rs"]
mod loop_provider;
#[path = "common/seeds.rs"]
mod seeds;

use std::path::{Path, PathBuf};

use loop_provider::loop_sm;
use seeds::combine;
use serde_json::Value;
use vibegraph::artifact::{EmbeddedModel, PdfInput, RunInputs};
use vibegraph::budget::{Budget, StopSignal};
use vibegraph::coupling::alphas::AlphaSSource;
use vibegraph::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use vibegraph::nlo::events::artifact::MatchedSetup;
use vibegraph::nlo::events::integrate::integrate;
use vibegraph::nlo::fxfx::sample::Multiplicities;
use vibegraph::nlo::integrand::process::VirtualPoints;
use vibegraph::nlo::mcatnlo::run_card::{matched_processes, merged_sample};
use vibegraph::nlo::mcatnlo::scale::EventKind;
use vibegraph::oneloop::amplitude::provider::OneLoopProvider;
use vibegraph::pdf::PdfSet;
use vibegraph::runcard::RunCard;
use vibegraph::ufo::loaded::LoadedModel;
use vibegraph::ufo::sm::SMRestrict;
use vibegraph::ufo::EvaluatedModel;

const SEEDS: std::ops::Range<u64> = 31..36;
const BUDGET: Budget = Budget::Fixed {
    neval: 400_000,
    niter: 6,
};
const SET: &str = "NNPDF30_nlo_as_0118_nf_4";
/// Largest pull, relative error of a reading and seed scatter.
const MAX_PULL: f64 = 3.5;
const MAX_ERROR: f64 = 0.005;
const MAX_CHI2_PER_DOF: f64 = 5.0;
/// Of the events of the reference before the shower. The modulus depends on how points
/// are grouped into weights, which the sampling may do differently by a per cent.
const NEGATIVE: f64 = 0.200;
const NEGATIVE_WITHIN: f64 = 0.015;
/// Points whose virtual counts as zero, of all that ask for one. They carry less than a
/// thousandth of the leading-order weight.
const MAX_LOST: f64 = 0.05;

fn validation() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation")
}

fn read(name: &str) -> String {
    let path = validation().join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn each_multiplicity_is_that_of_amcatnlo() {
    let bank: Value =
        serde_json::from_str(&read("nlo/fxfx/bank/dy4f_fxfx01/combined.qcut20.json")).unwrap();
    let (run_card, generate) = RunCard::parse(&read("nlo/dy13_4f_fxfx_run_card.dat"))
        .unwrap()
        .split()
        .unwrap();
    let set = PdfSet::load(&validation().join("pdf").join(SET), SET)
        .unwrap_or_else(|e| panic!("{e}\nrun `validation/pdf/fetch.sh {SET}`"));
    let member = set.member(0).unwrap();

    let loops = loop_sm();
    let model = loops.model().clone();
    let card = read("nlo/amcatnlo/param_card.dat").parse().unwrap();
    let evaluated = EvaluatedModel::from_model_card(model.clone(), &card).unwrap();
    let proc_card = read("nlo/dy13_fxfx01_proc_card.dat");
    let parsed = parse_proc_card(&proc_card, &ParsingOptions::default()).unwrap();
    let sets = generate_from_proc_card(&parsed, &model).unwrap();
    let provider = OneLoopProvider::new(loops);
    let processes = matched_processes(&sets, &evaluated, &provider, &run_card).unwrap();
    let info = Some(&set.info.alpha_s);
    let alpha_s =
        AlphaSSource::from_run_card(&run_card, evaluated.alpha_s().unwrap(), info).unwrap();
    let integrand = Multiplicities::from_run_card(&processes, &member, alpha_s, &run_card).unwrap();
    // Recorded in the artifact, which is not written.
    let loaded = LoadedModel::interned_sm(SMRestrict::Default);
    let setup = MatchedSetup {
        process: "p p > e+ e- + 0, 1 j [QCD]".to_string(),
        proc_card,
        beam_pdg: [2212, 2212],
        model: loaded.identity.clone(),
        embedded: EmbeddedModel::of(&loaded),
        param_card: None,
        inputs: RunInputs::with_pdf(PdfInput::None),
        merging: merged_sample(&processes, &run_card),
        run_card,
        generate,
    };

    let mut readings: [Vec<(f64, f64)>; 2] = Default::default();
    let mut negative = Vec::new();
    for seed in SEEDS {
        let start = std::time::Instant::now();
        let artifact = integrate(
            &integrand,
            setup.clone(),
            BUDGET,
            seed,
            &StopSignal::default(),
        )
        .unwrap();
        for (jets, readings) in readings.iter_mut().enumerate() {
            let own = |p: &&vibegraph::nlo::events::artifact::MatchedPart| {
                p.born_multiplicity as usize == jets
            };
            let sigma = artifact.parts.iter().filter(own).map(|p| p.sigma_pb).sum();
            let error = artifact.parts.iter().filter(own).map(|p| p.sigma_err_pb);
            readings.push((sigma, error.fold(0.0, f64::hypot)));
        }
        negative.push(artifact.negative_fraction());
        print!("seed {seed}, {:.0} s:", start.elapsed().as_secs_f64());
        for part in &artifact.parts {
            let kind = if part.kind == EventKind::S { 'S' } else { 'H' };
            print!(
                " {kind}{} {:.1} ± {:.1} (Σ|w| {:.1})",
                part.born_multiplicity, part.sigma_pb, part.sigma_err_pb, part.sigma_abs_pb
            );
        }
        println!("; negative {:.2}%", 100.0 * artifact.negative_fraction());
    }
    let mut failed = Vec::new();
    for (jets, readings) in readings.iter().enumerate() {
        let ours = combine(readings);
        let theirs = &bank["scalars"][format!("integrated_{jets}")];
        let number = |key: &str| theirs[key].as_f64().unwrap();
        let (want, error) = (number("mean"), number("error").max(number("spread_error")));
        let pull = ours.pull(want, error);
        println!(
            "{jets} jets: {:.2} ± {:.2} against {want:.2} ± {error:.2}: {:+.2}%, pull {pull:+.2}, \
             χ²/dof {:.2}",
            ours.mean,
            ours.err,
            100.0 * (ours.mean / want - 1.0),
            ours.chi2_per_dof
        );
        if pull.abs() > MAX_PULL
            || ours.err > MAX_ERROR * want
            || ours.chi2_per_dof > MAX_CHI2_PER_DOF
        {
            failed.push(jets);
        }
    }
    let members = integrand.members().iter();
    let points: VirtualPoints = members.map(|m| m.virtual_points()).sum();
    println!(
        "{} of {} points without a one-loop amplitude",
        points.without_value, points.evaluated
    );
    assert!(points.lost() < MAX_LOST);
    let negative = negative.iter().sum::<f64>() / negative.len() as f64;
    println!("negative {negative:.4} against {NEGATIVE}");
    assert!(failed.is_empty(), "multiplicities {failed:?}");
    assert!((negative - NEGATIVE).abs() < NEGATIVE_WITHIN);
}
