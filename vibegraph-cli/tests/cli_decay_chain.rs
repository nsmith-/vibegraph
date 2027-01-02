//! End-to-end gate on decay-chain cross sections: `vibegraph integrate` on a
//! decay-chain proc card (`e+ e- > t t~, t > w+ b, t~ > w- b~`) against MadEvent
//! on the same proc card and run card.
//!
//! The reference is `validation/madgraph/decay_chain_sigma_reference.json`,
//! written by `gen_decay_chain_sigma.sh`: one MadEvent run per seed. The gated
//! quantity is MadEvent's decay-chain cross section itself — every forced
//! resonance held within `bwcutoff` widths of its pole — not σ × BR.
//!
//! Gated behind `extended-validation`: the hadronic row needs the fetched PDF
//! set, and the sweep integrates every row over [`SEEDS`].
//!
//!     cargo test -p vibegraph --profile release-debug --features extended-validation \
//!         --test cli_decay_chain -- --nocapture
//!
//! # What the rows can and cannot see
//!
//! A cross section is blind to anything that moves no weight. What these rows do
//! see: the window itself (a window of the wrong half-width, or on the wrong legs,
//! moves σ by the Breit–Wigner tail it adds or removes, several per cent at
//! `bwcutoff = 15`), a missed region of the resonance-mapped channels, and — on
//! the `cut_decays = T` row — whether the decay products receive the lepton cuts
//! (at `F` the same cuts move nothing). The seed sweep reads the pull of the
//! seed mean, the χ²/dof of this side's seeds about their own mean, and each
//! seed's own pull, since a sampler that misses a region is confidently wrong
//! on every seed at once.
//!
//! `zz_ee` (`e+ e- > z z, z > e+ e-`) and `gg_zuu`/`gg_zuu_cut`
//! (`g g > z u u~, z > u u~` at `cut_decays = F` and `T`) have identical particles
//! across their decays. MadGraph keeps one pairing and divides by an
//! identical-decay-chain factor; this generator keeps every pairing, their
//! interference and the final state's own identical-particle factor. Those rows
//! are printed, not gated, in the default mode, and gated under
//! `identical_decay_pairing = single`, which is MadGraph's own treatment: there
//! the pairing's diagrams, factor, windows and `cut_decays = F` exemption are
//! MadGraph's, so σ must match with no attributed residual. Every other row has no
//! identical particle across its decays, so `single` leaves its diagrams alone:
//! one seed checks that its sets digest the same in both modes.
//!
//! `ttx_wb_narrow` sets the top width to 2e-7 of its mass, below the 1e-6 at which
//! MadEvent floors it in the propagator and in the window alike. The window here is
//! measured in the width the propagator carries, which keeps the same share of the line;
//! a window floored while the propagator is not reads 3.5% high, and no other row
//! sees it. The row is blind to the lineshape, which differs from MadEvent's.
//!
//! The rows on `MSSM_SLHA2` are chains with a Majorana fermion, read by a test of
//! their own over [`MSSM_SEEDS`]: `squarks_mssm` stitches two bosons, each decaying to
//! a neutralino, and `x1pn2_mssm` a chargino and a neutralino. The first is also
//! integrated at a finer target, which a region the coarser budget misses would move.
//! Neither has an epsilon or a sextet vertex, so the cross section of a chain with one is
//! not seen here; its amplitude is compared per colour flow in the library's
//! `chain_jamps_tests`.

#[path = "../../vibegraph-lib/tests/common/seeds.rs"]
mod seeds;

mod common;
use common::PdfDataPath;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use vibegraph::artifact::IntegrateArtifact;

/// Integration seeds per row.
const SEEDS: [u64; 10] = [11, 22, 33, 44, 55, 66, 77, 88, 99, 110];
/// Per-seed relative target, about one MadEvent run's precision.
const TARGET_REL: &str = "2e-3";
/// The seed mean against MadEvent's, in combined standard errors.
const MEAN_PULL_LIMIT: f64 = 3.0;
/// Any one seed against MadEvent's mean.
const SEED_PULL_LIMIT: f64 = 4.0;
/// This side's seeds about their own mean: the 0.1% and 99.9% points of χ²/dof
/// at nine degrees of freedom.
const SEED_CHI2_RANGE: (f64, f64) = (0.15, 3.1);
/// Rows reported against MadEvent without a gate in the default mode.
const INFORMATIONAL: &[&str] = &["zz_ee", "gg_zuu", "gg_zuu_cut"];
/// Rows `identical_decay_pairing = single` changes, gated in that mode over
/// [`SEEDS`]; every other row is checked to be unchanged by it.
const SINGLE_PAIRING: &[&str] = &["zz_ee", "gg_zuu", "gg_zuu_cut"];

