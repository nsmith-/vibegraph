//! Pass-1+2 vertex/leg descriptors: the symbolic, model-bound data carried by a rooted
//! diagram node.
//!
//! These `*Info` types ([`ExtLegInfo`], [`PropInfo`], [`VertexInfo`]/[`VertexTerm`]) are
//! the payloads of [`EvalNode`](super::root_diagram::EvalNode): vertices still carry
//! model ids (`CouplingId`/`ParticleId`) and rooted Lorentz contraction trees. The
//! per-diagram artifact that assembles them ([`DiagramEval`](super::root_diagram::DiagramEval))
//! lives in [`super::compile`]; [`super::lower`] inlines them into the unified
//! [`Ast`](super::ast::Ast), which the runtime evaluates.

use itertools::Itertools;

use super::root_lorentz::{Adjoint, LegAdjoint, RootLorentzError, RootedTerm};
use crate::helas::repr::numbers::Charge;
use crate::ufo::bilinear::{evaluated_terms, LineReading};
use crate::ufo::couplings::CouplingId;
#[cfg(test)]
use crate::ufo::lorentz::LorentzId;
use crate::ufo::lorentz::{LorentzOp, LorentzStructure, LorentzTerm};
use crate::ufo::particles::ParticleId;
use crate::ufo::topo::{flow_groups, FlowGroup};
use crate::ufo::vertices::VertexId;
use crate::ufo::{BoundCoupling, UFOModel, VertexBinding};

/// Description of an external leg baked in at compile time.
#[derive(Clone, Debug)]
pub(crate) struct ExtLegInfo {
    /// Particle information
    pub(crate) id: ParticleId,
    /// Index into external leg array (0..n_in are incoming; n_in.. are outgoing)
    pub(crate) leg_idx: usize,
    /// Spin code (UFOModel convention: 2s+1)
    pub(crate) spin: i32,
    /// Charge
    pub(crate) charge: Charge,
    /// Whether this leg is incoming (`leg_idx < n_in`); selects ket/bra adjoint and the
    /// HELAS `nsf` sign of the external wavefunction.
    pub(crate) incoming: bool,
}

impl ExtLegInfo {
    /// Spinor adjoint of this external leg, or `None` for non-Dirac legs.
    ///
    /// Mirrors the HELAS external-adjoint rule applied at eval time in
    /// `build_external_core`: a Dirac leg is a ket (ket) iff it is an incoming
    /// particle or an outgoing antiparticle, i.e. `incoming == is_particle`.
    pub(crate) fn adjoint(&self) -> Option<Adjoint> {
        if self.spin != 2 {
            return None;
        }
        let is_particle = matches!(self.charge, Charge::Particle);
        Some(if self.incoming == is_particle {
            Adjoint::Ket
        } else {
            Adjoint::Bra
        })
    }
}

impl std::fmt::Display for ExtLegInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "id: {:?}, leg: {} {} {} }}",
            self.id, self.leg_idx, self.spin, self.charge
        )
    }
}

/// Description of an internal propagator.
#[derive(Clone, Debug)]
pub(crate) struct PropInfo {
    /// Particle information
    pub(crate) id: ParticleId,
    /// True iff the line is t-channel — it separates the two initial-state legs
    /// (exactly one incoming external in its subtree), so its momentum is
    /// spacelike and can never resonate. MadGraph passes ZERO width for such
    /// propagators (cf. the Bhabha t-channel Z, `FFV2_4_3(..., MDL_MZ, ZERO, ...)`)
    /// and the width is dropped at lowering accordingly.
    pub(crate) t_channel: bool,
}

/// One (lorentz_structure, coupling_constant) pair at a vertex.
///
/// The `LorentzId` is stored so that the AST remains independent of the UFO model reference.
/// At compile time the `LorentzExpr` is pattern-matched into `RootedTerm`
/// At eval time, `coupling_id` is resolved via `EvaluatedModel::coupling(id)`.
#[derive(Clone, Debug)]
pub(crate) struct VertexTerm {
    /// Pre-compiled rooted dispatch (from LorentzTerm pattern match, rooted at output leg)
    pub(crate) terms: Vec<RootedTerm>,
    /// Model's coupling ID (resolved via EvaluatedModel at eval time)
    pub(crate) coupling_id: CouplingId,
}

