//! Vibegraph-owned diagram representation.
//!
//! A tree Feynman diagram is an undirected pseudograph. feyngraph generates the topology
//! and exposes it through borrowed `DiagramView`s whose conventions are implicit:
//! outgoing legs are presented in the all-incoming crossing, particle vs. antiparticle
//! lives in an `is_anti` flag, and each vertex's rays must be re-ordered to the UFO
//! interaction's particle-slot order (`propagators_ordered`).
//!
//! [`Diagram::from_view`] is the single boundary where those conventions are read: it
//! produces a UFO-resolved, `feyngraph`-free owned copy so downstream rooting
//! ([`crate::helas::eval`]) never touches a feyngraph view. Every positional index is a
//! distinct newtype so a leg index can't be used where a ray slot is expected.
//!
//! **Directedness.** Three orientations live on the pseudograph, and they are distinct:
//! momentum flow (intrinsic, fixed once the external convention is chosen — feyngraph
//! commits to it), the fermion-number arrow (intrinsic, from particle content), and the
//! evaluation direction the rooting pass imposes toward an arbitrary root. Momentum is the
//! one carried here: each [`Prop`] records the momentum it carries (as a signed
//! external-momentum combination) with the convention that momentum flows
//! `endpoints[0] → endpoints[1]`, giving each half-edge ([`Ray`]) a natural direction
//! (`endpoints[1]` is momentum-in). This does **not** replace rooting — it makes the
//! momentum-routing convention explicit data rather than something reconstructed later.

use std::collections::{BTreeMap, HashMap};

use feyngraph::diagram::view::{DiagramView, LegView};
use itertools::Either;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::helas::repr::numbers::Charge;
use crate::ufo::particles::ParticleId;
use crate::ufo::vertices::VertexId;
use crate::ufo::UFOModel;

// ── Newtype indices ─────────────────────────────────────────────────────────────

/// External leg, in `0..n_ext` with incoming legs first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LegIdx(pub usize);
/// A vertex within one diagram.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct VtxIdx(pub usize);
/// An internal propagator within one diagram.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PropIdx(pub usize);
/// The position of a ray within one vertex, in UFO interaction particle-slot order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RaySlot(pub(crate) usize);

// ── Owned diagram ───────────────────────────────────────────────────────────────

/// An external leg, resolved and crossing-baked.
///
/// `particle`/`charge` are as seen *from the attached vertex* (feyngraph's all-incoming
/// convention: an outgoing leg carries its crossed antiparticle here). `charge` is the
/// one the leg's fermion line is read with: its PDG sign, except on a line whose two
/// ends share a sign, where [`Diagram::orient_fermion_lines`] gives one end the other
/// (a Majorana fermion's PDG sign says nothing about its line). `incoming` is the
/// momentum-flow direction — equivalently `leg_idx.0 < n_in`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Leg {
    pub particle: ParticleId,
    pub(crate) charge: Charge,
    /// UFO spin code (2S+1).
    pub(crate) spin: i32,
    pub(crate) leg_idx: LegIdx,
    pub(crate) incoming: bool,
}

/// An internal propagator. Momentum flows `endpoints[0] → endpoints[1]`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Prop {
    /// The particle flowing `endpoints[0] → endpoints[1]`, with the momentum: the particle
    /// of the interaction slot at `endpoints[1]`, whose particles are all read incoming.
    pub particle: ParticleId,
    /// The two `(vertex, ray-slot)` endpoints this line connects.
    pub endpoints: [(VtxIdx, RaySlot); 2],
    /// Signed combination of external momenta (entry `i` = coefficient of external `i`).
    ///
    /// Of the combinations momentum conservation allows, the one without the last
    /// external momentum: the external legs on the side of the line that does not hold
    /// the last leg, incoming ones `+1` and outgoing ones `−1`, negated when that side is
    /// at `endpoints[1]` ([`Diagram::tree_momentum`]).
    pub momentum: Vec<i8>,
    /// MadGraph's `onshell` flag for this line.
    pub onshell: OnShell,
}

/// MadGraph's per-propagator `onshell` flag (`Leg.onshell`, written out as `gForceBW`).
///
/// It changes nothing about the amplitude; it tells phase space what to do with the
/// line's invariant mass.
///
/// MadGraph's third value, forbidden on shell (`False`, `gForceBW = 2`, an `$ A` line), is
/// not recorded per propagator: the `$` veto is kept per subprocess by
/// [`crate::onshell`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OnShell {
    /// No constraint (`None`): the line is whatever the amplitude makes it.
    #[default]
    Free,
    /// Forced on shell (`True`, `gForceBW = 1`): a decay-chain resonance, whose invariant
    /// mass is kept within `bwcutoff` widths of its mass.
    Forced,
}

/// A node of a process line's decay chain: `0` is the core, and the decays are numbered
/// from `1` in the order they are written, a decay's own decays straight after it
/// (`p p > t t~, (t > w+ b, w+ > e+ ve), t~ > w- b~`: `t` 1, `w+` 2, `t~` 3).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
pub(crate) struct ChainNode(pub(crate) usize);

/// Where one decay of a stitched diagram hangs: the chain node whose enumeration it came
/// from, the propagator its decaying particle became, and the outgoing legs MadGraph puts
/// the decay's products on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(crate) struct DecayOrigin {
    pub(crate) node: ChainNode,
    pub(crate) prop: PropIdx,
    /// The outgoing legs, bit `k` naming the `k`-th, that carry this decay's products
    /// (its own decays' products included) in MadGraph's layout: each decay's products
    /// take its particle's place in the final state, in the decay's order
    /// (`Process.get_legs_with_decays`, `base_objects.py:3667`). A diagram whose `prop`
    /// carries other legs is one of the permutations of identical particles between
    /// decays that MadGraph does not generate.
    pub(crate) layout: u64,
}

/// Where a diagram came from on the proc card.
///
/// Bookkeeping, not part of the graph: [`CanonicalDiagram`] equality ignores it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Provenance {
    /// MadGraph's process number of the card line (`@N`, or its position among the
    /// process lines).
    pub process: u32,
    /// For a decay-chain diagram, every decay stitched into it, the core being the rest.
    /// Empty for any other diagram.
    pub(crate) decays: Vec<DecayOrigin>,
}

