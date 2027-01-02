//! What the loop diagrams of a run lack.

use crate::diagrams::DiagramSet;
use crate::oneloop::diagrams::{enumerate_loops, LoopContent};
use crate::ufo::EvaluatedModel;

/// The massive quarks of `model` by name, if a subprocess of `borns` has closed loops of
/// them that [`OneLoopProvider::new`] leaves out of its amplitude; none if no subprocess has
/// any. A provider with [`QuarkLoops::Every`] leaves out none of them.
///
/// The loops of `OneLoopProvider::new` are of [`LoopContent::massless_coloured`], and its
/// amplitudes do not say what that left out, so the diagrams are enumerated here over the same
/// content and counted again. The count is of all massive quarks together.
///
/// A subprocess whose loop diagrams are refused counts as having none: the provider refuses
/// it too, with the reason.
///
/// [`OneLoopProvider::new`]: crate::oneloop::amplitude::provider::OneLoopProvider::new
/// [`QuarkLoops::Every`]: crate::oneloop::amplitude::provider::QuarkLoops::Every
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
    use crate::oneloop::amplitude::provider::{OneLoopProvider, QuarkLoops};
    use crate::ufo::loop_sm::loop_sm;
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

    /// `OneLoopProvider::new` does leave out the loops that are counted here: its amplitude has
    /// fewer diagrams than that of the provider with every quark, by the two directions of the
    /// triangle of each quark named. Where this fails [`quarks_left_out`] has to ask the
    /// provider instead of assuming its content.
    #[test]
    fn the_providers_default_lacks_the_loops_of_the_quarks_named() {
        let loops = loop_sm(SMRestrict::Default).unwrap();
        let model = EvaluatedModel::from_model(loops.model().clone());
        let born = &borns("u u~ > e+ e- g", &model)[0];
        let count = |provider: OneLoopProvider| {
            let amplitude = provider.admit(born, &model).unwrap();
            amplitude.loops().n_diagrams()
        };
        let default = count(OneLoopProvider::new(loops.clone()));
        let every = count(OneLoopProvider::with_quark_loops(loops, QuarkLoops::Every));
        let named = quarks_left_out(std::slice::from_ref(born), &model);
        // Both a photon and a `Z` are attached to the loop.
        assert_eq!(every - default, 2 * 2 * named.len());
        assert_eq!(named, ["b", "t"]);
    }
}