/// How [`VertexTerm::from_ufo_read`] turns a structure's terms into the ones it roots.
#[derive(Clone, Copy, Debug)]
enum TermReading<'a> {
    /// The terms as the model writes them.
    AsWritten,
    /// The terms with the chirality of every chain that carries no gamma exchanged
    /// ([`conjugate_standalone_projectors`]).
    ConjugateChirality,
    /// The terms of a two-fermion vertex as one line reads them ([`evaluated_terms`]).
    Line(&'a LineReading<'a>),
}

/// `term` with each chiral projector of a chain that carries no `Gamma` or `Sigma`
/// exchanged for the other chirality, and each `Gamma5` of such a chain negated
/// (`P_L ↔ P_R` is `γ⁵ → −γ⁵`, so `Identity − Gamma5` reads as `2 ProjM` does).
///
/// This is the reading of a vertex of four or more fermions whose particles are not their
/// own conjugate set (`b~ u ve~ e-`-type contacts): MadGraph evaluates its Hermitian
/// partner, whose structure is the Dirac conjugate `γ⁰Γ†γ⁰` of the one matched here. For
/// `γ^μ P_χ` that is the structure itself, and for a bare projector the other chirality,
/// `γ⁰ P_L† γ⁰ = P_R`. A vertex of two fermions is read by [`evaluated_terms`] instead.
fn conjugate_standalone_projectors(term: &LorentzTerm) -> LorentzTerm {
    let chained = term
        .ops
        .iter()
        .any(|op| matches!(op, LorentzOp::Gamma { .. } | LorentzOp::Sigma { .. }));
    if chained {
        return term.clone();
    }
    let mut out = term.clone();
    for op in &mut out.ops {
        let swapped = match op {
            LorentzOp::ProjM { i, j } => LorentzOp::ProjP { i: *i, j: *j },
            LorentzOp::ProjP { i, j } => LorentzOp::ProjM { i: *i, j: *j },
            LorentzOp::Gamma5 { .. } => {
                out.coeff = -out.coeff;
                continue;
            }
            _ => continue,
        };
        *op = swapped;
    }
    out
}

/// A term whose spinor chain is one `Gamma` beside a `Gamma5` (`γ^μ γ⁵`, the axial
/// current), written as its two chiral halves `γ^μ P_R − γ^μ P_L`; every other term as
/// it is.
///
/// The rooting conjugates a gamma-chained projector where a line reads the vertex
/// against its arrow (`C(γ^μ P_χ)ᵀC⁻¹ = −γ^μ P_χ̄`), and `γ⁵ = P_R − P_L` conjugates with
/// it: `C(γ^μ γ⁵)ᵀC⁻¹ = +γ^μ γ⁵` against the vector part's `−γ^μ`. A `Gamma5` node is
/// never conjugated, so the axial current is put in the form whose conjugation the
/// rooting performs. Chains of two gammas keep their `Gamma5`: their chirality is
/// restored by the chain reordering instead.
fn split_chained_gamma5(term: &LorentzTerm) -> Vec<LorentzTerm> {
    let gammas = term
        .ops
        .iter()
        .filter(|op| matches!(op, LorentzOp::Gamma { .. } | LorentzOp::Sigma { .. }))
        .count();
    let fives: Vec<usize> = term
        .ops
        .iter()
        .enumerate()
        .filter(|(_, op)| matches!(op, LorentzOp::Gamma5 { .. }))
        .map(|(k, _)| k)
        .collect();
    let [five] = fives[..] else {
        return vec![term.clone()];
    };
    if gammas != 1 {
        return vec![term.clone()];
    }
    let LorentzOp::Gamma5 { i, j } = term.ops[five] else {
        unreachable!("the position holds a Gamma5")
    };
    let chained = term.ops.iter().any(|op| {
        matches!(op, LorentzOp::Gamma { i: gi, j: gj, .. }
            if (*gi < 0 && (*gi == i || *gi == j)) || (*gj < 0 && (*gj == i || *gj == j)))
    });
    if !chained {
        return vec![term.clone()];
    }
    let half = |op: LorentzOp, coeff: f64| {
        let mut half = term.clone();
        half.ops[five] = op;
        half.coeff = coeff;
        half
    };
    vec![
        half(LorentzOp::ProjP { i, j }, term.coeff),
        half(LorentzOp::ProjM { i, j }, -term.coeff),
    ]
}

