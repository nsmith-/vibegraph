//! Unweighting maxima `integrate` stores, read by `generate`.
//!
//! `integrate` scans every channel's maximum on the frozen grids it banks,
//! under `generate`'s default `--scan-points` and `--max-truncation`, and
//! stores them with that recipe. `generate` reads them when it asks for the
//! same recipe, scans otherwise, and says which.
//!
//! The statistical comparison here is between two estimators of the same
//! sample: stored maxima are one draw of the scan that every fresh-scan run
//! repeats on its own seed, and overweight events keep their weight, so the
//! sample's cross section is unbiased under either. Needs only the interned
//! SM model.

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;

use common::PdfDataPath;
use serde_json::Value;
use vibegraph::artifact::{IntegrateArtifact, StoredMaxima, StoredScanBudget};
use vibegraph::generate::scan_seed;

/// `e+ e- > u u~ g`: four channels with heavy weight tails, where a scan's
/// maxima scatter by more than a factor of two between seeds.
const ISR_CARD: &str = "import model sm\ngenerate e+ e- > u u~ g\n";
/// `e+ e- > mu+ mu- a $ z`: an on-shell veto and a photon, five channels.
const VETO_CARD: &str = "import model sm\ngenerate e+ e- > mu+ mu- a $ z\n";

const RUN_CARD: &str = "  0 = lpp1\n  0 = lpp2\n  250 = ebeam1\n  250 = ebeam2\n  20 = ptj\n  \
                        10 = pta\n  0.4 = drjj\n  0.4 = draj\n";

/// Integrate `card` in `dir` at `seed` and `threads`, returning the artifact
/// path.
fn integrate(dir: &Path, card: &str, seed: u64, threads: usize) -> PathBuf {
    integrate_with(dir, card, seed, threads, &[])
}

/// [`integrate`] with `extra` arguments, into a directory of its own.
fn integrate_with(dir: &Path, card: &str, seed: u64, threads: usize, extra: &[&str]) -> PathBuf {
    std::fs::write(dir.join("proc_card.dat"), card).unwrap();
    std::fs::write(dir.join("run_card.dat"), RUN_CARD).unwrap();
    let out = dir.join(format!(
        "out-{seed}-{threads}{}",
        extra.join("_").replace('-', "")
    ));
    let run = common::vibegraph(dir, dir)
        .args(["integrate", "proc_card.dat", "--run-card", "run_card.dat"])
        .arg("--out")
        .arg(&out)
        .args(["--neval", "20000", "--seed", &seed.to_string()])
        .args(["-j", &threads.to_string()])
        .args(extra)
        .output()
        .expect("spawn vibegraph");
    assert!(run.status.success(), "{}", common::stderr_of(&run));
    out.join("grid.bin.zst")
}

/// `generate` on `artifact` at `seed` with `extra` arguments: the run's output
/// and its result object.
fn generate(
    dir: &Path,
    artifact: &Path,
    seed: u64,
    events: u64,
    extra: &[&str],
) -> (Output, Value) {
    let lhe = dir.join(format!(
        "events-{seed}-{}.lhe",
        extra.join("_").replace('-', "")
    ));
    let run = common::vibegraph(dir, dir)
        .arg("generate")
        .arg(artifact)
        .arg("-o")
        .arg(&lhe)
        .args([
            "--seed",
            &seed.to_string(),
            "--nevents",
            &events.to_string(),
        ])
        .args(["--output-ldjson"])
        .args(extra)
        .output()
        .expect("spawn vibegraph");
    assert!(run.status.success(), "{}", common::stderr_of(&run));
    let result: Value = common::stdout_of(&run)
        .lines()
        .rev()
        .find_map(|l| serde_json::from_str::<Value>(l).ok())
        .expect("a result object");
    assert_eq!(result["kind"], "result", "{result}");
    (run, result)
}

fn stored(artifact: &Path) -> StoredMaxima {
    IntegrateArtifact::read_from_path(artifact)
        .unwrap()
        .stored_maxima
        .expect("integrate stores maxima")
}

