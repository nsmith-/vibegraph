//! Extended validation: `integrate --matched pythia8` on `p p > e+ e-` against ten matched
//! aMC@NLO runs (`validation/nlo/fxfx/bank/dy4f_0j/combined.qed_off.json`), in four
//! flavours at 13 TeV with `60 < m(ee) < 120` GeV and `μR = μF = M_Z`.
//!
//! The total is what a fixed-order run gives too. The cross section of S and of H events
//! separately is not: they depend on the counterterm, on the modulations and on the hard
//! scale of the shower, and so does the integral of the modulus.
//!
//! What it cannot see: how the starting scales written into events are drawn, colour
//! flows, and a change of the counterterm that keeps its integral.
//!
//! Needs the fetched PDF set (`pixi run fetch-pdf-4f`):
//!
//!     cargo test -p vibegraph --features extended-validation \
//!                --test validate_matched_amcatnlo -- --nocapture

mod common;

use std::path::Path;

use common::{stderr_of, vibegraph_ambient, PdfDataPath};
use serde_json::Value;

#[path = "../../vibegraph-lib/tests/common/seeds.rs"]
mod seeds;

use seeds::combine;

const SEEDS: std::ops::Range<u64> = 21..26;
const MAX_PULL: f64 = 3.5;
/// Σ|w| of the reference with its spread, pb: the mean of the ten runs.
const MODULUS: (f64, f64) = (2138.7, 1.1);
/// The modulus depends on how the points are grouped into weights, which aMC@NLO's
/// sampling may do differently at the level of a per cent.
const MODULUS_WITHIN: f64 = 0.02;

/// The negative fractions of S and of H are printed, for comparison with the reference's
/// event files, which give them by class.
#[test]
fn s_and_h_are_those_of_amcatnlo() {
    let modulus = compare("1, 1, 1");
    assert!((modulus / MODULUS.0 - 1.0).abs() < MODULUS_WITHIN);
}

/// Folding moves the modulus and neither cross section.
#[test]
fn s_and_h_stay_those_of_amcatnlo_when_s_events_are_folded() {
    for folding in ["2, 2, 1", "4, 4, 1"] {
        let modulus = compare(folding);
        assert!(modulus < MODULUS.0 * (1.0 - MODULUS_WITHIN), "{folding}");
    }
}

/// The mean modulus with a run card's `folding`, after σ of S, of H and of both were
/// compared with the bank.
fn compare(folding: &str) -> f64 {
    let validation = Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation");
    let bank = validation.join("nlo/fxfx/bank/dy4f_0j/combined.qed_off.json");
    let bank: Value = serde_json::from_str(&std::fs::read_to_string(bank).unwrap()).unwrap();
    let mut readings: [Vec<(f64, f64)>; 3] = Default::default();
    let mut moduli = Vec::new();
    let mut fractions: [Vec<f64>; 2] = Default::default();
    let card = std::fs::read_to_string(validation.join("nlo/dy13_4f_matched_run_card.dat"));
    let cards = tempfile::tempdir().unwrap();
    let run_card = cards.path().join("run_card.dat");
    std::fs::write(
        &run_card,
        format!("{}\n{folding} = folding\n", card.unwrap()),
    )
    .unwrap();
    for seed in SEEDS {
        let work = tempfile::tempdir().unwrap();
        let output = vibegraph_ambient()
            .env("VIBEGRAPH_HOME", work.path())
            .pdf_data_path(validation.join("pdf"))
            .args(["--no-network", "--output-ldjson", "integrate"])
            .arg(validation.join("nlo/dy13_nlo_proc_card.dat"))
            .arg("--run-card")
            .arg(&run_card)
            .arg("--param-card")
            .arg(validation.join("nlo/amcatnlo/param_card.dat"))
            .arg("--out")
            .arg(work.path().join("out"))
            .args(["--matched", "pythia8", "--fixed-budget"])
            .args(["--neval", "400000", "--niter", "6"])
            .args(["--seed", &seed.to_string()])
            .output()
            .expect("spawn vibegraph");
        assert!(output.status.success(), "{}", stderr_of(&output));
        let result = String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .find(|object| object["kind"] == "result")
            .expect("a result object");
        let number = |v: &Value| v.as_f64().unwrap_or_else(|| panic!("{v} in {result:#}"));
        let reading = |v: &Value| (number(&v["sigma"]), number(&v["sigma_err"]));
        let part = |name: &str| {
            let mut parts = result["parts"].as_array().unwrap().iter();
            parts.find(|p| p["events"] == name).unwrap()
        };
        readings[0].push(reading(&result));
        readings[1].push(reading(part("S")));
        readings[2].push(reading(part("H")));
        moduli.push(number(&result["sigma_abs"]));
        for (fractions, name) in fractions.iter_mut().zip(["S", "H"]) {
            fractions.push(number(&part(name)["negative_fraction"]));
        }
    }
    let mut failed = Vec::new();
    for (name, readings) in ["integrated", "S", "H"].into_iter().zip(&readings) {
        let ours = combine(readings);
        let theirs = &bank["scalars"][name];
        let want = theirs["mean"].as_f64().unwrap();
        let error = theirs["error"].as_f64().unwrap();
        let error = error.max(theirs["spread_error"].as_f64().unwrap());
        let pull = (ours.mean - want) / ours.err.hypot(error);
        println!(
            "{name:10} {:.2} ± {:.2} against {want:.2} ± {error:.2}: {:+.3}%, pull {pull:+.2}, \
             χ²/dof {:.2}",
            ours.mean,
            ours.err,
            100.0 * (ours.mean / want - 1.0),
            ours.chi2_per_dof
        );
        if pull.abs() > MAX_PULL || ours.err > 0.004 * want || ours.chi2_per_dof > 5.0 {
            failed.push(name);
        }
    }
    let modulus = moduli.iter().sum::<f64>() / moduli.len() as f64;
    let total = combine(&readings[0]).mean;
    println!(
        "Σ|w| {modulus:.1} against {:.1} ± {:.1}; negative {:.2}% against 7.80% without folding",
        MODULUS.0,
        MODULUS.1,
        50.0 * (1.0 - total / modulus)
    );
    let [s, h] = fractions.map(|f| 100.0 * f.iter().sum::<f64>() / f.len() as f64);
    println!("folding {folding}: S {s:.2}% negative, H {h:.2}%");
    assert!(failed.is_empty(), "{failed:?}");
    modulus
}