impl VertexTerm {
    /// [`from_ufo_read`](Self::from_ufo_read) with the vertex's own chirality, the
    /// reading of a vertex whose particles are their own conjugate set.
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn from_ufo(
        model: &UFOModel,
        lorentz_id: LorentzId,
        color: &crate::ufo::color::ColorExpr,
        coupling_id: CouplingId,
        flow: &[(usize, usize)],
        result_leg_idx: Option<usize>,
        flows: &[Option<LegAdjoint>],
    ) -> Result<Self, RootLorentzError> {
        Self::from_ufo_read(
            model.lorentz_struct(lorentz_id),
            color,
            BoundCoupling {
                id: coupling_id,
                sign: 1,
            },
            flow,
            result_leg_idx,
            flows,
            TermReading::AsWritten,
        )
    }

    /// Generate a VertexTerm from a Lorentz structure on the vertex's slots, given the
    /// desired index of the result leg (0-indexed) and how the structure is read there.
    /// The coupling's sign multiplies every Lorentz term's coefficient.
    #[allow(clippy::too_many_arguments)]
    fn from_ufo_read(
        lorentz: &LorentzStructure,
        _color: &crate::ufo::color::ColorExpr, // TODO: handle color structures if needed
        coupling: BoundCoupling,
        flow: &[(usize, usize)],
        result_leg_idx: Option<usize>,
        flows: &[Option<LegAdjoint>],
        reading: TermReading,
    ) -> Result<Self, RootLorentzError> {
        super::root_lorentz::reject_cyclic_structure(
            &lorentz.name,
            &lorentz.structure,
            &lorentz.spins,
            &lorentz.expr,
        )?;

        let written: Vec<LorentzTerm> =
            lorentz.expr.iter().flat_map(split_chained_gamma5).collect();
        // No row against MadGraph has a momentum in a contact of four or more fermions.
        let reads_momentum = lorentz
            .expr
            .iter()
            .flat_map(|t| &t.ops)
            .any(|op| matches!(op, LorentzOp::P { .. }));
        if reads_momentum && lorentz.spins.iter().filter(|&&s| s == 2).count() > 2 {
            return Err(RootLorentzError::UnsupportedVertex(format!(
                "the structure {} = {} reads a momentum in a contact of more than two \
                 fermions, whose sign against MadGraph is not measured",
                lorentz.name, lorentz.structure
            )));
        }
        let read = match reading {
            TermReading::AsWritten => written,
            TermReading::ConjugateChirality => written
                .iter()
                .map(conjugate_standalone_projectors)
                .collect(),
            TermReading::Line(line) => evaluated_terms(&written, line).map_err(|why| {
                RootLorentzError::UnsupportedVertex(format!(
                    "the two-fermion structure {} = {} is not supported: {why}",
                    lorentz.name, lorentz.structure
                ))
            })?,
        };
        let terms = read
            .into_iter()
            .map(|mut term| {
                if coupling.sign < 0 {
                    term.coeff = -term.coeff;
                }
                term
            })
            .map(|term| {
                super::root_lorentz::root_term(&term, &lorentz.spins, flow, result_leg_idx, flows)
                    .map_err(|e| e.in_structure(&lorentz.name, &lorentz.structure))
            })
            .collect::<Result<Vec<_>, _>>()?;

        Ok(VertexTerm {
            terms,
            coupling_id: coupling.id,
        })
    }

