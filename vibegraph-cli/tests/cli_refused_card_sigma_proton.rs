//! MadEvent's cross sections on proton cards, most of which this crate agrees on
//! and a few of which it refuses, through the shipped binary. The tables are written by
//! `validation/madgraph/gen_refused_card_sigma.sh`, whose header says what each
//! row is; [`refused_cards`] says how a row is checked and what flips it.

#[path = "../../vibegraph-lib/tests/common/seeds.rs"]
mod seeds;

mod common;
#[path = "common/refused_cards.rs"]
mod refused_cards;

use refused_cards::{pull, Table, Today};

const DIVERGES: &str = "the massless a that carries all of ŝ makes the cross section diverge";

/// The lower end of the proton `τ` draw: an `mmnl` window with no lepton pT cut,
/// a resonance with no cut at all, and an MLM sum one of whose lines the cuts
/// zero.
#[test]
fn shat_floor_rows() {
    let table = Table::load("shat_floor_sigma_reference.json");
    // A soft lepton costs 1e-4 of the window, so the two cards are one cross
    // section at this precision: a floor of the wrong size on the first shows
    // against the second as well.
    let (open, cut) = (table.madevent("w_mmnl_ptl0"), table.madevent("w_mmnl_ptl1"));
    assert!(pull(open, cut).abs() < 3.0);
    // Every point of the 0-jet line fails `htjmin`, so the sum is the 1-jet line.
    for run in &table.rows["znunu_0j1j_mlm"].runs {
        assert_eq!(run.lines["P0_qq_vlvl"].value, 0.0);
    }
    let (sum, line) = (
        table.madevent("znunu_0j1j_mlm"),
        table.madevent("znunu_1j_mlm"),
    );
    assert!(pull(sum, line).abs() < 3.0);

    table.check(&[
        ("w_mmnl_ptl0", "", Today::Agrees { target_rel: 1e-3 }),
        ("w_mmnl_ptl1", "", Today::Agrees { target_rel: 1e-3 }),
        ("znunu_nocut", "", Today::Agrees { target_rel: 1e-3 }),
        ("znunu_0j1j_mlm", "", Today::Agrees { target_rel: 1e-3 }),
        ("znunu_1j_mlm", "", Today::Agrees { target_rel: 2e-3 }),
        ("ee_photon_nocut", "", Today::NoCrossSection(DIVERGES)),
    ]);
}

/// Two cards with a missing-ET minimum, the second counting a neutralino beside the
/// neutrinos (`pdgs_as_neutrinos`), and one with photon isolation. The
/// decisions themselves are pinned point by point in
/// `vibegraph-lib/tests/cut_decisions.rs`; these see whether a point the cut
/// rejects also leaves the integral.
#[test]
fn met_and_isolation_rows() {
    let table = Table::load("met_isolation_sigma_reference.json");
    // A cut read from the card and never applied integrates to the control. The
    // isolated card differs from its own by 1.4%.
    for (on, off) in [
        ("wj_met40", "wj_met0"),
        ("n1n1j_met100", "n1n1j_met0"),
        ("ajj_iso", "ajj_draj"),
    ] {
        assert!(pull(table.madevent(on), table.madevent(off)).abs() > 5.0);
    }
    table.check(&[
        ("wj_met40", "", Today::Agrees { target_rel: 2e-3 }),
        ("wj_met0", "", Today::Agrees { target_rel: 2e-3 }),
        ("n1n1j_met100", "", Today::Agrees { target_rel: 1e-3 }),
        ("n1n1j_met0", "", Today::Agrees { target_rel: 1e-3 }),
        // Another code listed, and the neutralino would be left out of the sum.
        (
            "n1n1j_met100",
            "pdgs_as_neutrinos=52",
            Today::Refuses("(PDG 1000022), which the cut would leave out"),
        ),
        ("ajj_iso", "", Today::Agrees { target_rel: 4e-3 }),
        ("ajj_draj", "", Today::Agrees { target_rel: 4e-3 }),
    ]);
}

/// Cards on which the `smin` MadEvent prints exceeds what the cuts admit. It is the
/// scale of MadEvent's `τ` map and no cut, so the two integrate alike where MadEvent
/// draws enough points below it. Cut at that scale the first card comes out far lower.
///
/// On the other two cards MadEvent does not: its seeds average 0.6% and 1.2% below the
/// same runs with `smin` held under the cuts' bound. The table's rows are those runs,
/// and it keeps the stock ones beside them.
#[test]
fn smin_above_cuts_rows() {
    let table = Table::load("smin_above_cuts_sigma_reference.json");
    table.check(&[
        ("ee_misset_neg", "", Today::Agrees { target_rel: 2e-3 }),
        (
            "ee_misset_neg",
            "dsqrt_shat=40",
            Today::Deviates { target_rel: 2e-3 },
        ),
        ("wj_rank_mixed", "", Today::Agrees { target_rel: 2e-3 }),
        (
            "wj_rank_mixed",
            "dsqrt_shat=300",
            Today::Deviates { target_rel: 2e-3 },
        ),
        ("hbb_pdg_three", "", Today::Agrees { target_rel: 2e-3 }),
    ]);
}

/// Two process lines with a `$` list each. The second line has no diagram its own
/// list marks, so it keeps the Z the first one loses: the first list applied to
/// both lines lowers σ by more than a hundred standard errors.
#[test]
fn onshell_veto_list_rows() {
    let table = Table::load("onshell_veto_lists_sigma_reference.json");
    let both = table.madevent("dy_two_lists");
    let (uu, dd, dd_noz) = (
        table.madevent("dy_uu_noz"),
        table.madevent("dy_dd_noh"),
        table.madevent("dy_dd_noz"),
    );
    let sum = |a: (f64, f64), b: (f64, f64)| (a.0 + b.0, a.1.hypot(b.1));
    assert!(pull(both, sum(uu, dd)).abs() < 3.0);
    assert!(pull(both, sum(uu, dd_noz)).abs() > 100.0);
    table.check(&[
        ("dy_two_lists", "", Today::Agrees { target_rel: 1e-3 }),
        ("dy_uu_noz", "", Today::Agrees { target_rel: 1e-3 }),
        ("dy_dd_noh", "", Today::Agrees { target_rel: 1e-3 }),
        ("dy_dd_noz", "", Today::Agrees { target_rel: 1e-3 }),
    ]);
}
