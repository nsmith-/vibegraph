//! The numerator of a one-loop diagram as a polynomial in the loop momentum.
//!
//! [`LoopWalk`] compiles a [`LoopDiagram`] against a model and evaluates it at one
//! phase-space point and one helicity assignment, for massless QCD lines in the loop:
//! gluons in Feynman gauge, ghosts and quarks. The trees attached to the loop are
//! evaluated first, vertices and propagators with their denominators, into one
//! wavefunction per tree. The walk then cuts the loop at `D_0`, puts each value of the
//! cut line's index in turn on it, and carries it round the cycle of
//! [`diagrams`](super::diagrams): through `V_0` with its attached currents, through the
//! numerator of `D_1`, through `V_1`, and so on to the numerator of `D_0`, where the
//! trace closes it. Each vertex and each numerator is an operator affine in `q`, so the
//! walk multiplies polynomials.
//!
//! The vertices are the tree evaluator's: the same rooted structures, the same kernels,
//! the same couplings and the same phase of `−i` per propagator.
//!
//! # The identity
//!
//! For an amplitude `A`, whose helicity amplitude is `A(diagram, λ)` in the convention
//! of the tree evaluator (`i𝓜` up to the evaluator's phase, which is common to every
//! diagram of a process and to its Born),
//!
//! ```text
//! A(diagram, λ) = Σ_chain colour(chain) · ∫ d^D q/(2π)^D  N_chain(q) / (D_0 ⋯ D_{N−1})
//!               = i/(16π²) · (4π)^ε/Γ(1−ε) · Σ_chain colour(chain) · Σ_r N_{μ1…μr} T^{μ1…μr}
//! ```
//!
//! up to `O(ε)`, with `μ^{2ε}` absorbed in the integrals `T` of [the parent](super) and
//! [`LOOP_PREFACTOR`] the number `1/(16π²)`. The sum over `r` is what
//! [`contract`](super::tensor::contraction::contract) returns for
//! [`numerator`](ChainNumerator::numerator), [`offsets`](LoopIntegrand::offsets) and the
//! coefficients of [`propagators`](LoopIntegrand::propagators), and
//! `D_k = (q + p_k)² + i0`.
//!
//! `colour(chain)` is the colour of the diagram with structure `chain[v]` of the UFO
//! colour list at vertex `v`, in [`LoopDiagram::vertices`] order, read slot by slot as
//! the tree code reads it. It is not evaluated here.
//!
//! # What `N` contains
//!
//! Everything but the colour, the loop denominators and the measure:
//!
//! * the couplings of every vertex, as the model writes them (with their `i`), of the
//!   loop and of the attached trees;
//! * `−i` and the numerator of every propagator; for the attached trees also the
//!   denominator;
//! * `1/`[`symmetry_factor`](LoopDiagram::symmetry_factor),
//!   [`closed_line_sign`](LoopDiagram::closed_line_sign) and
//!   [`fermion_pairing_sign`](LoopDiagram::fermion_pairing_sign);
//! * the signs that relate the kernels to the tree evaluator's amplitudes, which are
//!   products over the lines and vertices of the graph and are taken over it unchanged,
//!   the loop included: `−1` per fermion, scalar or ghost propagator (the kernels' `−i`
//!   for `+i`), `−1` per open fermion line with both ends in the final state, and the
//!   vertex signs of [`RootedVertex::new`](vertex::RootedVertex::new).
//!
//! An open fermion line through the loop therefore takes what the same line takes in a
//! tree, one `−1` per propagator on it, and no further sign.
//!
//! `N` is four-dimensional: its Lorentz and Dirac algebra are done at `D = 4`, and `q²`
//! in it is the square of the four-dimensional part of `q`. The rational terms this
//! leaves out are not included anywhere here.

mod affine;
pub(in crate::oneloop) mod sum;
mod table;
pub(in crate::oneloop) mod vertex;
pub(in crate::oneloop) mod walk;

