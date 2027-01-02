//! One-loop diagrams of a Born subprocess, for QCD corrections in Feynman gauge.
//!
//! [`enumerate_loops`] takes the Born subprocess as the tree enumeration returns it and
//! gives every one-loop diagram with the Born's coupling orders and two more powers of
//! `QCD`, as [`LoopDiagram`]s: an ordered cycle of loop propagators, and trees attached
//! where the propagators meet.
//!
//! # The cycle
//!
//! `N` propagators and `N` vertices alternate around the loop. Loop vertex `k` lies
//! between propagator `k`, which enters it, and propagator `k + 1` (modulo `N`), which
//! leaves it:
//!
//! ```text
//! ─ D_0 ─▶ V_0 ─ D_1 ─▶ V_1 ─ … ─ D_{N−1} ─▶ V_{N−1} ─┐
//! └──────────────────────────────────────────────────┘
//! ```
//!
//! Propagator `k` carries `q + p_k` along the arrow, `p_0 = 0` and
//! `p_{k+1} = p_k + (momentum entering V_k through its trees)`, which are the offset
//! momenta of [the integrals](super).
//!
//! # The cut and the orientation
//!
//! A loop with `N` propagators can be written down `2N` ways: cut at any propagator and
//! walked in either direction. Each diagram is returned once, under this choice:
//!
//! * **Cut.** `D_0` is the propagator entering the loop vertex whose trees hold external
//!   leg 0.
//! * **Direction of a closed fermion or ghost loop.** Along the particle: every loop
//!   propagator, read along the arrow, is a particle and not an antiparticle. The
//!   direction is part of the diagram there: the two ways a fermion can run round a
//!   triangle or a larger loop are two diagrams with different vertex orders, both
//!   returned. For a two-propagator loop the two are one graph, returned once.
//! * **Direction of every other loop.** A gluon loop, or one with open quark lines
//!   running through it, read backwards is the same diagram, so it is returned once: in
//!   the direction whose `V_1` holds the lower-numbered leg (comparing the lowest leg of
//!   `V_1` with that of `V_{N−1}`). With two propagators the vertices do not tell the
//!   directions apart, and `D_0` is the line of larger `|PDG|`: the gluon of a
//!   quark–gluon bubble.
//!
//! # The factor of a diagram
//!
//! A diagram enters the amplitude with `1 /` [`symmetry_factor`](LoopDiagram::symmetry_factor),
//! `−1` for a closed fermion or ghost line ([`closed_line`](LoopDiagram::closed_line)),
//! and the parity of its open fermion lines
//! ([`fermion_pairing_sign`](LoopDiagram::fermion_pairing_sign)). The three are kept
//! apart, and none is folded into another.
//!
//! # What is left out
//!
//! Diagrams that vanish in dimensional regularisation or by colour, and those that are
//! not QCD corrections, are dropped and counted ([`Omitted`]). Loops with one propagator
//! are never generated: over massless lines they are scaleless, and a massive quark's has
//! one tree attached, which is a colourless one without a `QCD` vertex or a coloured one
//! that the trace over colours sets to zero. A diagram the integrals
//! or the subtraction cannot treat is a [`LoopRefusal`] of the whole subprocess.

use std::collections::{BTreeMap, BTreeSet};

use feyngraph::diagram::{DiagramGenerator, DiagramSelector};
use thiserror::Error;

use crate::diagrams::diagram::{
    antiparticle, ConvertError, Diagram, FermionLine, Leg, LegIdx, Prop, PropIdx, Ray, RaySlot,
    Vertex, VtxIdx,
};
use crate::diagrams::DiagramSet;
use crate::ufo::loop_model::LoopParticles;
use crate::ufo::particles::{Particle, ParticleId};
use crate::ufo::topo::{build_loop_feyngraph_model, flow_groups, TopoError};
use crate::ufo::{EvaluatedModel, UFOModel};

pub(crate) mod induced;
#[cfg(test)]
mod tests;

/// The most propagators a loop may have: the tensor reduction stops at the pentagon.
pub const MAX_LOOP_PROPAGATORS: usize = crate::oneloop::tensor::reduction::MAX_PROPAGATORS;

/// The coupling order the correction is in.
const QCD: &str = "QCD";

