//! Extended validation: `p p > e+ e−` at next-to-leading order over FKS sectors against
//! aMC@NLO's fixed-order cross sections (`validation/nlo/amcatnlo_sigma_reference.json`).
//!
//! Five seeds of each row, read as their unweighted mean with `max(quoted, spread)` on
//! both sides. Both programs use the same subtraction in the same variables, so an error
//! of the method itself would be common to them; the library's tests compare the same
//! integrand with a dipole subtraction, at toy densities.
//!
//! What it cannot see: every row is inclusive in the leptons but for the pair's mass and
//! has `μR = μF = Q`, and a run is one number for all initial states.
//!
//! Needs the fetched PDF set:
//!
//!     cargo test -p vibegraph-lib --features extended-validation \
//!                --test validate_nlo_fks -- --nocapture

#[path = "common/seeds.rs"]
mod seeds;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use seeds::{combine, SeedMean};
use serde_json::Value;
use vibegraph::budget::{Budget, StopSignal};
use vibegraph::coupling::alphas::AlphaSSource;
use vibegraph::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use vibegraph::nlo::fks::integrand::{Beams, ConstantScales, FksIntegrand, Scales, Settings};
use vibegraph::nlo::fks::point::FksProcess;
use vibegraph::nlo::virtuals::QuarkLineProvider;
use vibegraph::pdf::PdfSet;
use vibegraph::proton::ProtonBeams;
use vibegraph::runcard::RunCard;
use vibegraph::ufo::sm::{sm_model, SMRestrict};
use vibegraph::ufo::EvaluatedModel;

const BUDGET: Budget = Budget::Fixed {
    neval: 400_000,
    niter: 6,
};
const SEEDS: std::ops::Range<u64> = 1..6;
/// Largest pull, relative difference and relative error of a reading, and seed scatter.
const MAX_PULL: f64 = 3.0;
const MAX_REL: f64 = 0.003;
const MAX_ERROR: f64 = 0.0015;
const MAX_CHI2_PER_DOF: f64 = 5.0;

const SET: &str = "NNPDF23_lo_as_0130_qed";

fn validation() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation")
}

fn read(name: &str) -> String {
    let path = validation().join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The failures of one reading, empty when it agrees.
fn judge(what: &str, ours: &SeedMean, reference: &SeedMean) -> Vec<String> {
    let pull = ours.pull(reference.mean, reference.err);
    let rel = ours.mean / reference.mean - 1.0;
    println!(
        "{what}: {:.6} ± {:.1e} (quoted {:.1e}, spread {:.1e}, χ²/dof {:.2}) against {:.6} ± \
         {:.1e}: pull {pull:+.2}, rel {rel:+.1e}",
        ours.mean,
        ours.err,
        ours.quoted,
        ours.spread,
        ours.chi2_per_dof,
        reference.mean,
        reference.err
    );
    [
        (pull.abs() < MAX_PULL, format!("pull {pull:+.2}")),
        (rel.abs() < MAX_REL, format!("off by {rel:+.1e}")),
        (
            ours.err < MAX_ERROR * ours.mean,
            format!("an error of {:.1e} decides nothing", ours.err),
        ),
        (
            ours.chi2_per_dof < MAX_CHI2_PER_DOF,
            format!("seed χ²/dof {:.2}", ours.chi2_per_dof),
        ),
    ]
    .into_iter()
    .filter(|(ok, _)| !ok)
    .map(|(_, why)| format!("{what}: {why}"))
    .collect()
}

fn gate(name: &str) {
    let reference: Value =
        serde_json::from_str(&read("nlo/amcatnlo_sigma_reference.json")).unwrap();
    let rows = reference["rows"].as_array().unwrap();
    let row = rows.iter().find(|r| r["name"] == name).unwrap();
    let run_card = row["vibegraph_run_card"].as_str().unwrap();
    let card = RunCard::parse(&read(run_card.strip_prefix("validation/").unwrap())).unwrap();

    let directory = validation().join("pdf").join(SET);
    let set = PdfSet::load(&directory, SET)
        .unwrap_or_else(|e| panic!("{e}\nrun `validation/pdf/fetch.sh`"));
    let pdf = set.member(0).unwrap();
    let model = sm_model(SMRestrict::Default);
    let proc_card =
        parse_proc_card(&read("nlo/dy13_proc_card.dat"), &ParsingOptions::default()).unwrap();
    let sets = generate_from_proc_card(&proc_card, &model).unwrap();
    let evaluated = EvaluatedModel::from_model(model);
    let process = FksProcess::new(&sets, &evaluated, &QuarkLineProvider).unwrap();
    let source =
        AlphaSSource::from_run_card(&card, evaluated.alpha_s().unwrap(), Some(&set.info.alpha_s))
            .unwrap();
    assert_eq!(card.dsqrt_q2fact1, card.dsqrt_q2fact2);
    let scales = Scales {
        mu_r: card.scale,
        mu_f: card.dsqrt_q2fact1,
    };
    let integrand = FksIntegrand::new(
        &process,
        Beams::Protons {
            beams: ProtonBeams::from_run_card(&card),
            densities: &pdf,
        },
        Arc::new(ConstantScales::new(scales)),
        Arc::new(move |mu_r| source.eval(mu_r)),
        Settings::default(),
        &card,
    )
    .unwrap();

    let runs: Vec<_> = SEEDS
        .map(|seed| {
            let start = std::time::Instant::now();
            let run = integrand.integrate(BUDGET, seed, &StopSignal::default());
            println!(
                "{name}, seed {seed}: LO {:?}, NLO {:?}, {} points, {:.1} s",
                run.lo,
                run.nlo,
                run.report.points,
                start.elapsed().as_secs_f64()
            );
            run
        })
        .collect();
    let mut failures = Vec::new();
    for (order, seeds) in [
        ("LO", runs.iter().map(|r| r.lo).collect::<Vec<_>>()),
        ("NLO", runs.iter().map(|r| r.nlo).collect()),
    ] {
        let ours: Vec<_> = seeds.iter().map(|e| (e.value, e.error)).collect();
        let theirs: Vec<_> = row["seeds"][order]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| ["sigma_pb", "error_pb"].map(|key| s[key].as_f64().unwrap()))
            .map(|[sigma, error]| (sigma, error))
            .collect();
        failures.extend(judge(
            &format!("{name} {order}"),
            &combine(&ours),
            &combine(&theirs),
        ));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The `Z` window, where the correction is 13%.
///
/// Catches what the points against aMC@NLO's cannot: a region or a flavour that is not
/// sampled, and a wrong measure of the Born.
#[test]
fn neutral_current_in_the_z_window() {
    gate("dy13_m60_120_mu_mz");
}

/// Above the `Z`, where the correction is 26% and has contributions of one sign from both
/// initial states.
#[test]
fn neutral_current_above_the_z() {
    gate("dy13_m200_400_mu_mz");
}
