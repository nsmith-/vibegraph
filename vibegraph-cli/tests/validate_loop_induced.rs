//! Extended validation: `integrate` on `p p > h j [noborn=QCD]` above a transverse momentum of
//! the Higgs, against the leading-order columns of table 1 of arXiv:2005.07762 and against
//! MadGraph's runs of the same setup (`validation/nlo/loop_induced_sigma_reference.json`).
//!
//! The shipped binary runs the committed cards in disjoint slices of `pT(H)`, five seeds
//! each; a threshold's cross section is the sum of the slices above it, seed by seed, then
//! the unweighted mean over the seeds with `max(quoted, spread)` (`common/seeds.rs`). Each
//! slice has its own seeds, so that the slices are independent while the thresholds, which
//! share them, are not.
//!
//! # What this cannot see
//!
//! * At this order the jet has the transverse momentum of the Higgs: a cut on the one is a
//!   cut on the other. The lower edge of a slice is a cut on the Higgs, the upper one a cut
//!   on the jet, and nothing here could tell if they were exchanged.
//! * The published numbers have two or three digits and state no integration error. A
//!   quadrature of the top loop (`validate_loop_induced_quadrature`) is beyond their rounding
//!   at half the thresholds, by up to 0.6%. An error below the sum of the two shows only
//!   against MadGraph.
//! * The table and MadGraph are sums over helicities and colours with real masses: neither
//!   sees a phase, nor what the width of the top would change.
//! * The heavy-top row is this library's loop with a heavy quark, and not its effective
//!   vertex, which `validate_loop_induced_quadrature` has from closed forms.

mod common;

use std::path::{Path, PathBuf};

use common::{stderr_of, vibegraph_ambient, PdfDataPath};
use serde_json::Value;

#[path = "../../vibegraph-lib/tests/common/seeds.rs"]
mod seeds;

#[path = "../../vibegraph-lib/tests/common/report.rs"]
mod report;

use report::{IntegralsRow, SeedResult, Stopwatch};
use seeds::{combine, SeedMean};

/// The thresholds in GeV with the published leading order in fb, as printed: the top loop,
/// and the effective vertex.
const TABLE: [(u32, &str, &str); 18] = [
    (400, "11.9", "32"),
    (450, "6.5", "21"),
    (500, "3.7", "14.2"),
    (550, "2.1", "9.8"),
    (600, "1.28", "6.8"),
    (650, "0.79", "4.9"),
    (700, "0.49", "3.5"),
    (750, "0.32", "2.6"),
    (800, "0.20", "1.90"),
    (850, "0.135", "1.42"),
    (900, "0.090", "1.07"),
    (950, "0.061", "0.81"),
    (1000, "0.041", "0.62"),
    (1050, "0.029", "0.47"),
    (1100, "0.0199", "0.37"),
    (1150, "0.0139", "0.28"),
    (1200, "0.0098", "0.22"),
    (1250, "0.0070", "0.173"),
];

const NITER: usize = 6;
const SEEDS: std::ops::Range<u64> = 21..26;
/// Between the seeds of neighbouring slices.
const SEED_STRIDE: u64 = 100;

/// What the published numbers may be off beyond their rounding, relative to them. Measured:
/// up to 0.6% by quadrature, and 0.9% for MadGraph's cross sections.
const TABLE_ERROR: f64 = 0.01;
/// Largest pull of a threshold or a slice.
const MAX_PULL: f64 = 3.5;
const MAX_CHI2_PER_DOF: f64 = 5.0;
/// Largest share of points at which an amplitude had no value of two digits.
const MAX_WITHOUT_VALUE: f64 = 1e-4;

const GROUPS: [&str; 3] = ["gg", "gq", "qq"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// A row of the reference and what is run for it.
struct Row {
    name: &'static str,
    /// Whether MadGraph's file has the row by that name.
    banked: bool,
    /// The mass of the quark in the loop, if not the parameter card's.
    top_mass: Option<f64>,
    neval: usize,
    /// Largest relative error of a threshold.
    max_error: f64,
    /// The column of the table.
    published: fn(&(u32, &'static str, &'static str)) -> &'static str,
}

/// One run of one slice, in fb, each with its error.
struct Run {
    sigma: (f64, f64),
    /// In the order of [`GROUPS`].
    by_group: [(f64, f64); 3],
}

fn replaced(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from:?}");
    text.replace(from, to)
}