/// The closed line a loop is, when it is one; either brings a factor `−1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ClosedLine {
    /// The loop is one fermion line, closed on itself.
    Fermion,
    /// The loop is one ghost line.
    Ghost,
}

/// One vertex of the loop, between the propagator that enters it and the one that leaves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoopVertex {
    /// The slot of the UFO interaction the entering propagator fills.
    pub slot_in: RaySlot,
    /// The slot the leaving propagator fills.
    pub slot_out: RaySlot,
    /// The trees attached to the vertex, in slot order.
    pub trees: Vec<AttachedTree>,
}

/// A tree attached to the loop: an external leg, or the line a larger tree ends in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttachedTree {
    /// The slot of the loop vertex the tree fills.
    pub slot: RaySlot,
    /// The leg or tree propagator in that slot. The rest of the tree is reached through
    /// [`LoopDiagram::prop`] and [`LoopDiagram::vertex`].
    pub root: Ray,
    /// The external legs the tree holds, ascending.
    pub legs: Vec<LegIdx>,
}

/// A one-loop diagram, under the numbering, cut and direction of the
/// [module's introduction](self).
///
/// The pieces are the tree [`Diagram`]'s, in one graph with a cycle in it:
///
/// * [`props`](Self::props) lists the `N` loop propagators first, in cycle order, then
///   the tree propagators. A loop propagator's `momentum` is its offset `p_k`; the loop
///   momentum `q`, which it also carries, is not in the vector. A tree propagator is
///   directed towards the loop: its `endpoints[1]` is the end nearer to it.
/// * [`vertices`](Self::vertices) lists the `N` loop vertices first, in cycle order, then
///   the tree vertices, each after the vertex nearer to the loop.
///
/// Every momentum vector has the tree code's representation: signed external momenta,
/// incoming `+1` and outgoing `−1`, with the last leg eliminated by momentum
/// conservation.
#[derive(Clone, Debug)]
pub struct LoopDiagram {
    legs: Vec<Leg>,
    props: Vec<Prop>,
    vertices: Vec<Vertex>,
    cycle: Vec<LoopVertex>,
    closed_line: Option<ClosedLine>,
    symmetry_factor: usize,
    fermion_pairing_sign: i8,
    fermion_lines: Vec<FermionLine>,
    n_in: usize,
}

impl LoopDiagram {
    /// The number of loop propagators, and of loop vertices.
    pub fn n_loop(&self) -> usize {
        self.cycle.len()
    }

    /// Number of incoming external legs.
    pub fn n_in(&self) -> usize {
        self.n_in
    }

    /// The external legs, incoming first, crossed as the tree [`Diagram`]'s are.
    pub fn legs(&self) -> &[Leg] {
        &self.legs
    }

    /// Every propagator, the loop's first.
    pub fn props(&self) -> &[Prop] {
        &self.props
    }

    /// The propagator a [`Ray::Prop`] names.
    pub fn prop(&self, idx: PropIdx) -> &Prop {
        &self.props[idx.0]
    }

    /// The loop propagators `D_0 … D_{N−1}`.
    pub fn loop_props(&self) -> &[Prop] {
        &self.props[..self.n_loop()]
    }

