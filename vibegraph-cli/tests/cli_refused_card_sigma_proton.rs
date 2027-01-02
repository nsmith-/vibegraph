//! MadEvent's cross sections on proton cards this crate refuses, and on controls
//! it agrees on, through the shipped binary. The tables are written by
//! `validation/madgraph/gen_refused_card_sigma.sh`, whose header says what each
//! row is; [`refused_cards`] says how a row is checked and what flips it.

#[path = "../../vibegraph-lib/tests/common/seeds.rs"]
mod seeds;

mod common;
#[path = "common/refused_cards.rs"]
mod refused_cards;

use refused_cards::{pull, Table, Today};

const NO_FLOOR: &str = "has no lower bound on ŝ";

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
        ("w_mmnl_ptl0", Today::Refuses(NO_FLOOR)),
        ("w_mmnl_ptl1", Today::Agrees { target_rel: 1e-3 }),
        ("znunu_nocut", Today::Refuses(NO_FLOOR)),
        ("znunu_0j1j_mlm", Today::Refuses(NO_FLOOR)),
        ("znunu_1j_mlm", Today::Agrees { target_rel: 2e-3 }),
        ("ee_photon_nocut", Today::NoCrossSection(NO_FLOOR)),
    ]);
}

/// One card with a missing-ET minimum and one with photon isolation. The
/// decisions themselves are pinned point by point in
/// `vibegraph-lib/tests/cut_decisions.rs`; these see whether a point the cut
/// rejects also leaves the integral.
#[test]
fn met_and_isolation_rows() {
    let table = Table::load("met_isolation_sigma_reference.json");
    // A cut read from the card and never applied integrates to the control. The
    // isolated card differs from its own by 1.4%.
    for (on, off) in [("wj_met40", "wj_met0"), ("ajj_iso", "ajj_draj")] {
        assert!(pull(table.madevent(on), table.madevent(off)).abs() > 5.0);
    }
    table.check(&[
        ("wj_met40", Today::Refuses("activates cut 'misset'")),
        ("wj_met0", Today::Agrees { target_rel: 2e-3 }),
        ("ajj_iso", Today::Refuses("activates cut 'ptgmin'")),
        ("ajj_draj", Today::Agrees { target_rel: 4e-3 }),
    ]);
}
