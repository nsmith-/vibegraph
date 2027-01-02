//! What the binary says about a decay that is dropped because the process it is written
//! under does not have its particle, and about a card whose lines become equal by it.
//!
//! Which decays are dropped is compared with MadGraph in
//! `vibegraph-lib/tests/decay_chain_census.rs`, a cross section in
//! `cli_refused_card_sigma.rs`. This file cannot see either being wrong.

mod common;

/// Whether `enumerate` takes the SM card `text`, and what it says.
fn enumerate(text: &str) -> (bool, String) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("proc_card.dat"), text).unwrap();
    let output = common::vibegraph(dir.path(), dir.path())
        .args(["enumerate", "proc_card.dat", "--out", "out"])
        .output()
        .expect("spawn vibegraph");
    (output.status.success(), common::stderr_of(&output))
}

fn warnings_in(stderr: &str) -> Vec<&str> {
    stderr.lines().filter(|l| l.contains("WARN")).collect()
}

#[test]
fn a_dropped_decay_is_named_with_the_parentheses_that_keep_it() {
    let cases: [(&str, &[&str]); 5] = [
        (
            "generate e+ e- > t t~, t > w+ b, w+ > e+ ve, t~ > w- b~",
            &[
                "'w+ > e+ ve'",
                "is dropped for W+",
                "(t > w+ b, w+ > e+ ve)",
            ],
        ),
        // Inside parentheses, with decays of its own.
        (
            "generate e+ e- > t t~, (t > w+ b, w+ > ta+ vt, ta+ > vt~ e+ ve)",
            &[
                "'ta+ > vt~ e+ ve'",
                "is dropped for ta+",
                "(w+ > ta+ vt, ta+ > vt~ e+ ve)",
            ],
        ),
        (
            "generate e+ e- > t t~, t > w+ b, (w+ > ta+ vt, ta+ > vt~ e+ ve)",
            &[
                "is dropped for W+",
                "(t > w+ b, (w+ > ta+ vt, ta+ > vt~ e+ ve))",
            ],
        ),
        // One particle of a label; nothing in the line decays into it.
        (
            "define wz = w+ z\ngenerate e+ e- > w+ w-, wz > l+ l- vl vl~",
            &[
                "is dropped for Z",
                "no final state of 'e+ e- > w+ w-' has it",
            ],
        ),
        // MadGraph says nothing about a particle only the beams hold.
        (
            "generate t t~ > z g, t > w+ b",
            &[
                "'t > w+ b'",
                "is dropped for t",
                "MadGraph ignores it too, without saying so",
            ],
        ),
    ];
    for (card, phrases) in cases {
        let (ok, stderr) = enumerate(card);
        assert!(ok, "{card}: {stderr}");
        let warned = warnings_in(&stderr);
        assert_eq!(warned.len(), 1, "{card}: {warned:#?}");
        for phrase in phrases {
            assert!(warned[0].contains(phrase), "{card}: {phrase}: {warned:#?}");
        }
    }
    let nested = "generate e+ e- > t t~, (t > w+ b, w+ > e+ ve), t~ > w- b~";
    let (ok, stderr) = enumerate(nested);
    assert!(ok && warnings_in(&stderr).is_empty(), "{stderr}");
    // Two levels without their parentheses: both decays, a warning each.
    let (ok, stderr) = enumerate("generate e+ e- > t t~, t > w+ b, w+ > ta+ vt, ta+ > vt~ e+ ve");
    assert!(ok, "{stderr}");
    let warned = warnings_in(&stderr);
    assert_eq!(warned.len(), 2, "{warned:#?}");
    assert!(warned[0].contains("is dropped for W+") && warned[1].contains("is dropped for ta+"));
}