#[cfg(test)]
pub(in crate::oneloop) mod tests;

use thiserror::Error;

use self::affine::Affine;
use self::vertex::RootedVertex;
use self::walk::{entering, propagator_operator, scale_of, trace, Line, Passage};
use super::diagrams::{ClosedLine, LoopDiagram, MAX_LOOP_PROPAGATORS};
use super::tensor::contraction::Numerator;
use super::tensor::reduction::Propagators;
use crate::diagrams::diagram::{Ray, RaySlot, VtxIdx};
use crate::helas::color::colorize::used_color_indices;
pub use crate::helas::eval::vertex_layer::RootLorentzError;
use crate::helas::eval::vertex_layer::{
    build_external_core, external_leg, kernel, vertex_flow_group, Adjoint, ExtLegInfo, LegAdjoint,
    WaveformSlot,
};
use crate::helas::repr::lorentz::LorentzVector;
use crate::ufo::particles::ParticleId;
use crate::ufo::{EvaluatedModel, UFOModel};

/// `1/(16π²)`. An amplitude is `i` times this times `(4π)^ε/Γ(1−ε)` times the sum of the
/// contracted integrals: see [the module](self#the-identity).
pub const LOOP_PREFACTOR: f64 = 1.0 / (16.0 * std::f64::consts::PI * std::f64::consts::PI);

/// Why a loop diagram has no numerator here.
#[derive(Clone, Debug, Error)]
pub enum NumeratorError {
    #[error("'{particle}' in the loop is massive; the walk covers massless loop lines")]
    MassiveLine { particle: String },
    #[error(
        "'{particle}' in the loop is neither a gluon, a ghost nor a quark; the walk covers \
         no other loop line"
    )]
    UnsupportedLine { particle: String },
    #[error("the loop has {n} propagators; the integrals stop at {MAX_LOOP_PROPAGATORS}")]
    TooManyPropagators { n: usize },
    #[error(
        "vertex '{vertex}' on the loop, with the propagator that follows it, has {power} \
         powers of the loop momentum; the walk covers one, which bounds the rank by the \
         number of propagators"
    )]
    MomentumPower { vertex: String, power: usize },
    #[error("vertex '{vertex}' has a structure the walk does not evaluate: {structure}")]
    UnsupportedStructure { vertex: String, structure: String },
    #[error(transparent)]
    Rooting(#[from] RootLorentzError),
}

/// The integrand of one diagram at one phase-space point and helicity assignment.
#[derive(Clone, Debug)]
pub struct LoopIntegrand {
    /// The loop propagators, all massless, with the invariants `(p_j − p_k)²`. One that
    /// is the squared momentum of a single external leg is that leg's squared mass
    /// exactly, so it is `0.0` for a massless leg.
    pub propagators: Propagators,
    /// The offset momenta `p_1 … p_{N−1}`; `p_0 = 0`.
    pub offsets: Vec<LorentzVector<f64>>,
    /// The numerators, one per chain of colour structures, in ascending order of chain.
    pub numerators: Vec<ChainNumerator>,
}

/// The numerator of a diagram at one choice of colour structure per vertex.
#[derive(Clone, Debug)]
pub struct ChainNumerator {
    /// The UFO colour structure of each vertex, in [`LoopDiagram::vertices`] order.
    pub chain: Vec<u8>,
    pub numerator: Numerator,
}

/// What fills an input slot of a vertex.
#[derive(Clone, Copy, Debug)]
enum Input {
    /// The loop line entering the vertex.
    LoopLine,
    Leg(usize),
    /// The tree whose nearest vertex to the loop is this one.
    Tree(usize),
}

/// A vertex rooted at the slot that leads round the loop, or towards it.
#[derive(Clone, Debug)]
struct VertexPlan {
    /// The rooted vertex per colour structure it has a coupling for.
    by_colour: Vec<(u8, RootedVertex)>,
    /// The input slots, in slot order.
    inputs: Vec<Input>,
}

