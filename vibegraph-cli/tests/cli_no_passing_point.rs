//! `integrate` gives up early on a card none of whose points has passed the cuts,
//! with the refusal a completed run gives and the number of points it tried.
//!
//! The card is `e+ e- > mu+ mu-` at `√s = 91.2 GeV`, with a `ptl` no muon can
//! reach or one a hair under the beam energy. Hermetic: the built-in SM,
//! fixed-energy beams.
//!
//! It cannot see how often the rule ends a run that had a passing point to come;
//! the library's window integrands measure that, where the rate is exact.

mod common;

use common::fixed_beams;

/// `integrate` the card with `ptl` and `budget`, which must be refused with
/// every one of `needles` in its log and no artifact.
fn assert_gives_up(ptl: &str, budget: &[&str], needles: &[&str]) {
    let tmp = tempfile::tempdir().unwrap();
    let proc_path = tmp.path().join("proc_card.dat");
    let run_path = tmp.path().join("run_card.dat");
    std::fs::write(&proc_path, "import model sm\ngenerate e+ e- > mu+ mu-\n").unwrap();
    std::fs::write(
        &run_path,
        format!("{}  {ptl} = ptl\n", fixed_beams(45.6, 45.6)),
    )
    .unwrap();
    let output = common::vibegraph_ambient()
        .arg("integrate")
        .arg(&proc_path)
        .arg("--run-card")
        .arg(&run_path)
        .arg("--out")
        .arg(tmp.path().join("out"))
        .args(["--neval", "4000", "--seed", "20261104"])
        .args(budget)
        .output()
        .expect("spawn vibegraph");
    let stderr = common::stderr_of(&output);
    assert!(!output.status.success(), "accepted:\n{stderr}");
    for needle in needles
        .iter()
        .chain(&["none passed the cuts", "no artifact was written"])
    {
        assert!(stderr.contains(needle), "no {needle:?} in:\n{stderr}");
    }
    assert!(!tmp.path().join("out").join("grid.bin.zst").exists());
}

#[test]
fn a_target_run_no_point_of_which_passes_is_refused_before_its_caps() {
    assert_gives_up(
        "50.0",
        &["--target-rel", "0.01", "--max-iters", "100"],
        &["giving up after iteration 35", "has zero weight"],
    );
}

/// About two points in 10⁴ pass this cut. Run to its end, this seed's four
/// iterations hold one kept point of weight, in the last; the run gives up
/// after the third, and says how many points it tried.
#[test]
fn a_point_that_would_pass_after_the_run_gives_up_is_not_waited_for() {
    assert_gives_up(
        "45.599999",
        &["--fixed-budget", "--niter", "4"],
        &[
            "giving up after iteration 3: none of the 12192 points drawn has weight",
            "every one of the 12192 points the integration evaluated has zero weight",
        ],
    );
}
