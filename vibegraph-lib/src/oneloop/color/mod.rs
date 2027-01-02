//! The colour of one-loop and counterterm diagrams, projected on the Born's colour flows.
//!
//! With the Born amplitude `Σ_f J_f C_f` over its colour flows, and a loop or counterterm
//! diagram `Σ_choice K_choice C_choice` over the choices of one colour structure at each
//! of its vertices, the interference summed over colours is
//!
//! ```text
//! Σ_colours M_1 M_0* = Σ_choice Σ_f K_choice J_f* ⟨C_f|C_choice⟩,
//! ⟨C_f|C_choice⟩ = Σ_colours C_choice C_f*.
//! ```
//!
//! [`BornColor`] computes the `⟨C_f|C_choice⟩` exactly at `N_c = 3`, as a
//! [`ColorProjection`]. `C_choice` need not lie in the space the `C_f` span (a loop brings
//! double traces); what lies outside it does not interfere and is not seen here.
//!
//! The strings are read, crossed and reduced by the tree code
//! ([`colorize`](crate::helas::color)), so the numbers belong to the evaluator's colour
//! amplitudes `J_f`. A structure is in general complex: every `f` of a diagram contributes
//! one factor `i` relative to the traces the flows are written in, so all the overlaps of
//! one choice are real or all are imaginary.
//!
//! # The choice of structures
//!
//! A choice is keyed by its *chain*, the index of the structure taken at each vertex in the
//! UFO vertex's `color` list, exactly as the tree code keys a diagram's:
//!
//! * for a loop diagram, one entry per vertex in the order of
//!   [`LoopDiagram::vertices`], the loop's vertices first;
//! * for a counterterm, first the counterterm vertex's structure
//!   ([`CtTerm::color`](crate::ufo::loop_model::CtTerm)), then the vertices of the attached
//!   trees, which are [`LoopDiagram::vertices`]`[n_loop..]` of the diagram that carries it.
//!
//! The integer in front of a UFO structure (the 2 of an octet `Identity`) is in the
//! overlap. Signs and symmetry factors of the diagram are not.
//!
//! # Counterterms on a loop's external structure
//!
//! `R2` and ultraviolet vertices stand in the place of a whole loop, joined to the trees
//! attached to it. [`attach_counterterms`] says which vertices go with the loops of a
//! process, once per distinct set of trees, and which tree stands in which slot:
//!
//! **The leg order.** The trees are taken by ascending lowest external leg
//! ([`external_trees`]), and the slots of the counterterm vertex are filled in order, each
//! with the first tree not yet used that has the slot's particle at the loop: the particle
//! of the slot it fills in the loop's own vertex. [`CountertermAttachment::roots`] is the
//! result, and the colour and the Lorentz structure of one term must both be evaluated with
//! it. Another assignment of like particles would do as well for the sum over a vertex's
//! terms, which is Bose symmetric, and not for a term by itself: `f(1,2,3)` changes sign.
//!
//! Wavefunction counterterms multiply the Born and need no colour of their own. A `UVtree`
//! vertex is an insertion in a Born diagram, not in the place of a loop, and is not attached
//! here.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use num_complex::Complex;
use num_rational::Ratio;
use num_traits::{CheckedAdd, CheckedMul, FromPrimitive, Zero};
use thiserror::Error;

use super::diagrams::{AttachedTree, LoopDiagram};
use crate::diagrams::diagram::Ray;
use crate::helas::color::colorize::{
    check_propagator_reps, colorize_graph, colorize_network, try_cf_entry, NetworkVertex, NC,
};
use crate::helas::color::factor::{ColorFactor, ColorString};
use crate::helas::color::{ColorAlgebraError, ColorBasis, ImmutableString};
use crate::helas::repr::{Real, C};
use crate::ufo::loop_model::{CtKind, CtTerm, CtVertex, LoopModel, LoopParticles};
use crate::ufo::particles::ParticleId;
use crate::ufo::UFOModel;

#[cfg(test)]
pub(in crate::oneloop) mod tests;