    /// The tensor-path sign shared by this vertex-term's Lorentz terms (see
    /// [`RootedTerm::build_sign`]); `+1` for tree-rooted terms and for an empty term
    /// list. Terms that disagree have no per-vertex sign to lift, and the vertex is
    /// refused.
    fn build_sign(&self) -> Result<i8, RootLorentzError> {
        uniform_sign(
            self.terms.iter().map(|t| t.build_sign),
            "tensor-path signs",
            self,
        )
    }

    /// Whether this vertex-term's Lorentz terms are evaluated through the rank-2 tensor
    /// path (see [`RootedTerm::tensor`]). Uniform across the terms: a vertex whose
    /// structures mix a cyclic tensor term with a tree-rootable one has no single
    /// per-vertex line convention. Empty term list → `false`.
    fn tensor(&self) -> bool {
        let mut it = self.terms.iter().map(|t| t.tensor);
        let Some(first) = it.next() else { return false };
        assert!(
            it.all(|s| s == first),
            "a vertex's Lorentz terms mix the tensor path with tree rooting"
        );
        first
    }

    /// The runtime `reversed`-bilinear parity shared by this vertex-term's Lorentz terms
    /// (see [`RootedTerm::reversed_sign`]). Uniform across the terms for the same reason
    /// as [`build_sign`](Self::build_sign) (they share the vertex's fermion legs). Empty
    /// term list → `+1`; terms that disagree are refused.
    fn reversed_sign(&self) -> Result<i8, RootLorentzError> {
        uniform_sign(
            self.terms.iter().map(|t| t.reversed_sign),
            "reversed-bilinear parities",
            self,
        )
    }

    /// Convert the rooted term
    fn render_term(&self) -> String {
        self.terms
            .iter()
            .map(|term| format!("{}", term))
            .collect::<Vec<_>>()
            .join("+")
    }
}

impl std::fmt::Display for VertexTerm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{:?}*({})",
            self.coupling_id,
            self.render_term().as_str()
        )
    }
}

/// Descriptor for one vertex with all its terms (sum over Lorentz × color).
#[derive(Clone, Debug)]
pub(crate) struct VertexInfo {
    /// Sum over Lorentz + color terms
    pub(crate) terms: Vec<VertexTerm>,
}

/// The fermion-flow group `group` of `id`'s Lorentz structures: which of the
/// vertex's spinor pairings this occurrence of it uses.
///
/// The group index comes from the diagram
/// ([`Vertex::flow_group`](crate::diagrams::diagram::Vertex::flow_group)), which
/// carries it from the feyngraph vertex the enumeration chose.
pub(super) fn vertex_flow_group(model: &UFOModel, id: VertexId, group: usize) -> FlowGroup {
    let mut groups = flow_groups(model.vertex_def(id), &model.lorentz);
    assert!(
        group < groups.len(),
        "vertex '{}' has {} fermion-flow groups, asked for {group}",
        model.vertex_def(id).name,
        groups.len()
    );
    groups.swap_remove(group)
}

