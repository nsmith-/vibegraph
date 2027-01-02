//! `integrate` gives up early on a card whose cuts reject every point, under a
//! convergence target, with the refusal a completed run gives.
//!
//! The card is `e+ e- > mu+ mu-` at `√s = 91.2 GeV` with `ptl = 50 GeV`, which
//! no muon can reach. Hermetic: the built-in SM, fixed-energy beams.
//!
//! It cannot see whether the rule spares a card with a rare passing point; the
//! library's window integrands pin that, where the rate is exact.

mod common;

use common::fixed_beams;

#[test]
fn a_target_run_no_point_of_which_passes_is_refused_before_its_caps() {
    let tmp = tempfile::tempdir().unwrap();
    let proc_path = tmp.path().join("proc_card.dat");
    let run_path = tmp.path().join("run_card.dat");
    std::fs::write(&proc_path, "import model sm\ngenerate e+ e- > mu+ mu-\n").unwrap();
    std::fs::write(
        &run_path,
        format!("{}  50.0 = ptl\n", fixed_beams(45.6, 45.6)),
    )
    .unwrap();
    let output = common::vibegraph_ambient()
        .arg("integrate")
        .arg(&proc_path)
        .arg("--run-card")
        .arg(&run_path)
        .arg("--out")
        .arg(tmp.path().join("out"))
        .args(["--target-rel", "0.01", "--neval", "4000"])
        .args(["--max-iters", "100", "--seed", "20261104"])
        .output()
        .expect("spawn vibegraph");
    let stderr = common::stderr_of(&output);
    assert!(!output.status.success(), "accepted:\n{stderr}");
    for needle in [
        "giving up after iteration 35",
        "has zero weight",
        "none passed the cuts",
        "no artifact was written",
    ] {
        assert!(stderr.contains(needle), "no {needle:?} in:\n{stderr}");
    }
    assert!(!tmp.path().join("out").join("grid.bin.zst").exists());
}