impl VertexPlan {
    fn at_colour(&self, colour: u8) -> &RootedVertex {
        let found = self.by_colour.iter().find(|(c, _)| *c == colour);
        &found
            .expect("a chain names a colour structure the vertex has a coupling for")
            .1
    }

    /// Position of the loop line among the inputs.
    fn loop_position(&self) -> usize {
        let on_loop = |i: &Input| matches!(i, Input::LoopLine);
        self.inputs
            .iter()
            .position(on_loop)
            .expect("a loop vertex is entered by a loop line")
    }
}

/// The propagator that leads from a tree vertex towards the loop.
#[derive(Clone, Copy, Debug, PartialEq)]
struct TreeLine {
    particle: ParticleId,
    /// Whether the line is spacelike, where the tree evaluator gives it no width.
    spacelike: bool,
}

/// A loop diagram ready to be evaluated. See [the module](self).
#[derive(Clone, Debug)]
pub struct LoopWalk {
    lines: Vec<Line>,
    legs: Vec<ExtLegInfo>,
    /// Every vertex, the loop's first, in the diagram's order.
    vertices: Vec<VertexPlan>,
    /// The line leaving each vertex beyond the loop's.
    tree_lines: Vec<TreeLine>,
    /// The external legs that enter at each loop vertex.
    entering: Vec<Vec<usize>>,
    /// The part of `N` that is a number of the graph.
    factor: f64,
    /// The highest power of the loop momentum at each loop vertex, with the propagator
    /// numerator behind it.
    powers: Vec<usize>,
    /// The degree of `N`, the sum of the powers.
    rank: usize,
    chains: Vec<Vec<u8>>,
}

impl LoopWalk {
    /// Prepare `diagram` for evaluation. `model` decides which loop lines are massless;
    /// its values are otherwise not read until [`evaluate`](Self::evaluate).
    pub fn compile(
        diagram: &LoopDiagram,
        model: &EvaluatedModel,
    ) -> Result<LoopWalk, NumeratorError> {
        let ufo = model.model().as_ref();
        let n = diagram.n_loop();
        if n > MAX_LOOP_PROPAGATORS {
            return Err(NumeratorError::TooManyPropagators { n });
        }
        let (legs, bindings) = external_legs(diagram, ufo);
        let ends = line_ends(diagram, ufo, &bindings);
        let lines = (0..n)
            .map(|k| loop_line(diagram, model, k, &ends))
            .collect::<Result<Vec<_>, _>>()?;

        let mut vertices = Vec::with_capacity(diagram.vertices().len());
        let mut tree_lines = Vec::new();
        for (v, vertex) in diagram.vertices().iter().enumerate() {
            let output = if v < n {
                diagram.cycle()[v].slot_out.0
            } else {
                let leading = |p: &&crate::diagrams::diagram::Prop| p.endpoints[0].0 == VtxIdx(v);
                let prop = diagram.props()[n..]
                    .iter()
                    .find(leading)
                    .expect("a tree vertex has a line leading towards the loop");
                tree_lines.push(TreeLine {
                    particle: prop.particle,
                    spacelike: prop.is_spacelike(diagram.n_in()),
                });
                prop.endpoints[0].1 .0
            };
            let inputs = (0..vertex.rays.len())
                .filter(|&slot| slot != output)
                .map(|slot| match vertex.rays[slot] {
                    _ if v < n && slot == diagram.cycle()[v].slot_in.0 => Input::LoopLine,
                    Ray::Leg(leg) => Input::Leg(leg.0),
                    Ray::Prop { prop, .. } => Input::Tree(diagram.prop(prop).endpoints[0].0 .0),
                })
                .collect();
            let by_colour = used_color_indices(ufo, vertex)
                .into_iter()
                .map(|colour| {
                    let rooted = RootedVertex::new(
                        ufo,
                        vertex.interaction,
                        colour,
                        vertex.flow_group,
                        output,
                        &ends[v],
                    )?;
                    Ok((colour as u8, rooted))
                })
                .collect::<Result<Vec<_>, NumeratorError>>()?;
            vertices.push(VertexPlan { by_colour, inputs });
        }

        let mut loop_powers = Vec::with_capacity(n);
        for k in 0..n {
            let plan = &vertices[k];
            let position = [plan.loop_position()];
            let powers = plan
                .by_colour
                .iter()
                .map(|(_, v)| v.momentum_power(&position, true));
            let line = usize::from(matches!(lines[(k + 1) % n], Line::Quark(_)));
            let power = powers.max().unwrap_or(0) + line;
            if power > 1 {
                return Err(NumeratorError::MomentumPower {
                    vertex: diagram.vertices()[k].interaction_name(ufo).to_owned(),
                    power,
                });
            }
            loop_powers.push(power);
        }

        let mut chains: Vec<Vec<u8>> = vec![Vec::new()];
        for plan in &vertices {
            chains = chains
                .iter()
                .flat_map(|chain| {
                    plan.by_colour.iter().map(|&(colour, _)| {
                        let mut next = chain.clone();
                        next.push(colour);
                        next
                    })
                })
                .collect();
        }

        Ok(LoopWalk {
            lines,
            legs,
            vertices,
            tree_lines,
            entering: diagram
                .cycle()
                .iter()
                .map(|v| v.trees.iter().flat_map(|t| &t.legs).map(|l| l.0).collect())
                .collect(),
            factor: graph_factor(diagram, ufo),
            rank: loop_powers.iter().sum(),
            powers: loop_powers,
            chains,
        })
    }

