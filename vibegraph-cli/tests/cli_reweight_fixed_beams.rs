//! `generate --reweight-card` at fixed-energy beams under the clustering scale,
//! whose strong coupling differs event by event and is read in an integration
//! configuration drawn apart from the channel an event was sampled in.
//!
//! Hermetic. `generate` refuses a file whose card-point `|M|²`, taken at the
//! event's recorded `AQCDUP`, is not the integrand's on every event; these runs
//! read that audit's count back, and the no-op launch's weight against the
//! event's own. Mutation: labelling an event at its sampling channel's scale
//! (`FixedBeamIntegrand::select_event`) refuses all three files.
//!
//! What it cannot see: a coupling the record and the integrand both take wrongly,
//! which cancels in the audit, and the values of the moved hypotheses, which
//! `reweight_mg_oracle` compares with MadGraph's.

mod common;

use common::{fixed_beams, stderr_of, vibegraph};

/// Generate 200 reweighted events of `process` and check the audit and weights.
fn reweights_cleanly(process: &str, ratio: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    std::fs::write(
        dir.join("proc_card.dat"),
        format!("import model sm\ngenerate {process}\n"),
    )
    .unwrap();
    std::fs::write(
        dir.join("run_card.dat"),
        format!(
            "{}  T = cut_decays\n  20.0 = ptj\n  5.0 = etaj\n  0.4 = drjj\n",
            fixed_beams(250.0, 250.0)
        ),
    )
    .unwrap();
    std::fs::write(
        dir.join("reweight_card.dat"),
        format!(
            "change helicity {ratio}\nlaunch --rwgt_name=wz\n set DECAY 23 4.0\n\
             launch --rwgt_name=nominal\n"
        ),
    )
    .unwrap();
    let run = |args: &[&str]| {
        let out = vibegraph(dir, dir)
            .arg("--no-network")
            .args(args)
            .output()
            .expect("spawn vibegraph");
        assert!(out.status.success(), "{process}: {}", stderr_of(&out));
        stderr_of(&out)
    };
    run(&[
        "integrate",
        "proc_card.dat",
        "--run-card",
        "run_card.dat",
        "--out",
        "grid",
        "--fixed-budget",
        "--neval",
        "2000",
        "--niter",
        "2",
    ]);
    let log = run(&[
        "generate",
        "grid/grid.bin.zst",
        "--seed",
        "7",
        "--nevents",
        "200",
        "--reweight-card",
        "reweight_card.dat",
        "-o",
        "events.lhe",
    ]);
    assert!(
        log.contains("beyond 1e-9: 0; flavour mismatches: 0"),
        "{log}"
    );

    let text = std::fs::read_to_string(dir.join("events.lhe")).unwrap();
    let mut couplings = std::collections::BTreeSet::new();
    let mut events = 0;
    for body in text.split("<event>").skip(1) {
        let head = body.lines().find(|l| !l.trim().is_empty()).unwrap();
        let fields: Vec<&str> = head.split_whitespace().collect();
        let xwgtup: f64 = fields[2].parse().unwrap();
        couplings.insert(fields[5].to_string());
        let nominal = body.split("<wgt id='nominal'>").nth(1).unwrap();
        let nominal: f64 = nominal
            .split("</wgt>")
            .next()
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        assert!(
            (nominal / xwgtup - 1.0).abs() < 1e-7,
            "{process}: the no-op launch weighs {nominal}, the event {xwgtup}"
        );
        events += 1;
    }
    assert!(events >= 200, "{process}: {events} events");
    assert!(
        couplings.len() * 2 > events,
        "{process}: {} couplings over {events} events",
        couplings.len()
    );
}

#[test]
fn cli_a_clustered_scale_decay_chain_is_reweighted() {
    reweights_cleanly("g g > z u u~, z > e+ e-", "False");
}

/// Identical quarks in the core and in the decay, which only the
/// helicity-summed ratio serves.
#[test]
fn cli_a_clustered_scale_identical_particle_chain_is_reweighted() {
    reweights_cleanly("g g > z u u~, z > u u~", "False");
}

/// No decay, and the ratio in each event's own helicity.
#[test]
fn cli_a_clustered_scale_event_is_reweighted_in_its_own_helicity() {
    reweights_cleanly("g g > z u u~", "True");
}
