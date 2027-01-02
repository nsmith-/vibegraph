//! Extended validation: `integrate` on `[QCD]` process cards against aMC@NLO's fixed-order
//! cross sections (`validation/nlo/amcatnlo_sigma_reference.json`).
//!
//! Every row runs the shipped binary on the committed process and run card, five seeds at
//! a fixed budget, and reads three numbers: `σ_LO` first, because no `σ_NLO` means anything
//! before it agrees, then `σ_NLO`, then `K = σ_NLO/σ_LO`, whose error leaves out what the
//! two have in common. Both sides are the unweighted mean of their seeds with
//! `max(quoted, spread)` (`common/seeds.rs`): aMC@NLO quotes about half its own seed
//! scatter on the `Z`-window row.
//!
//! A row says which reading of aMC@NLO's runs it is compared with (`gate_reads`). aMC@NLO
//! averages the iterations of a run with weights of one over their error, which biases its
//! total: the file's `by_points` averages the same iterations by their number of points, and
//! a row that has it reads it. The rows whose logs were not kept read aMC@NLO's own totals.
//!
//! The two sides share the parton density set and the electroweak inputs, and nothing
//! else: another program, FKS subtraction instead of dipoles, MadLoop's virtuals instead
//! of the analytic ones. The rows with jets beside a lepton pair at protons use FKS
//! sectors on both sides, each its own code, and this library's loops. They run in the
//! long tier, for their cost and for a density set that no other gate reads.
//!
//! # What this cannot see
//!
//! * Every row is inclusive in the lepton angles and has `μR = μF`; every row but
//!   `ee500_jj_ptj100_etaj15` is inclusive in the partons too.
//! * A run gives the sum of its initial states. The split into `q q̄` and `q g`, and by
//!   quark charge, is in the library's `validate_nlo_drell_yan`.
//! * Compensating errors below about `10⁻³`.
//! * `wp13_mlnu50` has no other reference in this repository: an error common to
//!   aMC@NLO's setting of that row and this one would pass.
//!
//! Each row writes two `integrals` cells, `lo` and `nlo`, for the validation report. The
//! K-factor, not being a cross section, goes into the note of the second.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use common::{stderr_of, vibegraph_ambient, PdfDataPath};
use serde::Deserialize;
use serde_json::Value;

#[path = "../../vibegraph-lib/tests/common/seeds.rs"]
mod seeds;

#[path = "../../vibegraph-lib/tests/common/report.rs"]
mod report;

use report::{IntegralsRow, SeedResult, Stopwatch};
use seeds::{combine, SeedMean};

/// How a row is run.
#[derive(Clone, Copy)]
struct Settings {
    neval: usize,
    niter: usize,
    /// The source of the one-loop amplitudes.
    virtuals: &'static str,
    /// Largest relative difference of a cross section, and of a K-factor.
    max_rel: f64,
    /// Largest error of a reading relative to it. One larger could hide a missing
    /// correction: the smallest of the rows by dipoles is the 3.7% of `e+ e- > j j`.
    max_error: f64,
}

const BY_DIPOLES: Settings = Settings {
    neval: 400_000,
    niter: 6,
    virtuals: "analytic",
    max_rel: 0.003,
    max_error: 0.0015,
};

/// For an error of a seed's `σ_NLO` of about a quarter of a per cent.
const ONE_JET: Settings = Settings {
    neval: 2_000_000,
    niter: 8,
    virtuals: "loops",
    max_rel: 0.003,
    max_error: 0.0015,
};

/// For an error of the mean like that of the reference, about half a per cent of a cross
/// section that the correction changes by 8%. The limit on the error is twice that: now
/// and then a seed has a heavy weight and quotes three times the error of the others.
const TWO_JETS: Settings = Settings {
    neval: 6_000_000,
    niter: 8,
    virtuals: "loops",
    max_rel: 0.03,
    max_error: 0.01,
};

/// Not the seeds `validate_nlo_drell_yan` runs, whose sampling of the `Z`-window row this
/// one would otherwise repeat point by point.
const SEEDS: std::ops::Range<u64> = 11..16;