impl Prop {
    /// Whether this propagator is spacelike (t-channel) for an `n_in`-beam process:
    /// exactly one of the two initial-state beams flows through it. Read directly off
    /// the baked momentum — the beams are externals `0..n_in`, so the line separates
    /// them iff exactly one of those coefficients is nonzero. Only meaningful for
    /// 2→n (`n_in == 2`); timelike (s-channel) lines carry both beams or neither.
    pub fn is_spacelike(&self, n_in: usize) -> bool {
        n_in == 2 && self.momentum[..n_in].iter().filter(|&&c| c != 0).count() == 1
    }
}

/// A directed half-edge attached to a vertex, in UFO particle-slot order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Ray {
    /// An external leg.
    Leg(LegIdx),
    /// An internal propagator, `end` selecting which of its `endpoints` this vertex is
    /// (`0` = momentum-out, `1` = momentum-in).
    Prop { prop: PropIdx, end: usize },
}

/// An internal vertex: its UFO interaction and its rays in interaction-slot order.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Vertex {
    pub(crate) interaction: VertexId,
    /// Which of the interaction's fermion-flow groups
    /// ([`topo::flow_groups`](crate::ufo::topo::flow_groups)) this occurrence uses:
    /// the index of the spinor pairing its Lorentz structures share. A vertex whose
    /// structures agree on one pairing — every vertex with fewer than four fermion
    /// legs, and every Standard-Model vertex — has only group `0`.
    pub(crate) flow_group: usize,
    pub rays: Vec<Ray>,
}

impl Vertex {
    /// The name of the UFO interaction this vertex binds (`V_12`), without the
    /// fermion-flow group.
    pub fn interaction_name<'m>(&self, model: &'m UFOModel) -> &'m str {
        &model.vertex_def(self.interaction).name
    }
}

/// A single UFO-resolved, convention-baked Feynman diagram.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Diagram {
    /// External legs, indexed by [`LegIdx`]; incoming first.
    pub legs: Vec<Leg>,
    /// Internal propagators, indexed by [`PropIdx`].
    pub props: Vec<Prop>,
    /// Internal vertices, indexed by [`VtxIdx`].
    pub vertices: Vec<Vertex>,
    /// The diagram's complete relative Fermi sign: the parity of the permutation that
    /// takes the external fermions, paired by line, to their leg order
    /// ([`fermion_pairing_sign`](Self::fermion_pairing_sign)), times the per-line
    /// [`fermion_line_sign`](Self::fermion_line_sign). Both are properties of the graph,
    /// and their product changes by one factor for every diagram of a process when its
    /// legs are listed in another order.
    pub(crate) sign: i8,
    /// Combined vertex × propagator symmetry factor (feyngraph `view.symmetry_factor()`).
    pub(crate) symmetry_factor: usize,
    /// Number of incoming external legs.
    pub n_in: usize,
    /// The card line and decay-chain nodes the diagram was enumerated from.
    pub provenance: Provenance,
}

/// One fermion line of a diagram ([`Diagram::fermion_lines`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FermionLine {
    /// The external legs the line starts and ends at, the lower index first.
    pub(crate) legs: [LegIdx; 2],
    /// Every vertex the line passes through, from `legs[0]`'s to `legs[1]`'s. One more
    /// than the number of internal fermion propagators on the line.
    pub(crate) vertices: Vec<VtxIdx>,
}

/// A [`Diagram`] under its canonical internal numbering ([`Diagram::canonical`]).
///
/// Equality and hashing compare every graph field of the renumbered diagram — legs,
/// propagators with their particles, endpoints, slots, momenta and on-shell flags,
/// vertices with their interaction, flow group and slot-ordered rays, the sign and the
/// symmetry factor — so two canonical forms are equal exactly when the diagrams are equal
/// up to renumbering their internal vertices and propagators. The
/// [`provenance`](Diagram::provenance) is not compared. Slot order within a vertex is part of the
/// identity: it is the UFO interaction's particle order, so two diagrams that bind the
/// same lines to a vertex's slots in different orders are different diagrams here even
/// where the vertex is symmetric under the swap.
#[derive(Clone, Debug)]
pub(crate) struct CanonicalDiagram(Diagram);

impl CanonicalDiagram {
    /// The canonically numbered diagram.
    #[cfg(test)]
    pub(crate) fn diagram(&self) -> &Diagram {
        &self.0
    }

    fn key(&self) -> (&[Leg], &[Prop], &[Vertex], i8, usize, usize) {
        let d = &self.0;
        (
            &d.legs,
            &d.props,
            &d.vertices,
            d.sign,
            d.symmetry_factor,
            d.n_in,
        )
    }
}

impl PartialEq for CanonicalDiagram {
    fn eq(&self, other: &Self) -> bool {
        self.key() == other.key()
    }
}

impl Eq for CanonicalDiagram {}

impl std::hash::Hash for CanonicalDiagram {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.key().hash(state);
    }
}

