//! End-to-end test of `vibegraph integrate` on fixed-energy (`lpp = 0`) proc
//! cards driven through the resonance-aware multichannel phase-space path.
//!
//! Unlike the hadronic `cli_integrate` gate, these need no PDF set and no banked
//! reference data — only the interned SM model — so they run in the default test
//! suite. They demonstrate the two generalizations of the CLI: `lpp = 0` beams
//! (no PDF convolution, ŝ = (p₁ + p₂)² of the two beams) and n-body final
//! states through the per-diagram multichannel combiner. The 2→2 run's σ is
//! pinned against the committed MadGraph reference for the same point; the
//! 2→3 run's σ is checked only to be finite and positive, since the reference
//! holds no point at its beam energy.

mod common;

use std::path::Path;

use common::fixed_beams;

use vibegraph::artifact::{IntegrateArtifact, PdfInput};

/// Drive `vibegraph integrate` on a fixed-energy proc/run card pair written to a
/// tempdir, with symmetric beams of energy `ebeam` (√ŝ = 2·ebeam). `expected_ndim`
/// pins the VEGAS dimensionality baked into each persisted per-channel grid: the
/// `3n − 4` invariant/angle coordinates one channel consumes, with no
/// channel-selection coordinate — the channel is frozen per grid.
fn run_fixed_energy(process: &str, ebeam: f64, expected_ndim: usize) -> IntegrateArtifact {
    let tmp = tempfile::tempdir().unwrap();
    let proc_path = tmp.path().join("proc_card.dat");
    let run_path = tmp.path().join("run_card.dat");
    std::fs::write(&proc_path, format!("import model sm\ngenerate {process}\n")).unwrap();
    // Fixed-energy partonic beams; MG default cuts otherwise.
    std::fs::write(&run_path, fixed_beams(ebeam, ebeam)).unwrap();
    let sqrt_s = 2.0 * ebeam;

    let out = tmp.path().join("out");
    let status = common::vibegraph(tmp.path(), tmp.path())
        .arg("integrate")
        .arg(&proc_path)
        .arg("--run-card")
        .arg(&run_path)
        .arg("--out")
        .arg(&out)
        .arg("--fixed-budget")
        .arg("--neval")
        .arg("20000")
        .arg("--niter")
        .arg("4")
        .status()
        .expect("spawn vibegraph");
    assert!(status.success(), "vibegraph integrate exited non-zero");

    let artifact =
        IntegrateArtifact::read_from_path(&out.join("grid.bin.zst")).expect("reload artifact");
    assert_eq!(artifact.process, process);
    assert_eq!(artifact.inputs.pdf, PdfInput::None);
    assert_eq!(artifact.sqrt_s_had, sqrt_s);
    assert!(
        !artifact.channels.is_empty(),
        "[{process}] artifact banked no channel grid"
    );
    for (j, channel) in artifact.channels.iter().enumerate() {
        assert_eq!(
            channel.grid.ndim(),
            expected_ndim,
            "[{process}] channel {j} grid dimensionality"
        );
        assert!(
            channel.alpha > 0.0 && channel.alpha <= 1.0,
            "[{process}] channel {j} selection weight {} out of range",
            channel.alpha
        );
    }
    // The banked total is the sum of the per-channel terms.
    let summed: f64 = artifact.channels.iter().map(|c| c.sigma_pb).sum();
    assert!(
        (summed - artifact.sigma_pb).abs() <= 1e-9 * artifact.sigma_pb.abs(),
        "[{process}] channel σ sum {summed} != banked σ {}",
        artifact.sigma_pb
    );
    assert!(
        artifact.sigma_pb.is_finite() && artifact.sigma_pb > 0.0,
        "[{process}] σ = {} pb is not finite-positive",
        artifact.sigma_pb
    );
    assert!(
        artifact.sigma_err_pb.is_finite() && artifact.sigma_err_pb >= 0.0,
        "[{process}] Δσ = {} pb is not finite",
        artifact.sigma_err_pb
    );
    eprintln!(
        "[{process}] fixed-energy σ = {:.4e} ± {:.2e} pb ({} channel grids of ndim {expected_ndim})",
        artifact.sigma_pb,
        artifact.sigma_err_pb,
        artifact.channels.len()
    );
    artifact
}

