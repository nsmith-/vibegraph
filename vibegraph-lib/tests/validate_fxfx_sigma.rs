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
//! The integrand is the one of a run: the one-loop amplitude is evaluated at a share of the
//! points and has a fitted stand-in at the others.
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
use std::time::Instant;

use loop_provider::loop_sm;
use seeds::combine;
use serde_json::Value;
use vibegraph::artifact::{EmbeddedModel, PdfInput, RunInputs};
use vibegraph::budget::{Budget, StopSignal};
use vibegraph::coupling::alphas::AlphaSSource;
use vibegraph::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use vibegraph::nlo::events::artifact::{MatchedArtifact, MatchedSetup, Virtuals};
use vibegraph::nlo::events::integrate::integrate;
use vibegraph::nlo::fxfx::sample::Multiplicities;
use vibegraph::nlo::integrand::process::VirtualPoints;
use vibegraph::nlo::mcatnlo::run_card::{matched_processes, merged_sample};
use vibegraph::nlo::virtuals::quark_loops::quark_loops;
use vibegraph::oneloop::amplitude::provider::{OneLoopProvider, QuarkLoops};
use vibegraph::pdf::PdfSet;
use vibegraph::runcard::RunCard;
use vibegraph::ufo::loaded::LoadedModel;
use vibegraph::ufo::sm::SMRestrict;
use vibegraph::ufo::EvaluatedModel;

const SEEDS: std::ops::Range<u64> = 31..36;
const fn budget(neval: usize, niter: usize) -> Budget {
    Budget::Fixed { neval, niter }
}
const WHOLE: Budget = budget(2_000_000, 8);
const SET: &str = "NNPDF30_nlo_as_0118_nf_4";
/// Largest pull, relative error per multiplicity and seed scatter.
const MAX_PULL: f64 = 3.5;
const MAX_ERROR: [f64; 2] = [0.002, 0.012];
const MAX_CHI2_PER_DOF: f64 = 5.0;
/// Of the events of the reference before the shower. The modulus depends on how points
/// are grouped into weights, which the sampling may do differently by a per cent.
const NEGATIVE: f64 = 0.200;
const NEGATIVE_WITHIN: f64 = 0.015;
/// Of the leading-order cross section, at points that count without a virtual.
const MAX_WITHOUT_VIRTUAL: f64 = 0.005;

/// The cross section of the parts with `jets` partons in the Born, pb.
fn of_multiplicity(artifact: &MatchedArtifact, jets: u32) -> (f64, f64) {
    let own = || (artifact.parts.iter()).filter(move |p| p.born_multiplicity == jets);
    (
        own().map(|p| p.sigma_pb).sum(),
        own().map(|p| p.sigma_err_pb).fold(0.0, f64::hypot),
    )
}

fn report(what: &str, artifact: &MatchedArtifact, start: Instant) {
    print!("{what}, {:.0} s:", start.elapsed().as_secs_f64());
    for part in &artifact.parts {
        print!(
            " {:?}{} {:.1} ± {:.1} (Σ|w| {:.1})",
            part.kind, part.born_multiplicity, part.sigma_pb, part.sigma_err_pb, part.sigma_abs_pb
        );
    }
    println!("; negative {:.2}%", 100.0 * artifact.negative_fraction());
}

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
    let quarks = quark_loops(&parsed, &sets, &evaluated).unwrap();
    assert_eq!(quarks, QuarkLoops::MasslessOnly);
    let provider = OneLoopProvider::with_quark_loops(loops, quarks);
    let processes = matched_processes(&sets, &evaluated, &provider, &run_card).unwrap();
    let info = Some(&set.info.alpha_s);
    let alpha_s =
        AlphaSSource::from_run_card(&run_card, evaluated.alpha_s().unwrap(), info).unwrap();
    let mut integrand =
        Multiplicities::from_run_card(&processes, &member, alpha_s, &run_card).unwrap();
    integrand.train(30);
    // Recorded in the artifact, which is not written.
    let loaded = LoadedModel::interned_sm(SMRestrict::Default);
    let setup = MatchedSetup {
        trained: integrand.trained(),
        process: "p p > e+ e- + 0, 1 j [QCD]".to_string(),
        proc_card,
        beam_pdg: [2212, 2212],
        model: loaded.identity.clone(),
        embedded: EmbeddedModel::of(&loaded),
        virtuals: Virtuals::Analytic,
        param_card: None,
        inputs: RunInputs::with_pdf(PdfInput::None),
        merging: merged_sample(&processes, &run_card),
        run_card,
        generate,
    };

    let stop = StopSignal::default();
    let mut readings: [Vec<(f64, f64)>; 2] = Default::default();
    let (mut negative, mut without_virtual) = (0.0, 0.0);
    for seed in SEEDS {
        let start = Instant::now();
        let artifact = integrate(&integrand, setup.clone(), WHOLE, seed, &stop).unwrap();
        report(&format!("seed {seed}"), &artifact, start);
        for (jets, readings) in readings.iter_mut().enumerate() {
            readings.push(of_multiplicity(&artifact, jets as u32));
        }
        negative += artifact.negative_fraction() / SEEDS.count() as f64;
        without_virtual += artifact.without_virtual() / SEEDS.count() as f64;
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
            || ours.err > MAX_ERROR[jets] * want
            || ours.chi2_per_dof > MAX_CHI2_PER_DOF
        {
            failed.push(jets);
        }
    }
    let members = integrand.members().iter();
    let points: VirtualPoints = members.map(|m| m.virtual_points()).sum();
    println!(
        "{} of {} points without a one-loop amplitude; {:.2e} of the leading order",
        points.without_value, points.evaluated, without_virtual
    );
    assert!(without_virtual < MAX_WITHOUT_VIRTUAL);
    println!("negative {negative:.4} against {NEGATIVE}");
    assert!(failed.is_empty(), "multiplicities {failed:?}");
    assert!((negative - NEGATIVE).abs() < NEGATIVE_WITHIN);
}
