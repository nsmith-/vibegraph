//! MadEvent's cross sections on fixed-energy cards this crate refuses, and on
//! controls it agrees on, through the shipped binary; the proton rows are in
//! `cli_refused_card_sigma_proton.rs`. The tables are written by
//! `validation/madgraph/gen_refused_card_sigma.sh`, whose header says what each
//! row is; [`refused_cards`] says how a row is checked and what flips it.

#[path = "../../vibegraph-lib/tests/common/seeds.rs"]
mod seeds;

mod common;
#[path = "common/refused_cards.rs"]
mod refused_cards;

use refused_cards::{Table, Today};

const SINGLE: &str = "identical_decay_pairing=single";

/// `$ z` on the decay of a chain, and `$ w+` on the core of a chain whose
/// positron sits in the decay in one pairing and in the core in the other, at
/// `cut_decays = F`.
///
/// MadEvent keeps one pairing, which is this crate's `single` mode. Its default
/// keeps both and their interference, 0.8% above on the card with and without its
/// `$`, so in the default mode the two must stay apart.
#[test]
fn onshell_veto_chain_rows() {
    let table = Table::load("onshell_veto_chain_sigma_reference.json");
    for (vetoed, full) in [("zh_h4l_veto", "zh_h4l"), ("zev_veto", "zev")] {
        assert!(table.madevent(vetoed).0 < 0.05 * table.madevent(full).0);
    }
    table.check(&[
        (
            "zh_h4l_veto",
            "",
            Today::Refuses("is on the decay 'h > e+ e- mu+ mu-', which is not supported"),
        ),
        ("zh_h4l", "", Today::Agrees { target_rel: 2e-3 }),
        ("zev_veto", "", Today::Deviates { target_rel: 2e-3 }),
        ("zev_veto", SINGLE, Today::Agrees { target_rel: 3e-3 }),
        ("zev", SINGLE, Today::Agrees { target_rel: 3e-3 }),
        ("zev", "", Today::Deviates { target_rel: 3e-3 }),
    ]);
}

/// A decay of a particle its process does not have, which MadGraph drops. Applied to
/// the top's W it would lower the cross section by the branching ratio, a ninth.
#[test]
fn dropped_decay_rows() {
    let table = Table::load("dropped_decay_sigma_reference.json");
    table.check(&[("ttx_dropped_w", "", Today::Agrees { target_rel: 1e-3 })]);
}