/// Errors from translating a feyngraph view into an owned [`Diagram`], and the diagram
/// shapes the evaluator refuses ([`MajoranaFermion`](Self::MajoranaFermion),
/// [`FermionNumberViolation`](Self::FermionNumberViolation),
/// [`CustomPropagator`](Self::CustomPropagator)). None involves rooting, so these are
/// distinct from `helas::eval`'s rooting errors.
#[derive(Clone, Debug, Error)]
pub enum ConvertError {
    /// A leg or propagator particle name is absent from the UFO model.
    #[error("particle not found in model: {0}")]
    ParticleNotFound(String),
    /// A vertex's interaction name is absent from the UFO model.
    #[error("vertex not found in model: {0}")]
    VertexNotFound(String),
    /// feyngraph's `is_anti` flag disagrees with the model's pdg-code sign.
    #[error(
        "antiparticle flag mismatch for {name}: feyngraph is_anti={is_anti}, model pdg_code={pdg}"
    )]
    AntiparticleMismatch {
        name: String,
        is_anti: bool,
        pdg: i64,
    },
    /// A particle whose model gives it a `propagators.py` form of its own is on an
    /// internal line. The evaluator builds every propagator from the default UFO
    /// forms, so honouring the custom one is out of reach and quietly using the
    /// default would be wrong physics.
    #[error(
        "particle '{particle}' propagates in this diagram with the custom propagator \
         '{propagator}' from propagators.py, which this evaluator does not implement"
    )]
    CustomPropagator {
        particle: String,
        propagator: String,
    },
    /// A self-conjugate (Majorana) fermion is a leg of a vertex with more than two
    /// fermion legs. Such a structure has no single charge-conjugated form; MadGraph
    /// refuses it too.
    #[error(
        "particle '{particle}' is a Majorana fermion (its own antiparticle) on the \
         four-fermion vertex '{vertex}'; a four-fermion structure has no single \
         charge-conjugated form, and MadGraph refuses it too"
    )]
    MajoranaFermion { particle: String, vertex: String },
    /// A vertex joins two of the same Majorana fermion with a Lorentz structure that
    /// is not its own charge conjugate (`C Γᵀ C⁻¹ ≠ Γ`, a bare `γ^μ` among them). Either
    /// end of such a pair can be the one the line enters by, and the two readings
    /// differ, so the vertex has no value independent of the fermion flow: the field
    /// theory's vertex is the symmetric part, and MadGraph reads `Γ` along whatever flow
    /// its diagram generation happens to choose.
    #[error(
        "vertex '{vertex}' joins two '{particle}' Majorana fermions with the Lorentz \
         structure '{structure}', which is not its own charge conjugate; its value would \
         depend on the direction the fermion line is read in"
    )]
    MajoranaPairNotSelfConjugate {
        vertex: String,
        particle: String,
        structure: String,
    },
    /// A vertex of more than two fermion legs pairs two particles, or two
    /// antiparticles, on one fermion line (its particles read all-incoming): it changes
    /// fermion number by two, and a four-fermion structure has no single
    /// charge-conjugated form.
    #[error(
        "vertex '{vertex}' joins '{first}' and '{second}' on one fermion line as two \
         incoming {kind}; a fermion-number-violating four-fermion vertex has no single \
         charge-conjugated form, and MadGraph refuses it too"
    )]
    FermionNumberViolation {
        vertex: String,
        first: String,
        second: String,
        /// `"particles"` or `"antiparticles"`.
        kind: &'static str,
    },
}

impl Diagram {
    /// Convert a feyngraph [`DiagramView`] into an owned diagram, resolving every particle
    /// and interaction against `model` and baking the crossing/ordering/momentum
    /// conventions. The single point where a feyngraph view is consumed.
    pub(crate) fn from_view(view: &DiagramView, model: &UFOModel) -> Result<Diagram, ConvertError> {
        let n_in = view.incoming().count();
        let n_ext = view.n_ext();

        // Propagators get a stable PropIdx from `view.propagators()`; alongside them build
        // a `(vertex, ordered slot) → (prop, endpoint)` map so vertex rays can reference
        // them by index. The key is unique (one ray per vertex slot), so this is safe for
        // multi-edges and self-loops that the raw pseudograph may contain.
        let mut props = Vec::new();
        let mut slot_to_prop: HashMap<(usize, usize), (PropIdx, usize)> = HashMap::new();
        for (pi, p) in view.propagators().enumerate() {
            let pid = resolve_particle(model, p.particle().name())?;
            let (v0, s0) = (p.vertex(0).id(), p.ray_index_ordered(0));
            let (v1, s1) = (p.vertex(1).id(), p.ray_index_ordered(1));
            slot_to_prop.insert((v0, s0), (PropIdx(pi), 0));
            slot_to_prop.insert((v1, s1), (PropIdx(pi), 1));
            if let Some(propagator) = &model.particle(pid).propagator {
                return Err(ConvertError::CustomPropagator {
                    particle: model.particle(pid).name.clone(),
                    propagator: propagator.clone(),
                });
            }
            props.push(Prop {
                particle: pid,
                endpoints: [(VtxIdx(v0), RaySlot(s0)), (VtxIdx(v1), RaySlot(s1))],
                momentum: p.momentum(),
                onshell: OnShell::Free,
            });
        }

        // Vertices (rays in interaction-slot order) and legs, populated together: an
        // external leg attaches to exactly one vertex, so it is resolved the first (only)
        // time its ray is seen — using the vertex-perspective particle, matching feyngraph's
        // all-incoming crossing.
        let mut vertices = Vec::with_capacity(view.vertices().count());
        let mut legs: Vec<Option<Leg>> = vec![None; n_ext];
        for vtx in view.vertices() {
            let (base, flow_group) = crate::ufo::topo::split_flow_group(vtx.interaction().name());
            let interaction = model
                .vertex_id(base)
                .ok_or_else(|| ConvertError::VertexNotFound(base.to_string()))?;
            let mut rays = Vec::new();
            for (slot, ray) in vtx.propagators_ordered().enumerate() {
                match ray {
                    Either::Left(leg) => {
                        let li = leg.id();
                        rays.push(Ray::Leg(LegIdx(li)));
                        if legs[li].is_none() {
                            legs[li] = Some(make_leg(model, &leg, li, n_in)?);
                        }
                    }
                    Either::Right(_) => {
                        let &(prop, end) = slot_to_prop
                            .get(&(vtx.id(), slot))
                            .expect("every internal ray slot was mapped from view.propagators()");
                        rays.push(Ray::Prop { prop, end });
                    }
                }
            }
            vertices.push(Vertex {
                interaction,
                flow_group,
                rays,
            });
        }

        let legs = legs
            .into_iter()
            .map(|l| l.expect("every external leg attaches to a vertex"))
            .collect();

        let mut diagram = Diagram {
            legs,
            props,
            vertices,
            sign: 1,
            symmetry_factor: view.symmetry_factor(),
            n_in,
            provenance: Provenance::default(),
        };
        diagram.orient_fermion_lines(model);
        diagram.sign = diagram.fermion_pairing_sign(model) * diagram.fermion_line_sign(model);
        Ok(diagram)
    }

    /// Number of external legs.
    pub fn n_ext(&self) -> usize {
        self.legs.len()
    }

