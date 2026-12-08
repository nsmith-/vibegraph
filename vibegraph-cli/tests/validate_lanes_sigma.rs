//! σ of the lane-batched collider evaluation against the scalar one:
//! `integrate --lanes 4` and `--lanes 1` over the same five seeds on every
//! collider row whose route the lane path batches.
//!
//! Each side reads its seeds under the seed policy (`common/seeds.rs`): the
//! unweighted mean with `max(quoted, spread)`, and the seeds' χ²/dof bounded on
//! its own. A row passes when the two means agree, `|pull| < 3`, and each
//! side's χ²/dof is below 4.
//!
//! The rows cover the routes a lane window takes: an unclustered fixed-scale
//! row (`dy_mmll`), a closed-form dynamical scale (`zj_closed_form_scale`), the
//! default run card's clustered scale on a many-group process (`jj_default`), a
//! clustered scale with AMP2-drawn configurations (`llj_dyn`), MLM matching
//! (`llj_mlm`), and a decay chain on a dynamical scale (`ttx_decay_chain_dyn`).
//! A lanes-4 run must record its width, so a build that silently evaluated it
//! one point at a time fails rather than compares the scalar path with itself.
//!
//! # What this gate cannot see
//!
//! While the lane path evaluates each point to the scalar path's bits, which
//! the byte-identity tests pin on every route, the two sides' seeds are equal
//! pairwise and the pull is zero: the gate then adds nothing to those tests.
//! It is the gate for when the two paths stop agreeing bit for bit — a fused
//! multiply-add the scalar build does not fuse, a vectorised special function,
//! a narrower float — where a per-point difference far below one seed's error
//! is invisible here by construction. The per-seed relative differences are
//! printed beside the gate, so that a change from bit-equal to merely close is
//! visible even when the pull stays small. Like every σ gate it cannot tell a
//! wrong value from a compensating one elsewhere in the same integral.

mod common;
use common::PdfDataPath;

use std::path::{Path, PathBuf};

use common::validation_dir;
use vibegraph::artifact::IntegrateArtifact;
use vibegraph::vegas::Chi2PerDof;

#[path = "../../vibegraph-lib/tests/common/seeds.rs"]
mod seeds;

use seeds::{combine, SeedMean};

const SEEDS: [u64; 5] = [20261208, 20261209, 20261210, 20261211, 20261212];
const LANES: &str = "4";

const MAX_PULL: f64 = 3.0;
const MAX_CHI2_PER_DOF: f64 = 4.0;

fn pdf_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/pdf")
}

/// One collider row: its proc card, the run card it is integrated on, relative
/// to `validation/madgraph` (`None` for the built-in default card), and its
/// budget per seed. The gate compares the two paths on one row, not either
/// with a reference, so a row needs only a budget that resolves it: each
/// takes its own σ gate's where the validate layer has one, and records where
/// its budget comes from.
struct Row {
    key: &'static str,
    proc_card: &'static str,
    run_card: Option<&'static str>,
    neval: &'static str,
    niter: &'static str,
    /// Where the budget comes from.
    budget_source: &'static str,
}

const ROWS: [Row; 6] = [
    Row {
        key: "dy_mmll",
        proc_card: "import model sm\ngenerate p p > e+ e-\n",
        run_card: Some("dy13_mmll_run_card.dat"),
        neval: "120000",
        niter: "12",
        budget_source: "validate_hadronic's Drell-Yan σ gate (DY_NEVAL × DY_NITER)",
    },
    Row {
        key: "zj_closed_form_scale",
        proc_card: "import model sm\ngenerate p p > z j\n",
        run_card: Some("output/pp_to_zj_dsc3/Cards/run_card.dat"),
        neval: "75000",
        niter: "10",
        budget_source: "the pp_to_zj_dsc3 manifest row's σ gate",
    },
    Row {
        key: "jj_default",
        proc_card: "import model sm\ngenerate p p > j j\n",
        run_card: None,
        neval: "75000",
        niter: "10",
        budget_source: "validate_hadronic's dijet σ gate (JJ_NEVAL × JJ_NITER)",
    },
    Row {
        key: "llj_dyn",
        proc_card: "import model sm\ngenerate p p > l+ l- j QCD=2 QED=2\n",
        run_card: Some("output/pp_to_llj_dyn/Cards/run_card.dat"),
        neval: "150000",
        niter: "10",
        budget_source: "validate_hadronic's l+l-j σ gate (LLJ_NEVAL × LLJ_NITER)",
    },
    Row {
        key: "llj_mlm",
        proc_card: "import model sm\ngenerate p p > e+ e- @0\nadd process p p > e+ e- j @1\n",
        run_card: Some("pp_to_llj_mlm_run_card.dat"),
        neval: "150000",
        niter: "10",
        budget_source:
            "no σ gate on this merged card: the single-multiplicity MLM row's (pp_to_llj_mlm)",
    },
    Row {
        key: "ttx_decay_chain_dyn",
        proc_card: "import model sm\n\
                    generate p p > t t~, t > b e+ ve, t~ > b~ mu- vm~\n",
        run_card: Some("decay_chain_pp13_dyn_run_card.dat"),
        neval: "75000",
        niter: "10",
        budget_source:
            "no σ gate on this card (an events-layer input only): a budget that resolves the row",
    },
];