/// Why a diagram's colour has no overlap with the Born's.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum LoopColorError {
    /// A structure or representation the algebra does not read, a sextet generator among
    /// them.
    #[error(transparent)]
    Algebra(#[from] ColorAlgebraError),
    /// The algebra read every structure and has no rule to contract their product to a
    /// number.
    #[error("the colour contraction with Born flow {} leaves {rest} uncontracted", .flow + 1)]
    Uncontracted {
        /// The flow's position in the Born basis, from 0.
        flow: usize,
        /// The tensors left over.
        rest: String,
    },
    /// A counterterm vertex of a type with no rule for where it goes, on the external
    /// structure of one of the loops.
    #[error("no rule attaches the counterterm vertex '{vertex}' of type '{kind}' to a loop")]
    UnknownCounterterm { vertex: String, kind: String },
}

/// `⟨C_f|C_choice⟩` of every colour-structure choice of one diagram with every Born flow,
/// exact at `N_c = 3`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColorProjection {
    chains: Vec<Vec<u8>>,
    n_flows: usize,
    /// Choice-major, then the Born flows in the order of the basis.
    weights: Vec<Complex<Ratio<i64>>>,
}

impl ColorProjection {
    /// The chain of every choice, in lexicographic order of the vertices' structures.
    pub fn chains(&self) -> &[Vec<u8>] {
        &self.chains
    }

    /// The index of the choice with this chain.
    pub fn choice(&self, chain: &[u8]) -> Option<usize> {
        self.chains.iter().position(|c| c == chain)
    }

    /// `⟨C_f|C_choice⟩` over the Born flows `f`.
    #[cfg(test)]
    pub fn flows(&self, choice: usize) -> &[Complex<Ratio<i64>>] {
        &self.weights[choice * self.n_flows..(choice + 1) * self.n_flows]
    }

    /// The overlaps as scalars of the field `F`, for evaluation.
    pub fn bind<F: Real + FromPrimitive>(&self) -> BoundColorProjection<F> {
        let scalar = |r: Ratio<i64>| {
            F::from_i64(*r.numer()).expect("overlap numerator convertible to scalar")
                / F::from_i64(*r.denom()).expect("overlap denominator convertible to scalar")
        };
        BoundColorProjection {
            n_flows: self.n_flows,
            weights: self
                .weights
                .iter()
                .map(|w| C::new(scalar(w.re), scalar(w.im)))
                .collect(),
        }
    }
}

/// [`ColorProjection`] at scalar precision `F`. Choices and flows are numbered as there.
#[derive(Clone, Debug)]
pub struct BoundColorProjection<F: Real> {
    n_flows: usize,
    weights: Box<[C<F>]>,
}

impl<F: Real> BoundColorProjection<F> {
    /// `⟨C_f|C_choice⟩` over the Born flows `f`.
    pub fn flows(&self, choice: usize) -> &[C<F>] {
        &self.weights[choice * self.n_flows..(choice + 1) * self.n_flows]
    }

    /// `Σ_f J_f* ⟨C_f|C_choice⟩`: what the amplitude `K_choice` is multiplied by in the
    /// colour-summed `M_1 M_0*`. `jamp(f)` is the Born's `J_f`.
    pub fn against_born(&self, choice: usize, jamp: impl Fn(usize) -> C<F>) -> C<F> {
        self.flows(choice)
            .iter()
            .enumerate()
            .fold(C::new(F::zero(), F::zero()), |sum, (f, &w)| {
                sum + jamp(f).conj() * w
            })
    }
}

/// The colour flows of a Born subprocess, to project other diagrams of the same external
/// legs on.
#[derive(Clone, Debug)]
pub struct BornColor {
    flows: Vec<ImmutableString>,
    /// The overlaps of each reduced structure met so far with every flow. They are real:
    /// both sides are products of generator strings with unit coefficient.
    overlaps: HashMap<ImmutableString, Vec<Ratio<i64>>>,
}

impl From<&ColorBasis> for BornColor {
    /// The flows of [`colorize_process`](crate::helas::color::colorize_process), in its
    /// order, which is that of the evaluator's colour amplitudes.
    fn from(basis: &ColorBasis) -> Self {
        BornColor::new(basis.elements.iter().map(|e| e.structure.clone()).collect())
    }
}

impl BornColor {
    /// Project on these flows, in this order.
    pub fn new(flows: Vec<ImmutableString>) -> Self {
        BornColor {
            flows,
            overlaps: HashMap::new(),
        }
    }

    /// The number of flows.
    pub fn n_flows(&self) -> usize {
        self.flows.len()
    }

    /// Every reduced structure met in the diagrams projected so far, in a fixed order.
    /// Together they span the colour of those diagrams, and may be linearly dependent.
    pub(in crate::oneloop) fn structures(&self) -> Vec<ImmutableString> {
        let mut met: Vec<_> = self.overlaps.keys().cloned().collect();
        met.sort_unstable();
        met
    }