    /// The diagram's coupling orders: per order name, the sum over its vertices of
    /// the powers each vertex's interaction carries, with their sign. An order no
    /// vertex carries is absent rather than zero; one whose powers cancel is zero.
    ///
    /// A vertex carries one coupling-order tuple, read off any one of its couplings:
    /// the model splits a vertex whose couplings differ in their orders into one
    /// interaction per tuple.
    pub fn coupling_orders(&self, model: &UFOModel) -> BTreeMap<String, i64> {
        let mut orders = BTreeMap::new();
        for vertex in &self.vertices {
            let def = model.vertex_def(vertex.interaction);
            if let Some(&coupling) = def.couplings.values().next() {
                for (name, &n) in &model.coupling_def(coupling).orders {
                    *orders.entry(name.clone()).or_default() += n;
                }
            }
        }
        orders
    }

    /// External leg by index.
    pub(crate) fn leg(&self, idx: LegIdx) -> &Leg {
        &self.legs[idx.0]
    }

    /// Internal vertex by index.
    pub(crate) fn vertex(&self, idx: VtxIdx) -> &Vertex {
        &self.vertices[idx.0]
    }

    /// Internal propagator by index.
    pub(crate) fn prop(&self, idx: PropIdx) -> &Prop {
        &self.props[idx.0]
    }

    /// The same diagram with its internal vertices and propagators renumbered.
    ///
    /// New vertex `i` is old vertex `vertex_order[i]`; new propagator `j` is old
    /// propagator `prop_order[j]`, with its orientation reversed when `flip[j]` (its
    /// endpoints swapped, its momentum negated and its particle conjugated, so what flows
    /// along the line is unchanged). Legs, rays' slot order, sign, symmetry factor and
    /// provenance are carried over, so the result is the same graph under another
    /// internal numbering.
    pub(crate) fn renumbered(
        &self,
        vertex_order: &[usize],
        prop_order: &[usize],
        flip: &[bool],
        model: &UFOModel,
    ) -> Diagram {
        assert_eq!(vertex_order.len(), self.vertices.len());
        assert_eq!(prop_order.len(), self.props.len());
        assert_eq!(flip.len(), self.props.len());
        let mut new_vertex = vec![usize::MAX; self.vertices.len()];
        for (new, &old) in vertex_order.iter().enumerate() {
            new_vertex[old] = new;
        }
        let mut new_prop = vec![usize::MAX; self.props.len()];
        for (new, &old) in prop_order.iter().enumerate() {
            new_prop[old] = new;
        }
        assert!(new_vertex.iter().chain(&new_prop).all(|&i| i != usize::MAX));

        let props = prop_order
            .iter()
            .zip(flip)
            .map(|(&old, &flip)| {
                let p = &self.props[old];
                let mut endpoints = p.endpoints.map(|(v, slot)| (VtxIdx(new_vertex[v.0]), slot));
                let mut momentum = p.momentum.clone();
                let mut particle = p.particle;
                if flip {
                    endpoints.swap(0, 1);
                    momentum.iter_mut().for_each(|c| *c = -*c);
                    particle = antiparticle(model, particle);
                }
                Prop {
                    particle,
                    endpoints,
                    momentum,
                    onshell: p.onshell,
                }
            })
            .collect();
        let vertices = vertex_order
            .iter()
            .map(|&old| {
                let v = &self.vertices[old];
                Vertex {
                    interaction: v.interaction,
                    flow_group: v.flow_group,
                    rays: v
                        .rays
                        .iter()
                        .map(|&ray| match ray {
                            Ray::Leg(li) => Ray::Leg(li),
                            Ray::Prop { prop, end } => {
                                let p = new_prop[prop.0];
                                Ray::Prop {
                                    prop: PropIdx(p),
                                    end: if flip[p] { 1 - end } else { end },
                                }
                            }
                        })
                        .collect(),
                }
            })
            .collect();
        let mut provenance = self.provenance.clone();
        for decay in &mut provenance.decays {
            decay.prop = PropIdx(new_prop[decay.prop.0]);
        }
        Diagram {
            legs: self.legs.clone(),
            props,
            vertices,
            sign: self.sign,
            symmetry_factor: self.symmetry_factor,
            n_in: self.n_in,
            provenance,
        }
    }

    /// The fermion lines of the diagram: per line, its two external legs and every vertex
    /// it passes through, in order from the first leg.
    ///
    /// A line is followed from each unvisited external fermion leg through each vertex's
    /// fermion pairing (the vertex's [`flow_group`](Vertex::flow_group) of
    /// [`flow_groups`](crate::ufo::topo::flow_groups)) until it leaves by another external
    /// leg; legs are taken in index order, so the list is a property of the graph.
    pub(crate) fn fermion_lines(&self, model: &UFOModel) -> Vec<FermionLine> {
        let pairing = |v: VtxIdx| {
            let vertex = self.vertex(v);
            crate::ufo::topo::flow_groups(model.vertex_def(vertex.interaction), &model.lorentz)
                .swap_remove(vertex.flow_group)
        };
        let mut visited = vec![false; self.legs.len()];
        let mut lines = Vec::new();
        for leg in &self.legs {
            if leg.spin.abs() != 2 || visited[leg.leg_idx.0] {
                continue;
            }
            let (mut vtx, RaySlot(mut slot)) = self.leg_attachment(leg.leg_idx);
            let mut vertices = Vec::new();
            // A tree line ends at a leg; the bound only guards against a malformed graph.
            let end = (0..=self.vertices.len())
                .find_map(|_| {
                    vertices.push(vtx);
                    match self.vertex(vtx).rays[pairing(vtx).partner(slot)] {
                        Ray::Leg(end) => Some(end),
                        Ray::Prop { prop, end } => {
                            (vtx, RaySlot(slot)) = self.prop(prop).endpoints[1 - end];
                            None
                        }
                    }
                })
                .expect("a fermion line of a tree diagram ends at an external leg");
            visited[leg.leg_idx.0] = true;
            visited[end.0] = true;
            lines.push(FermionLine {
                legs: [leg.leg_idx, end],
                vertices,
            });
        }
        lines
    }