    /// Every vertex, the loop's first.
    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }

    /// The vertex a propagator's endpoint names.
    pub fn vertex(&self, idx: VtxIdx) -> &Vertex {
        &self.vertices[idx.0]
    }

    /// How the loop passes through its vertices `V_0 … V_{N−1}`; entry `k` describes
    /// [`vertices`](Self::vertices)`[k]`.
    pub fn cycle(&self) -> &[LoopVertex] {
        &self.cycle
    }

    /// The closed fermion or ghost line the loop is, or `None` for a loop that contains
    /// a vector or an open fermion line.
    pub fn closed_line(&self) -> Option<ClosedLine> {
        self.closed_line
    }

    /// The factor of the loop as a closed line: `−1` for a fermion or a ghost, else `+1`.
    pub fn closed_line_sign(&self) -> i8 {
        if self.closed_line.is_some() {
            -1
        } else {
            1
        }
    }

    /// The order of the diagram's symmetry group, by whose inverse it is multiplied: 2
    /// for a loop of two gluons, 1 for every other diagram of the Standard Model.
    pub fn symmetry_factor(&self) -> usize {
        self.symmetry_factor
    }

    /// The parity of the external fermions paired by the open fermion lines, as
    /// `Diagram::fermion_pairing_sign` defines it for a tree, so that it is relative to
    /// the Born diagrams' own.
    ///
    /// It holds neither the closed line's `−1` nor `Diagram::fermion_line_sign`, which
    /// compensates phases of the tree evaluator's propagators and conjugated spinors.
    pub fn fermion_pairing_sign(&self) -> i8 {
        self.fermion_pairing_sign
    }

    /// The open fermion lines: per line its two external legs, the lower first, and every
    /// vertex it passes through from the one to the other, those on the loop included.
    pub fn open_fermion_lines(&self) -> impl Iterator<Item = ([LegIdx; 2], &[VtxIdx])> {
        self.fermion_lines
            .iter()
            .map(|line| (line.legs, line.vertices.as_slice()))
    }

    /// The diagram with `particle` on `D_0`, whatever its vertices say: a loop content
    /// the enumeration leaves out, for a test of what the numerator refuses.
    #[cfg(test)]
    pub(in crate::oneloop) fn with_loop_particle(&self, particle: ParticleId) -> LoopDiagram {
        let mut diagram = self.clone();
        diagram.props[0].particle = particle;
        diagram
    }
}

/// Which particles a loop may contain, and which no line may.
#[derive(Clone, Debug)]
pub struct LoopContent {
    allowed: BTreeSet<ParticleId>,
    forbidden: BTreeSet<ParticleId>,
}

impl LoopContent {
    /// Loops of the particles of `allowed` and their antiparticles.
    ///
    /// A closed fermion loop with any other particle in it is left out. An open fermion
    /// line of a particle that is not allowed cannot be: see
    /// [`LoopRefusal::OpenLineNotAllowed`].
    pub fn new(model: &UFOModel, allowed: impl IntoIterator<Item = ParticleId>) -> Self {
        LoopContent {
            allowed: with_antiparticles(model, allowed),
            forbidden: BTreeSet::new(),
        }
    }

    /// Loops of every coloured particle of `model`, ghosts included, whatever its mass.
    pub fn every_coloured(model: &UFOModel) -> Self {
        let coloured = (0..model.particles.len())
            .map(ParticleId::from)
            .filter(|&p| is_coloured(model.particle(p)));
        LoopContent::new(model, coloured)
    }

    /// Loops of every coloured particle that is massless in `model`, ghosts included: the
    /// theory with the heavy quarks decoupled.
    pub fn massless_coloured(model: &EvaluatedModel) -> Self {
        let ufo = model.model();
        let allowed = (0..ufo.particles.len())
            .map(ParticleId::from)
            .filter(|&p| is_coloured(ufo.particle(p)) && model.mass(p) == 0.0);
        LoopContent::new(ufo, allowed)
    }

    /// The same, with every diagram left out that has a propagator of `forbidden`, in
    /// the loop or outside it.
    ///
    /// A [`DiagramSet`] does not record the `/ X` of its process line, so a caller whose
    /// Born was enumerated with one repeats it here.
    pub fn forbidding(
        mut self,
        model: &UFOModel,
        forbidden: impl IntoIterator<Item = ParticleId>,
    ) -> Self {
        self.forbidden = with_antiparticles(model, forbidden);
        self
    }

    /// The same species as the counterterms of `model` name them, the forbidden ones left
    /// out.
    pub fn species(&self, model: &UFOModel) -> LoopParticles {
        let allowed = self.allowed.difference(&self.forbidden);
        LoopParticles::only(allowed.map(|&p| model.particle(p).pdg_code))
    }
}

impl LoopContent {
    /// Whether a closed loop of `particle` is among them, as far as the species goes.
    pub(crate) fn allows(&self, particle: ParticleId) -> bool {
        self.allowed.contains(&particle) && !self.forbidden.contains(&particle)
    }

    /// The number of massless quarks a loop may consist of: the `n_f` of the infrared poles
    /// and of the running of `αs`, to which a massive quark's loops add nothing.
    pub(crate) fn massless_flavours(&self, model: &EvaluatedModel) -> u32 {
        let allowed = self.allowed.difference(&self.forbidden);
        let quarks = allowed.filter(|&&p| {
            let particle = model.model().particle(p);
            particle.color.abs() == 3 && particle.pdg_code > 0 && model.mass(p) == 0.0
        });
        quarks.count() as u32
    }
}