impl Row {
    fn param_card(&self, dir: &Path) -> PathBuf {
        let committed = root().join("validation/nlo/loop_induced/hj_top_param_card.dat");
        let Some(mass) = self.top_mass else {
            return committed;
        };
        // The mass, and the Yukawa coupling that goes with it.
        let mut changed = 0;
        let card: Vec<String> = (std::fs::read_to_string(committed).unwrap().lines())
            .map(|line| {
                let mut fields = line.split_whitespace();
                let of_the_top = fields.next() == Some("6")
                    && fields.next().and_then(|v| v.parse::<f64>().ok()) == Some(173.2);
                if of_the_top {
                    changed += 1;
                    return format!("  6 {mass:e}");
                }
                line.to_string()
            })
            .collect();
        assert_eq!(changed, 2, "the mass and the Yukawa coupling of the top");
        let path = dir.join("param_card.dat");
        std::fs::write(&path, card.join("\n") + "\n").unwrap();
        path
    }

    fn slice(&self, slice: usize, seed: u64) -> Run {
        let home = tempfile::tempdir().unwrap();
        let out = tempfile::tempdir().unwrap();
        let low = TABLE[slice].0;
        let mut cut = format!("{{25:{low}}} = pt_min_pdg");
        if let Some((high, ..)) = TABLE.get(slice + 1) {
            cut += &format!("\n  {high} = ptjmax");
        }
        let committed =
            std::fs::read_to_string(root().join("validation/nlo/hj_run_card.dat")).unwrap();
        let run_card = out.path().join("run_card.dat");
        std::fs::write(
            &run_card,
            replaced(&committed, "{25:400} = pt_min_pdg", &cut),
        )
        .unwrap();
        let output = vibegraph_ambient()
            .env("VIBEGRAPH_HOME", home.path())
            .pdf_data_path(root().join("validation/pdf"))
            .args(["--no-network", "integrate"])
            .arg(root().join("validation/nlo/hj_top_proc_card.dat"))
            .arg("--run-card")
            .arg(&run_card)
            .arg("--param-card")
            .arg(self.param_card(out.path()))
            .arg("--out")
            .arg(out.path())
            .arg("--fixed-budget")
            .args(["--neval", &self.neval.to_string()])
            .args(["--niter", &NITER.to_string()])
            .args(["--seed", &seed.to_string()])
            .output()
            .expect("spawn vibegraph");
        assert!(output.status.success(), "{}", stderr_of(&output));
        let record = std::fs::read_to_string(out.path().join("loop_induced.json")).unwrap();
        let record: Value = serde_json::from_str(&record).unwrap();
        let result = &record["result"];
        let number = |v: &Value| v.as_f64().unwrap_or_else(|| panic!("{v} in {record:#}"));
        assert_eq!(result["unit"], "pb");
        assert_eq!(
            result["amplitudes"]["quarks_left_out"],
            serde_json::json!([])
        );
        let without = number(&result["amplitudes"]["points_without_value"]);
        let points = number(&result["amplitudes"]["points"]);
        assert!(
            without <= MAX_WITHOUT_VALUE * points,
            "{without} of {points} points have no amplitude"
        );
        let mut by_group: [(f64, f64); 3] = Default::default();
        for part in result["subprocesses"].as_array().unwrap() {
            let gluons = (part["pdg"].as_array().unwrap()[..2].iter())
                .filter(|code| code.as_i64() == Some(21))
                .count();
            // One sample gives every subprocess of a group: their errors add linearly at worst.
            let group = &mut by_group[2 - gluons];
            group.0 += 1e3 * number(&part["sigma"]);
            group.1 += 1e3 * number(&part["sigma_err"]);
        }
        let sigma = (
            1e3 * number(&result["sigma"]),
            1e3 * number(&result["sigma_err"]),
        );
        println!(
            "{} above {low}, seed {seed}: {:.5} ± {:.5} fb, {without} of {points} points without a value",
            self.name, sigma.0, sigma.1
        );
        Run { sigma, by_group }
    }
}