    /// Choose a fermion flow for every line whose two end legs carry the same charge,
    /// by giving one end the opposite [`Leg::charge`].
    ///
    /// A line with a Majorana fermion on it, or through a vertex whose fermion pairing
    /// joins two particles or two antiparticles, has no fermion-number arrow: its ends
    /// can be two particles (both read all-incoming), and a Majorana end has whichever
    /// charge its PDG sign says. The evaluator reads a line along a flow from a ket end
    /// to a bra end, so the ends need opposite charges, and either choice is a valid
    /// flow: the amplitude does not depend on it (Denner, Eck, Hahn and Küblbeck,
    /// Nucl. Phys. B387 (1992) 467), the spinor of the flipped end being the charge
    /// conjugate of its physical one (`v̄` for an incoming particle). The Majorana end
    /// is flipped when only one end is Majorana, otherwise the end of higher index.
    ///
    /// A line whose ends already carry opposite charges keeps them, so every line of a
    /// fermion-number-conserving diagram is left as diagram enumeration bound it.
    ///
    /// The ends are read from their particles' PDG signs, not from the charges they
    /// carry, so orienting twice, or after legs were joined or relabelled, gives what
    /// orienting the finished diagram once does.
    pub(super) fn orient_fermion_lines(&mut self, model: &UFOModel) {
        for leg in self.legs.iter_mut() {
            leg.charge = pdg_charge(model, leg.particle);
        }
        for line in self.fermion_lines(model) {
            let [a, b] = line.legs;
            if self.leg(a).charge != self.leg(b).charge {
                continue;
            }
            let majorana = |l: LegIdx| model.particle(self.leg(l).particle).is_majorana();
            let flip = if majorana(a) && !majorana(b) { a } else { b };
            self.legs[flip.0].charge = self.legs[flip.0].charge.anti();
        }
    }

    /// A one-line description of the diagram's fermion lines, for diagnosis: per line
    /// its end legs with the charge each is read with (`+` particle, `-` antiparticle,
    /// all-incoming) and the vertices it passes through, then the internal
    /// propagators' particles.
    pub fn fermion_flow_summary(&self, model: &UFOModel) -> String {
        let sign = |l: LegIdx| match self.leg(l).charge {
            Charge::Particle => '+',
            Charge::Antiparticle => '-',
        };
        let lines: Vec<String> = self
            .fermion_lines(model)
            .iter()
            .map(|line| {
                let [a, b] = line.legs;
                let vertices: Vec<&str> = line
                    .vertices
                    .iter()
                    .map(|&v| self.vertex(v).interaction_name(model))
                    .collect();
                format!(
                    "{}{}~{}{} [{}]",
                    a.0,
                    sign(a),
                    b.0,
                    sign(b),
                    vertices.join(" ")
                )
            })
            .collect();
        let props: Vec<&str> = self
            .props
            .iter()
            .map(|p| model.particle(p.particle).name.as_str())
            .collect();
        format!("lines {} props [{}]", lines.join(", "), props.join(" "))
    }

    /// Whether the diagram has a line with no fermion-number arrow: a Majorana fermion
    /// on a leg or propagator, or a vertex pairing two particles or two antiparticles.
    pub(crate) fn violates_fermion_flow(&self, model: &UFOModel) -> bool {
        let majorana = |pid: ParticleId| model.particle(pid).is_majorana();
        self.legs.iter().any(|l| majorana(l.particle))
            || self.props.iter().any(|p| majorana(p.particle))
            || self
                .vertices
                .iter()
                .any(|v| fermion_number_violating_pair(model, v).is_some())
    }

    /// The first propagator flagged [`OnShell::Forced`] that lies on a fermion line
    /// without a fermion-number arrow: a Majorana fermion at an end or on a propagator
    /// of the line, or a vertex of it pairing two particles or two antiparticles.
    pub(super) fn forced_line_without_arrow(&self, model: &UFOModel) -> Option<PropIdx> {
        let majorana = |pid: ParticleId| model.particle(pid).is_majorana();
        self.fermion_lines(model).iter().find_map(|line| {
            let props: Vec<PropIdx> = (0..self.props.len())
                .map(PropIdx)
                .filter(|&p| {
                    let prop = self.prop(p);
                    model.particle(prop.particle).spin.abs() == 2
                        && prop
                            .endpoints
                            .iter()
                            .all(|(v, _)| line.vertices.contains(v))
                })
                .collect();
            let forced = props
                .iter()
                .copied()
                .find(|&p| self.prop(p).onshell == OnShell::Forced)?;
            let arrowless = line.legs.iter().any(|&l| majorana(self.leg(l).particle))
                || props.iter().any(|&p| majorana(self.prop(p).particle))
                || line
                    .vertices
                    .iter()
                    .any(|&v| fermion_number_violating_pair(model, self.vertex(v)).is_some());
            arrowless.then_some(forced)
        })
    }