    /// The overlaps of a one-loop diagram.
    pub fn loop_diagram(
        &mut self,
        model: &UFOModel,
        diagram: &LoopDiagram,
    ) -> Result<ColorProjection, LoopColorError> {
        self.project(colorize_graph(model, diagram.vertices(), diagram.props())?)
    }

    /// The overlaps of a counterterm vertex in the place of a loop, for each of the colour
    /// structures the attachment has a term for. `diagram` is the one `attachment` was made
    /// on, [`CountertermAttachment::diagram`].
    pub fn counterterm(
        &mut self,
        loops: &LoopModel,
        diagram: &LoopDiagram,
        attachment: &CountertermAttachment,
    ) -> Result<ColorProjection, LoopColorError> {
        let (_, vertex) = attachment.vertex(loops);
        let used: BTreeSet<usize> = attachment.terms.iter().map(|t| t.color).collect();
        let structures = used.into_iter().map(|c| (c, &vertex.color[c])).collect();
        let model = loops.model();
        let vertex = NetworkVertex::new(model, structures, &vertex.particles, &attachment.roots);
        self.in_place_of_the_loop(model, diagram, vertex)
    }

    /// The overlaps of `diagram`'s attached trees joined at `vertex`.
    fn in_place_of_the_loop(
        &mut self,
        model: &UFOModel,
        diagram: &LoopDiagram,
        vertex: NetworkVertex,
    ) -> Result<ColorProjection, LoopColorError> {
        check_propagator_reps(model, diagram.vertices(), diagram.props())?;
        let trees = &diagram.vertices()[diagram.n_loop()..];
        let mut network = vec![vertex];
        network.extend(trees.iter().map(|v| NetworkVertex::of(model, v)));
        self.project(colorize_network(&network, diagram.props().len())?)
    }

    pub(in crate::oneloop) fn project(
        &mut self,
        choices: Vec<(Vec<u8>, ColorString)>,
    ) -> Result<ColorProjection, LoopColorError> {
        let n_flows = self.n_flows();
        let mut chains = Vec::with_capacity(choices.len());
        let mut weights = Vec::with_capacity(choices.len() * n_flows);
        for (chain, string) in choices {
            let mut row = vec![Complex::<Ratio<i64>>::zero(); n_flows];
            for term in &ColorFactor(vec![string]).full_simplify().0 {
                let q = term.coeff.eval_nc(NC);
                let overlaps = self.overlaps_of(term.to_immutable())?;
                for (sum, &overlap) in row.iter_mut().zip(overlaps) {
                    let part = if term.coeff.imag {
                        &mut sum.im
                    } else {
                        &mut sum.re
                    };
                    *part = q
                        .checked_mul(&overlap)
                        .and_then(|x| part.checked_add(&x))
                        .expect("colour projection: i64 overflow");
                }
            }
            chains.push(chain);
            weights.extend(row);
        }
        Ok(ColorProjection {
            chains,
            n_flows,
            weights,
        })
    }

