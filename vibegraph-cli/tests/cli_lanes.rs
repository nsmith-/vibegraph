//! `integrate --lanes`: the width is reported in the result object and
//! recorded in the artifact, and apart from that record the artifact a run
//! writes is the same bytes at every width and pool size.
//!
//! The fixed-beam integrand evaluates a lane group one point at a time, so a
//! different artifact would mean the batching moved a draw, a point's state or
//! a sum. Needs only the interned SM model.

mod common;

use std::path::Path;

use serde_json::{json, Value};
use vibegraph::artifact::IntegrateArtifact;

/// A multichannel fixed-energy process, so the driver batches several blocks
/// whose budgets leave padded groups.
const PROCESS: &str = "e+ e- > u u~ g";
const EBEAM: f64 = 45.6;

/// The artifact's bytes with its recorded lane width cleared, the width it
/// recorded, and the result object of one run at `lanes` on `threads` threads.
fn run(dir: &Path, lanes: &str, threads: &str) -> (Vec<u8>, Option<u32>, Value) {
    let proc_card = dir.join("proc_card.dat");
    let run_card = dir.join("run_card.dat");
    std::fs::write(&proc_card, format!("import model sm\ngenerate {PROCESS}\n")).unwrap();
    std::fs::write(&run_card, common::fixed_beams(EBEAM, EBEAM)).unwrap();
    let out = dir.join(format!("out-{lanes}-{threads}"));
    let output = common::vibegraph(dir, dir)
        .arg("integrate")
        .arg(&proc_card)
        .arg("--run-card")
        .arg(&run_card)
        .arg("--out")
        .arg(&out)
        .args(["--fixed-budget", "--neval", "3001", "--niter", "3"])
        .args([
            "--seed",
            "7",
            "--lanes",
            lanes,
            "-j",
            threads,
            "--output-ldjson",
        ])
        .output()
        .expect("spawn vibegraph");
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

#[test]
fn every_lane_width_writes_the_scalar_artifact_and_records_its_width() {
    let tmp = tempfile::tempdir().unwrap();
    let (scalar, recorded, result) = run(tmp.path(), "1", "1");
    assert_eq!(result["lanes"], json!(1));
    assert_eq!(recorded, None, "one lane is recorded as no width");
    for lanes in ["2", "4", "8"] {
        for threads in ["1", "4"] {
            let (bytes, recorded, result) = run(tmp.path(), lanes, threads);
            let width: u32 = lanes.parse().unwrap();
            assert_eq!(result["lanes"], json!(width));
            assert_eq!(recorded, Some(width));
            assert!(
                bytes == scalar,
                "--lanes {lanes} -j {threads} wrote another artifact"
            );
        }
    }
}

#[test]
fn inspect_reports_the_recorded_width() {
    let tmp = tempfile::tempdir().unwrap();
    run(tmp.path(), "4", "1");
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

#[test]
fn an_unsupported_width_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let output = common::vibegraph(tmp.path(), tmp.path())
        .args(["integrate", "proc_card.dat", "--lanes", "3"])
        .output()
        .expect("spawn vibegraph");
    assert!(!output.status.success());
    let stderr = common::stderr_of(&output);
    assert!(stderr.contains("give 1, 2, 4 or 8"), "{stderr}");
}