    /// Refuse a diagram with a Majorana fermion or a fermion-number-violating pairing
    /// at a vertex of more than two fermion legs.
    ///
    /// MadGraph's ALOHA refuses the same ("Unable to deal with 4(or more) point
    /// interactions in presence of majorana particle/flow violation",
    /// `aloha/create_aloha.py`, `apply_conjugation`): a four-fermion structure has no
    /// single charge-conjugated form. Every other diagram has its lines oriented by
    /// [`orient_fermion_lines`](Self::orient_fermion_lines), so each line has a particle
    /// end and an antiparticle end, which gives it the one ket and one bra every
    /// bilinear needs.
    pub(crate) fn check_fermion_flow(&self, model: &UFOModel) -> Result<(), ConvertError> {
        for vertex in &self.vertices {
            let def = model.vertex_def(vertex.interaction);
            let fermions = def
                .particles
                .iter()
                .filter(|&&p| model.particle(p).spin.abs() == 2)
                .count();
            if fermions <= 2 {
                continue;
            }
            if let Some(&pid) = def
                .particles
                .iter()
                .find(|&&p| model.particle(p).is_majorana())
            {
                return Err(ConvertError::MajoranaFermion {
                    particle: model.particle(pid).name.clone(),
                    vertex: def.name.clone(),
                });
            }
            if let Some((first, second, kind)) = fermion_number_violating_pair(model, vertex) {
                return Err(ConvertError::FermionNumberViolation {
                    vertex: def.name.clone(),
                    first,
                    second,
                    kind,
                });
            }
        }
        for vertex in &self.vertices {
            let def = model.vertex_def(vertex.interaction);
            let group =
                crate::ufo::topo::flow_groups(def, &model.lorentz).swap_remove(vertex.flow_group);
            for &(ket, bra) in &group.flow {
                let particle = model.particle(def.particles[ket]);
                if def.particles[ket] != def.particles[bra] || !particle.is_self_conjugate {
                    continue;
                }
                for &l in &group.lorentz {
                    let structure = model.lorentz_struct(def.lorentz[l]);
                    if structure.charge_conjugation_parity(ket, bra) != Some(1) {
                        return Err(ConvertError::MajoranaPairNotSelfConjugate {
                            vertex: def.name.clone(),
                            particle: particle.name.clone(),
                            structure: structure.name.clone(),
                        });
                    }
                }
            }
        }
        debug_assert!(
            self.fermion_lines(model)
                .iter()
                .all(|line| self.leg(line.legs[0]).charge != self.leg(line.legs[1]).charge),
            "every fermion line is oriented from a particle end to an antiparticle end"
        );
        Ok(())
    }

    /// The relative fermion sign that the external-leg permutation parity leaves out,
    /// one factor per fermion line.
    ///
    /// * A line with at least one **initial-state** end takes `(−1)^P`, one `−1` per
    ///   internal fermion propagator on it. That is the propagator's phase: MadGraph's
    ///   off-shell fermion current carries `i(q̸ + m)/D` and the evaluator's `−i(q̸ + m)/D`.
    ///   It does not depend on what the line's vertices are: a chain of Yukawa vertices
    ///   takes it exactly as a gauge line does. Pinned per diagram against MadGraph's
    ///   `AMP()` by the `u u~ > c c~ e+ e- mu+ mu- QCD=0` oracle for the initial–initial
    ///   case, by `u d > e+ e- u d QCD=0`, whose 35 diagrams split on whether a *mixed*
    ///   quark line carries the propagator, for the mixed case, and by the tau line of
    ///   `ta+ ta- > t t~ h` and `ta+ ta- > t t~ h h` that radiates a Higgs and then
    ///   annihilates, for an all-Yukawa line.
    /// * A **crossed** line — both ends final-state, kept in the all-incoming
    ///   (conjugate-wavefunction) representation — takes a single `−1`, the operator
    ///   reordering of the conjugated pair relative to the reference's physical pair
    ///   (`ū₁Γv₂ = −ū₂(CΓᵀC⁻¹)v₁`). Its propagators' phases are counted with the
    ///   evaluator's other propagator phases, in its convention sign. Exposed by Bhabha,
    ///   where the s-channel has one crossed line and the t-channel none.
    ///
    /// How each vertex reads its bilinears (against its UFO order on a line with an
    /// initial-state end, along it on a crossed one) is a per-vertex sign of the
    /// evaluator's, not part of this factor.
    ///
    /// Both arms read only the lines themselves — their ends and their propagator count —
    /// so this is a property of the diagram, not of how it is rooted or numbered.
    pub(crate) fn fermion_line_sign(&self, model: &UFOModel) -> i8 {
        let mut sign = 1i8;
        for line in self.fermion_lines(model) {
            let crossed = line.legs.iter().all(|l| l.0 >= self.n_in);
            let propagators = line.vertices.len() - 1;
            let flip = crossed || propagators % 2 == 1;
            if flip {
                sign = -sign;
            }
        }
        sign
    }

    /// The parity of the external fermions paired by line: the fermion lines' end legs,
    /// the pairs in the order of their lower index, read as a permutation of the legs,
    /// `+1` when even. With [`fermion_line_sign`](Self::fermion_line_sign) it makes up
    /// [`sign`](Self::sign).
    ///
    /// Within a pair the ends are put in an order the leg numbering does not choose:
    /// on a line with both ends in the initial state, or both in the final state, the
    /// end that is physically the antiparticle comes first; on a mixed line, the
    /// incoming end. Relabelling the legs then permutes the listed ends the same way in
    /// every diagram, so the parity of all of them moves together. Taken lower index
    /// first, as feyngraph's `view.sign()` takes it, the order within a pair would
    /// follow the labels: two diagrams pairing the same legs differently could then
    /// change their relative sign when the legs are relabelled (`e+ e- > e+ e-` against
    /// `e+ e- > e- e+`, where the s-channel's initial- and final-state lines face the
    /// t-channel's two mixed ones; `t t~ b b~`'s (t t~)(b b~) pairing against the
    /// (t b~)(b t~) one a W joins). MadGraph's amplitudes are invariant under the
    /// relabelling, and agree with this order on both.
    ///
    /// Read against the spinor order of each line, ket end first, this order swaps
    /// the pair on exactly the lines with an incoming end bound as a bra (an
    /// initial-state line, or a mixed one entering as an antiparticle): its parity is
    /// the ket-first parity, MadGraph's fermion factor (`calculate_fermionfactor` in
    /// `madgraph/core/helas_objects.py`), times `−1` per incoming leg read as an
    /// antiparticle. For a process whose lines keep fermion number that count is the
    /// same in every diagram. A line oriented by
    /// [`orient_fermion_lines`](Self::orient_fermion_lines) can bind an incoming leg
    /// either way from one diagram to the next, so each incoming leg read with the
    /// opposite of its PDG charge (a Majorana fermion's being a particle's) takes one
    /// more `−1`, which puts every diagram back on the PDG count.
    pub(crate) fn fermion_pairing_sign(&self, model: &UFOModel) -> i8 {
        // `Leg::charge` is all-incoming: a final-state leg carries its antiparticle.
        let physical_antiparticle =
            |leg: &Leg| (leg.charge == Charge::Antiparticle) == leg.incoming;
        let order: Vec<usize> = self
            .fermion_lines(model)
            .iter()
            .flat_map(|line| {
                let [a, b] = line.legs.map(|l| self.leg(l));
                let a_first = a.incoming != b.incoming && a.incoming
                    || a.incoming == b.incoming && physical_antiparticle(a);
                if a_first {
                    [a.leg_idx.0, b.leg_idx.0]
                } else {
                    [b.leg_idx.0, a.leg_idx.0]
                }
            })
            .collect();
        let inversions = (0..order.len())
            .flat_map(|i| (i + 1..order.len()).map(move |j| (i, j)))
            .filter(|&(i, j)| order[i] > order[j])
            .count();
        let reoriented = self
            .legs
            .iter()
            .filter(|leg| {
                let pdg_antiparticle = model.particle(leg.particle).pdg_code < 0;
                leg.incoming
                    && leg.spin.abs() == 2
                    && pdg_antiparticle != (leg.charge == Charge::Antiparticle)
            })
            .count();
        if (inversions + reoriented) % 2 == 0 {
            1
        } else {
            -1
        }
    }