/// MadGraph's σ ± Δσ for one row of the committed fixed-energy reference.
fn mg_sigma(row: &str) -> (f64, f64) {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/madgraph/sigma_reference.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    let v: serde_json::Value = serde_json::from_str(&text).expect("sigma_reference.json parses");
    let field = |name: &str| {
        v[row][name]
            .as_f64()
            .unwrap_or_else(|| panic!("{}: no numeric {row}.{name}", path.display()))
    };
    (field("sigma_pb"), field("sigma_err_pb"))
}

/// 2→2 fixed-energy final state (n = 2 → 2 dims per channel grid). At
/// √ŝ = 500 GeV this is the MG-validated `ee_to_ttx` point. MadGraph ran it on
/// its default card for the process, which differs from the one written here in
/// nothing a σ of `e+ e- > t t~` reads, so the two σ agree within three combined
/// standard errors.
#[test]
fn fixed_energy_2to2_reproduces_madgraphs_sigma() {
    let a = run_fixed_energy("e+ e- > t t~", 250.0, 2);
    let (mg, mg_err) = mg_sigma("ee_to_ttx");
    let combined = (a.sigma_err_pb.powi(2) + mg_err * mg_err).sqrt();
    let pull = (a.sigma_pb - mg) / combined;
    eprintln!(
        "[e+ e- > t t~] CLI σ = {:.6} ± {:.6} pb | MG σ = {mg:.6} ± {mg_err:.6} pb | pull {pull:+.2}",
        a.sigma_pb, a.sigma_err_pb
    );
    assert!(
        pull.abs() < 3.0,
        "e+e- > t t~ σ = {} ± {} pb disagrees with MadGraph's {mg} ± {mg_err} pb ({pull:+.1}σ)",
        a.sigma_pb,
        a.sigma_err_pb
    );
}

/// n-body (2→3) fixed-energy final state (n = 3 → 5 dims per channel grid). The
/// per-diagram combiner resolves the Z → τ⁺τ⁻ Breit–Wigner pole, so — unlike flat
/// RAMBO — the integral converges even when the τ-pair invariant can reach the Z.
#[test]
fn fixed_energy_nbody_finite_sigma() {
    run_fixed_energy("e+ e- > ta+ ta- H", 100.0, 5);
}

/// The artifact `integrate` writes does not depend on how many threads wrote it.
///
/// VEGAS chunks run concurrently but draw from seeked substream positions and are
/// reduced in point order, so the whole run is the sequential one bit for bit at
/// any pool size. That property is what lets the validation layer measure σ on a
/// single-threaded run and have it be the number the parallel command produces —
/// so it is checked on the artifact bytes, the thing both would ship, rather than
/// on a printed σ that rounding could hide a difference behind.
///
/// A 2→3 process with a resonance: several channels of unequal budget, which is
/// where an off-by-one in a chunk's starting draw would show.
#[test]
fn integrate_is_thread_count_independent() {
    let tmp = tempfile::tempdir().unwrap();
    let proc_path = tmp.path().join("proc_card.dat");
    let run_path = tmp.path().join("run_card.dat");
    std::fs::write(&proc_path, "import model sm\ngenerate e+ e- > ta+ ta- H\n").unwrap();
    std::fs::write(&run_path, fixed_beams(100, 100)).unwrap();

    let mut bytes = Vec::new();
    for threads in ["1", "16"] {
        let out = tmp.path().join(format!("out-j{threads}"));
        let status = common::vibegraph(tmp.path(), tmp.path())
            .args(["integrate"])
            .arg(&proc_path)
            .arg("--run-card")
            .arg(&run_path)
            .arg("--out")
            .arg(&out)
            .arg("--fixed-budget")
            .args(["--neval", "20000", "--niter", "4", "-j", threads])
            .status()
            .expect("spawn vibegraph");
        assert!(
            status.success(),
            "vibegraph integrate -j {threads} exited non-zero"
        );
        bytes.push(std::fs::read(out.join("grid.bin.zst")).expect("read artifact"));
    }
    assert_eq!(
        bytes[0], bytes[1],
        "`integrate -j 1` and `-j 16` wrote different artifacts"
    );
}