    fn overlaps_of(&mut self, key: ImmutableString) -> Result<&[Ratio<i64>], LoopColorError> {
        if !self.overlaps.contains_key(&key) {
            let row = self
                .flows
                .iter()
                .enumerate()
                .map(|(flow, born)| {
                    try_cf_entry(&key, born).map_err(|rest| LoopColorError::Uncontracted {
                        flow,
                        rest: format!("{rest:?}"),
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            self.overlaps.insert(key.clone(), row);
        }
        Ok(&self.overlaps[&key])
    }
}

/// The trees attached to a loop with the particle each has there, ascending by their lowest
/// external leg.
///
/// The particle is that of the slot the tree fills in the loop's vertex: the one read as
/// entering the vertex, as all the particles of a UFO vertex are.
pub fn external_trees<'a>(
    model: &UFOModel,
    diagram: &'a LoopDiagram,
) -> Vec<(ParticleId, &'a AttachedTree)> {
    let mut trees: Vec<_> = diagram
        .cycle()
        .iter()
        .zip(diagram.vertices())
        .flat_map(|(on_loop, vertex)| {
            let slots = &model.vertex_def(vertex.interaction).particles;
            on_loop.trees.iter().map(|t| (slots[t.slot.0], t))
        })
        .collect();
    trees.sort_by_key(|(_, t)| t.legs[0]);
    trees
}

/// A counterterm vertex in the place of the loop of one or more diagrams.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CountertermAttachment {
    /// The first of the diagrams that share the external structure, by its position in the
    /// list given to [`attach_counterterms`]. The trees are that diagram's.
    pub diagram: usize,
    /// The vertex, by its position in [`LoopModel::vertices`].
    vertex: usize,
    /// What stands in each slot of the vertex: the [`AttachedTree::root`] of a tree of
    /// `diagram`, in the [leg order of the module](self).
    pub roots: Vec<Ray>,
    /// The vertex's terms that go with this loop, each to be counted
    /// [`multiplicity`](CtTerm::multiplicity) times.
    pub terms: Vec<CtTerm>,
    /// The species in the loop where the terms are tied to them, as the absolute values of
    /// their PDG codes: `None` for a term that goes with any loop.
    pub species: Option<BTreeSet<i64>>,
}

impl CountertermAttachment {
    /// The name and definition of the vertex.
    pub fn vertex<'a>(&self, loops: &'a LoopModel) -> (&'a str, &'a CtVertex) {
        let (name, vertex) = loops
            .vertices
            .get_index(self.vertex)
            .expect("an attachment is of the model it was made with");
        (name, vertex)
    }
}

/// How a counterterm vertex is tied to a loop, besides by its legs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tie {
    /// To a loop of the species of its content; with an empty content, to any.
    Content,
    /// To any loop, once for each content the calculation allows.
    Legs,
}

/// How `vertex` is tied, or `None` for one that does not stand in the place of a loop.
/// The reading of a bare `UV` is MadGraph's (`add_CTinteraction` in `import_ufo.py`).
fn tie_of(name: &str, vertex: &CtVertex) -> Result<Option<Tie>, LoopColorError> {
    match &vertex.kind {
        CtKind::R2 | CtKind::UvMass => Ok(Some(Tie::Content)),
        CtKind::UvLoop => Ok(Some(Tie::Legs)),
        CtKind::Uv => Ok(Some(match vertex.particles[..] {
            [a, b] if a == b => Tie::Content,
            _ => Tie::Legs,
        })),
        CtKind::UvTree => Ok(None),
        CtKind::Other(kind) => Err(LoopColorError::UnknownCounterterm {
            vertex: name.to_owned(),
            kind: kind.clone(),
        }),
    }
}

/// An attached tree by what it is, whatever diagram it is in: its branches are a set, since
/// two assignments of like particles to the slots of a vertex are one tree.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum TreeShape {
    Leg(usize),
    Joined {
        /// The particle flowing to the loop.
        particle: ParticleId,
        vertex: usize,
        flow_group: usize,
        branches: Vec<TreeShape>,
    },
}

impl TreeShape {
    fn of(diagram: &LoopDiagram, root: Ray) -> Self {
        let prop = match root {
            Ray::Leg(leg) => return TreeShape::Leg(leg.0),
            Ray::Prop { prop, .. } => diagram.prop(prop),
        };
        // A tree propagator is directed towards the loop.
        let (vertex, slot) = prop.endpoints[0];
        let vertex = diagram.vertex(vertex);
        let mut branches: Vec<TreeShape> = vertex
            .rays
            .iter()
            .enumerate()
            .filter(|&(s, _)| s != slot.0)
            .map(|(_, &ray)| TreeShape::of(diagram, ray))
            .collect();
        branches.sort_unstable();
        TreeShape::Joined {
            particle: prop.particle,
            vertex: vertex.interaction.0,
            flow_group: vertex.flow_group,
            branches,
        }
    }
}

/// The coupling orders of the loop's own vertices, without the zero powers.
fn loop_orders(model: &UFOModel, diagram: &LoopDiagram) -> BTreeMap<String, i64> {
    let mut orders = BTreeMap::new();
    for vertex in &diagram.vertices()[..diagram.n_loop()] {
        let couplings = &model.vertex_def(vertex.interaction).couplings;
        let coupling = couplings.values().next().expect("a vertex has a coupling");
        for (order, n) in &model.coupling_def(*coupling).orders {
            *orders.entry(order.clone()).or_insert(0) += n;
        }
    }
    orders.retain(|_, n| *n != 0);
    orders
}