    /// Whether each external leg is on the `endpoints[0]` side of `prop`: reached from
    /// that endpoint's vertex without crossing the line.
    pub(crate) fn legs_on_start_side(&self, prop: PropIdx) -> Vec<bool> {
        let mut on_side = vec![false; self.legs.len()];
        let mut seen = vec![false; self.vertices.len()];
        let mut stack = vec![self.prop(prop).endpoints[0].0];
        while let Some(v) = stack.pop() {
            if std::mem::replace(&mut seen[v.0], true) {
                continue;
            }
            for &ray in &self.vertex(v).rays {
                match ray {
                    Ray::Leg(li) => on_side[li.0] = true,
                    Ray::Prop { prop: p, end } if p != prop => {
                        stack.push(self.prop(p).endpoints[1 - end].0)
                    }
                    Ray::Prop { .. } => {}
                }
            }
        }
        on_side
    }

    /// The momentum `prop` carries `endpoints[0] → endpoints[1]`, from the graph alone, in
    /// the representation [`Prop::momentum`] documents: the external legs on the side
    /// without the last leg, incoming `+1` and outgoing `−1`, negated when that side is
    /// at `endpoints[1]`.
    pub(crate) fn tree_momentum(&self, prop: PropIdx) -> Vec<i8> {
        let start = self.legs_on_start_side(prop);
        let last = self.legs.len() - 1;
        let (side, orientation) = if start[last] { (false, -1) } else { (true, 1) };
        start
            .iter()
            .zip(&self.legs)
            .map(|(&s, leg)| match (s == side, leg.incoming) {
                (false, _) => 0,
                (true, true) => orientation,
                (true, false) => -orientation,
            })
            .collect()
    }

    /// The external legs on the side of `prop` that holds no incoming leg, in index order,
    /// or `None` when both sides hold one (a spacelike line). For a timelike line these are
    /// the final-state particles whose momenta the line carries.
    pub fn final_state_side(&self, prop: PropIdx) -> Option<Vec<LegIdx>> {
        let start = self.legs_on_start_side(prop);
        let incoming_at_start = (0..self.n_in).any(|i| start[i]);
        let incoming_at_end = (0..self.n_in).any(|i| !start[i]);
        let side = match (incoming_at_start, incoming_at_end) {
            (true, false) => false,
            (false, true) => true,
            _ => return None,
        };
        Some(
            (0..self.legs.len())
                .filter(|&i| start[i] == side)
                .map(LegIdx)
                .collect(),
        )
    }

    /// The diagram under its canonical internal numbering.
    ///
    /// Vertices are numbered in depth-first preorder from the vertex external leg 0
    /// attaches to, descending through each vertex's rays in slot order. Each propagator
    /// takes the number of the vertex it leads to, less one, and is oriented with
    /// `endpoints[0]` at the end the walk reaches first (its momentum negated and its
    /// particle conjugated where that reverses it). The walk reads only the labelled external legs and slot order, so
    /// every numbering of one diagram has the same canonical form, and two diagrams with
    /// the same canonical form differ only in numbering.
    pub(crate) fn canonical(&self, model: &UFOModel) -> CanonicalDiagram {
        let (vertex_order, prop_order, flip) = self.canonical_numbering();
        CanonicalDiagram(self.renumbered(&vertex_order, &prop_order, &flip, model))
    }

    /// The [`canonical`](Self::canonical) numbering as [`renumbered`](Self::renumbered)
    /// arguments: vertices in walk order, propagators in the order the walk crosses them,
    /// and whether each is crossed against its orientation.
    fn canonical_numbering(&self) -> (Vec<usize>, Vec<usize>, Vec<bool>) {
        struct Walk<'a> {
            diagram: &'a Diagram,
            seen: Vec<bool>,
            vertex_order: Vec<usize>,
            prop_order: Vec<usize>,
            flip: Vec<bool>,
        }
        impl Walk<'_> {
            fn visit(&mut self, v: VtxIdx) {
                self.seen[v.0] = true;
                self.vertex_order.push(v.0);
                for &ray in &self.diagram.vertex(v).rays {
                    let Ray::Prop { prop, end } = ray else {
                        continue;
                    };
                    let (w, _) = self.diagram.prop(prop).endpoints[1 - end];
                    if self.seen[w.0] {
                        continue;
                    }
                    self.prop_order.push(prop.0);
                    self.flip.push(end == 1);
                    self.visit(w);
                }
            }
        }
        let mut walk = Walk {
            diagram: self,
            seen: vec![false; self.vertices.len()],
            vertex_order: Vec::with_capacity(self.vertices.len()),
            prop_order: Vec::with_capacity(self.props.len()),
            flip: Vec::with_capacity(self.props.len()),
        };
        walk.visit(self.leg_attachment(LegIdx(0)).0);
        assert!(
            walk.vertex_order.len() == self.vertices.len()
                && walk.prop_order.len() == self.props.len(),
            "a tree diagram is connected and every propagator lies on the walk"
        );
        (walk.vertex_order, walk.prop_order, walk.flip)
    }

    /// The `(vertex, ray-slot)` where an external leg attaches. Every leg attaches to
    /// exactly one vertex.
    pub(crate) fn leg_attachment(&self, target: LegIdx) -> (VtxIdx, RaySlot) {
        for (vi, v) in self.vertices.iter().enumerate() {
            for (slot, ray) in v.rays.iter().enumerate() {
                if let Ray::Leg(li) = ray {
                    if *li == target {
                        return (VtxIdx(vi), RaySlot(slot));
                    }
                }
            }
        }
        unreachable!("every external leg attaches to a vertex")
    }
}

