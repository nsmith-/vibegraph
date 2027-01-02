//! What the loop diagrams of a run lack.

use crate::diagrams::DiagramSet;
use crate::oneloop::diagrams::{enumerate_loops, LoopContent};
use crate::ufo::EvaluatedModel;

/// The massive quarks of `model` by name, if a subprocess of `borns` has closed loops of
/// them that [`OneLoopProvider`](crate::oneloop::amplitude::provider::OneLoopProvider)
/// leaves out of its amplitude; none if no subprocess has any.
///
/// The provider's loops are of [`LoopContent::massless_coloured`], and its amplitudes do not
/// say what that left out, so the diagrams are enumerated here over the same content and
/// counted again. The count is of all massive quarks together.
///
/// A subprocess whose loop diagrams are refused counts as having none: the provider refuses
/// it too, with the reason.
pub fn quarks_left_out(borns: &[DiagramSet], model: &EvaluatedModel) -> Vec<String> {
    let content = LoopContent::massless_coloured(model);
    let lacks = |born: &DiagramSet| {
        !born.diagrams.is_empty()
            && enumerate_loops(born, model, &content)
                .is_ok_and(|loops| loops.omitted.not_allowed > 0)
    };
    if !borns.iter().any(lacks) {
        return Vec::new();
    }
    let ufo = model.model();
    let mut quarks: Vec<_> = (0..ufo.particles.len())
        .filter(|&id| {
            let particle = ufo.particle(id.into());
            particle.color == 3 && particle.spin == super::SPIN_HALF && model.mass(id.into()) != 0.0
        })
        .map(|id| ufo.particle(id.into()))
        .filter(|particle| particle.pdg_code > 0)
        .collect();
    quarks.sort_by_key(|particle| particle.pdg_code);
    quarks.iter().map(|q| q.name.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
    use crate::oneloop::diagrams::LoopRefusal;
    use crate::ufo::sm::{sm_model, SMRestrict};

    fn model(restrict: SMRestrict) -> EvaluatedModel {
        EvaluatedModel::from_model(sm_model(restrict))
    }

    fn borns(process: &str, model: &EvaluatedModel) -> Vec<DiagramSet> {
        let card = format!("generate {process}\n");
        let parsed = parse_proc_card(&card, &ParsingOptions::default()).unwrap();
        generate_from_proc_card(&parsed, model.model()).unwrap()
    }

    /// A lepton pair and a parton have triangles of both massive quarks on a `Z`; a pair of
    /// quarks from leptons has no closed loop that counts. The bottom is named only where it
    /// has a mass, and one subprocess with such loops is enough.
    ///
    /// Blind to how much the loops would add.
    #[test]
    fn the_massive_quarks_are_named_where_they_have_loops() {
        let four = model(SMRestrict::Default);
        let named = |process: &str, model| quarks_left_out(&borns(process, model), model);
        assert_eq!(named("u u~ > e+ e- g", &four), ["b", "t"]);
        assert_eq!(named("e+ e- > u u~", &four), [""; 0]);
        let both = [borns("e+ e- > u u~", &four), borns("u u~ > e+ e- g", &four)].concat();
        assert_eq!(quarks_left_out(&both, &four), ["b", "t"]);
        let five = model(SMRestrict::NoBMass);
        assert_eq!(named("g g > g g", &five), ["t"]);
    }

    /// The loops that are counted as left out cannot be computed yet: with the top among the
    /// allowed particles the same subprocess is refused for its mass. Where this fails the
    /// provider may have such loops, and [`quarks_left_out`] has to ask it instead of
    /// assuming its content.
    #[test]
    fn a_loop_of_a_massive_quark_is_still_refused() {
        let model = model(SMRestrict::Default);
        let ufo = model.model();
        let names = ["g", "ghG", "u", "d", "c", "s", "t"];
        let allowed = names.map(|name| ufo.particle_id(name).unwrap());
        let content = LoopContent::new(ufo, allowed);
        let refused = enumerate_loops(&borns("u u~ > e+ e- g", &model)[0], &model, &content);
        assert!(
            matches!(refused, Err(LoopRefusal::MassiveLoopLine { .. })),
            "{refused:?}"
        );
    }
}