fn with_antiparticles(
    model: &UFOModel,
    particles: impl IntoIterator<Item = ParticleId>,
) -> BTreeSet<ParticleId> {
    particles
        .into_iter()
        .flat_map(|p| [p, antiparticle(model, p)])
        .collect()
}

/// The one-loop diagrams of one Born subprocess.
#[derive(Clone, Debug)]
pub struct LoopDiagramSet {
    pub diagrams: Vec<LoopDiagram>,
    pub omitted: Omitted,
}

/// How many diagrams of the right coupling orders were left out, by reason. A diagram
/// with several is counted under the first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Omitted {
    /// Self-energies on an external leg: a scaleless integral on a massless leg, and part
    /// of the wavefunction renormalisation in general.
    pub external_self_energies: usize,
    /// Loops with exactly one coloured tree attached, which colour conservation sets to
    /// zero: a quark loop that turns a photon into a gluon.
    pub colour_forbidden: usize,
    /// Loops with a colourless line, or without a `QCD` vertex on the loop: electroweak
    /// corrections to a Born diagram with fewer electroweak and more `QCD` vertices.
    pub electroweak: usize,
    /// Closed fermion loops with a particle that [`LoopContent`] does not allow.
    pub not_allowed: usize,
    /// The particles of those loops, each by the one of it and its antiparticle that has the
    /// positive PDG code.
    pub particles_not_allowed: BTreeSet<ParticleId>,
}

impl Omitted {
    fn count_not_allowed(&mut self, particle: ParticleId, model: &UFOModel) {
        self.not_allowed += 1;
        let quark = match model.particle(particle).pdg_code {
            ..0 => antiparticle(model, particle),
            _ => particle,
        };
        self.particles_not_allowed.insert(quark);
    }
}