/// `flows` with each fermion leg's [`LegAdjoint::crossed`] set to whether its line runs
/// against the vertex's arrow here.
///
/// `flow` is the vertex's pairing as MadGraph reads it, `(ket slot, bra slot)`.
/// MadGraph binds a leg at the slot of its all-outgoing particle; diagram enumeration
/// binds it at the slot of its all-incoming one, its antiparticle's. A line that runs
/// along the vertex's arrow, as MadGraph reads `Γ`, therefore arrives here with its ket
/// at the `bra` slot and its bra at the `ket` slot, and the rooting re-reads it in
/// that order. A line whose spinors sit at the slots their adjoints name runs against
/// the arrow, where the vertex is `CΓᵀC⁻¹`, and the rooting emits the conjugate
/// chirality for it. The input end of the pair decides: an off-shell fermion current
/// carries its input's adjoint to its output, so the output leg says nothing.
///
/// On a line that keeps fermion number this is exactly whether the line is crossed
/// (both ends final-state, bound by their conjugate spinors): every vertex of a crossed
/// line has its spinors at the slots their adjoints name, and every vertex of any
/// other line has them swapped. On a line through a Majorana fermion or a
/// fermion-number-violating vertex the vertices of one line can differ, and it is
/// each vertex's own binding that fixes `Γ` against `CΓᵀC⁻¹` there.
pub(crate) fn against_arrow(
    flow: &[(usize, usize)],
    result: Option<usize>,
    flows: &[Option<LegAdjoint>],
) -> Vec<Option<LegAdjoint>> {
    let mut out = flows.to_vec();
    for &(ket, bra) in flow {
        let input = if result == Some(ket) { bra } else { ket };
        let Some(Some(bound)) = flows.get(input) else {
            continue;
        };
        let at_named_slot = (input == ket) == (bound.adjoint == Adjoint::Ket);
        for leg in [ket, bra] {
            if let Some(Some(b)) = out.get_mut(leg) {
                b.crossed = at_named_slot;
            }
        }
    }
    out
}

impl VertexInfo {
    /// Generate VertexInfo from a UFO vertex definition, restricted to a single
    /// color structure `color_idx` and a single fermion-flow group `flow_group`,
    /// given the model and the desired index of the result leg.
    ///
    /// Only the `(color_idx, lorentz_idx)` couplings whose first component equals
    /// `color_idx` are summed into the term list, so a vertex with several color
    /// structures (e.g. the 4-gluon vertex) compiles into a distinct term list per
    /// color-index chain. For the usual single-structure vertex every coupling key
    /// has first component `0`, so `color_idx == 0` keeps them all in their original
    /// iteration order.
    ///
    /// `flow_group` narrows the same way along the other axis: a four-fermion vertex
    /// whose structures contract its legs two different ways describes two fermion-line
    /// topologies, which the enumeration has already separated into two vertices, so
    /// only the structures of the named group belong to this occurrence.
    pub(crate) fn from_ufo(
        model: &UFOModel,
        id: VertexId,
        color_idx: usize,
        flow_group: usize,
        result_leg_idx: Option<usize>,
        flows: &[Option<LegAdjoint>],
    ) -> Result<Self, RootLorentzError> {
        let vertex = model.vertex_def(id);
        let group = vertex_flow_group(model, id, flow_group);
        let flows = &against_arrow(&group.flow, result_leg_idx, flows);
        let own_conjugate = model.antiparticle_slots(vertex, vertex);
        let line = (group.flow.len() == 1).then(|| {
            let (col, row) = group.flow[0];
            let input_is = |slot: usize, adjoint: Adjoint| {
                Some(slot) != result_leg_idx
                    && matches!(flows.get(slot), Some(Some(b)) if b.adjoint == adjoint)
            };
            LineReading {
                row,
                col,
                own_conjugate: own_conjugate.as_deref(),
                against_arrow: [row, col]
                    .iter()
                    .any(|&s| matches!(flows.get(s), Some(Some(b)) if b.crossed)),
                ket_input: [row, col].into_iter().find(|&s| input_is(s, Adjoint::Ket)),
            }
        });
        let reading = match &line {
            Some(line) => TermReading::Line(line),
            None if own_conjugate.is_some() => TermReading::AsWritten,
            None => TermReading::ConjugateChirality,
        };
        let term = |structure: &LorentzStructure, coupling: BoundCoupling| {
            VertexTerm::from_ufo_read(
                structure,
                &vertex.color[color_idx],
                coupling,
                &group.flow,
                result_leg_idx,
                flows,
                reading,
            )
        };
        let binding = model.vertex_binding(id).map_err(|why| {
            let names = vertex.particles.iter().map(|&p| &*model.particle(p).name);
            let names = names.collect::<Vec<_>>().join(" ");
            RootLorentzError::UnsupportedVertex(format!(
                "vertex '{}' ({names}) is not supported: {why}",
                vertex.name
            ))
        })?;
        let terms = match binding {
            VertexBinding::Own(couplings) => couplings
                .iter()
                .filter(|(&(c, l), _)| c == color_idx && group.lorentz.contains(&l))
                .map(|(&(_, l), &coupling)| term(model.lorentz_struct(vertex.lorentz[l]), coupling))
                .collect::<Result<Vec<_>, _>>()?,
            VertexBinding::Partners(partners) => partners
                .iter()
                .filter(|t| t.color_idx == color_idx)
                .map(|t| {
                    let id = t.coupling;
                    term(&t.structure, BoundCoupling { id, sign: 1 })
                })
                .collect::<Result<Vec<_>, _>>()?,
        };
        // An occurrence with no coupling would lower to an empty sum, which has no
        // momentum or value to route; the color walk only pairs a vertex with color
        // structures its flow group couples, so reaching this is a caller defect.
        if terms.is_empty() {
            return Err(RootLorentzError::UnsupportedVertex(format!(
                "vertex '{}' has no coupling for color structure {color_idx} in \
                 fermion-flow group {flow_group}",
                vertex.name
            )));
        }
        Ok(VertexInfo { terms })
    }