/// MadGraph's cross section in fb and its error, of a threshold, a slice or a group of one.
fn banked(entry: &Value) -> (f64, f64) {
    let number = |key: &str| entry[key].as_f64().unwrap_or_else(|| panic!("{key}"));
    (
        1e3 * number("sigma_pb"),
        1e3 * number("error_pb").max(number("seed_spread_error_pb")),
    )
}

/// Half a unit of the last digit printed.
fn rounding(printed: &str) -> f64 {
    let digits = printed
        .split_once('.')
        .map_or(0, |(_, digits)| digits.len());
    0.5 * 10f64.powi(-(digits as i32))
}

fn summed(parts: impl Iterator<Item = (f64, f64)>) -> (f64, f64) {
    let (value, square) = parts.fold((0.0, 0.0), |(v, s), (x, e)| (v + x, s + e * e));
    (value, square.sqrt())
}

fn gate(row: &Row) {
    let clock = Stopwatch::start();
    // `runs[slice][seed]`
    let runs: Vec<Vec<Run>> = (0..TABLE.len())
        .map(|slice| {
            SEEDS
                .map(|seed| row.slice(slice, seed + SEED_STRIDE * slice as u64))
                .collect()
        })
        .collect();
    let seconds = clock.seconds();
    let above = |first: usize, part: &dyn Fn(&Run) -> (f64, f64)| -> Vec<(f64, f64)> {
        (0..runs[0].len())
            .map(|seed| summed(runs[first..].iter().map(|slice| part(&slice[seed]))))
            .collect()
    };
    let mut failures = Vec::new();

    println!("{} against table 1 of arXiv:2005.07762, in fb", row.name);
    println!("  pT >    sigma    error chi2/dof  table");
    for (first, line) in TABLE.iter().enumerate() {
        let ours = combine(&above(first, &|run| run.sigma));
        let printed = (row.published)(line);
        let published: f64 = printed.parse().unwrap();
        let beyond = (ours.mean - published).abs() - rounding(printed);
        let verdict = if beyond <= 0.0 {
            "rounds to it".to_string()
        } else {
            let (errors, share) = (beyond / ours.err, 100.0 * beyond / published);
            format!("{errors:.1} errors, {share:.2}%, beyond the rounding")
        };
        println!(
            "{:>6} {:>8.5} {:>8.5} {:>8.2} {printed:>6}  {verdict}",
            line.0, ours.mean, ours.err, ours.chi2_per_dof
        );
        let good = ours.err <= row.max_error * ours.mean && ours.chi2_per_dof <= MAX_CHI2_PER_DOF;
        if !good || beyond > 3.0 * ours.err + TABLE_ERROR * published {
            failures.push(format!(
                "above {}: {ours:?} against {printed}, {verdict}",
                line.0
            ));
        }
    }

    if !row.banked {
        assert!(failures.is_empty(), "{}", failures.join("\n"));
        return;
    }
    let bank: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("validation/nlo/loop_induced_sigma_reference.json"))
            .unwrap(),
    )
    .unwrap();
    let Some(bank) = (bank["rows"].as_array().unwrap().iter()).find(|r| r["name"] == row.name)
    else {
        panic!(
            "no row {} of MadGraph to compare with; {failures:?}",
            row.name
        );
    };
    let mut check = |what: String, ours: &SeedMean, reference: (f64, f64)| {
        let pull = ours.pull(reference.0, reference.1);
        println!(
            "{what}: {:.5} ± {:.1e} against {:.5} ± {:.1e}: pull {pull:+.2}, rel {:+.2e}, \
             χ²/dof {:.2}",
            ours.mean,
            ours.err,
            reference.0,
            reference.1,
            ours.mean / reference.0 - 1.0,
            ours.chi2_per_dof
        );
        let passes = pull.abs() <= MAX_PULL && ours.chi2_per_dof <= MAX_CHI2_PER_DOF;
        if !passes {
            failures.push(format!("{what}: pull {pull:+.2}, {ours:?}"));
        }
        (pull, passes)
    };

    println!("{} against MadGraph, in fb", row.name);
    let mut pulls = 0.0;
    for (slice, seeds) in runs.iter().enumerate() {
        let ours = combine(&seeds.iter().map(|run| run.sigma).collect::<Vec<_>>());
        let entry = &bank["slices"][slice];
        assert_eq!(entry["pt_min_gev"], TABLE[slice].0);
        pulls += check(
            format!("slice from {}", TABLE[slice].0),
            &ours,
            banked(entry),
        )
        .0;
    }
    println!(
        "unweighted mean of the {} independent pulls: {:+.2} ± {:.2}",
        runs.len(),
        pulls / runs.len() as f64,
        (runs.len() as f64).sqrt().recip()
    );
    for (group, &label) in GROUPS.iter().enumerate() {
        let ours = combine(&above(0, &|run| run.by_group[group]));
        let entry = (bank["above_pt_higgs"][0]["by_group"].as_object().unwrap())
            .iter()
            .find(|(name, _)| name.split('_').next() == Some(label))
            .unwrap_or_else(|| panic!("no group {label}"));
        check(
            format!("{label} above {}", TABLE[0].0),
            &ours,
            banked(entry.1),
        );
    }
    for (first, line) in TABLE.iter().enumerate() {
        let per_seed = above(first, &|run| run.sigma);
        let ours = combine(&per_seed);
        let entry = &bank["above_pt_higgs"][first];
        assert_eq!(entry["pt_min_gev"], line.0);
        let reference = banked(entry);
        let (pull, passes) = check(format!("above {}", line.0), &ours, reference);
        let mut cell = IntegralsRow::new(
            &format!("loop_induced_{}", row.name),
            "p p > h j [noborn=QCD]",
            "gate",
        )
        .with_variant(&format!("pt{}", line.0));
        cell.status = if passes { "pass" } else { "fail" };
        cell.sigma_vg_pb = 1e-3 * ours.mean;
        cell.sigma_vg_err_pb = 1e-3 * ours.err;
        cell.sigma_mg_pb = 1e-3 * reference.0;
        cell.sigma_mg_err_pb = 1e-3 * reference.1;
        cell.pull = pull;
        cell.rel = ours.mean / reference.0 - 1.0;
        cell.chi2_dof = ours.chi2_per_dof;
        cell.seeds = SEEDS.collect();
        cell.per_seed = (SEEDS.zip(&per_seed))
            .map(|(seed, &(sigma, error))| SeedResult {
                seed,
                sigma_pb: 1e-3 * sigma,
                sigma_err_pb: 1e-3 * error,
            })
            .collect();
        (cell.neval, cell.niter) = (row.neval, NITER);
        let printed = (row.published)(line);
        cell.note = Some(format!("arXiv:2005.07762 table 1: {printed} fb"));
        cell.duration_s = Some(seconds);
        cell.write();
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The exact top loop.
#[test]
#[ignore = "long tier: an hour of sampling, and the PDF4LHC15_nnlo_mc density set"]
fn a_higgs_with_a_jet_through_the_top_loop() {
    gate(&Row {
        name: "hj_top",
        banked: true,
        top_mass: None,
        neval: 20_000,
        max_error: 0.003,
        published: |line| line.1,
    });
}

/// The limit of a heavy quark in the loop, against the published column of the effective
/// vertex.
#[test]
#[ignore = "long tier: an hour of sampling, and the PDF4LHC15_nnlo_mc density set"]
fn the_limit_of_a_heavy_quark_in_the_loop() {
    gate(&Row {
        name: "heavy_quark",
        banked: false,
        top_mass: Some(1e5),
        neval: 4_000,
        max_error: 0.006,
        published: |line| line.2,
    });
}
