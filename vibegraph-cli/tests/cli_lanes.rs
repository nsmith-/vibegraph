//! `integrate --lanes`: the width is reported in the result object and
//! recorded in the artifact, and apart from that record the artifact a run
//! writes is the same bytes at every pool size for one width.
//!
//! Across widths the artifacts are not the same bytes: a lane pack draws its
//! phase space through vector `exp`/`ln` routines a few ulp from glibc's, so
//! the four-lane run's σ and error are compared with the scalar run's at a
//! tolerance instead. A different artifact between pool sizes would mean the
//! batching moved a draw, a point's state or a sum. Needs only the interned
//! SM model.

mod common;

use std::path::Path;

use serde_json::{json, Value};
use vibegraph::artifact::IntegrateArtifact;

/// A multichannel fixed-energy process, so the driver batches several blocks
/// whose budgets leave padded groups.
const PROCESS: &str = "e+ e- > u u~ g";
const EBEAM: f64 = 45.6;

/// The artifact's bytes with its recorded lane width cleared, the width it
/// recorded, and the result object of one run at `lanes` (the build's default
/// width when `None`) on `threads` threads.
fn run(dir: &Path, lanes: Option<&str>, threads: &str) -> (Vec<u8>, Option<u32>, Value) {
    let proc_card = dir.join("proc_card.dat");
    let run_card = dir.join("run_card.dat");
    std::fs::write(&proc_card, format!("import model sm\ngenerate {PROCESS}\n")).unwrap();
    std::fs::write(&run_card, common::fixed_beams(EBEAM, EBEAM)).unwrap();
    let out = dir.join(format!("out-{}-{threads}", lanes.unwrap_or("default")));
    let mut cmd = common::vibegraph(dir, dir);
    cmd.arg("integrate")
        .arg(&proc_card)
        .arg("--run-card")
        .arg(&run_card)
        .arg("--out")
        .arg(&out)
        .args(["--fixed-budget", "--neval", "3001", "--niter", "3"])
        .args(["--seed", "7", "-j", threads, "--output-ldjson"]);
    if let Some(lanes) = lanes {
        cmd.args(["--lanes", lanes]);
    }
    let output = cmd.output().expect("spawn vibegraph");
    assert!(output.status.success(), "{}", common::stdout_of(&output));
    let stdout = common::stdout_of(&output);
    let result: Value = serde_json::from_str(stdout.lines().last().expect("a final line")).unwrap();
    assert_eq!(result["kind"], "result", "{result}");
    let written = out.join("grid.bin.zst");
    let mut artifact = IntegrateArtifact::read_from_path(&written).unwrap();
    let recorded = artifact.lanes.take();
    let cleared = out.join("cleared.bin.zst");
    artifact.write_to_path(&cleared, true).unwrap();
    let bytes = std::fs::read(&cleared).unwrap();
    if recorded.is_none() {
        assert!(
            bytes == std::fs::read(&written).unwrap(),
            "rewriting an artifact without a lane width moved its bytes"
        );
    }
    (bytes, recorded, result)
}

/// The four-lane run's σ and error against the scalar run's, relative.
/// Largest difference measured on this card: 4.4e-15. A point that landed
/// elsewhere moves σ by far more; a drift below this bound passes.
const SIGMA_REL: f64 = 1e-12;

#[test]
fn every_lane_width_writes_one_artifact_per_width_and_records_it() {
    let tmp = tempfile::tempdir().unwrap();
    let (scalar_bytes, recorded, scalar) = run(tmp.path(), Some("1"), "1");
    assert_eq!(scalar["lanes"], json!(1));
    assert_eq!(recorded, None, "one lane is recorded as no width");
    for lanes in ["4"] {
        let width: u32 = lanes.parse().unwrap();
        let mut first: Option<Vec<u8>> = None;
        for threads in ["1", "4"] {
            let (bytes, recorded, result) = run(tmp.path(), Some(lanes), threads);
            assert_eq!(result["lanes"], json!(width));
            assert_eq!(recorded, Some(width));
            for key in ["sigma", "sigma_err"] {
                let (got, want) = (result[key].as_f64().unwrap(), scalar[key].as_f64().unwrap());
                let rel = (got - want).abs() / want.abs();
                if std::env::var_os("LANE_CLOSE_LOG").is_some() {
                    eprintln!("LANECLOSE cli {key} {rel:e}");
                }
                assert!(
                    rel <= SIGMA_REL,
                    "--lanes {lanes} -j {threads}: {key} {got:e} against {want:e}"
                );
            }
            match &first {
                None => first = Some(bytes),
                Some(b) => assert!(
                    &bytes == b,
                    "--lanes {lanes} -j {threads} wrote another artifact than -j 1"
                ),
            }
        }
        assert!(
            first.as_ref() != Some(&scalar_bytes),
            "--lanes {lanes} wrote the scalar artifact: the vector routines are not in use"
        );
    }
}

/// Without `--lanes` a run evaluates at the build's `VIBEGRAPH_DEFAULT_LANES`
/// (read here at this test's own compile time, which is the binary's), one
/// point at a time when the build left it unset or empty, and writes the artifact an
/// explicit `--lanes` of that width writes.
#[test]
fn a_run_without_a_width_uses_the_build_default() {
    let tmp = tempfile::tempdir().unwrap();
    let build: u32 = match option_env!("VIBEGRAPH_DEFAULT_LANES") {
        None | Some("") => 1,
        Some(width) => width.parse().unwrap(),
    };
    let (bytes, recorded, result) = run(tmp.path(), None, "1");
    assert_eq!(result["lanes"], json!(build), "{result}");
    assert_eq!(recorded, (build != 1).then_some(build));
    let (explicit, _, _) = run(tmp.path(), Some(&build.to_string()), "1");
    assert!(
        bytes == explicit,
        "the default width wrote another artifact"
    );
}

#[test]
fn inspect_reports_the_recorded_width() {
    let tmp = tempfile::tempdir().unwrap();
    run(tmp.path(), Some("4"), "1");
    let output = common::vibegraph(tmp.path(), tmp.path())
        .arg("inspect")
        .arg(tmp.path().join("out-4-1").join("grid.bin.zst"))
        .arg("--output-ldjson")
        .output()
        .expect("spawn vibegraph");
    assert!(output.status.success(), "{}", common::stdout_of(&output));
    let stdout = common::stdout_of(&output);
    let result: Value = serde_json::from_str(stdout.lines().last().unwrap()).unwrap();
    assert_eq!(result["lanes"], json!(4), "{result}");
}

/// The binary evaluates one or four points at a time; two and eight, which the
/// library's own tests run the lane code at, are refused like any other count.
#[test]
fn an_unsupported_width_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    for lanes in ["2", "3", "8"] {
        let output = common::vibegraph(tmp.path(), tmp.path())
            .args(["integrate", "proc_card.dat", "--lanes", lanes])
            .output()
            .expect("spawn vibegraph");
        assert!(!output.status.success(), "--lanes {lanes} was accepted");
        let stderr = common::stderr_of(&output);
        assert!(stderr.contains("give 1 or 4"), "--lanes {lanes}: {stderr}");
    }
}
