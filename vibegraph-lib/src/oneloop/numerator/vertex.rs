//! One vertex of a loop diagram, rooted at the slot its value leaves through.

use num_complex::Complex64;

use super::NumeratorError;
use crate::helas::eval::vertex_layer::{
    kernel, momentum_parity_sign, mul_apply, structure_constant_vertex_sign, vertex_flow_group,
    LegAdjoint, LorentzEvalNode, LorentzEvalTree, Tree, VertexInfo, WaveformSlot,
};
use crate::ufo::lorentz::LorentzOp;
use crate::ufo::vertices::VertexId;
use crate::ufo::{EvaluatedModel, UFOModel};

/// `Σ_terms coupling · coefficient · structure` of one vertex at one colour structure,
/// as a function of the wavefunctions in every slot but the output one.
///
/// The structure trees are the evaluator's own ([`VertexInfo::from_ufo`]), and each of
/// their nodes is evaluated by the evaluator's kernel of the same name.
#[derive(Clone, Debug)]
pub(in crate::oneloop) struct RootedVertex {
    info: VertexInfo,
    /// Positions, among the inputs, of the ghosts.
    ghosts: Vec<usize>,
    /// The vertex's factor in the diagram's sign: see [`RootedVertex::new`].
    pub(in crate::oneloop) sign: i8,
}

impl RootedVertex {
    /// Root `interaction` at `output`.
    ///
    /// `ends` gives per slot the spinor binding of the external leg its fermion line
    /// ends at through that slot; an off-shell fermion leaving through `output` carries
    /// the binding of the slot its line enters by.
    ///
    /// The vertex's sign is the product of the per-vertex signs a tree diagram takes:
    ///
    /// * the reversed-bilinear parity of the vertex with every slot an input, times the
    ///   parity of the rooting used, which cancels the one its kernels apply;
    /// * `−1` for a vertex of self-conjugate bosons with an odd number of momenta, which
    ///   reads its momenta incoming where the model's rule has them outgoing;
    /// * `−1` for the ghost–gluon vertex by the same count. The incoming reading also
    ///   puts each ghost in its antighost's slot, which for a closed ghost line is the
    ///   same loop run in the other direction;
    /// * the sign of a two-fermion contact with an odd number of structure constants.
    pub(in crate::oneloop) fn new(
        model: &UFOModel,
        interaction: VertexId,
        colour: usize,
        flow_group: usize,
        output: usize,
        ends: &[Option<LegAdjoint>],
    ) -> Result<RootedVertex, NumeratorError> {
        let def = model.vertex_def(interaction);
        let as_root = VertexInfo::from_ufo(model, interaction, colour, flow_group, None, ends)?;
        let mut bindings = ends.to_vec();
        if bindings[output].is_some() {
            let group = vertex_flow_group(model, interaction, flow_group);
            bindings[output] = ends[group.partner(output)];
        }
        let info = VertexInfo::from_ufo(
            model,
            interaction,
            colour,
            flow_group,
            Some(output),
            &bindings,
        )?;
        let unsupported = |structure: String| NumeratorError::UnsupportedStructure {
            vertex: def.name.clone(),
            structure,
        };
        if info.tensor() {
            return Err(unsupported("a cyclic four-fermion contact".to_owned()));
        }
        for tree in info.terms.iter().flat_map(|t| &t.terms).map(|t| &t.tree) {
            for node in tree.iter() {
                if !is_supported(tree.value(node)) {
                    return Err(unsupported(format!("{:?}", tree.value(node))));
                }
            }
        }
        let is_ghost = |slot: usize| model.particle(def.particles[slot]).is_ghost();
        let ghosts: Vec<usize> = (0..def.particles.len())
            .filter(|&slot| slot != output)
            .enumerate()
            .filter(|&(_, slot)| is_ghost(slot))
            .map(|(position, _)| position)
            .collect();
        let sign = as_root.reversed_sign()?
            * info.reversed_sign()?
            * momentum_parity_sign(model, interaction)?
            * ghost_sign(model, interaction)
            * structure_constant_vertex_sign(model, interaction, colour)?;
        Ok(RootedVertex { info, ghosts, sign })
    }

    /// The highest power of the loop momentum in the vertex when the inputs at the
    /// positions `loop_inputs` carry it, and with them the output if `output_carries`.
    pub(super) fn momentum_power(&self, loop_inputs: &[usize], output_carries: bool) -> usize {
        self.info
            .terms
            .iter()
            .flat_map(|t| &t.terms)
            .map(|term| {
                term.tree
                    .iter()
                    .filter(|&node| match term.tree.value(node) {
                        LorentzEvalNode::P { leg } => loop_inputs.contains(leg),
                        LorentzEvalNode::POut => output_carries,
                        _ => false,
                    })
                    .count()
            })
            .max()
            .unwrap_or(0)
    }

