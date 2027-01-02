//! MadGraph's single pairing of identical particles across decays, selected by the run
//! card's `identical_decay_pairing = single`.
//!
//! A decay-chain card whose decays share a particle with each other or with the core
//! (`e+ e- > z z, z > e+ e-`, `g g > z u u~, z > u u~`) is enumerated here with every
//! pairing of those particles to the decays, and the identical-particle factor of the
//! full final state ([`identical-particles-across-decays`]). MadGraph keeps one pairing:
//! each decay's products sit on the legs that took its particle's place in the final
//! state (`Process.get_legs_with_decays`, `base_objects.py:3667`), its diagrams are the
//! core's glued to the decays' without moving a particle between blocks
//! (`HelasMatrixElement.insert_decay_chains`), and the subprocess is divided by
//! `identical_decay_chain_factor` (`helas_objects.py:4581`) instead.
//!
//! Single-pairing mode keeps the diagrams of that one pairing: those whose forced lines
//! carry the legs each decay's [`DecayOrigin::layout`] names, up to an exchange of whole
//! identical decays, which leaves a diagram in MadGraph's set. The cuts, the decay
//! windows and the `cut_decays = F` exemption then follow from the one pairing's forced
//! lines, as MadEvent reads them off its configuration 1 (`check_decay`,
//! `setcuts.f:961`).
//!
//! [`identical-particles-across-decays`]: https://github.com/nsmith-/vibegraph/blob/main/research/kb/process/identical-particles-across-decays.md

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::diagram::{DecayOrigin, Diagram, PropIdx};
use super::DiagramSet;
use crate::ufo::particles::ParticleId;

/// The run card's `identical_decay_pairing`: which pairings of identical particles
/// across a decay chain's decays the amplitude keeps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DecayPairing {
    /// `all`: every pairing, coherently, with the full final state's identical-particle
    /// factor.
    #[default]
    All,
    /// `single`: MadGraph's one pairing, with its `identical_decay_chain_factor`.
    Single,
}

impl DecayPairing {
    /// The value a run card spells, or `None` for any other.
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "all" => Some(DecayPairing::All),
            "single" => Some(DecayPairing::Single),
            _ => None,
        }
    }

    /// The run-card spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            DecayPairing::All => "all",
            DecayPairing::Single => "single",
        }
    }
}

/// The outgoing legs `prop` carries, bit `k` naming the `k`-th; zero for a spacelike
/// line.
fn carried(diagram: &Diagram, prop: PropIdx) -> u64 {
    let n_in = diagram.n_in;
    diagram.final_state_side(prop).map_or(0, |side| {
        side.iter()
            .filter(|l| l.0 >= n_in)
            .fold(0u64, |m, l| m | 1u64 << (l.0 - n_in))
    })
}

/// Whether every decay of `diagram` carries the legs MadGraph puts its products on, up
/// to an exchange of whole decays of the same particle: the diagram is one MadGraph
/// generates. True for a diagram without decays.
///
/// The exchange is what one diagram reached from two core diagrams looks like
/// (`e+ e- > z z, z > e+ e-`: the two Z lines trade blocks between the t- and u-channel
/// core diagrams), so each decay's particle is compared with its legs: a Z and a Higgs
/// trading blocks (`e+ e- > z h, z > b b~, h > b b~`) is a pairing MadGraph does not
/// generate.
pub(crate) fn in_madgraph_layout(diagram: &Diagram) -> bool {
    let decays = &diagram.provenance.decays;
    let particle = |o: &DecayOrigin| diagram.props[o.prop.0].particle;
    let mut carried: Vec<(ParticleId, u64)> = decays
        .iter()
        .map(|o| (particle(o), carried(diagram, o.prop)))
        .collect();
    let mut layout: Vec<(ParticleId, u64)> =
        decays.iter().map(|o| (particle(o), o.layout)).collect();
    carried.sort_unstable();
    layout.sort_unstable();
    carried == layout
}

/// One node of a decay chain as MadGraph's factor reads it: the core, or a decay.
struct Node {
    /// The decaying particle; `None` for the core.
    parent: Option<ParticleId>,
    /// The outgoing legs below this node.
    legs: u64,
    children: Vec<usize>,
}