/// The first pair of a vertex's fermion pairing that joins two particles or two
/// antiparticles (its particles read all-incoming, by PDG sign): the two particle
/// names and `"particles"` or `"antiparticles"`. A self-conjugate fermion is neither.
fn fermion_number_violating_pair(
    model: &UFOModel,
    vertex: &Vertex,
) -> Option<(String, String, &'static str)> {
    let def = model.vertex_def(vertex.interaction);
    let group = crate::ufo::topo::flow_groups(def, &model.lorentz).swap_remove(vertex.flow_group);
    for (a, &pa) in def.particles.iter().enumerate() {
        let b = group.partner(a);
        let (first, second) = (model.particle(pa), model.particle(def.particles[b]));
        if b <= a || first.spin.abs() != 2 || first.is_self_conjugate || second.is_self_conjugate {
            continue;
        }
        if (first.pdg_code > 0) == (second.pdg_code > 0) {
            let kind = if first.pdg_code > 0 {
                "particles"
            } else {
                "antiparticles"
            };
            return Some((first.name.clone(), second.name.clone(), kind));
        }
    }
    None
}

/// The charge a leg is read with before its fermion line is oriented: its PDG sign.
fn pdg_charge(model: &UFOModel, particle: ParticleId) -> Charge {
    if model.particle(particle).pdg_code < 0 {
        Charge::Antiparticle
    } else {
        Charge::Particle
    }
}

/// The antiparticle of `particle` (itself when self-conjugate).
pub(crate) fn antiparticle(model: &UFOModel, particle: ParticleId) -> ParticleId {
    let p = model.particle(particle);
    if p.name == p.antiname {
        return particle;
    }
    model
        .particle_id(&p.antiname)
        .expect("a model particle's antiparticle is in the model")
}

fn resolve_particle(model: &UFOModel, name: &str) -> Result<ParticleId, ConvertError> {
    model
        .particle_id(name)
        .ok_or_else(|| ConvertError::ParticleNotFound(name.to_string()))
}

/// Resolve one external leg, validating feyngraph's `is_anti` against the model pdg sign.
///
/// Uses `pdg_code < 0` (not charge sign) because up-type quarks have positive charge yet
/// are particles (`is_anti = false`), which a charge-based check would misclassify.
fn make_leg(model: &UFOModel, leg: &LegView, li: usize, n_in: usize) -> Result<Leg, ConvertError> {
    let particle = leg.particle();
    let pid = resolve_particle(model, particle.name())?;
    let mp = model.particle(pid);
    if particle.is_anti() != (mp.pdg_code < 0) {
        return Err(ConvertError::AntiparticleMismatch {
            name: particle.name().to_string(),
            is_anti: particle.is_anti(),
            pdg: mp.pdg_code,
        });
    }
    Ok(Leg {
        particle: pid,
        charge: pdg_charge(model, pid),
        spin: mp.spin,
        leg_idx: LegIdx(li),
        incoming: li < n_in,
    })
}

#[cfg(test)]
mod tests {
    use crate::diagrams::{
        generate_from_proc_card, parse_proc_card, ConvertError, DiagramError, ParsingOptions,
    };
    use crate::ufo::propagators::Propagator;
    use crate::ufo::sm::{sm_parsed_model, SMRestrict};

    /// A particle carrying a `propagators.py` form of its own is refused where it
    /// propagates, and only there.
    ///
    /// No model in reach reaches this refusal on its own — SMEFTsim's four
    /// width-corrected auxiliary fields are the only particles that carry a custom
    /// propagator, and no coverage-table process selects a diagram they appear in —
    /// so the refusal is pinned on a Standard Model deliberately given one. The `Z`
    /// is an internal line of `e+ e- > mu+ mu-` and only an external leg of
    /// `e+ e- > Z Z` (which goes through t- and u-channel electrons), which is the
    /// distinction the refusal turns on.
    #[test]
    fn a_custom_propagator_is_refused_where_it_propagates() {
        let mut parsed = sm_parsed_model();
        parsed.propagators.insert(
            "V1".to_owned(),
            Propagator {
                python_name: "V1".to_owned(),
                name: "V1".to_owned(),
                numerator: "- Metric(1, 2)".to_owned(),
                denominator: Some("P('mu', id) * P('mu', id)".to_owned()),
            },
        );
        parsed
            .particles
            .get_mut("Z")
            .expect("Z in the SM")
            .propagator = Some("V1".to_owned());
        let card = SMRestrict::Default
            .restrict_card_text()
            .parse()
            .expect("parse the interned SM restrict card");
        let model = parsed
            .into_model(Some(&card))
            .expect("build the SM with a custom Z propagator");

        let generate = |process: &str| {
            let pc = parse_proc_card(&format!("generate {process}"), &ParsingOptions::default())
                .unwrap();
            generate_from_proc_card(&pc, &model)
        };

        let err = match generate("e+ e- > mu+ mu-") {
            Err(e) => e,
            Ok(_) => panic!("a propagating Z must be refused"),
        };
        assert!(
            matches!(
                err,
                DiagramError::Convert(ConvertError::CustomPropagator { ref particle, .. })
                    if particle == "Z"
            ),
            "expected CustomPropagator(Z), got {err}"
        );

        // The same particle as an external leg is not propagating, so it is fine.
        let sets = generate("e+ e- > Z Z").expect("an external Z must not be refused");
        let diagrams: usize = sets.iter().map(|s| s.diagrams.len()).sum();
        assert!(diagrams > 0, "no diagrams to judge");
        for set in &sets {
            for diagram in &set.diagrams {
                for prop in &diagram.props {
                    assert_ne!(model.particle(prop.particle).name, "Z");
                }
            }
        }
    }
}