/// Why a Born subprocess has no usable set of one-loop diagrams.
#[derive(Debug, Error)]
pub enum LoopRefusal {
    #[error("'{subprocess}' has no Born diagram to correct")]
    NoBornDiagrams { subprocess: String },
    #[error(
        "the Born diagrams of '{subprocess}' differ in their coupling orders ({first} and \
         {second}), so there is no one set of orders for its one-loop diagrams"
    )]
    MixedBornOrders {
        subprocess: String,
        first: String,
        second: String,
    },
    #[error("'{subprocess}' has a decay chain, whose resonances the one-loop diagrams would lose")]
    DecayChain { subprocess: String },
    #[error(
        "'{subprocess}' has the massive coloured external leg '{particle}'; one-loop \
         amplitudes are implemented for massless coloured legs"
    )]
    MassiveColouredLeg {
        subprocess: String,
        particle: String,
    },
    #[error(
        "'{subprocess}' has a one-loop diagram with '{particle}' in the loop, which is \
         massive; one-loop amplitudes are implemented for massive lines only in closed loops \
         of quarks"
    )]
    MassiveLoopLine {
        subprocess: String,
        particle: String,
    },
    /// Only a closed loop can be left out by its particle: a loop an external quark line
    /// runs through belongs to one gauge-invariant set with the others.
    #[error(
        "'{subprocess}' has a one-loop diagram with an open line of '{particle}' running \
         through the loop, and '{particle}' is not among the particles allowed there; the \
         diagram cannot be left out as a closed loop could"
    )]
    OpenLineNotAllowed {
        subprocess: String,
        particle: String,
    },
    #[error(
        "'{subprocess}' has a one-loop diagram with {n} loop propagators; the integrals stop \
         at {MAX_LOOP_PROPAGATORS}"
    )]
    TooManyPropagators { subprocess: String, n: usize },
    #[error("the model has negative powers of the coupling order '{order}', which one-loop enumeration does not count")]
    NegativeOrder { order: String },
    #[error(transparent)]
    Topology(#[from] TopoError),
    #[error(transparent)]
    FeynGraph(#[from] feyngraph::model::ModelError),
    #[error(transparent)]
    Convert(#[from] ConvertError),
}

/// The one-loop diagrams of `born` with the Born's coupling orders and `QCD + 2`.
///
/// `model` gives the masses that decide what is refused. The Born may have been
/// enumerated under any order constraint, as long as all its diagrams carry the same
/// orders.
pub fn enumerate_loops(
    born: &DiagramSet,
    model: &EvaluatedModel,
    content: &LoopContent,
) -> Result<LoopDiagramSet, LoopRefusal> {
    let ufo = model.model().as_ref();
    let subprocess = born.label();
    let mut orders = born_orders(born, ufo)?;
    *orders.entry(QCD.to_owned()).or_default() += 2;
    for leg in &born.diagrams[0].legs {
        let particle = ufo.particle(leg.particle);
        if is_coloured(particle) && model.mass(leg.particle) != 0.0 {
            return Err(LoopRefusal::MassiveColouredLeg {
                subprocess,
                particle: particle.name.clone(),
            });
        }
    }

    let mut set = LoopDiagramSet {
        diagrams: Vec::new(),
        omitted: Omitted::default(),
    };
    for diagram in generate(born, &orders, ufo, content)? {
        match classify(&diagram, ufo, content) {
            Verdict::ExternalSelfEnergy => set.omitted.external_self_energies += 1,
            Verdict::ColourForbidden => set.omitted.colour_forbidden += 1,
            Verdict::Electroweak => set.omitted.electroweak += 1,
            Verdict::NotAllowed(p) => set.omitted.count_not_allowed(p, ufo),
            Verdict::OpenLineNotAllowed(p) if model.mass(p) == 0.0 => {
                return Err(LoopRefusal::OpenLineNotAllowed {
                    subprocess,
                    particle: ufo.particle(p).name.clone(),
                });
            }
            Verdict::OpenLineNotAllowed(p) => {
                return Err(LoopRefusal::MassiveLoopLine {
                    subprocess,
                    particle: ufo.particle(p).name.clone(),
                });
            }
            Verdict::Kept => {
                let closed = diagram.closed_line == Some(ClosedLine::Fermion);
                let massive = |p: &&Prop| !closed && model.mass(p.particle) != 0.0;
                if let Some(p) = diagram.loop_props().iter().find(massive) {
                    return Err(LoopRefusal::MassiveLoopLine {
                        subprocess,
                        particle: ufo.particle(p.particle).name.clone(),
                    });
                }
                if diagram.n_loop() > MAX_LOOP_PROPAGATORS {
                    return Err(LoopRefusal::TooManyPropagators {
                        subprocess,
                        n: diagram.n_loop(),
                    });
                }
                set.diagrams.push(diagram);
            }
        }
    }
    Ok(set)
}

fn is_coloured(particle: &Particle) -> bool {
    particle.color.abs() != 1
}

/// The coupling orders all the Born diagrams share, without the zero powers.
fn born_orders(born: &DiagramSet, model: &UFOModel) -> Result<BTreeMap<String, i64>, LoopRefusal> {
    let mut first: Option<BTreeMap<String, i64>> = None;
    for diagram in &born.diagrams {
        if !diagram.provenance.decays.is_empty() {
            return Err(LoopRefusal::DecayChain {
                subprocess: born.label(),
            });
        }
        let mut orders = diagram.coupling_orders(model);
        orders.retain(|_, n| *n != 0);
        match &first {
            None => first = Some(orders),
            Some(first) if *first == orders => {}
            Some(first) => {
                let text = |orders: &BTreeMap<String, i64>| {
                    let powers: Vec<String> =
                        orders.iter().map(|(o, n)| format!("{o}={n}")).collect();
                    powers.join(" ")
                };
                return Err(LoopRefusal::MixedBornOrders {
                    subprocess: born.label(),
                    first: text(first),
                    second: text(&orders),
                });
            }
        }
    }
    first.ok_or_else(|| LoopRefusal::NoBornDiagrams {
        subprocess: born.label(),
    })
}

/// Every diagram with one loop of two or more propagators, the given coupling orders and
/// no forbidden propagator, canonically cut and directed.
fn generate(
    born: &DiagramSet,
    orders: &BTreeMap<String, i64>,
    model: &UFOModel,
    content: &LoopContent,
) -> Result<Vec<LoopDiagram>, LoopRefusal> {
    let (topo, negative) = build_loop_feyngraph_model(
        &model.particles,
        &model.lorentz,
        &model.couplings,
        &model.vertices,
    )?;
    let mut selector = DiagramSelector::new();
    selector.select_self_loops(0);
    let order_names: BTreeSet<&String> = model
        .couplings
        .values()
        .flat_map(|c| c.orders.keys())
        .chain(orders.keys())
        .collect();
    for order in order_names {
        let power = orders.get(order).copied().unwrap_or(0);
        match usize::try_from(power) {
            Ok(power) if !negative.carries(order) => selector.select_coupling_power(order, power),
            _ => {
                return Err(LoopRefusal::NegativeOrder {
                    order: order.clone(),
                })
            }
        }
    }
    for &p in &content.forbidden {
        selector.select_propagator_count(&model.particle(p).name, 0);
    }
    let container = DiagramGenerator::new(
        &born.particles_in,
        &born.particles_out,
        1,
        topo,
        Some(selector),
    )?
    .generate();
    container
        .views()
        .map(|view| Ok(canonical(&Diagram::from_view(&view, model)?, model)))
        .collect()
}

/// One step round the loop: along a propagator, into the vertex at its end.
#[derive(Clone, Copy, Debug)]
struct Step {
    prop: usize,
    /// Whether the step runs from the propagator's `endpoints[1]` to its `endpoints[0]`.
    flip: bool,
    vertex: usize,
    slot_in: usize,
    slot_out: usize,
}

/// The loop walked the other way, from the same vertex.
fn reversed(steps: &[Step]) -> Vec<Step> {
    let n = steps.len();
    (0..n)
        .map(|j| {
            // The step into vertex `k` of the reversed walk crosses the propagator that
            // leaves it in the original one.
            let vertex = &steps[(n - j) % n];
            let prop = &steps[(n - j + 1) % n];
            Step {
                prop: prop.prop,
                flip: !prop.flip,
                vertex: vertex.vertex,
                slot_in: vertex.slot_out,
                slot_out: vertex.slot_in,
            }
        })
        .collect()
}

/// Walk the loop of `graph`, given which of its propagators are on it.
fn walk_loop(graph: &Diagram, on_loop: &[bool]) -> Vec<Step> {
    let start = on_loop
        .iter()
        .position(|&l| l)
        .expect("a one-loop diagram has a loop propagator");
    let (mut prop, mut flip) = (start, false);
    let mut steps = Vec::new();
    loop {
        let (vertex, RaySlot(slot_in)) = graph.props[prop].endpoints[usize::from(!flip)];
        let leaving: Vec<(usize, PropIdx, usize)> = graph.vertices[vertex.0]
            .rays
            .iter()
            .enumerate()
            .filter_map(|(slot, &ray)| match ray {
                Ray::Prop { prop, end } if slot != slot_in && on_loop[prop.0] => {
                    Some((slot, prop, end))
                }
                _ => None,
            })
            .collect();
        let &[(slot_out, next, end)] = leaving.as_slice() else {
            panic!("a loop vertex of a one-loop diagram holds two loop lines");
        };
        steps.push(Step {
            prop,
            flip,
            vertex: vertex.0,
            slot_in,
            slot_out,
        });
        (prop, flip) = (next.0, end == 1);
        if prop == start {
            break;
        }
    }
    assert_eq!(
        steps.len(),
        on_loop.iter().filter(|&&l| l).count(),
        "the loop passes through every loop propagator once"
    );
    steps
}

/// The trees outside the loop, numbered from it outwards.
struct TreeWalk<'a> {
    graph: &'a Diagram,
    vertex_order: Vec<usize>,
    prop_order: Vec<usize>,
    flip: Vec<bool>,
}

impl TreeWalk<'_> {
    /// Number what hangs on `ray` of a vertex already numbered; the external legs of it.
    fn visit(&mut self, ray: Ray) -> Vec<LegIdx> {
        let (prop, end) = match ray {
            Ray::Leg(leg) => return vec![leg],
            Ray::Prop { prop, end } => (prop, end),
        };
        let (vertex, RaySlot(slot)) = self.graph.props[prop.0].endpoints[1 - end];
        self.prop_order.push(prop.0);
        // Directed towards the loop, the near end is `endpoints[1]`.
        self.flip.push(end == 0);
        self.vertex_order.push(vertex.0);
        let mut legs = Vec::new();
        for (s, &ray) in self.graph.vertices[vertex.0].rays.iter().enumerate() {
            if s != slot {
                legs.extend(self.visit(ray));
            }
        }
        legs.sort_unstable_by_key(|l| l.0);
        legs
    }
}