/// `--target-rel` spends iterations rather than counting them out, and spends
/// more of them for a tighter target.
///
/// The claim a convergence run makes is that its pilot stopped *because* it
/// reached the accuracy asked of it, so the test is not that it terminated but
/// that the pilot's widened error is the accuracy requested and that asking for
/// twice as good costs more work. A run that ignored its target — stopping on
/// `--min-iters`, say — would satisfy the first half and fail the second.
///
/// The reported error is not held to the target on every run. The result is a
/// second stage of fresh iterations whose count the pilot fixed before they
/// were drawn, which is what keeps it unbiased; its quoted error meets the
/// target in expectation, scattering about it from run to run, and is held here
/// to within 1.5× of it.
///
/// The two targets have to straddle what the *shortest permitted* run already
/// achieves, or the comparison measures nothing: a convergence run cannot stop
/// before `warmup + 2` iterations, and four iterations of this process reach
/// 0.46%. A tight target inside that is met at the iteration floor exactly as
/// the loose one is, so the two counts come out equal and the test reads a
/// stopping rule that never ran. `0.25%` is the far side of that boundary —
/// about thirty iterations here, against a cap of a hundred — while `2%` is
/// comfortably the near side.
#[test]
fn integrate_spends_iterations_to_reach_a_target() {
    let tmp = tempfile::tempdir().unwrap();
    let proc_path = tmp.path().join("proc_card.dat");
    let run_path = tmp.path().join("run_card.dat");
    std::fs::write(&proc_path, "import model sm\ngenerate e+ e- > ta+ ta- H\n").unwrap();
    std::fs::write(&run_path, fixed_beams(100, 100)).unwrap();

    let integrate = |target: &str, out: &std::path::Path| {
        let output = common::vibegraph(tmp.path(), tmp.path())
            .args(["integrate"])
            .arg(&proc_path)
            .arg("--run-card")
            .arg(&run_path)
            .arg("--out")
            .arg(out)
            .args([
                "--neval",
                "8000",
                "--target-rel",
                target,
                "--min-iters",
                "4",
                "--output-ldjson",
            ])
            .output()
            .expect("spawn vibegraph");
        assert!(
            output.status.success(),
            "integrate --target-rel {target} exited non-zero"
        );
        let stdout = common::stdout_of(&output);
        let result: serde_json::Value =
            serde_json::from_str(stdout.lines().last().expect("a result line")).expect("JSON");
        let pilot_rel = result["pilot"]["rel_err_scaled"]
            .as_f64()
            .unwrap_or_else(|| panic!("no pilot in {result}"));
        // The summary names the reported stage's iteration count, which the
        // pilot's kept iterations generally are not.
        let reported = result["iterations"]
            .as_array()
            .expect("iterations")
            .iter()
            .filter(|i| i["kept"] == serde_json::Value::Bool(true))
            .count();
        let summary = format!("the result is {reported} fresh iterations");
        assert!(
            stdout.contains(&summary),
            "[{target}] the summary does not say `{summary}`:\n{stdout}"
        );
        (
            IntegrateArtifact::read_from_path(&out.join("grid.bin.zst")).expect("reload artifact"),
            pilot_rel,
        )
    };

    let (loose, loose_pilot) = integrate("0.02", &tmp.path().join("loose"));
    let (tight, tight_pilot) = integrate("0.0025", &tmp.path().join("tight"));

    for (label, a, pilot_rel, target) in [
        ("loose", &loose, loose_pilot, 0.02),
        ("tight", &tight, tight_pilot, 0.0025),
    ] {
        assert!(
            a.sigma_pb > 0.0 && a.sigma_err_pb > 0.0,
            "[{label}] σ = {} ± {} pb",
            a.sigma_pb,
            a.sigma_err_pb
        );
        // The pilot's stop reads its χ²-widened error, so that error is at or
        // inside the target — never outside it.
        assert!(
            pilot_rel <= target,
            "[{label}] the pilot stopped at {:.4}% against a {:.4}% target",
            100.0 * pilot_rel,
            100.0 * target
        );
        // The result's error scatters about the target from run to run.
        assert!(
            a.sigma_err_pb / a.sigma_pb <= 1.5 * target,
            "[{label}] reported {:.4}% against a {:.4}% target",
            100.0 * a.sigma_err_pb / a.sigma_pb,
            100.0 * target
        );
        // The banked iteration count is what the run actually did, not what a
        // `--niter` default said.
        assert!(a.niter >= 4, "[{label}] banked niter {}", a.niter);
    }
    assert!(
        tight.niter > loose.niter,
        "an 8× tighter target cost no extra iterations: {} vs {}",
        tight.niter,
        loose.niter
    );
    let (lo, hi) = (loose.sigma_pb, tight.sigma_pb);
    let spread = (lo - hi).abs() / (loose.sigma_err_pb.powi(2) + tight.sigma_err_pb.powi(2)).sqrt();
    assert!(
        spread < 5.0,
        "the two runs disagree: {lo} vs {hi} pb ({spread:.1}σ)"
    );
}

