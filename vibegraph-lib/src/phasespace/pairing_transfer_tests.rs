//! The transfer bound a channel is built with, where the cuts depend on which legs a
//! decay produced.
//!
//! `g b > b g z, z > b b~` under `F = cut_decays` has two pairings, one per final-state
//! `b` the `Z` can have decayed to, and each exempts its own products. A diagram's
//! channel must carry the bounds of its own pairing: with `ptj = 20` and `ptb = 5`, the
//! gluon holds a line to `400 GeV²`, the `b` radiated with it to `25 GeV²`, and a decay
//! product to nothing. The bounds here are those numbers, written out, not read from
//! the compiled cuts.
//!
//! What this cannot see: which lines a diagram's decay chain forces on shell, which both
//! sides read from `forced_lines`.

use super::maps::{ChannelBounds, MapChoices, PairOrder, RungOrder, SplitAngle, TauMap};
use crate::cuts::{forced_lines, Cuts, ExternalLeg, ForcedResonances};
use crate::diagrams::diagram::Diagram;
use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use crate::runcard::RunCard;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::EvaluatedModel;

/// `cuts`, except that a single leg's transfer bound is `bound(slots)`, and that the
/// channel must ask for it with its own diagram's decay `products`.
struct Stated<'a> {
    cuts: &'a Cuts,
    products: u64,
    bound: &'a dyn Fn(u64) -> Option<f64>,
}

impl ChannelBounds for Stated<'_> {
    fn spacelike_floor(&self) -> f64 {
        self.cuts.spacelike_floor()
    }
    fn timelike_floor(&self, slots: u64) -> f64 {
        self.cuts.timelike_floor(slots)
    }
    fn energy_floor(&self, slots: u64) -> f64 {
        self.cuts.energy_floor(slots)
    }
    fn single_leg_transfer_bound(&self, slots: u64, products: u64) -> Option<f64> {
        assert_eq!(products, self.products, "the products the channel names");
        (self.bound)(slots)
    }
    fn bwcutoff(&self) -> f64 {
        self.cuts.bwcutoff()
    }
    fn tau_range(&self, s: f64) -> (f64, f64) {
        self.cuts.tau_range(s)
    }
    fn upper_multijet_ht_bound(&self) -> Option<f64> {
        self.cuts.upper_multijet_ht_bound()
    }
}

#[test]
fn a_channel_reads_its_own_pairings_transfer_bounds() {
    let model = sm_model(SMRestrict::Default);
    let evaluated = EvaluatedModel::from_model(model.clone());
    let card =
        parse_proc_card("generate g b > b g z, z > b b~", &ParsingOptions::default()).unwrap();
    let diagrams: Vec<Diagram> = generate_from_proc_card(&card, &model)
        .unwrap()
        .into_iter()
        .flat_map(|s| s.diagrams)
        .collect();
    let mb = evaluated.mass(diagrams[0].legs[1].particle);
    let legs = [
        ExternalLeg::incoming(21, 0.0),
        ExternalLeg::incoming(5, mb),
        ExternalLeg::outgoing(5, mb),
        ExternalLeg::outgoing(21, 0.0),
        ExternalLeg::outgoing(5, mb),
        ExternalLeg::outgoing(-5, mb),
    ];
    let run_card =
        RunCard::parse("F = cut_decays\n20 = ptj\n5 = ptb\n").expect("the run card parses");
    let cuts = Cuts::compile_with(
        &run_card,
        &legs,
        &ForcedResonances::of(&diagrams, &evaluated),
    )
    .unwrap();
    assert!(cuts.is_pairing_weighted());
    assert_eq!(
        cuts.spacelike_floor(),
        400.0,
        "the gluon's, in each pairing"
    );

    const B1: u64 = 0b0001;
    const GLUON: u64 = 0b0010;
    const B2: u64 = 0b0100;
    const BBAR: u64 = 0b1000;
    let choices = MapChoices {
        split_angle: SplitAngle::SoftAll,
        tau: TauMap::InverseSquare,
        rung_order: RungOrder::Derived,
        pair_order: PairOrder::Ordered,
    };
    let mut per_pairing = [0usize; 2];
    let (mut unlike_weakest, mut unlike_unbounded) = (0, 0);
    for (i, diagram) in diagrams.iter().enumerate() {
        let products = forced_lines(diagram, &evaluated)
            .iter()
            .fold(0u64, |m, l| m | l.slots);
        let core = match products {
            p if p == B2 | BBAR => B1,
            p if p == B1 | BBAR => B2,
            p => panic!("diagram {i}: the Z's products are {p:#b}"),
        };
        per_pairing[usize::from(core == B2)] += 1;
        let built = |bounds: &dyn ChannelBounds| {
            choices
                .channel(diagram, &evaluated, 500.0, bounds)
                .map_key()
        };
        let stated = |bound: &dyn Fn(u64) -> Option<f64>| {
            built(&Stated {
                cuts: &cuts,
                products,
                bound,
            })
        };

        let own = stated(&|slots| match slots {
            GLUON => Some(400.0),
            s if s == core => Some(25.0),
            s if s.count_ones() == 1 => Some(0.0),
            _ => None,
        });
        assert_eq!(built(&cuts), own, "diagram {i}: its own pairing's bounds");

        // The weakest bounds over the pairings, where either `b` may be a product, and
        // no bound at all: what a channel with no pairing of its own would carry.
        let weakest = stated(&|slots| match slots {
            GLUON => Some(400.0),
            s if s.count_ones() == 1 => Some(0.0),
            _ => None,
        });
        unlike_weakest += usize::from(own != weakest);
        unlike_unbounded += usize::from(own != stated(&|_| None));
    }
    assert!(per_pairing.iter().all(|&n| n > 0), "{per_pairing:?}");
    assert!(
        unlike_weakest > 0,
        "no channel tells its bounds from the weakest"
    );
    assert!(
        unlike_unbounded > 0,
        "no channel tells its bounds from none"
    );
}