#[derive(Deserialize)]
struct Reference {
    mg_version: String,
    rows: BTreeMap<String, Row>,
}

/// Seeds of a row on `MSSM_SLHA2`.
const MSSM_SEEDS: [u64; 5] = [1, 2, 3, 4, 5];
/// Their target, and the finer one the budget is checked at.
const MSSM_TARGET_REL: &str = "1e-3";
const MSSM_FINE_TARGET_REL: &str = "3e-4";
/// [`SEED_CHI2_RANGE`]'s points at four degrees of freedom.
const MSSM_SEED_CHI2_RANGE: (f64, f64) = (0.0227, 4.62);

#[derive(Deserialize)]
struct Row {
    process: String,
    /// A directory of the pinned MadGraph's `models/`; the Standard Model without one.
    model: Option<String>,
    /// Widths (GeV) by PDG code, set over the model's default param card.
    #[serde(default)]
    widths: BTreeMap<String, f64>,
    run_card: String,
    runs: Vec<MgRun>,
}

#[derive(Deserialize)]
struct MgRun {
    sigma_pb: f64,
    err_pb: f64,
}

fn madgraph_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/madgraph")
}

fn mg_models_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../research/refs/mg5amcnlo/models")
}

fn pdf_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/pdf")
}

fn reference() -> Reference {
    let path = madgraph_dir().join("decay_chain_sigma_reference.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    serde_json::from_str(&text).expect("decay_chain_sigma_reference.json parses")
}

/// One seed's artifact: `(σ, error)` in pb, read from it rather than the printed
/// line, whose fixed six decimals do not resolve a femtobarn row, and its diagram
/// sets' digest.
fn integrate(
    dir: &Path,
    card: &Path,
    run_card: &Path,
    param_card: Option<&Path>,
    seed: u64,
) -> (f64, f64) {
    let (sigma, err, _) =
        integrate_artifact(dir, card, run_card, param_card, seed, TARGET_REL, None);
    (sigma, err)
}

fn integrate_artifact(
    dir: &Path,
    card: &Path,
    run_card: &Path,
    param_card: Option<&Path>,
    seed: u64,
    target_rel: &str,
    ufo_dir: Option<&Path>,
) -> (f64, f64, String) {
    let tag = run_card.file_stem().unwrap().to_string_lossy();
    let out = dir.join(format!("run_{tag}_{seed}"));
    let output = common::vibegraph_ambient()
        .arg("integrate")
        .arg(card)
        .arg("--run-card")
        .arg(run_card)
        .args(
            param_card
                .iter()
                .flat_map(|c| [Path::new("--param-card"), *c]),
        )
        .args(ufo_dir.iter().flat_map(|d| [Path::new("--ufo-dir"), *d]))
        .pdf_data_path(pdf_dir())
        .arg("--out")
        .arg(&out)
        .arg("--force")
        .args(["--target-rel", target_rel, "--seed", &seed.to_string()])
        .current_dir(dir)
        .output()
        .expect("spawn vibegraph");
    assert!(
        output.status.success(),
        "vibegraph integrate {} failed:\n{}",
        card.display(),
        common::stderr_of(&output)
    );
    let artifact =
        IntegrateArtifact::read_from_path(&out.join("grid.bin.zst")).expect("reload artifact");
    (
        artifact.sigma_pb,
        artifact.sigma_err_pb,
        artifact.diagram_set_digest,
    )
}

/// `run_card` with `identical_decay_pairing = single` appended, written beside the
/// row's process card.
fn single_pairing_card(dir: &Path, run_card: &Path) -> PathBuf {
    let text = std::fs::read_to_string(run_card).unwrap();
    let stem = run_card.file_stem().unwrap().to_string_lossy();
    let path = dir.join(format!("{stem}_single.dat"));
    std::fs::write(
        &path,
        format!("{text}\n single = identical_decay_pairing\n"),
    )
    .unwrap();
    path
}

/// A param card holding only the row's widths, every other parameter keeping the
/// model's default; `None` for a row that sets none.
fn widths_card(dir: &Path, row: &Row) -> Option<PathBuf> {
    if row.widths.is_empty() {
        return None;
    }
    let path = dir.join("param_card.dat");
    let lines: String = row
        .widths
        .iter()
        .map(|(pdg, width)| format!("DECAY {pdg} {width:e}\n"))
        .collect();
    std::fs::write(&path, lines).unwrap();
    Some(path)
}

/// The seed sweep's reading of one mode of one row against MadEvent, printed; `true`
/// when it is inside the gate.
fn read_row(name: &str, mode: &str, row: &Row, ours: &[(f64, f64)], gated: bool) -> bool {
    read_row_in(name, mode, row, ours, gated, SEED_CHI2_RANGE)
}

fn read_row_in(
    name: &str,
    mode: &str,
    row: &Row,
    ours: &[(f64, f64)],
    gated: bool,
    chi2_range: (f64, f64),
) -> bool {
    let mg: Vec<(f64, f64)> = row.runs.iter().map(|r| (r.sigma_pb, r.err_pb)).collect();
    let (mg_mean, mg_err) = seed_mean(&mg);
    let (our_mean, our_err) = seed_mean(ours);
    let chi2 = chi2_per_dof(ours);
    let pull = (our_mean - mg_mean) / (our_err.powi(2) + mg_err.powi(2)).sqrt();
    let worst_seed = ours
        .iter()
        .map(|(v, e)| ((v - mg_mean) / (e * e + mg_err * mg_err).sqrt()).abs())
        .fold(0.0f64, f64::max);
    println!(
        "{name:<11} {mode:<6} {:<52} MG {mg_mean:.6e} ± {mg_err:.2e} ({} seeds, χ²/dof {:.2}) | \
         ours {our_mean:.6e} ± {our_err:.2e} (χ²/dof {chi2:.2}) | ours/MG − 1 = {:+.3e} \
         ± {:.1e} | pull {pull:+.2}, worst seed {worst_seed:.2}{}",
        row.process,
        mg.len(),
        chi2_per_dof(&mg),
        our_mean / mg_mean - 1.0,
        (our_err.powi(2) + mg_err.powi(2)).sqrt() / mg_mean,
        if gated { "" } else { " (informational)" },
    );
    for (v, e) in ours {
        println!("                   seed {v:.6e} ± {e:.2e}");
    }
    !gated
        || (pull.abs() <= MEAN_PULL_LIMIT
            && worst_seed <= SEED_PULL_LIMIT
            && (chi2_range.0..chi2_range.1).contains(&chi2))
}

/// The seed policy's reading of equal-budget seeds ([`seeds::combine`]): the
/// unweighted mean, with an error no smaller than the seeds' spread allows.
fn seed_mean(values: &[(f64, f64)]) -> (f64, f64) {
    let read = seeds::combine(values);
    (read.mean, read.err)
}

/// χ²/dof of `values` about their unweighted mean.
fn chi2_per_dof(values: &[(f64, f64)]) -> f64 {
    seeds::combine(values).chi2_per_dof
}

#[test]
fn decay_chain_cross_sections_match_madevent_over_seeds() {
    let reference = reference();
    let mut failures = Vec::new();
    println!(
        "MadEvent {} decay-chain cross sections against vibegraph, {} seeds each",
        reference.mg_version,
        SEEDS.len()
    );
    for (name, row) in reference.rows.iter().filter(|(_, r)| r.model.is_none()) {
        let tmp = tempfile::tempdir().unwrap();
        let card = tmp.path().join("proc_card.dat");
        std::fs::write(
            &card,
            format!("import model sm\ngenerate {}\n", row.process),
        )
        .unwrap();
        let run_card = madgraph_dir().join(&row.run_card);
        let widths = widths_card(tmp.path(), row);
        let ours: Vec<(f64, f64)> = SEEDS
            .iter()
            .map(|&seed| integrate(tmp.path(), &card, &run_card, widths.as_deref(), seed))
            .collect();
        let gated = !INFORMATIONAL.contains(&name.as_str());
        if !read_row(name, "all", row, &ours, gated) {
            failures.push(format!("{name} (all)"));
        }
        let single = single_pairing_card(tmp.path(), &run_card);
        if SINGLE_PAIRING.contains(&name.as_str()) {
            let ours: Vec<(f64, f64)> = SEEDS
                .iter()
                .map(|&seed| integrate(tmp.path(), &card, &single, widths.as_deref(), seed))
                .collect();
            if !read_row(name, "single", row, &ours, true) {
                failures.push(format!("{name} (single)"));
            }
        } else {
            let seed = SEEDS[0];
            let (_, _, all) = integrate_artifact(
                tmp.path(),
                &card,
                &run_card,
                widths.as_deref(),
                seed,
                TARGET_REL,
                None,
            );
            let (_, _, one) = integrate_artifact(
                tmp.path(),
                &card,
                &single,
                widths.as_deref(),
                seed,
                TARGET_REL,
                None,
            );
            println!(
                "{name:<11} single: diagram sets digest {} the default's",
                if all == one { "as" } else { "UNLIKE" }
            );
            if all != one {
                failures.push(format!("{name} (single changes its diagrams)"));
            }
        }
    }
    assert!(failures.is_empty(), "rows outside the gate: {failures:?}");
}

#[test]
fn majorana_decay_chain_cross_sections_match_madevent_over_seeds() {
    let reference = reference();
    let models = mg_models_dir();
    let mut failures = Vec::new();
    let mut seen = Vec::new();
    for (name, row) in &reference.rows {
        let Some(model) = &row.model else { continue };
        seen.push(name.as_str());
        if !models.join(model).is_dir() {
            vibegraph::validation::require(
                "majorana_decay_chain_cross_sections_match_madevent_over_seeds",
                "the mg5amcnlo submodule",
                models.join(model).display(),
            );
        }
        let tmp = tempfile::tempdir().unwrap();
        let card = tmp.path().join("proc_card.dat");
        std::fs::write(
            &card,
            format!("import model {model}\ngenerate {}\n", row.process),
        )
        .unwrap();
        let run_card = madgraph_dir().join(&row.run_card);
        let widths = widths_card(tmp.path(), row);
        let sweep = |run_card: &Path, target: &str| -> Vec<(f64, f64)> {
            MSSM_SEEDS
                .iter()
                .map(|&seed| {
                    let (sigma, err, _) = integrate_artifact(
                        tmp.path(),
                        &card,
                        run_card,
                        widths.as_deref(),
                        seed,
                        target,
                        Some(&models),
                    );
                    (sigma, err)
                })
                .collect()
        };
        let mut gate = |mode: &str, ours: &[(f64, f64)]| {
            if !read_row_in(name, mode, row, ours, true, MSSM_SEED_CHI2_RANGE) {
                failures.push(format!("{name} ({mode})"));
            }
        };
        let coarse = sweep(&run_card, MSSM_TARGET_REL);
        gate("all", &coarse);
        if name == "squarks_mssm" {
            let single = single_pairing_card(tmp.path(), &run_card);
            gate("single", &sweep(&single, MSSM_TARGET_REL));
            let fine = sweep(&run_card, MSSM_FINE_TARGET_REL);
            gate("fine", &fine);
            let ((a, ea), (b, eb)) = (seed_mean(&coarse), seed_mean(&fine));
            let pull = (b - a) / ea.hypot(eb);
            println!(
                "{name:<11} {MSSM_FINE_TARGET_REL} against {MSSM_TARGET_REL}: {:+.3e}, pull {pull:+.2}",
                b / a - 1.0
            );
            if pull.abs() > MEAN_PULL_LIMIT {
                failures.push(format!("{name} (budget)"));
            }
        }
    }
    assert_eq!(
        seen,
        ["squarks_mssm", "x1pn2_mssm"],
        "the rows with a model"
    );
    assert!(failures.is_empty(), "rows outside the gate: {failures:?}");
}
