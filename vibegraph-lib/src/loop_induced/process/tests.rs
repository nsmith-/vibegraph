//! What a card comes to: which subprocesses, at which orders, and each refusal.

use std::sync::LazyLock;

use super::*;
use crate::diagrams::{parse_proc_card, ParsingOptions};
use crate::ufo::loop_sm::loop_sm;
use crate::ufo::sm::SMRestrict;

/// Five massless flavours, and a top that is not.
static COUNTERTERMS: LazyLock<LoopModel> = LazyLock::new(|| loop_sm(SMRestrict::NoBMass).unwrap());
static MODEL: LazyLock<EvaluatedModel> =
    LazyLock::new(|| EvaluatedModel::from_model(COUNTERTERMS.model().clone()));

fn card(lines: &str) -> SupportedCard {
    parse_proc_card(&format!("generate {lines}"), &ParsingOptions::default()).unwrap()
}

pub(in crate::loop_induced) fn process(lines: &str) -> Result<InducedProcess, InducedProcessError> {
    let content = LoopContent::massless_coloured(&MODEL);
    InducedProcess::new(&card(lines), &COUNTERTERMS, &MODEL, &content)
}

/// A label in the case of a process card; the loop model names its bosons in capitals.
fn lower(labels: &[String]) -> Vec<String> {
    labels.iter().map(|l| l.to_lowercase()).collect()
}

/// Of `p p > a a` only the gluons have no tree, and the quarks are named as left out, in one
/// beam ordering each.
///
/// Catches a diverging square of the loops of `u u~ > a a` in the sum, and the top left out
/// of the loops without a word.
#[test]
fn only_the_gluons_make_two_photons_by_a_loop() {
    let found = process("p p > a a [noborn=QCD]").unwrap();
    let [group] = found.groups() else {
        panic!("{:?}", found.groups());
    };
    let [gluons] = group.subprocesses() else {
        panic!("{:?}", group.subprocesses());
    };
    assert_eq!(gluons.pdg, [21, 21, 22, 22]);
    assert_eq!(gluons.symmetry, 0.5);
    assert!(!gluons.mirrored);
    assert_eq!(group.amplitude().alpha_s_power(), 2);
    assert_eq!(group.amplitude().n_diagrams(), 30);
    assert_eq!(found.with_tree().len(), 5, "{:?}", found.with_tree());
    assert!(lower(found.with_tree()).contains(&"u u~ > a a".to_owned()));
    assert!(
        found.without_loops().is_empty(),
        "{:?}",
        found.without_loops()
    );
    assert_eq!(found.quarks_left_out(), ["t"]);
}

/// `/ X` reaches the loops: without the top there is nothing to name, and without a flavour
/// its diagrams go.
#[test]
fn excluded_particles_leave_the_loops() {
    let without_top = process("g g > a a / t [noborn=QCD]").unwrap();
    assert!(without_top.quarks_left_out().is_empty());
    assert_eq!(without_top.groups()[0].amplitude().n_diagrams(), 30);
    let without_up = process("g g > a a / t u [noborn=QCD]").unwrap();
    assert_eq!(without_up.groups()[0].amplitude().n_diagrams(), 24);
}

/// The leading orders are the ones of most `QCD` that have a loop, and a bound on `QCD` is
/// one on the tree the loop would correct.
///
/// Catches the coupling of the loop left out of the power of `αs`, and the bound applied to
/// it.
#[test]
fn the_orders_are_the_leading_ones_within_the_bounds() {
    for (line, power) in [
        ("g g > a a [noborn=QCD]", 2),
        ("g g > a a QCD<=0 [noborn=QCD]", 2),
        ("g g > a g [noborn=QCD]", 3),
        ("g g > a g QCD=1 QED=1 [noborn=QCD]", 3),
    ] {
        let found = process(line).unwrap();
        let amplitude = found.groups()[0].amplitude();
        assert_eq!(amplitude.alpha_s_power(), power, "{line}");
    }
    let none = process("g g > a g QCD<=0 [noborn=QCD]").unwrap_err();
    assert_eq!(
        none.to_string().to_lowercase(),
        "'g g > a g qcd<=0 [noborn=qcd]' has no one-loop diagram in qcd within qcd<=0 for \
         g g > a g"
    );
}

/// Each way for a line to have no cross section here, by name.
#[test]
fn a_line_without_a_loop_induced_cross_section_is_refused() {
    for (line, expected) in [
        ("u u~ > a a [noborn=QCD]", "u u~ > a a has a tree diagram"),
        ("g g > g g [noborn=QCD]", "g g > g g has a tree diagram"),
        ("g g > u d [noborn=QCD]", "has no subprocess that conserves"),
        (
            "g g > h h [noborn=QCD]",
            "are of t alone, which is left out",
        ),
        (
            "g g > h g [noborn=QCD]",
            "are of t alone, which is left out",
        ),
        ("g g > a a g [noborn=QCD]", "has 3 outgoing particles"),
        (
            "g g > a a [noborn=QCD]\nadd process g g > a a / t [noborn=QCD]",
            "two process lines would count twice",
        ),
    ] {
        let refused = process(line).unwrap_err().to_string().to_lowercase();
        assert!(refused.contains(expected), "{line}: {refused}");
    }
}

/// A subprocess joins the group whose squared amplitude it has at every probe, and begins
/// one otherwise.
///
/// Catches a comparison that always holds, and one that never does. A crossing of photons and
/// gluons is no second one: the sum over helicities is symmetric in the invariants.
#[test]
fn subprocesses_of_one_squared_amplitude_are_evaluated_once() {
    let all = LoopContent::massless_coloured(&MODEL);
    let up = MODEL.model().particle_id("u");
    let without_up = all.clone().forbidding(MODEL.model(), up);
    let orders = BTreeMap::from([("QCD".to_owned(), 2), ("QED".to_owned(), 2)]);
    let mut found = process("g a > g a [noborn=QCD]").unwrap();
    let card = card("g a > a g [noborn=QCD]");
    let legs = expand_legs(&card.processes[0], MODEL.model()).unwrap();
    for (content, groups) in [(all, 1), (without_up, 2)] {
        let set = &legs.subprocesses[0];
        let amplitude =
            InducedAmplitude::compile(set, &orders, &COUNTERTERMS, &MODEL, &content).unwrap();
        found.insert(set, amplitude).unwrap();
        assert_eq!(found.groups().len(), groups);
    }
    assert_eq!(found.groups()[0].subprocesses().len(), 2);
}

/// Two bodies of any masses are on their shells, balance the beams and go where they are
/// sent; at the threshold there are none.
#[test]
fn a_two_body_point_is_one() {
    let masses = [125.0, 91.0];
    let momenta = two_body(9e4, masses, -0.4).unwrap();
    let total: [f64; 2] = [
        momenta[2].e() + momenta[3].e(),
        momenta[0].e() + momenta[1].e(),
    ];
    assert!((total[0] - 300.0).abs() < 1e-11 && (total[1] - 300.0).abs() < 1e-11);
    for (p, mass) in momenta[2..].iter().zip(masses) {
        let squared = p.e().powi(2) - p.px().powi(2) - p.py().powi(2) - p.pz().powi(2);
        assert!((squared.sqrt() - mass).abs() < 1e-10);
    }
    assert!((momenta[2].pz() / momenta[2].px() + 0.4 / 0.84f64.sqrt()).abs() < 1e-13);
    assert!(two_body(216.0 * 216.0, masses, 0.0).is_none());
}