/// `integrate` stores one maximum per channel under `generate`'s default
/// recipe; a default `generate` reads them and scans nothing, and every
/// departure from the recipe scans, with the log naming why.
#[test]
fn generate_reads_the_stored_maxima_and_says_which_path_ran() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let artifact = integrate(dir, ISR_CARD, 7, 2);
    let maxima = stored(&artifact);
    let read = IntegrateArtifact::read_from_path(&artifact).unwrap();
    assert_eq!(maxima.channels.len(), read.channels.len());
    assert_eq!(maxima.budget, StoredScanBudget::IntegrationShare);
    assert_eq!(maxima.excess_share, 0.003);
    assert!(maxima
        .channels
        .iter()
        .all(|c| c.w_max > 0.0 && c.w_peak >= c.w_max));

    let (run, result) = generate(dir, &artifact, 3, 200, &[]);
    assert_eq!(result["maxima"], "stored", "{result}");
    let log = common::stdout_of(&run);
    assert!(
        log.contains(&format!(
            "stored by integrate: each channel's share of the integration budget, truncated at \
             0.003, scan seed {}; not scanned",
            maxima.seed
        )),
        "{log}"
    );
    assert!(!log.contains("\"scan:     "), "a stored run scanned: {log}");

    for (extra, why) in [
        (&["--rescan"][..], "--rescan asks for a scan"),
        (
            &["--scan-points", "1000"][..],
            "--scan-points asks for 1000 scan points per channel, the stored maxima were \
             scanned on each channel's share of the integration budget",
        ),
        (
            &["--max-truncation", "0.02"][..],
            "--max-truncation asks for 0.02, the stored maxima were truncated at 0.003",
        ),
        // The buffer strategy truncates at MadGraph's 0.01 unless told
        // otherwise, so it scans, and says it is the strategy's choice rather
        // than a flag's.
        (
            &["--strategy", "buffer"][..],
            "buffer strategy truncates at 0.01",
        ),
    ] {
        let (run, result) = generate(dir, &artifact, 3, 200, extra);
        assert_eq!(result["maxima"], "scanned", "{extra:?}: {result}");
        let log = common::stdout_of(&run);
        assert!(
            log.contains(&format!("not reading stored maxima: {why}")),
            "{extra:?}: {log}"
        );
    }

    // Naming the stored truncation reads the stored maxima under buffer too,
    // and unit reads them by default, as quota does.
    for extra in [
        &["--strategy", "buffer", "--max-truncation", "0.003"][..],
        &["--strategy", "unit"][..],
    ] {
        let (run, result) = generate(dir, &artifact, 3, 200, extra);
        assert_eq!(result["maxima"], "stored", "{extra:?}: {result}");
        assert_eq!(result["strategy"], extra[1], "{result}");
        assert!(
            !common::stdout_of(&run).contains("\"scan:     "),
            "{extra:?} scanned"
        );
    }
}

/// `--no-maxima-scan` banks the run without the scan and changes nothing else
/// the artifact records; `generate` then scans the maxima itself, and says why.
#[test]
fn an_artifact_banked_without_the_scan_generates_by_scanning() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let scanned = integrate(dir, ISR_CARD, 7, 2);
    let skipped = integrate_with(dir, ISR_CARD, 7, 2, &["--no-maxima-scan"]);
    let mut with = IntegrateArtifact::read_from_path(&scanned).unwrap();
    let without = IntegrateArtifact::read_from_path(&skipped).unwrap();
    assert!(with.stored_maxima.is_some());
    assert!(without.stored_maxima.is_none());
    // Written again without the maxima, the two artifacts are the same file.
    with.stored_maxima = None;
    with.maxima_scan = None;
    let (a, b) = (dir.join("with.bin.zst"), dir.join("without.bin.zst"));
    with.write_to_path(&a, false).unwrap();
    without.write_to_path(&b, false).unwrap();
    assert!(
        std::fs::read(&a).unwrap() == std::fs::read(&b).unwrap(),
        "the flag moved something besides the maxima"
    );

    let (run, result) = generate(dir, &skipped, 3, 200, &[]);
    assert_eq!(result["maxima"], "scanned", "{result}");
    let log = common::stdout_of(&run);
    assert!(
        log.contains("not reading stored maxima: the artifact stores no maxima"),
        "{log}"
    );
}

/// The stored maxima are `generate`'s own scan: a generation whose scan seed
/// is the stored one, told to rescan, writes the same event file byte for byte
/// as one reading the stored maxima. Each event is drawn from the same
/// generation stream against the same maxima; the card draws no trailing
/// uniforms, so nothing else separates the two runs.
#[test]
fn a_scan_on_the_stored_seed_reproduces_the_stored_maxima() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let artifact = integrate(dir, ISR_CARD, 7, 2);
    let seed = scan_seed(stored(&artifact).seed);

    let (_, read) = generate(dir, &artifact, seed, 300, &[]);
    let (_, scanned) = generate(dir, &artifact, seed, 300, &["--rescan"]);
    assert_eq!(read["maxima"], "stored");
    assert_eq!(scanned["maxima"], "scanned");
    let read = std::fs::read_to_string(read["output"].as_str().unwrap()).unwrap();
    let scanned = std::fs::read_to_string(scanned["output"].as_str().unwrap()).unwrap();
    assert!(read.matches("<event>").count() >= 300);
    assert_eq!(read, scanned, "the two event files differ");
}