/// `integrate` bounds every bin at the library's default width unless
/// `--grid-max-bin-width none` asks for the unbounded grid, and the artifact
/// records the rule the grids were refined under: the default rule's artifact
/// is the one an explicit `--grid-max-bin-width 6` writes, byte for byte, with
/// no bin wider than six uniform widths; the unbounded one is a version-9 file
/// whose grids exceed that width.
#[test]
fn cli_integrate_records_its_grid_rule_and_none_unbounds_it() {
    use vibegraph::vegas::{GridRule, DEFAULT_MAX_BIN_WIDTH};

    let tmp = tempfile::tempdir().unwrap();
    let proc_path = tmp.path().join("proc_card.dat");
    let run_path = tmp.path().join("run_card.dat");
    std::fs::write(&proc_path, "import model sm\ngenerate e+ e- > mu+ mu- a\n").unwrap();
    std::fs::write(&run_path, fixed_beams(250, 250)).unwrap();
    let integrate = |name: &str, flags: &[&str]| {
        let out = tmp.path().join(name);
        let status = common::vibegraph(tmp.path(), tmp.path())
            .arg("integrate")
            .arg(&proc_path)
            .arg("--run-card")
            .arg(&run_path)
            .arg("--out")
            .arg(&out)
            .args(["--fixed-budget", "--neval", "20000", "--niter", "4"])
            .args(flags)
            .status()
            .expect("spawn vibegraph");
        assert!(status.success(), "[{name}] integrate exited non-zero");
        let path = out.join("grid.bin.zst");
        let bytes = std::fs::read(&path).unwrap();
        let artifact = IntegrateArtifact::read_from_path(&path).expect("reload artifact");
        (bytes, artifact)
    };
    // The widest bin of any channel's grid, in uniform widths, read off the
    // grid's serialized edges.
    let widest = |a: &IntegrateArtifact| {
        a.channels
            .iter()
            .flat_map(|c| {
                let grid = serde_json::to_value(&c.grid).unwrap();
                let nbins = grid["nbins"].as_f64().unwrap();
                let xi: Vec<Vec<f64>> = serde_json::from_value(grid["xi"].clone()).unwrap();
                xi.iter()
                    .flat_map(|edges| edges.windows(2).map(|w| (w[1] - w[0]) * nbins))
                    .collect::<Vec<_>>()
            })
            .fold(0.0_f64, f64::max)
    };

    let (default_bytes, default) = integrate("default", &[]);
    let (six_bytes, _) = integrate("six", &["--grid-max-bin-width", "6"]);
    let (_, unbounded) = integrate("none", &["--grid-max-bin-width", "none"]);

    assert_eq!(DEFAULT_MAX_BIN_WIDTH, 6.0);
    assert_eq!(default.grid_rule, Some(GridRule::default()));
    assert_eq!(default.format_version, vibegraph::artifact::FORMAT_VERSION);
    assert!(default_bytes == six_bytes, "the default is not K = 6");
    assert!(
        widest(&default) <= DEFAULT_MAX_BIN_WIDTH * (1.0 + 1e-9),
        "a default-rule bin is {} uniform widths wide",
        widest(&default)
    );

    assert_eq!(unbounded.grid_rule, Some(GridRule::UNBOUNDED));
    assert_eq!(
        unbounded.format_version,
        vibegraph::artifact::FORMAT_VERSION
    );
    assert!(
        widest(&unbounded) > DEFAULT_MAX_BIN_WIDTH,
        "the unbounded grid's widest bin is {} uniform widths, so the bound does not bind here",
        widest(&unbounded)
    );
}