    /// The tensor-path sign of this vertex, common to all its `(color, lorentz)` terms
    /// (see [`VertexTerm::build_sign`]); with the vertex as the amplitude root it is one
    /// factor of the diagram's convention sign (`root_diagram::vertex_root_signs`).
    ///
    /// A vertex whose couplings disagree on the sign is refused: the sign is lifted to
    /// one factor per vertex, which such a vertex does not have.
    pub(super) fn build_sign(&self) -> Result<i8, RootLorentzError> {
        let signs = self
            .terms
            .iter()
            .map(VertexTerm::build_sign)
            .collect::<Result<Vec<_>, _>>()?;
        uniform_sign(signs, "tensor-path signs", self)
    }

    /// Whether this vertex is evaluated through the rank-2 tensor path, common to all its
    /// terms (see [`VertexTerm::tensor`]).
    pub(super) fn tensor(&self) -> bool {
        let mut it = self.terms.iter().map(|t| t.tensor());
        let Some(first) = it.next() else { return false };
        assert!(
            it.all(|s| s == first),
            "a vertex's couplings mix the tensor path with tree rooting"
        );
        first
    }

    /// The reversed-bilinear parity of this vertex, common to all its terms (see
    /// [`VertexTerm::reversed_sign`]). With the vertex as the amplitude root it is one
    /// factor of the diagram's convention sign (`root_diagram::vertex_root_signs`); the
    /// product over a live tree is
    /// [`live_reversed_parity`](super::root_diagram::DiagramEvalTree::live_reversed_parity).
    ///
    /// A vertex whose couplings disagree on the parity is refused, as for
    /// [`build_sign`](Self::build_sign).
    pub(super) fn reversed_sign(&self) -> Result<i8, RootLorentzError> {
        let signs = self
            .terms
            .iter()
            .map(VertexTerm::reversed_sign)
            .collect::<Result<Vec<_>, _>>()?;
        uniform_sign(signs, "reversed-bilinear parities", self)
    }
}

/// The one sign every entry of `signs` carries (`+1` for none), or a refusal naming
/// `what` and the vertex when they differ.
fn uniform_sign(
    signs: impl IntoIterator<Item = i8>,
    what: &str,
    vertex: &impl std::fmt::Display,
) -> Result<i8, RootLorentzError> {
    let mut it = signs.into_iter();
    let Some(first) = it.next() else { return Ok(1) };
    if it.all(|s| s == first) {
        Ok(first)
    } else {
        Err(RootLorentzError::UnsupportedVertex(format!(
            "the structures of `{vertex}` carry mixed {what}, so the vertex has no single \
             sign to lift into the diagram's"
        )))
    }
}