/// One seed's σ, its quoted error, and the lane width its artifact records.
struct Seed {
    sigma_pb: f64,
    sigma_err_pb: f64,
    lanes: Option<u32>,
}

impl seeds::SeedValue for Seed {
    fn value_and_err(&self) -> (f64, f64) {
        (self.sigma_pb, self.sigma_err_pb)
    }
}

/// `integrate` the row at `seed` and `lanes` points at a time, and read its
/// artifact.
fn integrate(row: &Row, run_card: Option<&Path>, seed: u64, lanes: &str) -> Seed {
    let tmp = tempfile::tempdir().expect("temporary directory");
    let proc_card = tmp.path().join("proc_card.dat");
    std::fs::write(&proc_card, row.proc_card).expect("write the proc card");
    let out = tmp.path().join("out");
    let mut cmd = common::vibegraph_ambient();
    cmd.arg("integrate")
        .arg(&proc_card)
        .arg("--out")
        .arg(&out)
        .pdf_data_path(pdf_dir())
        .args(["--fixed-budget", "--neval", row.neval, "--niter", row.niter])
        .args(["--seed", &seed.to_string(), "--lanes", lanes]);
    if let Some(card) = run_card {
        cmd.arg("--run-card").arg(card);
    }
    let output = cmd.output().expect("spawn vibegraph");
    assert!(
        output.status.success(),
        "[{}] vibegraph integrate --lanes {lanes} failed:\n{}",
        row.key,
        common::stderr_of(&output)
    );
    let artifact =
        IntegrateArtifact::read_from_path(&out.join("grid.bin.zst")).expect("read the artifact");
    eprintln!(
        "  [{}] --lanes {lanes} seed {seed}: σ = {:.7e} ± {:.2e} pb (χ²/dof {:.2})",
        row.key,
        artifact.sigma_pb,
        artifact.sigma_err_pb,
        Chi2PerDof(artifact.chi2_per_dof)
    );
    Seed {
        sigma_pb: artifact.sigma_pb,
        sigma_err_pb: artifact.sigma_err_pb,
        lanes: artifact.lanes,
    }
}

/// The row's run card, which the banked layer must provide.
fn run_card(row: &Row) -> Option<PathBuf> {
    row.run_card.map(|card| {
        let path = validation_dir().join(card);
        if !path.is_file() {
            vibegraph::validation::require(
                "validate_lanes_sigma",
                "the row's run card",
                path.display(),
            );
        }
        path
    })
}

/// Both sides of one row over [`SEEDS`]; whether the row passes.
fn check(row: &Row) -> bool {
    let card = run_card(row);
    let lanes: Vec<Seed> = SEEDS
        .iter()
        .map(|&seed| integrate(row, card.as_deref(), seed, LANES))
        .collect();
    let scalar: Vec<Seed> = SEEDS
        .iter()
        .map(|&seed| integrate(row, card.as_deref(), seed, "1"))
        .collect();
    let width: u32 = LANES.parse().unwrap();
    for (seed, run) in SEEDS.iter().zip(&lanes) {
        assert_eq!(
            run.lanes,
            Some(width),
            "[{}] seed {seed}: --lanes {LANES} recorded another width",
            row.key
        );
    }
    let paired = lanes
        .iter()
        .zip(&scalar)
        .map(|(l, s)| (l.sigma_pb / s.sigma_pb - 1.0).abs())
        .fold(0.0, f64::max);
    let l: SeedMean = combine(&lanes);
    let s: SeedMean = combine(&scalar);
    let pull = l.pull(s.mean, s.err);
    let ok = pull.abs() < MAX_PULL
        && l.chi2_per_dof < MAX_CHI2_PER_DOF
        && s.chi2_per_dof < MAX_CHI2_PER_DOF;
    eprintln!(
        "[{}] {} lanes{LANES} σ = {:.7e} ± {:.2e} pb (spread {:.2e}, χ²/dof {:.2}) | \
         scalar σ = {:.7e} ± {:.2e} pb (spread {:.2e}, χ²/dof {:.2}) | pull = {pull:+.2} | \
         max per-seed |rel| = {paired:.1e} | {} × {} a seed ({})",
        row.key,
        if ok { "PASS" } else { "FAIL" },
        l.mean,
        l.err,
        l.spread,
        l.chi2_per_dof,
        s.mean,
        s.err,
        s.spread,
        s.chi2_per_dof,
        row.neval,
        row.niter,
        row.budget_source,
    );
    ok
}

#[test]
#[ignore = "long tier: five seeds a side on six collider rows; pixi run validate-lanes-sigma"]
fn lane_batched_sigma_matches_the_scalar_path_over_seeds() {
    let failed: Vec<&str> = ROWS
        .iter()
        .filter(|row| !check(row))
        .map(|row| row.key)
        .collect();
    assert!(
        failed.is_empty(),
        "lanes{LANES} σ gate failed on {failed:?}"
    );
}