/// `e+ e- > mu+ mu-` at √ŝ = 100 TeV on `--fixed-budget --niter <niter>`: the
/// artifact, the result line on stdout and the run summary on stderr.
fn run_small_sigma(niter: &str) -> (IntegrateArtifact, String, String) {
    let tmp = tempfile::tempdir().unwrap();
    let proc_path = tmp.path().join("proc_card.dat");
    let run_path = tmp.path().join("run_card.dat");
    std::fs::write(&proc_path, "import model sm\ngenerate e+ e- > mu+ mu-\n").unwrap();
    std::fs::write(&run_path, fixed_beams(5.0e4, 5.0e4)).unwrap();
    let out = tmp.path().join("out");
    let output = common::vibegraph(tmp.path(), tmp.path())
        .arg("integrate")
        .arg(&proc_path)
        .arg("--run-card")
        .arg(&run_path)
        .arg("--out")
        .arg(&out)
        .args(["--fixed-budget", "--neval", "4000", "--niter", niter])
        .output()
        .expect("spawn vibegraph");
    let stderr = common::stderr_of(&output);
    assert!(output.status.success(), "integrate failed:\n{stderr}");
    let artifact =
        IntegrateArtifact::read_from_path(&out.join("grid.bin.zst")).expect("reload artifact");
    (artifact, common::stdout_of(&output), stderr)
}

/// The digits after a printed number's decimal point.
fn decimals(text: &str) -> usize {
    text.split_once('.').map_or(0, |(_, d)| d.len())
}

/// A cross section of order `1e-5` pb is printed in attobarns with the digits
/// its error supports: the error to two significant figures, and σ to the same
/// decimal place, so σ reads back to within a twentieth of its error and the
/// two carry the same number of decimals.
#[test]
fn a_small_cross_section_prints_the_digits_its_error_supports() {
    let (artifact, stdout, _) = run_small_sigma("4");
    let (sigma, err) = (artifact.sigma_pb, artifact.sigma_err_pb);
    assert!(
        (1.0e-6..1.0e-4).contains(&sigma) && err > 0.0,
        "σ = {sigma} ± {err} pb is not the small cross section this test is for"
    );
    let printed = common::result_line(&stdout);
    let line = printed.line;
    assert_eq!((printed.symbol, printed.unit), ("σ", "ab"), "{line}");
    let mantissa: f64 = printed.value_text.parse().expect("σ parses");
    assert!(
        (1.0..1000.0).contains(&mantissa),
        "{line}: σ's mantissa is outside [1, 1000)"
    );
    let figures = printed
        .error_text
        .trim_start_matches(['0', '.'])
        .chars()
        .filter(char::is_ascii_digit)
        .count();
    assert_eq!(
        figures, 2,
        "{line}: the error carries two significant figures"
    );
    assert_eq!(
        decimals(printed.value_text),
        decimals(printed.error_text),
        "{line}: σ is not printed to the error's decimal place"
    );
    assert!(
        (printed.error / err - 1.0).abs() <= 0.05,
        "{line}: the error reads {} pb for {err} pb",
        printed.error
    );
    assert!(
        (printed.value - sigma).abs() <= 0.05 * err,
        "{line}: σ reads {} pb for {sigma} ± {err} pb",
        printed.value
    );
}

/// A `--fixed-budget --niter 3` run keeps one iteration past the two warm-up
/// ones, and a χ² over one value has no degree of freedom: the summary prints
/// `n/a` and the artifact records no χ²/dof, for the run or any channel. A
/// fourth iteration makes it a number again, printed as the artifact records
/// it. A fixed-energy run reads no parton densities, which the summary says
/// and the artifact records as no factorization scale.
#[test]
fn a_chi2_over_one_iteration_is_reported_undefined() {
    let vegas_line = |log: &str| -> String {
        log.lines()
            .find(|l| l.contains("VEGAS:"))
            .unwrap_or_else(|| panic!("no VEGAS summary in:\n{log}"))
            .to_string()
    };
    let (one, _, log) = run_small_sigma("3");
    let line = vegas_line(&log);
    assert!(
        line.contains(" over 3 iters,") && line.trim_end().ends_with("(χ²/dof = n/a)"),
        "{line}"
    );
    assert_eq!(one.chi2_per_dof, None);
    for (j, c) in one.channels.iter().enumerate() {
        assert_eq!(c.chi2_per_dof, None, "channel {j}");
    }
    assert!(log.contains("GeV,  no parton densities"), "{log}");
    assert!(!log.contains("μF"), "{log}");
    assert_eq!(one.mu_f, None);

    let (two, _, log) = run_small_sigma("4");
    let chi2 = two
        .chi2_per_dof
        .expect("two kept iterations define a χ²/dof");
    let line = vegas_line(&log);
    assert!(
        line.contains(" over 4 iters,")
            && line.trim_end().ends_with(&format!("(χ²/dof = {chi2:.3})")),
        "{line}"
    );
    assert!(two.channels.iter().all(|c| c.chi2_per_dof.is_some()));
}