/// The momentum a set of external legs brings in, without the last leg's.
fn momentum_of(legs: &[LegIdx], all: &[Leg]) -> Vec<i8> {
    let last = all.len() - 1;
    let complement = legs.iter().any(|l| l.0 == last);
    all.iter()
        .enumerate()
        .map(|(i, leg)| {
            let brought = legs.iter().any(|l| l.0 == i);
            match (brought != complement, leg.incoming != complement) {
                (false, _) => 0,
                (true, true) => 1,
                (true, false) => -1,
            }
        })
        .collect()
}

/// The closed line the loop is, walked by `steps`, if it is one.
fn closed_line(graph: &Diagram, steps: &[Step], model: &UFOModel) -> Option<ClosedLine> {
    let particle = |s: &Step| model.particle(graph.props[s.prop].particle);
    if steps.iter().all(|s| particle(s).is_ghost()) {
        return Some(ClosedLine::Ghost);
    }
    let one_fermion_line = steps.iter().all(|s| {
        let vertex = &graph.vertices[s.vertex];
        particle(s).spin.abs() == 2
            && flow_groups(model.vertex_def(vertex.interaction), &model.lorentz)[vertex.flow_group]
                .partner(s.slot_in)
                == s.slot_out
    });
    one_fermion_line.then_some(ClosedLine::Fermion)
}

