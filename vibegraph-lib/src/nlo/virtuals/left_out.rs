//! What the loop diagrams of a run lack.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use super::{VirtualAmplitude, VirtualProvider, VirtualRefusal};
use crate::diagrams::DiagramSet;
use crate::ufo::EvaluatedModel;

/// The amplitudes of another provider, with a record of the quarks whose closed loops they
/// leave out ([`VirtualAmplitude::quarks_left_out`]).
///
/// The record is of the amplitudes that were asked for and given, so it is complete once the
/// process that uses them is set up.
pub struct Recorded<'a> {
    provider: &'a dyn VirtualProvider,
    /// The names of the quarks by their PDG codes.
    left_out: Mutex<BTreeMap<i64, String>>,
}

impl<'a> Recorded<'a> {
    pub fn new(provider: &'a dyn VirtualProvider) -> Self {
        Recorded {
            provider,
            left_out: Mutex::default(),
        }
    }

    /// The quarks that at least one amplitude given so far leaves out, by name and in the
    /// order of their PDG codes.
    pub fn quarks_left_out(&self) -> Vec<String> {
        let left_out = self.left_out.lock();
        let left_out = left_out.unwrap_or_else(PoisonError::into_inner);
        left_out.values().cloned().collect()
    }
}

impl VirtualProvider for Recorded<'_> {
    fn amplitude(
        &self,
        born: &DiagramSet,
        model: &EvaluatedModel,
    ) -> Result<Box<dyn VirtualAmplitude>, VirtualRefusal> {
        let amplitude = self.provider.amplitude(born, model)?;
        let quarks = amplitude.quarks_left_out().into_iter().map(|id| {
            let quark = model.model().particle(id);
            (quark.pdg_code, quark.name.clone())
        });
        let left_out = self.left_out.lock();
        left_out
            .unwrap_or_else(PoisonError::into_inner)
            .extend(quarks);
        Ok(amplitude)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
    use crate::nlo::virtuals::QuarkLineProvider;
    use crate::oneloop::amplitude::provider::{OneLoopProvider, QuarkLoops};
    use crate::ufo::loop_sm::loop_sm;
    use crate::ufo::sm::SMRestrict;

    /// The names recorded for the amplitudes of `processes`, and the number of diagrams.
    fn recorded(
        processes: &[&str],
        restrict: SMRestrict,
        quarks: QuarkLoops,
    ) -> (Vec<String>, usize) {
        let loops = loop_sm(restrict).unwrap();
        let model = EvaluatedModel::from_model(loops.model().clone());
        let provider = OneLoopProvider::with_quark_loops(loops, quarks);
        let recorded = Recorded::new(&provider);
        let mut diagrams = 0;
        for process in processes {
            let born = born(process, &model);
            recorded.amplitude(&born, &model).unwrap();
            let amplitude = provider.admit(&born, &model).unwrap();
            diagrams += amplitude.loops().n_diagrams();
        }
        (recorded.quarks_left_out(), diagrams)
    }

    fn born(process: &str, model: &EvaluatedModel) -> DiagramSet {
        let card = format!("generate {process}\n");
        let parsed = parse_proc_card(&card, &ParsingOptions::default()).unwrap();
        let mut sets = generate_from_proc_card(&parsed, model.model()).unwrap();
        assert_eq!(sets.len(), 1);
        sets.remove(0)
    }

    /// A lepton pair and a parton have triangles of both massive quarks on a `Z`; a pair of
    /// quarks from leptons has no closed loop that counts. The bottom is named only where it
    /// has a mass, and one subprocess with such loops is enough.
    ///
    /// Blind to how much the loops would add.
    #[test]
    fn the_massive_quarks_are_named_where_their_loops_are_left_out() {
        let named = |processes: &[&str], restrict| {
            let (names, _) = recorded(processes, restrict, QuarkLoops::MasslessOnly);
            names
        };
        let four = SMRestrict::Default;
        assert_eq!(named(&["u u~ > e+ e- g"], four), ["b", "t"]);
        assert_eq!(named(&["e+ e- > u u~"], four), [""; 0]);
        let both = ["u u~ > e+ e- g", "e+ e- > u u~"];
        assert_eq!(named(&both, four), ["b", "t"]);
        assert_eq!(named(&["g g > g g"], SMRestrict::NoBMass), ["t"]);
    }

    /// With every quark in the loops nothing is named, and the amplitude has the diagrams
    /// that were missing: the two directions of a triangle on a photon and on a `Z` for each
    /// quark that was named.
    #[test]
    fn no_quark_is_named_where_every_one_is_in_the_loops() {
        let of = |quarks| recorded(&["u u~ > e+ e- g"], SMRestrict::Default, quarks);
        let (names, every) = of(QuarkLoops::Every);
        assert_eq!(names, [""; 0]);
        let (names, massless) = of(QuarkLoops::MasslessOnly);
        assert_eq!(every - massless, 2 * 2 * names.len());
    }

    /// The closed form has no closed loop to leave out.
    #[test]
    fn nothing_is_left_out_of_the_closed_form() {
        let model = EvaluatedModel::from_model(crate::ufo::sm::sm_model(SMRestrict::Default));
        let recorded = Recorded::new(&QuarkLineProvider);
        let born = born("u u~ > e+ e-", &model);
        recorded.amplitude(&born, &model).unwrap();
        assert_eq!(recorded.quarks_left_out(), [""; 0]);
    }
}