    /// The integrand at external `momenta` (physical, energies positive) and
    /// `helicities`, in the order of the diagram's legs.
    ///
    /// # Panics
    ///
    /// If either list does not have one entry per external leg.
    pub fn evaluate(
        &self,
        model: &EvaluatedModel,
        momenta: &[LorentzVector<f64>],
        helicities: &[i32],
    ) -> LoopIntegrand {
        let external = self.external_wavefunctions(model, momenta, helicities);
        self.evaluate_external(model, momenta, &external)
    }

    /// [`evaluate`](Self::evaluate) with these wavefunctions on the external legs, in
    /// the legs' order; `momenta` must be the ones they carry.
    pub(in crate::oneloop) fn evaluate_external(
        &self,
        model: &EvaluatedModel,
        momenta: &[LorentzVector<f64>],
        external: &[WaveformSlot<f64>],
    ) -> LoopIntegrand {
        let (propagators, offsets) = self.denominators(model, momenta);
        let from_first = self.offsets(momenta);
        let numerators = self
            .chains
            .iter()
            .map(|chain| {
                let attached = self.attached_currents(model, external, chain);
                ChainNumerator {
                    chain: chain.clone(),
                    numerator: self.numerator(model, chain, &attached, &from_first),
                }
            })
            .collect();
        LoopIntegrand {
            propagators,
            offsets,
            numerators,
        }
    }

    /// The propagators and offsets of the [`LoopIntegrand`], which no helicity or chain
    /// enters.
    pub(in crate::oneloop) fn denominators(
        &self,
        model: &EvaluatedModel,
        momenta: &[LorentzVector<f64>],
    ) -> (Propagators, Vec<LorentzVector<f64>>) {
        let offsets = self.offsets(momenta)[1..].to_vec();
        (self.propagators(model, momenta), offsets)
    }

    /// The chains of colour structures [`evaluate`](Self::evaluate) returns numerators
    /// for, in its order.
    pub fn chains(&self) -> &[Vec<u8>] {
        &self.chains
    }

    /// What runs along each loop propagator.
    pub(in crate::oneloop) fn lines(&self) -> &[Line] {
        &self.lines
    }

    /// The degree of the numerators in the loop momentum.
    pub fn rank(&self) -> usize {
        self.rank
    }