/// The diagram `graph`, whose propagators' last momentum component is the loop momentum,
/// under the module's numbering, cut and direction.
fn canonical(graph: &Diagram, model: &UFOModel) -> LoopDiagram {
    let n_ext = graph.n_ext();
    let on_loop: Vec<bool> = graph.props.iter().map(|p| p.momentum[n_ext] != 0).collect();
    let mut steps = walk_loop(graph, &on_loop);
    let n = steps.len();
    let closed_line = closed_line(graph, &steps, model);

    // The lowest external leg at each loop vertex.
    let lowest = |step: &Step| -> usize {
        let mut walk = TreeWalk {
            graph,
            vertex_order: Vec::new(),
            prop_order: Vec::new(),
            flip: Vec::new(),
        };
        let rays = &graph.vertices[step.vertex].rays;
        (0..rays.len())
            .filter(|&s| s != step.slot_in && s != step.slot_out)
            .flat_map(|s| walk.visit(rays[s]))
            .map(|l| l.0)
            .min()
            .expect("a loop vertex has a tree attached, and a tree has an external leg")
    };
    let cut = steps
        .iter()
        .position(|s| lowest(s) == 0)
        .expect("external leg 0 is attached to the loop through one of its vertices");
    steps.rotate_left(cut);

    let pdg = |step: &Step| {
        let particle = graph.props[step.prop].particle;
        let along = if step.flip {
            antiparticle(model, particle)
        } else {
            particle
        };
        model.particle(along).pdg_code
    };
    let backwards = reversed(&steps);
    let turn = match closed_line {
        Some(_) => pdg(&steps[0]) < 0,
        None => {
            let key = |s: &[Step]| {
                let code = pdg(&s[0]);
                (
                    lowest(&s[1 % n]),
                    std::cmp::Reverse(code.abs()),
                    code < 0,
                    s[0].slot_in,
                )
            };
            key(&backwards) < key(&steps)
        }
    };
    if turn {
        steps = backwards;
    }

    let mut walk = TreeWalk {
        graph,
        vertex_order: steps.iter().map(|s| s.vertex).collect(),
        prop_order: steps.iter().map(|s| s.prop).collect(),
        flip: steps.iter().map(|s| s.flip).collect(),
    };
    let trees: Vec<Vec<(RaySlot, Vec<LegIdx>)>> = steps
        .iter()
        .map(|step| {
            let rays = &graph.vertices[step.vertex].rays;
            (0..rays.len())
                .filter(|&s| s != step.slot_in && s != step.slot_out)
                .map(|s| (RaySlot(s), walk.visit(rays[s])))
                .collect()
        })
        .collect();
    let TreeWalk {
        vertex_order,
        prop_order,
        flip,
        ..
    } = walk;
    let mut renumbered = graph.renumbered(&vertex_order, &prop_order, &flip, model);

    let cycle: Vec<LoopVertex> = steps
        .iter()
        .zip(trees)
        .enumerate()
        .map(|(k, (step, trees))| LoopVertex {
            slot_in: RaySlot(step.slot_in),
            slot_out: RaySlot(step.slot_out),
            trees: trees
                .into_iter()
                .map(|(slot, legs)| AttachedTree {
                    slot,
                    root: renumbered.vertices[k].rays[slot.0],
                    legs,
                })
                .collect(),
        })
        .collect();

    // `p_{k+1}` is what the vertices `V_0 … V_k` take in together.
    let mut entered: Vec<LegIdx> = Vec::new();
    for (k, vertex) in cycle.iter().enumerate() {
        renumbered.props[k].momentum = if k == 0 {
            vec![0; n_ext]
        } else {
            momentum_of(&entered, &renumbered.legs)
        };
        entered.extend(vertex.trees.iter().flat_map(|t| &t.legs));
    }
    for p in n..renumbered.props.len() {
        let legs = tree_legs(&renumbered, PropIdx(p));
        renumbered.props[p].momentum = momentum_of(&legs, &renumbered.legs);
    }

    LoopDiagram {
        closed_line,
        symmetry_factor: renumbered.symmetry_factor,
        fermion_pairing_sign: renumbered.fermion_pairing_sign(model),
        fermion_lines: renumbered.fermion_lines(model),
        n_in: renumbered.n_in,
        legs: renumbered.legs,
        props: renumbered.props,
        vertices: renumbered.vertices,
        cycle,
    }
}

