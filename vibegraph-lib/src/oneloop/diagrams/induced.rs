//! One-loop diagrams of a process that has no tree diagram at their coupling orders.
//!
//! [`enumerate_loops`](super::enumerate_loops) reads the coupling orders off the Born. Here
//! they are an argument: the powers of each coupling order in the one-loop amplitude itself.

use std::collections::BTreeMap;

use super::{
    classify, generate, LoopContent, LoopDiagramSet, LoopRefusal, Omitted, Verdict,
    MAX_LOOP_PROPAGATORS,
};
use crate::diagrams::DiagramSet;
use crate::ufo::UFOModel;

/// The one-loop diagrams of `process` whose couplings have together exactly the powers
/// `orders`, with lines of `content`.
///
/// Of `process` only the external particles are read. What is left out, and counted, is
/// what [`enumerate_loops`](super::enumerate_loops) leaves out. Masses are not looked at:
/// which lines a loop can be evaluated with is for the numerators to say.
pub(crate) fn enumerate_induced(
    process: &DiagramSet,
    orders: &BTreeMap<String, i64>,
    model: &UFOModel,
    content: &LoopContent,
) -> Result<LoopDiagramSet, LoopRefusal> {
    let mut set = LoopDiagramSet {
        diagrams: Vec::new(),
        omitted: Omitted::default(),
    };
    for diagram in generate(process, orders, model, content)? {
        match classify(&diagram, model, content) {
            Verdict::ExternalSelfEnergy => set.omitted.external_self_energies += 1,
            Verdict::ColourForbidden => set.omitted.colour_forbidden += 1,
            Verdict::Electroweak => set.omitted.electroweak += 1,
            Verdict::NotAllowed(p) => set.omitted.count_not_allowed(p, model),
            Verdict::OpenLineNotAllowed(p) => {
                return Err(LoopRefusal::OpenLineNotAllowed {
                    subprocess: process.label(),
                    particle: model.particle(p).name.clone(),
                });
            }
            Verdict::Kept if diagram.n_loop() > MAX_LOOP_PROPAGATORS => {
                return Err(LoopRefusal::TooManyPropagators {
                    subprocess: process.label(),
                    n: diagram.n_loop(),
                });
            }
            Verdict::Kept => set.diagrams.push(diagram),
        }
    }
    Ok(set)
}