    /// The wavefunction of every external leg.
    ///
    /// # Panics
    ///
    /// If either list does not have one entry per external leg.
    pub(in crate::oneloop) fn external_wavefunctions(
        &self,
        model: &EvaluatedModel,
        momenta: &[LorentzVector<f64>],
        helicities: &[i32],
    ) -> Vec<WaveformSlot<f64>> {
        assert_eq!(momenta.len(), self.legs.len(), "one momentum per leg");
        assert_eq!(helicities.len(), self.legs.len(), "one helicity per leg");
        self.legs
            .iter()
            .map(|leg| {
                build_external_core(
                    momenta[leg.leg_idx],
                    helicities[leg.leg_idx],
                    leg.spin,
                    leg.charge,
                    leg.incoming,
                    model.mass(leg.id),
                )
            })
            .collect()
    }

    /// The currents attached at each loop vertex, as [`attached_at`](Self::attached_at)
    /// gives them.
    fn attached_currents(
        &self,
        model: &EvaluatedModel,
        external: &[WaveformSlot<f64>],
        chain: &[u8],
    ) -> Vec<Vec<WaveformSlot<f64>>> {
        (0..self.lines.len())
            .map(|k| self.attached_at(model, external, chain, k))
            .collect()
    }

    /// The currents entering vertex `v` other than by the loop line, in slot order, each
    /// with its trees' vertices and propagators but without their signs, which are in
    /// [`constant`](Self::constant).
    fn attached_at(
        &self,
        model: &EvaluatedModel,
        external: &[WaveformSlot<f64>],
        chain: &[u8],
        v: usize,
    ) -> Vec<WaveformSlot<f64>> {
        let inputs = self.vertices[v].inputs.iter();
        inputs
            .filter_map(|input| match *input {
                Input::LoopLine => None,
                Input::Leg(leg) => Some(external[leg]),
                Input::Tree(tree) => Some(self.tree_current(model, external, chain, tree)),
            })
            .collect()
    }

    /// The propagated current leaving tree vertex `v` towards the loop.
    fn tree_current(
        &self,
        model: &EvaluatedModel,
        external: &[WaveformSlot<f64>],
        chain: &[u8],
        v: usize,
    ) -> WaveformSlot<f64> {
        let inputs = self.attached_at(model, external, chain, v);
        let current = self.vertices[v].at_colour(chain[v]).current(model, &inputs);
        let line = self.tree_lines[v - self.lines.len()];
        let width = if line.spacelike {
            0.0
        } else {
            model.width(line.particle)
        };
        kernel::propagate_core(&current, model.mass(line.particle), width)
    }

    /// The vertices and propagator numerators the walk meets, `V_0, D_1, V_1, …, D_0`,
    /// with `attached` at the loop vertices and `offsets` `p_0 … p_{N−1}`.
    fn operators(
        &self,
        model: &EvaluatedModel,
        chain: &[u8],
        attached: &[Vec<WaveformSlot<f64>>],
        offsets: &[LorentzVector<f64>],
    ) -> Vec<Affine> {
        let n = self.lines.len();
        let currents = attached.iter().flatten().map(entering);
        let unit = scale_of(currents.chain(offsets.iter().copied()));
        (0..n)
            .flat_map(|k| {
                let next = (k + 1) % n;
                let plan = &self.vertices[k];
                let passage = Passage {
                    vertex: plan.at_colour(chain[k]),
                    position: plan.loop_position(),
                    line_in: self.lines[k],
                };
                [
                    passage.vertex_operator(model, &attached[k], offsets[k], unit),
                    propagator_operator(self.lines[next], offsets[next], unit),
                ]
            })
            .collect()
    }

    /// Everything of `N` that does not depend on `q` or the wavefunctions: the graph's
    /// factor and the signs of the vertices beyond the loop, at `chain`.
    fn constant(&self, chain: &[u8]) -> f64 {
        let trees = self.lines.len()..self.vertices.len();
        trees.fold(self.factor, |factor, v| {
            factor * f64::from(self.vertices[v].at_colour(chain[v]).sign)
        })
    }