impl std::fmt::Display for VertexInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(
            self.terms
                .iter()
                .map(|term| format!("{}", term))
                .join(" + ")
                .as_str(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ufo::lorentz::LorentzTerm;

    /// A plain all-scalar term rooted at the amplitude.
    fn scalar_term() -> RootedTerm {
        let term = LorentzTerm {
            coeff: 1.0,
            ops: vec![],
        };
        super::super::root_lorentz::root_term(&term, &[1, 1, 1], &[], None, &[None; 3]).unwrap()
    }

    /// A vertex whose structures disagree on the tensor-path sign, or on the
    /// reversed-bilinear parity, is refused rather than given the first term's sign.
    #[test]
    fn mixed_vertex_signs_are_refused() {
        let plain = scalar_term();
        assert_eq!(plain.build_sign, 1);
        let mut flipped = plain.clone();
        flipped.build_sign = -1;
        let mut reversed = plain.clone();
        reversed.reversed_sign = -reversed.reversed_sign;

        let vertex = |a: &RootedTerm, b: &RootedTerm| VertexInfo {
            terms: vec![
                VertexTerm {
                    terms: vec![a.clone()],
                    coupling_id: CouplingId::from(0),
                },
                VertexTerm {
                    terms: vec![b.clone()],
                    coupling_id: CouplingId::from(1),
                },
            ],
        };
        assert_eq!(vertex(&plain, &plain).build_sign().unwrap(), 1);
        assert_eq!(vertex(&plain, &plain).reversed_sign().unwrap(), 1);
        for (what, a, b) in [
            (
                "across couplings",
                vertex(&plain, &flipped),
                vertex(&plain, &reversed),
            ),
            (
                "within one coupling",
                VertexInfo {
                    terms: vec![VertexTerm {
                        terms: vec![plain.clone(), flipped.clone()],
                        coupling_id: CouplingId::from(0),
                    }],
                },
                VertexInfo {
                    terms: vec![VertexTerm {
                        terms: vec![plain.clone(), reversed.clone()],
                        coupling_id: CouplingId::from(0),
                    }],
                },
            ),
        ] {
            let err = a.build_sign().unwrap_err();
            assert!(
                matches!(&err, RootLorentzError::UnsupportedVertex(why) if why.contains("tensor-path")),
                "{what}: {err:?}"
            );
            let err = b.reversed_sign().unwrap_err();
            assert!(
                matches!(&err, RootLorentzError::UnsupportedVertex(why) if why.contains("reversed-bilinear")),
                "{what}: {err:?}"
            );
        }
    }

    /// A vertex occurrence paired with a color structure its fermion-flow group does
    /// not couple has no term, and is refused by name rather than lowered to an empty
    /// sum. SMEFTsim's `t~ b b~ t` contact couples color structure 0 only through its
    /// second spinor pairing, and color structure 1 only through its first.
    #[test]
    fn uncoupled_color_and_flow_group_is_refused() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../validation/ufo/SMEFTsim_topU3l_MwScheme_UFO");
        let model = UFOModel::load(&dir, Some(&dir.join("restrict_massless.dat"))).unwrap();
        let (index, vertex) = model
            .vertices
            .values()
            .enumerate()
            .find(|(_, v)| v.name.starts_with("V_753#"))
            .expect("SMEFTsim's t~ b b~ t contact");
        let id = VertexId(index);
        assert_eq!(flow_groups(vertex, &model.lorentz).len(), 2);
        let flows = [None; 4];
        for (color_idx, flow_group) in [(0, 0), (1, 1)] {
            let err = VertexInfo::from_ufo(&model, id, color_idx, flow_group, None, &flows)
                .map(|_| ())
                .unwrap_err();
            assert!(
                matches!(&err, RootLorentzError::UnsupportedVertex(why) if why.contains("no coupling")),
                "color {color_idx}, group {flow_group}: {err:?}"
            );
        }
        for (color_idx, flow_group) in [(1, 0), (0, 1)] {
            let info = VertexInfo::from_ufo(&model, id, color_idx, flow_group, None, &flows)
                .unwrap_or_else(|e| panic!("color {color_idx}, group {flow_group}: {e:?}"));
            assert!(!info.terms.is_empty());
        }
    }

    /// Every row of `validation/madgraph/standalone/` on a committed model, compiled once
    /// as it is and once with each charged vertex evaluating its partners'
    /// terms in place of its own: the same complex flow amplitudes at every helicity. The
    /// rows themselves hold the first against MadGraph (`tests/standalone_jamps.rs`), so
    /// this holds the second to it on structures no model in reach writes differently in
    /// its two charge states.
    #[test]
    fn partner_terms_evaluate_to_the_vertexs_own_reading() {
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::helas::eval::{AmplitudeEvaluator, BoundAmplitude};
        use crate::helas::LorentzVector;
        use crate::ufo::{EvaluatedModel, PREFER_PARTNER_TERMS};
        let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let tables = std::fs::read_dir(repo.join("validation/madgraph/standalone")).unwrap();
        let mut tables: Vec<_> = tables.map(|f| f.unwrap().path()).collect();
        tables.sort();
        let mut switched = 0;
        for path in tables {
            let text = std::fs::read_to_string(&path).unwrap();
            let table: serde_json::Value = serde_json::from_str(&text).unwrap();
            let Some(dir) = table["ufo"]["dir"]
                .as_str()
                .filter(|d| d.starts_with("validation/ufo/"))
            else {
                continue;
            };
            let card = table["ufo"]["restrict_card"].as_str();
            let card = card.map(|c| repo.join(c));
            let model = UFOModel::load(&repo.join(dir), card.as_deref()).unwrap();
            let evaluated = EvaluatedModel::from_model(model.clone());
            let key = table["key"].as_str().unwrap();
            let process = format!("generate {}", table["process"].as_str().unwrap());
            let proc_card = parse_proc_card(&process, &ParsingOptions::default()).unwrap();
            let set = generate_from_proc_card(&proc_card, &model)
                .unwrap()
                .remove(0);
            let charged = |id: VertexId| {
                let v = model.vertex_def(id);
                let fermions = v.particles.iter().filter(|&&p| model.particle(p).spin == 2);
                fermions.count() == 2 && model.antiparticle_slots(v, v).is_none()
            };
            let mut vertices = set.diagrams.iter().flat_map(|d| &d.vertices);
            if !vertices.any(|v| charged(v.interaction)) {
                continue;
            }
            let own = AmplitudeEvaluator::compile(&set, &model).unwrap();
            PREFER_PARTNER_TERMS.set(true);
            let partners = AmplitudeEvaluator::compile(&set, &model).unwrap();
            PREFER_PARTNER_TERMS.set(false);
            switched += 1;

            let momenta: Vec<LorentzVector<f64>> = table["points"][0]["momenta"]
                .as_array()
                .unwrap()
                .iter()
                .map(|k| {
                    let c = |i: usize| k[i].as_f64().unwrap();
                    LorentzVector::new(c(0), c(1), c(2), c(3))
                })
                .collect();
            let flows = |evaluator: &AmplitudeEvaluator| {
                let bound = BoundAmplitude::<f64>::bind(evaluator, &evaluated);
                let mut scratch = bound.scratch_space();
                own.helicities()
                    .iter()
                    .flat_map(|h| {
                        if evaluator.n_flows() == 1 {
                            vec![bound.eval_amplitude(&momenta, h, &mut scratch)]
                        } else {
                            bound.run_flows(&momenta, h, &mut scratch)
                        }
                    })
                    .collect::<Vec<_>>()
            };
            let (a, b) = (flows(&own), flows(&partners));
            let scale = a.iter().map(|x| x.norm()).fold(0.0, f64::max);
            assert!(scale > 0.0, "{key}: every amplitude vanishes");
            for (x, y) in a.iter().zip(&b) {
                assert!((x - y).norm() <= 1e-12 * scale, "{key}: {x} against {y}");
            }
        }
        assert!(switched >= 50, "{switched} rows with a charged vertex");
    }
}