/// The scan `integrate` stores rebuilds the integrand from the artifact, and
/// repeats nothing that building it the first time warned of: on lines of two
/// multiplicities without matching, the run warns of the overlap once.
/// `generate`, which builds it for itself, warns of it too.
#[test]
fn the_stored_scan_repeats_no_warning_of_the_integration() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    common::synthetic_pdf_set(&dir.join("pdf"));
    std::fs::write(
        dir.join("proc_card.dat"),
        "import model sm\ngenerate p p > e+ e-\nadd process p p > e+ e- j\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("run_card.dat"),
        "  lhapdf = pdlabel\n  247000 = lhaid\n  40.0 = ptj\n  40.0 = mmll\n",
    )
    .unwrap();
    let warnings = |args: &[&str]| {
        let run = common::vibegraph(dir, dir)
            .env("VIBEGRAPH_NO_NETWORK", "1")
            .pdf_data_path(dir.join("pdf"))
            .args(args)
            .arg("--output-ldjson")
            .output()
            .expect("spawn vibegraph");
        let log = common::stdout_of(&run);
        assert!(run.status.success(), "{log}");
        log.matches("2 different final-state multiplicities")
            .count()
    };
    assert_eq!(
        warnings(&[
            "integrate",
            "proc_card.dat",
            "--run-card",
            "run_card.dat",
            "--out",
            "run",
            "--fixed-budget",
            "--neval",
            "4000",
            "--niter",
            "3",
        ]),
        1
    );
    assert!(stored(&dir.join("run/grid.bin.zst")).channels.len() > 1);
    let generated = warnings(&[
        "generate",
        "run/grid.bin.zst",
        "--seed",
        "2",
        "--nevents",
        "20",
    ]);
    assert_eq!(generated, 1);
}

/// The stored maxima depend on the integration seed and not on the thread
/// count: each channel's scan is a function of its own streams.
#[test]
fn stored_maxima_do_not_depend_on_the_thread_count() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let one = stored(&integrate(dir, ISR_CARD, 11, 1));
    let four = stored(&integrate(dir, ISR_CARD, 11, 4));
    assert_eq!(one, four, "-j 1 and -j 4 stored different maxima");
    let bits = |m: &StoredMaxima| -> Vec<[u64; 2]> {
        m.channels
            .iter()
            .map(|c| [c.w_max.to_bits(), c.w_peak.to_bits()])
            .collect()
    };
    assert_eq!(bits(&one), bits(&four));
}

/// The mean and the standard error of the mean of `values`.
fn mean_and_error(values: &[f64]) -> (f64, f64) {
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    let var = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0);
    (mean, (var / n).sqrt())
}

/// The two-sided bound on the stored-against-fresh σ pull. The pull divides the
/// difference of two five-seed means by the two five-sample standard errors in
/// quadrature: a Welch t-statistic, whose Welch–Satterthwaite degrees of freedom
/// are 8 when the two spreads are equal. At 8 dof, |t| > 3.83 has probability
/// 0.005. A normal 3σ cut on the same statistic fails about 2% of unbiased
/// artifacts per card, and the sample σ is heavy-tailed where the maxima sit low.
const SIGMA_PULL_T_BOUND: f64 = 3.83;