/// `identical_decay_chain_factor` (`helas_objects.py:4581-4664`) of a set in MadGraph's
/// layout, read from its first diagram's decays: at a node with decays, the factorial
/// of each particle's count among the node's own legs, by particle and not by
/// polarization (`non_chain_factor`, L4605-4617), times the factorial of each group of
/// equal decays (`check_equal_decay_processes`, `helas_objects.py:5137`), times each
/// decay's own factor; at a node without decays, the factorial of each species' count,
/// a species being a particle with its polarization (`identical_particle_factor`,
/// `base_objects.py:3742`).
///
/// `e+ e- > z z, z > e+ e-` is 2 and `g g > z u u~, z > u u~` is 1, where the full
/// final state's factor is 4 for both.
pub(crate) fn madgraph_identical_factor(set: &DiagramSet) -> u64 {
    let n_in = set.particles_in.len();
    let n_out = set.particles_out.len();
    let all = if n_out == 64 {
        u64::MAX
    } else {
        (1u64 << n_out) - 1
    };
    let Some(diagram) = set.diagrams.first() else {
        return 1;
    };
    let mut nodes = vec![Node {
        parent: None,
        legs: all,
        children: Vec::new(),
    }];
    let mut origins: Vec<(u64, ParticleId)> = diagram
        .provenance
        .decays
        .iter()
        .map(|o| (o.layout, diagram.props[o.prop.0].particle))
        .collect();
    // Widest first, so a decay's parent is already placed: the narrowest node already
    // holding all of its legs.
    origins.sort_by_key(|&(legs, _)| std::cmp::Reverse(legs.count_ones()));
    for (legs, parent) in origins {
        let up = (0..nodes.len())
            .filter(|&k| nodes[k].legs & legs == legs)
            .min_by_key(|&k| nodes[k].legs.count_ones())
            .expect("the core holds every leg");
        nodes.push(Node {
            parent: Some(parent),
            legs,
            children: Vec::new(),
        });
        let k = nodes.len() - 1;
        nodes[up].children.push(k);
    }
    let own = |k: usize| {
        nodes[k]
            .children
            .iter()
            .fold(nodes[k].legs, |m, &c| m & !nodes[c].legs)
    };
    let species = |k: usize, with_polarization: bool| -> Vec<String> {
        let own = own(k);
        let mut out: Vec<String> = (0..n_out)
            .filter(|&l| own >> l & 1 == 1)
            .map(|l| {
                if with_polarization {
                    format!("{}{:?}", set.particles_out[l], set.polarizations[n_in + l])
                } else {
                    set.particles_out[l].clone()
                }
            })
            .collect();
        out.sort();
        out
    };
    // A decay's identity for `check_equal_decay_processes`: its particle, its own
    // products and its decays' identities.
    fn signature(k: usize, nodes: &[Node], species: &dyn Fn(usize, bool) -> Vec<String>) -> String {
        let mut children: Vec<String> = nodes[k]
            .children
            .iter()
            .map(|&c| signature(c, nodes, species))
            .collect();
        children.sort();
        format!(
            "{:?}:{:?}:{:?}",
            nodes[k].parent,
            species(k, true),
            children
        )
    }
    fn factorials<I: IntoIterator<Item = String>>(items: I) -> u64 {
        let mut counts: BTreeMap<String, u64> = BTreeMap::new();
        for item in items {
            *counts.entry(item).or_default() += 1;
        }
        counts.values().map(|&n| (1..=n).product::<u64>()).product()
    }
    fn factor(k: usize, nodes: &[Node], species: &dyn Fn(usize, bool) -> Vec<String>) -> u64 {
        if nodes[k].children.is_empty() {
            return factorials(species(k, true));
        }
        let own = factorials(species(k, false));
        let copies = factorials(
            nodes[k]
                .children
                .iter()
                .map(|&c| signature(c, nodes, species)),
        );
        let below: u64 = nodes[k]
            .children
            .iter()
            .map(|&c| factor(c, nodes, species))
            .product();
        own * copies * below
    }
    factor(0, &nodes, &species)
}

/// The sets of a card as `pairing` integrates them: unchanged under
/// [`DecayPairing::All`]; under [`DecayPairing::Single`], each decay-chain set reduced
/// to MadGraph's pairing ([`in_madgraph_layout`]) and given MadGraph's factor
/// ([`DiagramSet::madgraph_symmetry`]). A set without decays is unchanged in either
/// mode.
///
/// MadGraph's factor has one more branch, dividing identical decays by their parents'
/// polarizations (`helas_objects.py:4635-4648`). It is never reached here: the card
/// check refuses a polarized decaying particle (`Unsupported::DecayedPolarization`).
pub fn select_pairing(mut sets: Vec<DiagramSet>, pairing: DecayPairing) -> Vec<DiagramSet> {
    if pairing == DecayPairing::All {
        return sets;
    }
    for set in &mut sets {
        if !is_chain(set) {
            continue;
        }
        set.diagrams.retain(in_madgraph_layout);
        set.madgraph_symmetry = Some(1.0 / madgraph_identical_factor(set) as f64);
    }
    sets
}