    fn numerator(
        &self,
        model: &EvaluatedModel,
        chain: &[u8],
        attached: &[Vec<WaveformSlot<f64>>],
        offsets: &[LorentzVector<f64>],
    ) -> Numerator {
        let operators = self.operators(model, chain, attached, offsets);
        let mut numerator = trace(self.lines[0], &operators, self.rank);
        let constant = self.constant(chain);
        for coefficient in numerator.coefficients_mut() {
            *coefficient *= constant;
        }
        numerator
    }

    /// The offsets `p_0 … p_{N−1}`.
    fn offsets(&self, momenta: &[LorentzVector<f64>]) -> Vec<LorentzVector<f64>> {
        (0..self.lines.len())
            .map(|k| self.momentum_of(self.entering[..k].iter().flatten(), momenta))
            .collect()
    }

    /// The momentum the external `legs` bring in together.
    fn momentum_of<'a>(
        &self,
        legs: impl IntoIterator<Item = &'a usize>,
        momenta: &[LorentzVector<f64>],
    ) -> LorentzVector<f64> {
        legs.into_iter()
            .fold(LorentzVector::new(0.0, 0.0, 0.0, 0.0), |sum, &leg| {
                if self.legs[leg].incoming {
                    sum + momenta[leg]
                } else {
                    sum - momenta[leg]
                }
            })
    }

    /// `(p_j − p_k)²` for `j < k`: the square of what the vertices `V_j … V_{k−1}` take
    /// in, or equally of what the others do.
    fn invariant(
        &self,
        j: usize,
        k: usize,
        model: &EvaluatedModel,
        momenta: &[LorentzVector<f64>],
    ) -> f64 {
        let between: Vec<usize> = self.entering[j..k].concat();
        let others: Vec<usize> = [&self.entering[..j], &self.entering[k..]].concat().concat();
        let side = if between.len() <= others.len() {
            between
        } else {
            others
        };
        if let [leg] = side[..] {
            return model.mass(self.legs[leg].id).powi(2);
        }
        self.momentum_of(&side, momenta).m2()
    }

    fn propagators(&self, model: &EvaluatedModel, momenta: &[LorentzVector<f64>]) -> Propagators {
        let p = |j, k| self.invariant(j, k, model, momenta);
        match self.lines.len() {
            2 => Propagators::bubble(p(0, 1), [0.0; 2]),
            3 => Propagators::triangle([p(0, 1), p(1, 2), p(0, 2)], [0.0; 3]),
            4 => Propagators::quadrangle(
                [p(0, 1), p(1, 2), p(2, 3), p(0, 3), p(0, 2), p(1, 3)],
                [0.0; 4],
            ),
            n => unreachable!("a compiled loop has two to four propagators, not {n}"),
        }
    }
}

/// The external wavefunctions to build, and the spinor binding of each. A final-state
/// fermion whose line starts at an initial-state one is its physical self; one whose
/// line ends in the final state too is read crossed, as in a tree.
fn external_legs(
    diagram: &LoopDiagram,
    model: &UFOModel,
) -> (Vec<ExtLegInfo>, Vec<Option<LegAdjoint>>) {
    let incoming = |leg: usize| diagram.legs()[leg].incoming;
    let mut uncrossed = vec![false; diagram.legs().len()];
    for (ends, _) in diagram.open_fermion_lines() {
        let [a, b] = ends.map(|l| l.0);
        if incoming(a) != incoming(b) {
            uncrossed[if incoming(a) { b } else { a }] = true;
        }
    }
    diagram
        .legs()
        .iter()
        .map(|leg| {
            external_leg(
                model,
                leg.particle,
                leg.leg_idx,
                leg.charge,
                leg.spin,
                leg.incoming,
                uncrossed[leg.leg_idx.0],
            )
        })
        .unzip()
}