/// Samples drawn against the stored maxima agree with samples drawn against a
/// fresh scan per job, over five generation seeds each on two cards.
///
/// The cross section is unbiased under any maxima, so the two seed means agree
/// within [`SIGMA_PULL_T_BOUND`] combined standard errors. The overweight share is not: it
/// depends on the maxima, and every stored-maxima run shares one draw of them,
/// so their seed spread leaves out the scan-to-scan variance the fresh runs
/// carry. The stored maxima are one draw from the fresh scans' population, so
/// their mean share is compared with that population: within three of the
/// fresh runs' standard deviations, widened by `√(1 + 1/n)` for the fresh
/// mean's own error.
///
/// Cannot see a bias smaller than the seed spread of a 2000-event sample (about
/// 2.5%), nor one that stored and fresh maxima would share; what it rules out is
/// a stored-maxima path that normalises, selects channels or keeps overweights
/// differently from the scanning one.
#[test]
fn stored_and_fresh_maxima_sample_the_same_cross_section() {
    const SEEDS: [u64; 5] = [101, 202, 303, 404, 505];
    for (name, card) in [
        ("e+ e- > u u~ g", ISR_CARD),
        ("e+ e- > mu+ mu- a $ z", VETO_CARD),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let artifact = integrate(dir, card, 19, 2);
        let mut sigma = [Vec::new(), Vec::new()];
        let mut share = [Vec::new(), Vec::new()];
        for &seed in &SEEDS {
            for (k, extra) in [&[][..], &["--rescan"][..]].into_iter().enumerate() {
                let (_, result) = generate(dir, &artifact, seed, 2000, extra);
                sigma[k].push(result["sample_sigma"].as_f64().unwrap());
                share[k].push(result["overweight_share"].as_f64().unwrap());
            }
        }
        let [(s_st, e_st), (s_fr, e_fr)] = sigma.map(|v| mean_and_error(&v));
        let [(o_st, oe_st), (o_fr, oe_fr)] = share.map(|v| mean_and_error(&v));
        let sigma_pull = (s_st - s_fr) / e_st.hypot(e_fr);
        let n = SEEDS.len() as f64;
        let fresh_sd = oe_fr * n.sqrt();
        let share_pull = (o_st - o_fr) / (fresh_sd * (1.0 + 1.0 / n).sqrt()).max(f64::MIN_POSITIVE);
        println!(
            "{name}: sigma stored {s_st:.6e} ± {e_st:.2e}, fresh {s_fr:.6e} ± {e_fr:.2e}, pull \
             {sigma_pull:+.2}; overweight share stored {o_st:.4} ± {oe_st:.4}, fresh {o_fr:.4} ± \
             {oe_fr:.4} (fresh sd {fresh_sd:.4}), against the fresh population {share_pull:+.2}"
        );
        assert!(
            sigma_pull.abs() < SIGMA_PULL_T_BOUND,
            "{name}: sigma pull {sigma_pull}"
        );
        assert!(
            share_pull.abs() < 3.0,
            "{name}: overweight-share pull {share_pull}"
        );
    }
}

/// `u u~ > u u~ QCD^2==2` keeps only the QCD-electroweak interference, whose
/// sign follows the kinematics: `integrate` reports its cross section and banks
/// its grids with no maxima stored, logging why once, and `generate` refuses
/// the artifact with the signed-weight message rather than scanning it.
#[test]
fn a_signed_interference_card_integrates_and_stores_no_maxima() {
    const SIGNED: &str = "import model sm\ngenerate u u~ > u u~ QCD^2==2\n";
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    std::fs::write(dir.join("proc_card.dat"), SIGNED).unwrap();
    std::fs::write(dir.join("run_card.dat"), RUN_CARD).unwrap();
    let out = dir.join("out");
    let run = common::vibegraph(dir, dir)
        .args(["integrate", "proc_card.dat", "--run-card", "run_card.dat"])
        .arg("--out")
        .arg(&out)
        .args(["--neval", "4000", "--niter", "3", "--seed", "1", "-j", "2"])
        .args(["--output-ldjson"])
        .output()
        .expect("spawn vibegraph");
    assert!(run.status.success(), "{}", common::stderr_of(&run));
    let stdout = common::stdout_of(&run);
    let result: Value = stdout
        .lines()
        .rev()
        .find_map(|l| serde_json::from_str::<Value>(l).ok())
        .expect("a result object");
    assert_eq!(result["kind"], "result", "{result}");
    let sigma = result["sigma"].as_f64().expect("a cross section");
    assert!(sigma.is_finite() && sigma != 0.0, "{result}");
    let not_stored: Vec<&str> = stdout
        .lines()
        .filter(|l| l.contains("maxima:   not stored:"))
        .collect();
    assert_eq!(not_stored.len(), 1, "{stdout}");
    assert!(
        not_stored[0].contains("keep interference terms whose sign follows the kinematics"),
        "{stdout}"
    );

    let artifact = out.join("grid.bin.zst");
    let read = IntegrateArtifact::read_from_path(&artifact).unwrap();
    assert!(read.stored_maxima.is_none(), "{:?}", read.stored_maxima);

    let refused = common::vibegraph(dir, dir)
        .arg("generate")
        .arg(&artifact)
        .arg("-o")
        .arg(dir.join("events.lhe"))
        .args(["--seed", "1", "--nevents", "10"])
        .output()
        .expect("spawn vibegraph");
    assert!(!refused.status.success());
    let stderr = common::stderr_of(&refused);
    assert!(
        stderr.contains("QCD^2==2 keep interference terms whose sign follows the kinematics"),
        "{stderr}"
    );
}