/// Largest pull of a reading.
const MAX_PULL: f64 = 3.0;
const MAX_CHI2_PER_DOF: f64 = 5.0;

#[derive(Deserialize)]
struct Reference {
    rows: Vec<Row>,
}

#[derive(Deserialize)]
struct Row {
    name: String,
    process: String,
    vibegraph_run_card: String,
    amcatnlo_run_card: String,
    alpha_s: f64,
    gate_reads: Reading,
    /// aMC@NLO's own totals.
    #[serde(flatten)]
    amcatnlo: Totals,
    by_points: Option<Totals>,
}

/// Which average of aMC@NLO's iterations a row is compared with.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Reading {
    Amcatnlo,
    ByPoints,
}

#[derive(Deserialize)]
struct Totals {
    k_factor: f64,
    k_factor_error: f64,
    seeds: BTreeMap<String, Vec<Seed>>,
}

#[derive(Deserialize)]
struct Seed {
    sigma_pb: f64,
    error_pb: f64,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn row(name: &str) -> Row {
    let path = root().join("validation/nlo/amcatnlo_sigma_reference.json");
    let reference: Reference =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut rows = reference.rows.into_iter();
    rows.find(|r| r.name == name)
        .unwrap_or_else(|| panic!("no row {name}"))
}

impl Row {
    fn reference(&self) -> &Totals {
        match self.gate_reads {
            Reading::Amcatnlo => &self.amcatnlo,
            Reading::ByPoints => self
                .by_points
                .as_ref()
                .unwrap_or_else(|| panic!("{} has no by_points", self.name)),
        }
    }
}

impl Totals {
    fn order(&self, order: &str) -> SeedMean {
        let seeds: Vec<(f64, f64)> = self.seeds[order]
            .iter()
            .map(|s| (s.sigma_pb, s.error_pb))
            .collect();
        combine(&seeds)
    }
}

/// `σ_LO`, `σ_NLO` and `K` of one run, each with its error.
fn integrate(row: &Row, proc_card: &str, settings: Settings, seed: u64) -> [(f64, f64); 3] {
    let source = ["--virtual", settings.virtuals];
    integrate_card(
        row,
        &row.vibegraph_run_card,
        proc_card,
        settings,
        &source,
        seed,
    )
}

/// The same from another run card, with more options.
fn integrate_card(
    row: &Row,
    run_card: &str,
    proc_card: &str,
    settings: Settings,
    more: &[&str],
    seed: u64,
) -> [(f64, f64); 3] {
    let home = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let output = vibegraph_ambient()
        .env("VIBEGRAPH_HOME", home.path())
        .pdf_data_path(root().join("validation/pdf"))
        .args(["--no-network", "integrate"])
        .arg(root().join("validation/nlo").join(proc_card))
        .arg("--run-card")
        .arg(root().join(run_card))
        .arg("--out")
        .arg(out.path())
        .args(more)
        .arg("--fixed-budget")
        .args(["--neval", &settings.neval.to_string()])
        .args(["--niter", &settings.niter.to_string()])
        .args(["--seed", &seed.to_string()])
        .output()
        .expect("spawn vibegraph");
    assert!(output.status.success(), "{}", stderr_of(&output));
    let record: Value =
        serde_json::from_str(&std::fs::read_to_string(out.path().join("nlo.json")).unwrap())
            .unwrap();
    let result = &record["result"];
    let number = |v: &Value| v.as_f64().unwrap_or_else(|| panic!("{v} in {record:#}"));
    assert_eq!(result["seed"].as_u64(), Some(seed));
    let alpha_s = number(&result["alpha_s"]);
    // Without a PDF set aMC@NLO interpolates αs in a grid of scales, which returns the
    // parameter card's 0.118 at `M_Z` as 0.11800044…: 1e-7 in a K-factor.
    assert!(
        (alpha_s / row.alpha_s - 1.0).abs() < 1e-5,
        "{}: αs(μR) = {alpha_s} against {}",
        row.name,
        row.alpha_s
    );
    println!(
        "{} seed {seed}: σ_LO {} ± {}, σ_NLO {} ± {}, virtual {}",
        row.name,
        result["lo"]["sigma"],
        result["lo"]["sigma_err"],
        result["sigma"],
        result["sigma_err"],
        result["virtual"]
    );
    [
        (
            number(&result["lo"]["sigma"]),
            number(&result["lo"]["sigma_err"]),
        ),
        (number(&result["sigma"]), number(&result["sigma_err"])),
        (number(&result["k_factor"]), number(&result["k_factor_err"])),
    ]
}

/// One reading's failures, empty when it agrees.
fn judge(what: &str, ours: &SeedMean, reference: (f64, f64), settings: Settings) -> Vec<String> {
    let pull = ours.pull(reference.0, reference.1);
    let rel = ours.mean / reference.0 - 1.0;
    println!(
        "{what}: {:.7} ± {:.2e} (quoted {:.2e}, spread {:.2e}, χ²/dof {:.2}) against {:.7} ± \
         {:.2e}: pull {pull:+.2}, rel {rel:+.1e}",
        ours.mean, ours.err, ours.quoted, ours.spread, ours.chi2_per_dof, reference.0, reference.1
    );
    [
        (pull.abs() < MAX_PULL, format!("pull {pull:+.2}")),
        (rel.abs() < settings.max_rel, format!("off by {rel:+.1e}")),
        (
            ours.err < settings.max_error * ours.mean,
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

fn gate(name: &str, proc_card: &str) {
    gate_with(name, proc_card, BY_DIPOLES);
}

fn gate_with(name: &str, proc_card: &str, settings: Settings) {
    let watch = Stopwatch::start();
    let row = row(name);
    let totals = row.reference();
    let runs: Vec<[(f64, f64); 3]> = SEEDS
        .map(|seed| integrate(&row, proc_card, settings, seed))
        .collect();
    let seconds = watch.seconds();
    let sweep = |n: usize| runs.iter().map(|r| r[n]).collect::<Vec<_>>();
    let k = combine(&sweep(2));
    let k_note = format!(
        "K = {:.5} ± {:.5} against {:.5} ± {:.5}, pull {:+.2}",
        k.mean,
        k.err,
        totals.k_factor,
        totals.k_factor_error,
        k.pull(totals.k_factor, totals.k_factor_error)
    );
    let mut failures = Vec::new();
    for (n, order) in ["LO", "NLO"].into_iter().enumerate() {
        let per_seed = sweep(n);
        let (ours, reference) = (combine(&per_seed), totals.order(order));
        println!(
            "{name} {order}: aMC@NLO's {} seeds have χ²/dof {:.2}",
            reference.n, reference.chi2_per_dof
        );
        let failed = judge(
            &format!("{name} {order}"),
            &ours,
            (reference.mean, reference.err),
            settings,
        );
        let mut cell = IntegralsRow::new(&format!("nlo_{name}"), &row.process, "gate")
            .with_variant(&order.to_lowercase());
        cell.status = if failed.is_empty() { "pass" } else { "fail" };
        cell.sigma_vg_pb = ours.mean;
        cell.sigma_vg_err_pb = ours.err;
        cell.sigma_mg_pb = reference.mean;
        cell.sigma_mg_err_pb = reference.err;
        cell.pull = ours.pull(reference.mean, reference.err);
        cell.rel = ours.mean / reference.mean - 1.0;
        cell.chi2_dof = ours.chi2_per_dof;
        cell.seeds = SEEDS.collect();
        cell.per_seed = SEEDS
            .zip(&per_seed)
            .map(|(seed, &(sigma_pb, sigma_err_pb))| SeedResult {
                seed,
                sigma_pb,
                sigma_err_pb,
            })
            .collect();
        (cell.neval, cell.niter) = (settings.neval, settings.niter);
        cell.note = (order == "NLO").then(|| k_note.clone());
        cell.duration_s = Some(seconds);
        cell.write();
        failures.extend(failed);
    }
    failures.extend(judge(
        &format!("{name} K"),
        &k,
        (totals.k_factor, totals.k_factor_error),
        settings,
    ));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Two jets at the `Z` mass: final-state dipoles, the virtual, and the sum over flavours
/// with `Z` exchange on.
#[test]
fn two_jets_at_the_z() {
    gate("ee91_jj", "ee_jj_nlo_proc_card.dat");
}

/// Two jets at 500 GeV with `μR = M_Z`: the logarithms of `μR` in `V` and `I`.
#[test]
fn two_jets_at_500_gev() {
    gate("ee500_jj", "ee_jj_nlo_proc_card.dat");
}

/// The same with a cut on anti-kT jets that turns `K` from 1.038 to 0.966: the jets of
/// the real emission and of each dipole's mapped momenta.
#[test]
fn two_central_jets_at_500_gev() {
    gate("ee500_jj_ptj100_etaj15", "ee_jj_nlo_proc_card.dat");
}

/// The same row from the run card that aMC@NLO's own runs read, with nothing said of the
/// one-loop amplitudes: three readings against the cross sections that card gave there.
///
/// Its seeds are others than those of the row, whose runs it would otherwise repeat point by
/// point. Blind to what the card leaves at a default or at a value without effect.
#[test]
fn two_central_jets_from_the_card_of_the_reference() {
    let row = row("ee500_jj_ptj100_etaj15");
    let runs: Vec<[(f64, f64); 3]> = (21..26)
        .map(|seed| {
            let (card, process) = (&row.amcatnlo_run_card, "ee_jj_nlo_proc_card.dat");
            integrate_card(
                &row,
                card,
                process,
                BY_DIPOLES,
                &["--matched", "none"],
                seed,
            )
        })
        .collect();
    let totals = row.reference();
    let sigma = |order| {
        let reference = totals.order(order);
        (reference.mean, reference.err)
    };
    let k = (totals.k_factor, totals.k_factor_error);
    let readings = [("LO", sigma("LO")), ("NLO", sigma("NLO")), ("K", k)];
    let failures: Vec<String> = (readings.iter().enumerate())
        .flat_map(|(n, &(what, reference))| {
            let ours = combine(&runs.iter().map(|r| r[n]).collect::<Vec<_>>());
            judge(what, &ours, reference, BY_DIPOLES)
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The neutral current in the `Z` window.
#[test]
fn neutral_current_in_the_z_window() {
    gate("dy13_m60_120_mu_mz", "dy13_nlo_proc_card.dat");
}

/// The neutral current above the `Z`, where the `q q̄` and `q g` corrections add.
#[test]
fn neutral_current_above_the_z() {
    gate("dy13_m200_400_mu_mz", "dy13_nlo_proc_card.dat");
}

/// The charged current: quarks of two flavours on one line, with unlike densities.
#[test]
fn charged_current() {
    gate("wp13_mlnu50", "wp13_enu_nlo_proc_card.dat");
}

/// A lepton pair with a jet of more than 30 GeV: partons in the initial and the final
/// state, the jet algorithm on the real emission, and the engine's one-loop amplitudes.
#[test]
#[ignore = "long tier: minutes of sampling, and the four-flavour density set"]
fn a_lepton_pair_with_a_jet() {
    gate_with("dy13_4f_j_ptj30", "dy13_4f_j_nlo_proc_card.dat", ONE_JET);
}

/// The same with five massless flavours, a `b` in the protons and the jets among them, and
/// the top in the closed loops.
///
/// Blind to the top: what its loops add to up-type and down-type quarks has opposite signs,
/// and the sum is below the errors here.
#[test]
#[ignore = "long tier: minutes of sampling, and the five-flavour density set"]
fn a_lepton_pair_with_a_jet_and_five_flavours() {
    gate_with("dy13_5f_j_ptj30", "dy13_5f_j_nlo_proc_card.dat", ONE_JET);
}

/// A lepton pair with two jets: Borns with two outgoing partons, whose own singular
/// limits the cuts keep away and the emission's sectors have to tell from theirs, all
/// splittings of an outgoing parton, and one-loop amplitudes with four coloured legs.
#[test]
#[ignore = "long tier: hours of sampling, and the four-flavour density set"]
fn a_lepton_pair_with_two_jets() {
    gate_with("dy13_4f_jj_ptj30", "dy13_4f_jj_nlo_proc_card.dat", TWO_JETS);
}