/// The external legs a tree propagator, directed towards the loop, carries to it.
fn tree_legs(graph: &Diagram, prop: PropIdx) -> Vec<LegIdx> {
    TreeWalk {
        graph,
        vertex_order: Vec::new(),
        prop_order: Vec::new(),
        flip: Vec::new(),
    }
    .visit(Ray::Prop { prop, end: 1 })
}

/// What becomes of a generated diagram.
enum Verdict {
    Kept,
    ExternalSelfEnergy,
    ColourForbidden,
    Electroweak,
    NotAllowed(ParticleId),
    OpenLineNotAllowed(ParticleId),
}

fn classify(diagram: &LoopDiagram, model: &UFOModel, content: &LoopContent) -> Verdict {
    let trees = || diagram.cycle.iter().flat_map(|v| &v.trees);
    if diagram.n_loop() == 2
        && trees().count() == 2
        && trees().any(|t| matches!(t.root, Ray::Leg(_)))
    {
        return Verdict::ExternalSelfEnergy;
    }
    let coloured_trees = trees()
        .filter(|t| {
            let particle = match t.root {
                Ray::Leg(leg) => diagram.legs[leg.0].particle,
                Ray::Prop { prop, .. } => diagram.prop(prop).particle,
            };
            is_coloured(model.particle(particle))
        })
        .count();
    if coloured_trees == 1 {
        return Verdict::ColourForbidden;
    }
    let qcd_on_loop = diagram.vertices[..diagram.n_loop()].iter().any(|v| {
        let def = model.vertex_def(v.interaction);
        def.couplings.values().any(|&c| {
            model
                .coupling_def(c)
                .orders
                .get(QCD)
                .is_some_and(|&n| n > 0)
        })
    });
    let colourless = |p: &Prop| !is_coloured(model.particle(p.particle));
    if !qcd_on_loop || diagram.loop_props().iter().any(colourless) {
        return Verdict::Electroweak;
    }
    let excluded = diagram
        .loop_props()
        .iter()
        .find(|p| !content.allowed.contains(&p.particle));
    match (excluded, diagram.closed_line) {
        (None, _) => Verdict::Kept,
        (Some(p), Some(_)) => Verdict::NotAllowed(p.particle),
        (Some(p), None) => Verdict::OpenLineNotAllowed(p.particle),
    }
}