    /// Whether this is the same function of its inputs as `other`, by structure: vertices
    /// of two particles with one coupling and the same Lorentz structures are.
    pub(super) fn is_same(&self, other: &RootedVertex) -> bool {
        self.sign == other.sign
            && self.ghosts == other.ghosts
            && self.info.terms.len() == other.info.terms.len()
            && self.info.terms.iter().zip(&other.info.terms).all(|(a, b)| {
                a.coupling_id == b.coupling_id
                    && a.terms.len() == b.terms.len()
                    && (a.terms.iter().zip(&b.terms))
                        .all(|(a, b)| a.coeff == b.coeff && a.tree == b.tree)
            })
    }

    /// The current leaving the vertex, with neither the vertex's [`sign`](Self::sign)
    /// nor a propagator. `inputs` are in slot order, without the output slot.
    pub(in crate::oneloop) fn current(
        &self,
        model: &EvaluatedModel,
        inputs: &[WaveformSlot<f64>],
    ) -> WaveformSlot<f64> {
        let mut sum = WaveformSlot::Empty;
        for term in &self.info.terms {
            let coupling = model.coupling(term.coupling_id);
            for rooted in &term.terms {
                let value = node_value(&rooted.tree, rooted.tree.root(), inputs);
                sum = sum + Complex64::new(rooted.coeff, 0.0) * coupling * value;
            }
        }
        // The rooted structure of the ghost vertex is the gluon's index alone: a ghost
        // is a spinless leg no operator of it names.
        mul_apply(std::iter::once(sum).chain(self.ghosts.iter().map(|&g| inputs[g])))
    }
}

/// `−1` for a vertex with a ghost and an odd number of momenta per term.
fn ghost_sign(model: &UFOModel, interaction: VertexId) -> i8 {
    let def = model.vertex_def(interaction);
    if !def.particles.iter().any(|&p| model.particle(p).is_ghost()) {
        return 1;
    }
    let odd = def.lorentz.iter().any(|&l| {
        model.lorentz_struct(l).expr.iter().any(|term| {
            let momenta = term
                .ops
                .iter()
                .filter(|op| matches!(op, LorentzOp::P { .. }));
            momenta.count() % 2 == 1
        })
    });
    if odd {
        -1
    } else {
        1
    }
}

pub(in crate::oneloop) fn is_supported(node: &LorentzEvalNode) -> bool {
    use LorentzEvalNode::*;
    matches!(
        node,
        Leg(_)
            | GammaVout { .. }
            | GammaIout { .. }
            | GammaOout { .. }
            | ProjM { .. }
            | ProjP { .. }
            | ProjMAmp { .. }
            | ProjPAmp { .. }
            | Metric { .. }
            | MetricVout { .. }
            | Mul { .. }
            | P { .. }
            | POut
            | IdentityAmp { .. }
            | Gamma5 { .. }
            | Gamma5Amp { .. }
            | EpsilonVout { .. }
            | EpsilonAmp { .. }
    )
}

pub(in crate::oneloop) fn node_value(
    tree: &LorentzEvalTree,
    node: usize,
    inputs: &[WaveformSlot<f64>],
) -> WaveformSlot<f64> {
    use LorentzEvalNode::*;
    let at = |child: usize| node_value(tree, child, inputs);
    match tree.value(node) {
        Leg(i) => inputs[*i],
        GammaVout { i, j } => kernel::gamma_vout(&at(*i), &at(*j)),
        GammaIout { mu, j } => kernel::gamma_iout(&at(*mu), &at(*j)),
        GammaOout { mu, i } => kernel::gamma_oout(&at(*mu), &at(*i)),
        ProjM { i } => kernel::proj_m(&at(*i)),
        ProjP { i } => kernel::proj_p(&at(*i)),
        ProjMAmp { i, j } => kernel::proj_m_amp(&at(*i), &at(*j)),
        ProjPAmp { i, j } => kernel::proj_p_amp(&at(*i), &at(*j)),
        Metric { mu, nu } => kernel::metric(&at(*mu), &at(*nu)),
        MetricVout { v } => kernel::metric_vout(&at(*v)),
        Mul { children } => mul_apply(children.iter().map(|&c| at(c))),
        P { leg } => kernel::pmom(&inputs[*leg]),
        POut => kernel::pmom_out(inputs),
        IdentityAmp { i, j } => kernel::identity_amp(&at(*i), &at(*j)),
        Gamma5 { i } => kernel::gamma5(&at(*i)),
        Gamma5Amp { i, j } => kernel::gamma5_amp(&at(*i), &at(*j)),
        EpsilonVout { a, b, c } => kernel::epsilon_vout(&at(*a), &at(*b), &at(*c)),
        EpsilonAmp { a, b, c, d } => kernel::epsilon_amp(&at(*a), &at(*b), &at(*c), &at(*d)),
        FierzOut { .. }
        | FierzOutRev { .. }
        | MultivectorIout { .. }
        | MultivectorOout { .. }
        | FierzPair { .. }
        | SigmaVout { .. }
        | SigmaVoutRev { .. }
        | SigmaMv { .. }
        | SigmaOut { .. }
        | SigmaOutRev { .. } => {
            unreachable!("RootedVertex::new refuses a structure with this node")
        }
    }
}