/// Per vertex and slot, the binding of the external leg reached by following the fermion
/// line out of the vertex through that slot, or `None` for a boson or ghost slot.
///
/// A closed fermion loop reaches no leg. It is walked along the particle, as a ket: each
/// of its vertices has the ket at the slot the loop enters by and the bra at the other.
fn line_ends(
    diagram: &LoopDiagram,
    model: &UFOModel,
    bindings: &[Option<LegAdjoint>],
) -> Vec<Vec<Option<LegAdjoint>>> {
    let end = |mut v: usize, mut slot: usize| loop {
        match diagram.vertices()[v].rays[slot] {
            Ray::Leg(leg) => return bindings[leg.0],
            Ray::Prop { prop, end } => {
                let (next, RaySlot(entered)) = diagram.prop(prop).endpoints[1 - end];
                let vertex = diagram.vertex(next);
                let group = vertex_flow_group(model, vertex.interaction, vertex.flow_group);
                (v, slot) = (next.0, group.partner(entered));
            }
        }
    };
    let closed = diagram.closed_line() == Some(ClosedLine::Fermion);
    (0..diagram.vertices().len())
        .map(|v| {
            let vertex = &diagram.vertices()[v];
            let particles = &model.vertex_def(vertex.interaction).particles;
            (0..vertex.rays.len())
                .map(|slot| {
                    if model.particle(particles[slot]).spin != 2 {
                        return None;
                    }
                    let passage = (closed && v < diagram.n_loop()).then(|| &diagram.cycle()[v]);
                    let bound = |adjoint| {
                        Some(LegAdjoint {
                            adjoint,
                            crossed: false,
                        })
                    };
                    match passage {
                        Some(p) if slot == p.slot_in.0 => bound(Adjoint::Ket),
                        Some(p) if slot == p.slot_out.0 => bound(Adjoint::Bra),
                        _ => end(v, slot),
                    }
                })
                .collect()
        })
        .collect()
}

/// What runs along `D_k`, refusing what the walk does not cover.
fn loop_line(
    diagram: &LoopDiagram,
    model: &EvaluatedModel,
    k: usize,
    ends: &[Vec<Option<LegAdjoint>>],
) -> Result<Line, NumeratorError> {
    let id = diagram.loop_props()[k].particle;
    let particle = model.model().particle(id);
    let name = || particle.name.clone();
    let line = if particle.is_ghost() && particle.color.abs() == 8 {
        Line::Ghost
    } else if particle.spin == 3 && particle.color.abs() == 8 && particle.is_self_conjugate {
        Line::Gluon
    } else if particle.spin == 2 && particle.color.abs() == 3 {
        let binding = ends[k][diagram.cycle()[k].slot_in.0];
        Line::Quark(binding.expect("a quark's slot has a spinor").adjoint)
    } else {
        return Err(NumeratorError::UnsupportedLine { particle: name() });
    };
    if model.mass(id) != 0.0 {
        return Err(NumeratorError::MassiveLine { particle: name() });
    }
    Ok(line)
}

/// The factor of the graph as a whole: `1/symmetry_factor`, the closed line's sign, the
/// open lines' pairing parity, `−1` per open line with both ends in the final state, and
/// `−1` per fermion, scalar or ghost propagator.
fn graph_factor(diagram: &LoopDiagram, model: &UFOModel) -> f64 {
    let crossed = diagram
        .open_fermion_lines()
        .filter(|(ends, _)| ends.iter().all(|l| !diagram.legs()[l.0].incoming))
        .count();
    let flipped = diagram
        .props()
        .iter()
        .filter(|p| matches!(model.particle(p.particle).spin.abs(), 1 | 2))
        .count();
    let sign = diagram.closed_line_sign() * diagram.fermion_pairing_sign();
    let parity = if (crossed + flipped) % 2 == 0 {
        1.0
    } else {
        -1.0
    };
    parity * f64::from(sign) / diagram.symmetry_factor() as f64
}