/// The ray for each slot of a vertex of `particles`, the first one left that has the
/// slot's particle, or `None` if `rays` are not the vertex's legs.
pub(in crate::oneloop) fn fill_slots(
    particles: &[ParticleId],
    rays: impl IntoIterator<Item = (ParticleId, Ray)>,
) -> Option<Vec<Ray>> {
    let mut free: Vec<_> = rays.into_iter().collect();
    if particles.len() != free.len() {
        return None;
    }
    particles
        .iter()
        .map(|&p| {
            let at = free.iter().position(|&(q, _)| q == p)?;
            Some(free.remove(at).1)
        })
        .collect()
}

/// The particle and the root of each tree.
fn roots_of<'a>(
    trees: &'a [(ParticleId, &AttachedTree)],
) -> impl Iterator<Item = (ParticleId, Ray)> + 'a {
    trees.iter().map(|&(particle, tree)| (particle, tree.root))
}

/// The counterterm vertices that stand in the place of the loops of `diagrams`.
///
/// The rules are those of MadLoop (`set_LoopCT_vertices` in
/// `madgraph/loop/loop_diagram_generation.py`). A vertex goes with a loop whose attached
/// trees end in the vertex's particles and whose vertices have together the coupling orders
/// of the counterterm's coupling, and
///
/// * an `R2` or `UVmass` term, if the set of species in the loop is one of the contents of
///   its group: once for each such content (a quark loop of each flavour has its own), or
///   once for any loop if the content is empty;
/// * a `UVloop` term, whatever runs in the loop: once for each content of its group that
///   `allowed` admits.
///
/// Either is attached once per distinct set of trees (and species), however many loops
/// share them. A ghost loop matches no content; its terms are with the gluon loop on the
/// same trees.
///
/// `diagrams` must be enumerated over [`loops.model()`](LoopModel::model), and `allowed`
/// must be the species they were allowed.
pub fn attach_counterterms(
    diagrams: &[LoopDiagram],
    loops: &LoopModel,
    allowed: &LoopParticles,
) -> Result<Vec<CountertermAttachment>, LoopColorError> {
    let model = loops.model().as_ref();
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for (index, diagram) in diagrams.iter().enumerate() {
        let trees = external_trees(model, diagram);
        let shape: Vec<TreeShape> = trees
            .iter()
            .map(|(_, t)| TreeShape::of(diagram, t.root))
            .collect();
        let species: BTreeSet<i64> = diagram
            .loop_props()
            .iter()
            .map(|p| model.particle(p.particle).pdg_code.abs())
            .collect();
        let orders = loop_orders(model, diagram);
        // Terms tied to the species are shared by fewer loops than those tied to the legs.
        for species in [Some(species), None] {
            if !seen.insert((shape.clone(), species.clone())) {
                continue;
            }
            for (v, (name, vertex)) in loops.vertices.iter().enumerate() {
                let Some(roots) = fill_slots(&vertex.particles, roots_of(&trees)) else {
                    continue;
                };
                let Some(tie) = tie_of(name, vertex)? else {
                    continue;
                };
                let multiplicity = |group: usize| {
                    let contents = vertex.loop_groups[group].iter();
                    let counted = contents.filter(|c| match (tie, &species) {
                        (Tie::Content, Some(s)) => c.species() == s,
                        (Tie::Content, None) => c.species().is_empty(),
                        (Tie::Legs, Some(_)) => false,
                        (Tie::Legs, None) => allowed.admits(c),
                    });
                    counted.count() as u32
                };
                let has_the_orders = |term: &CtTerm| {
                    let of_the_term = &loops.coupling(term.coupling).1.orders;
                    let of_the_term = of_the_term.iter().filter(|(_, &n)| n != 0);
                    of_the_term.eq(orders.iter())
                };
                let terms: Vec<CtTerm> = vertex
                    .couplings
                    .iter()
                    .flat_map(|(&(color, lorentz, group), couplings)| {
                        let multiplicity = multiplicity(group);
                        couplings.iter().map(move |&coupling| CtTerm {
                            color,
                            lorentz,
                            group,
                            coupling,
                            multiplicity,
                        })
                    })
                    .filter(|t| t.multiplicity > 0 && has_the_orders(t))
                    .collect();
                if !terms.is_empty() {
                    found.push(CountertermAttachment {
                        diagram: index,
                        vertex: v,
                        roots,
                        terms,
                        species: species.clone(),
                    });
                }
            }
        }
    }
    Ok(found)
}