/// [`DiagramSet::madgraph_symmetry`] again on sets an artifact recorded under
/// `pairing` (the field is not serialized). Under [`DecayPairing::Single`] every
/// diagram of a decay-chain set must be in MadGraph's layout; a set holding another
/// pairing was recorded under `all`, and is refused.
pub fn annotate_pairing(sets: &mut [DiagramSet], pairing: DecayPairing) -> Result<(), String> {
    if pairing == DecayPairing::All {
        return Ok(());
    }
    for set in sets.iter_mut() {
        if !is_chain(set) {
            continue;
        }
        if !set.diagrams.iter().all(in_madgraph_layout) {
            return Err(format!(
                "the run card records identical_decay_pairing = single, but the diagram set \
                 {} holds diagrams of every pairing of its identical particles, as \
                 identical_decay_pairing = all enumerates them; the artifact's sets and \
                 card disagree",
                set.label()
            ));
        }
        set.madgraph_symmetry = Some(1.0 / madgraph_identical_factor(set) as f64);
    }
    Ok(())
}

fn is_chain(set: &DiagramSet) -> bool {
    set.diagrams
        .first()
        .is_some_and(|d| !d.provenance.decays.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cuts::{Cuts, ForcedResonances};
    use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
    use crate::hadronic::{compile_class, process_external_legs};
    use crate::runcard::RunCard;
    use crate::ufo::sm::{sm_model, SMRestrict};
    use crate::ufo::EvaluatedModel;

    fn enumerate(process: &str) -> Vec<DiagramSet> {
        let card = parse_proc_card(process, &ParsingOptions::default()).unwrap();
        generate_from_proc_card(&card, &sm_model(SMRestrict::Default)).unwrap()
    }

    fn single(process: &str) -> Vec<DiagramSet> {
        select_pairing(enumerate(process), DecayPairing::Single)
    }

    #[test]
    fn the_run_card_values_parse() {
        assert_eq!(DecayPairing::parse("all"), Some(DecayPairing::All));
        assert_eq!(DecayPairing::parse(" Single "), Some(DecayPairing::Single));
        assert_eq!(DecayPairing::parse("one"), None);
        assert_eq!(DecayPairing::default(), DecayPairing::All);
        for p in [DecayPairing::All, DecayPairing::Single] {
            assert_eq!(DecayPairing::parse(p.as_str()), Some(p));
        }
    }

    /// `all` hands the sets back untouched.
    #[test]
    fn every_pairing_mode_changes_nothing() {
        let sets = enumerate("generate e+ e- > z z, z > e+ e-\n");
        let before: Vec<usize> = sets.iter().map(|s| s.diagrams.len()).collect();
        let after = select_pairing(sets, DecayPairing::All);
        assert_eq!(
            after.iter().map(|s| s.diagrams.len()).collect::<Vec<_>>(),
            before
        );
        assert!(after.iter().all(|s| s.madgraph_symmetry.is_none()));
    }

    /// `e+ e- > z z, z > e+ e-`: MadGraph's two diagrams of four, divided by 2, where
    /// the full final state is divided by 4; a set without decays is left alone.
    #[test]
    fn identical_decays_keep_madgraph_s_two_diagrams_and_its_factor_2() {
        let all = enumerate("generate e+ e- > z z, z > e+ e-\n");
        assert_eq!(all[0].diagrams.len(), 4);
        let sets = single("generate e+ e- > z z, z > e+ e-\n");
        assert_eq!(sets[0].diagrams.len(), 2);
        assert_eq!(sets[0].madgraph_symmetry, Some(0.5));
        let plain = single("generate e+ e- > mu+ mu- mu+ mu-\n");
        assert!(plain.iter().all(|s| s.madgraph_symmetry.is_none()));
    }

    /// `g g > z u u~, z > u u~` at `cut_decays = F`: one pairing, so a plain filter
    /// (not pairing-weighted) exempting MadGraph's Z products, legs 0 and 1, and one
    /// window; MadGraph's factor is 1.
    #[test]
    fn one_pairing_is_a_plain_filter_exempting_madgraph_s_decay_legs() {
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let rc = RunCard::parse("False = cut_decays\n0.4 = drjj\n").unwrap();
        let legs_and_forced = |set: &DiagramSet| {
            let eval = compile_class(set, &model, &evaluated).unwrap();
            let legs = process_external_legs(&eval, &model, &evaluated);
            (legs, ForcedResonances::of(&set.diagrams, &evaluated))
        };
        let all = enumerate("generate g g > z u u~, z > u u~\n");
        let (legs, forced) = legs_and_forced(&all[0]);
        assert_eq!(forced.pairings().len(), 4);
        assert!(Cuts::compile_with(&rc, &legs, &forced)
            .unwrap()
            .is_pairing_weighted());

        let sets = single("generate g g > z u u~, z > u u~\n");
        let set = &sets[0];
        assert_eq!(set.madgraph_symmetry, Some(1.0));
        let (legs, forced) = legs_and_forced(set);
        assert_eq!(forced.pairings().len(), 1);
        assert_eq!(forced.patterns().len(), 1, "one window");
        assert_eq!(forced.decay_products(), 0b0011);
        let cuts = Cuts::compile_with(&rc, &legs, &forced).expect("IR-safe on one pairing");
        assert!(!cuts.is_pairing_weighted());
    }

    /// A set's layout moves with its legs: reordered, every diagram is still
    /// MadGraph's and the factor is unchanged.
    #[test]
    fn reordering_the_legs_keeps_the_layout() {
        let model = sm_model(SMRestrict::Default);
        let set = &single("generate g g > z u u~, z > u u~\n")[0];
        let reordered = set.with_final_order(&[2, 0, 3, 1], &model).unwrap();
        assert!(reordered.diagrams.iter().all(in_madgraph_layout));
        assert_eq!(reordered.madgraph_symmetry, set.madgraph_symmetry);
        assert_eq!(madgraph_identical_factor(&reordered), 1);
        // The every-pairing set, reordered, still holds the other pairings.
        let all = enumerate("generate g g > z u u~, z > u u~\n");
        let reordered = all[0].with_final_order(&[2, 0, 3, 1], &model).unwrap();
        assert_eq!(
            reordered
                .diagrams
                .iter()
                .filter(|d| in_madgraph_layout(d))
                .count(),
            set.diagrams.len()
        );
    }

    /// An artifact's sets are read back under its card's mode: single-pairing sets
    /// under `single`, and every-pairing sets refused under it.
    #[test]
    fn annotation_refuses_every_pairing_sets_under_single() {
        let mut all = enumerate("generate e+ e- > z z, z > e+ e-\n");
        annotate_pairing(&mut all, DecayPairing::All).unwrap();
        assert!(all[0].madgraph_symmetry.is_none());
        let why = annotate_pairing(&mut all, DecayPairing::Single).unwrap_err();
        assert!(why.contains("identical_decay_pairing = single"), "{why}");
        let mut sets = single("generate e+ e- > z z, z > e+ e-\n");
        for set in &mut sets {
            set.madgraph_symmetry = None;
        }
        annotate_pairing(&mut sets, DecayPairing::Single).unwrap();
        assert_eq!(sets[0].madgraph_symmetry, Some(0.5));
    }

    /// MadGraph's polarization branch of the factor cannot be reached: the card check
    /// refuses a polarized decaying particle before any set exists.
    #[test]
    fn a_polarized_parent_never_reaches_the_factor() {
        let err = parse_proc_card(
            "generate e+ e- > z{0} z, z > e+ e-\n",
            &ParsingOptions::default(),
        )
        .unwrap_err();
        assert!(
            format!("{err:?}").contains("DecayedPolarization"),
            "{err:?}"
        );
    }

    /// The `$` veto refusal on a pairing-weighted card lifts in single mode: one
    /// pairing, no pairing weight formed from unvetoed amplitudes.
    #[test]
    fn the_onshell_veto_refusal_lifts_in_single_mode() {
        use crate::onshell::{refuse_vetoed_pairing_weights, subprocess_vetoes};
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let rc = RunCard::parse("False = cut_decays\n0.4 = drjj\n").unwrap();
        let card = parse_proc_card(
            "generate g g > z u u~ $ h, z > u u~\n",
            &ParsingOptions::default(),
        )
        .unwrap();
        let h = crate::diagrams::forbidden_onshell_lists(&card, &model).unwrap();
        let check = |sets: Vec<DiagramSet>| {
            let set = &sets[0];
            let eval = compile_class(set, &model, &evaluated).unwrap();
            let legs = process_external_legs(&eval, &model, &evaluated);
            let forced = ForcedResonances::of(&set.diagrams, &evaluated);
            let cuts = Cuts::compile_with(&rc, &legs, &forced).unwrap();
            let vetoes = subprocess_vetoes(&sets, &[eval], &h, &evaluated, &rc).unwrap();
            assert_eq!(vetoes.len(), 1);
            refuse_vetoed_pairing_weights(&sets, &vetoes, &cuts)
        };
        let all = enumerate("generate g g > z u u~, z > u u~\n");
        assert!(check(all).is_err());
        check(single("generate g g > z u u~, z > u u~\n")).unwrap();
    }
}
