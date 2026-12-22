//! `generate --reweight-card` on a decay-chain card whose `cut_decays = F`
//! exemption is pairing-weighted (identical quarks in the core and in the
//! decay), at fixed-energy gluon beams.
//!
//! Hermetic. The event weight there is `|M|² · F`, `F` the share of the
//! pairings whose filters accept the event, and each ratio is that whole
//! weight's; what its values are is the reweighting engine's per-event oracle's
//! business. This pins what a run does with such a card: every such event lists
//! identical quarks under different mothers, so MadGraph's default ratio (in
//! each event's own helicity) is refused with the way to the helicity-summed
//! one named, and that one runs and writes every hypothesis's weight. At a
//! fixed scale, so the generation's audit of every event's card-point weight
//! `|M|² · F` against the integrand's reads the matrix element and the share
//! alone. Mutation: taking the card's share on the complement of the event's
//! mask fails that audit.

mod common;

use std::path::Path;

use common::{fixed_beams, stderr_of, vibegraph};

const LAUNCHES: &str = "\
launch --rwgt_name=wz
 set DECAY 23 4.0
launch --rwgt_name=nominal
";

/// Each event's `XWGTUP` and its `<wgt id='…'>` values, in file order.
fn weights(path: &Path) -> Vec<(f64, Vec<(String, f64)>)> {
    let text = std::fs::read_to_string(path).unwrap();
    text.split("<event>")
        .skip(1)
        .map(|body| {
            let head = body.lines().find(|l| !l.trim().is_empty()).unwrap();
            let xwgtup: f64 = head.split_whitespace().nth(2).unwrap().parse().unwrap();
            let wgts = body
                .lines()
                .filter_map(|l| l.trim().strip_prefix("<wgt id='"))
                .map(|rest| {
                    let (id, rest) = rest.split_once("'>").unwrap();
                    let value = rest.trim_end_matches("</wgt>").trim().parse().unwrap();
                    (id.to_string(), value)
                })
                .collect();
            (xwgtup, wgts)
        })
        .collect()
}

#[test]
fn cli_a_pairing_weighted_card_is_reweighted_helicity_summed() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    std::fs::write(
        dir.join("proc_card.dat"),
        "import model sm\ngenerate g g > z u u~, z > u u~\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("run_card.dat"),
        format!(
            "{}  F = cut_decays\n  20.0 = ptj\n  5.0 = etaj\n  0.4 = drjj\n  \
             True = fixed_ren_scale\n  91.188 = scale\n",
            fixed_beams(250.0, 250.0)
        ),
    )
    .unwrap();
    let integrate = vibegraph(dir, dir)
        .arg("--no-network")
        .arg("integrate")
        .arg(dir.join("proc_card.dat"))
        .arg("--run-card")
        .arg(dir.join("run_card.dat"))
        .arg("--out")
        .arg(dir.join("grid"))
        .args(["--fixed-budget", "--neval", "2000", "--niter", "2"])
        .output()
        .expect("spawn vibegraph");
    assert!(integrate.status.success(), "{}", stderr_of(&integrate));
    let grid = dir.join("grid").join("grid.bin.zst");

    let generate = |name: &str, card: &str| {
        let rw = dir.join(format!("{name}.dat"));
        std::fs::write(&rw, card).unwrap();
        let lhe = dir.join(format!("{name}.lhe"));
        let out = vibegraph(dir, dir)
            .arg("--no-network")
            .arg("generate")
            .arg(&grid)
            .args(["--seed", "7", "--nevents", "200"])
            .arg("--reweight-card")
            .arg(&rw)
            .arg("-o")
            .arg(&lhe)
            .output()
            .expect("spawn vibegraph");
        (out.status.success(), stderr_of(&out), lhe)
    };

    let (ok, log, lhe) = generate("default", LAUNCHES);
    assert!(!ok, "the per-event-helicity ratio must be refused:\n{log}");
    assert!(
        log.contains("under different mothers") && log.contains("change helicity False"),
        "{log}"
    );
    assert!(!lhe.exists(), "no event file is written");

    let (ok, log, lhe) = generate("summed", &format!("change helicity False\n{LAUNCHES}"));
    assert!(ok, "{log}");
    let events = weights(&lhe);
    assert!(events.len() >= 200, "{} events", events.len());
    let mut moved = 0;
    for (xwgtup, w) in &events {
        let ids: Vec<&str> = w.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids, ["wz", "nominal"]);
        assert!(
            (w[1].1 / xwgtup - 1.0).abs() < 1e-7,
            "the no-op launch's weight {} is not the event's {xwgtup}",
            w[1].1
        );
        assert!(w[0].1 > 0.0 && w[0].1.is_finite(), "{w:?}");
        moved += usize::from(w[0].1 != w[1].1);
    }
    assert!(
        moved * 10 > events.len() * 9,
        "the width moves {moved} of {} events",
        events.len()
    );
}
