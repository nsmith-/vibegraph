//! Counterterm and rational-term amplitudes of a one-loop process.
//!
//! [`Counterterms`] collects every diagram with one counterterm vertex of a [`LoopModel`]
//! in it, and evaluates each per choice of colour structures and per helicity assignment:
//!
//! ```text
//! A_ct(λ) = Σ_diagrams Σ_chain colour(chain) · K_chain(λ),
//! ```
//!
//! with `K` a [`Laurent`] series and `colour(chain)` what the diagram's
//! [`projection`](CountertermDiagram::projection) holds against the Born flows. The
//! diagrams are
//!
//! * the counterterms in the place of a loop ([`attach_counterterms`]): `R2` and
//!   ultraviolet vertices, two-point ones on internal lines among them;
//! * the insertions of a `UVtree` vertex in a Born diagram, at each vertex in turn with the
//!   vertex's particles and coupling orders, the latter up to the loop's `g²`.
//!
//! The third part of the renormalised amplitude, the external legs' wavefunction constants,
//! multiplies the Born and is [`BoundCounterterms::wavefunction_constant`].
//!
//! # Normalisation
//!
//! `K` is in the convention of the tree evaluator's helicity amplitudes, and multiplies
//! `(4π)^ε/Γ(1−ε)` as it is. The counterterm couplings hold their `g²/(16π²)` and their `i`
//! ([normalisation](crate::ufo::loop_model#normalisation)). The integrated numerator of a
//! loop diagram multiplies [`LOOP_PREFACTOR`](super::numerator::LOOP_PREFACTOR)` · i`
//! besides, so the one-loop amplitude is
//!
//! ```text
//! i/(16π²) · Σ_loops colour · Σ_r N T  +  Σ_counterterms colour · K  +  Σ_legs ½δZ · A_Born.
//! ```
//!
//! # What `K` contains
//!
//! A counterterm diagram is a tree, and `K` is what the tree evaluator computes for a tree
//! with the counterterm vertex read as an ordinary one: the couplings of all vertices, the
//! propagators of the attached trees, the pairing sign of the external fermions, the sign
//! of each open line and the vertices' own. The vertex's coupling is counted
//! [`multiplicity`](crate::ufo::loop_model::CtTerm::multiplicity) times. The loop's
//! symmetry factor and the sign of its closed line are in the counterterm's coupling and
//! are **not** applied.
//!
//! # Scheme
//!
//! The rational terms and the subtraction are those of the 't Hooft–Veltman scheme with
//! `αs` in MS-bar. The four-dimensional helicity scheme is refused: not every vertex of a
//! model follows the switch
//! ([`RegularisationScheme`]).

mod graph;
mod site;
#[cfg(all(test, feature = "extended-validation"))]
mod tests;

use std::collections::{BTreeSet, VecDeque};

use thiserror::Error;

use self::graph::{in_place_of_the_loop, insertions, SITE};
use self::site::{vertex_name, Site, SiteModel};
use super::color::{
    attach_counterterms, BornColor, ColorProjection, CountertermAttachment, LoopColorError,
};
use super::diagrams::LoopDiagram;
use super::laurent::Laurent;
use super::numerator::vertex::RootedVertex;
use super::numerator::NumeratorError;
use crate::diagrams::diagram::{Diagram, LegIdx, Ray, VtxIdx};
use crate::diagrams::DiagramSet;
use crate::helas::color::colorize::{
    check_propagator_reps, colorize_network, used_color_indices, NetworkVertex,
};
use crate::helas::eval::vertex_layer::{
    build_external_core, external_leg, kernel, line_end, mixed_line_final_legs,
    propagator_phase_sign, ExtLegInfo, LegAdjoint, RootLorentzError, WaveformSlot,
};
use crate::helas::repr::lorentz::LorentzVector;
use crate::ufo::loop_model::{
    CtKind, CtTerm, EvaluatedLoopModel, LoopEvaluationError, LoopInputs, LoopModel, LoopParticles,
    RegularisationScheme,
};
use crate::ufo::particles::ParticleId;
use crate::ufo::vertices::VertexId;
use crate::ufo::EvaluatedModel;

/// The coupling order the correction is in.
const QCD: &str = "QCD";

/// Why a process has no counterterm amplitude here.
#[derive(Clone, Debug, Error)]
pub enum CountertermError {
    #[error(transparent)]
    Color(#[from] LoopColorError),
    #[error("counterterm vertex '{vertex}' has the structure {structure}, which is not evaluated: {why}")]
    UnsupportedStructure {
        vertex: String,
        structure: String,
        why: String,
    },
    #[error("counterterm vertex '{vertex}': {source}")]
    Rooting {
        vertex: String,
        source: RootLorentzError,
    },
    /// A vertex of the trees around the counterterm.
    #[error(transparent)]
    Tree(#[from] NumeratorError),
    /// A charged two-fermion vertex enters with the coupling of its Hermitian conjugate.
    #[error(
        "the counterterm vertex '{vertex}' is charged and the model has no single conjugate \
         vertex to take its coupling from"
    )]
    ChargedVertex { vertex: String },
    #[error("no rule inserts the UVtree vertex '{vertex}' in a tree diagram")]
    UnplacedInsertion { vertex: String },
    #[error("the rational terms are those of the 't Hooft-Veltman scheme; {0:?} is not covered")]
    Scheme(RegularisationScheme),
    #[error(transparent)]
    Evaluation(#[from] LoopEvaluationError),
}

/// Every diagram by its vertex and its place.
impl std::fmt::Debug for Counterterms {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let diagrams = self.diagrams.iter().map(|d| (&d.vertex, &d.place));
        f.debug_list().entries(diagrams).finish()
    }
}

/// Where a counterterm vertex stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// In the place of a loop. The attachment's `diagram` is a position in the list of
    /// loop diagrams compiled.
    Loop(CountertermAttachment),
    /// In the place of a vertex of a Born diagram, both by position.
    Born { diagram: usize, vertex: usize },
}

/// What fills a slot of a tree vertex or of the site.
#[derive(Clone, Copy, Debug)]
enum Input {
    Leg(usize),
    /// The line from a vertex, by the vertex's position.
    Line(usize),
}

/// A tree vertex rooted towards the site, and the line it feeds.
#[derive(Clone, Debug)]
struct TreeVertex {
    vertex: usize,
    by_colour: Vec<(u8, RootedVertex)>,
    inputs: Vec<Input>,
    particle: ParticleId,
    /// Whether the line is spacelike, where the tree evaluator gives it no width.
    spacelike: bool,
}

impl TreeVertex {
    fn at(&self, chain: &[u8]) -> &RootedVertex {
        let colour = chain[self.vertex];
        let found = self.by_colour.iter().find(|(c, _)| *c == colour);
        &found
            .expect("a chain names a colour structure the vertex has a coupling for")
            .1
    }
}

/// One diagram with a counterterm vertex, ready to be evaluated.
#[derive(Clone, Debug)]
pub struct CountertermDiagram {
    /// The UFO name of the counterterm vertex.
    pub vertex: String,
    pub place: Place,
    /// The colour of every chain against the Born flows. A chain is the counterterm
    /// vertex's structure, then that of every other vertex: the trees in the order of the
    /// loop diagram's list, or the Born diagram's remaining vertices in theirs.
    pub projection: ColorProjection,
    legs: Vec<ExtLegInfo>,
    /// Farthest from the site first.
    trees: Vec<TreeVertex>,
    site: Site,
    site_inputs: Vec<Input>,
    /// The sign of the graph, over its symmetry factor.
    factor: f64,
}

/// The counterterm diagrams of one Born subprocess. See [the module](self).
#[derive(Clone)]
pub struct Counterterms {
    loops: LoopModel,
    allowed: LoopParticles,
    external: Vec<ParticleId>,
    diagrams: Vec<CountertermDiagram>,
}

impl Counterterms {
    /// Find and prepare the counterterm diagrams of `born`, whose loop diagrams are
    /// `diagrams`.
    ///
    /// Both must be enumerated over [`loops.model()`](LoopModel::model), and `allowed` must
    /// be the species the loops were allowed. `colour` holds the Born's flows.
    ///
    /// # Errors
    ///
    /// A counterterm that belongs to the process and cannot be evaluated is an error, never
    /// left out.
    pub fn compile(
        born: &DiagramSet,
        diagrams: &[LoopDiagram],
        loops: &LoopModel,
        allowed: &LoopParticles,
        colour: &mut BornColor,
    ) -> Result<Counterterms, CountertermError> {
        let model = SiteModel::new(loops);
        let mut found = Vec::new();
        for attachment in attach_counterterms(diagrams, loops, allowed)? {
            let diagram = &diagrams[attachment.diagram];
            let name = attachment.vertex(loops).0;
            let vertex = loops
                .vertices
                .get_index_of(name)
                .expect("an attachment is of the model it was made with");
            let id = model.id(loops, vertex, &attachment.terms[0]);
            let tree = in_place_of_the_loop(&model, diagram, id, &attachment);
            let projection = colour.counterterm(loops, diagram, &attachment)?;
            let terms = attachment.terms.clone();
            let place = Place::Loop(attachment);
            found.push(CountertermDiagram::new(
                &model, loops, vertex, &terms, tree, projection, place,
            )?);
        }
        for (vertex, definition) in loops.vertices.values().enumerate() {
            if definition.kind != CtKind::UvTree {
                continue;
            }
            let terms: Vec<CtTerm> = definition.terms(allowed).collect();
            if terms.is_empty() {
                continue;
            }
            if definition.particles.len() < 3 {
                return Err(CountertermError::UnplacedInsertion {
                    vertex: vertex_name(loops, vertex),
                });
            }
            let at_orders_of = |tree: VertexId| -> Vec<CtTerm> {
                let couplings = &model.ufo.vertex_def(tree).couplings;
                let coupling = couplings.values().next().expect("a vertex has a coupling");
                let mut orders = model.ufo.coupling_def(*coupling).orders.clone();
                *orders.entry(QCD.to_owned()).or_insert(0) += 2;
                orders.retain(|_, n| *n != 0);
                let has_them = |term: &&CtTerm| {
                    let own = &loops.coupling(term.coupling).1.orders;
                    own.iter().filter(|(_, &n)| n != 0).eq(orders.iter())
                };
                terms.iter().filter(has_them).copied().collect()
            };
            let matching = |tree: VertexId| {
                let first = at_orders_of(tree).first().copied()?;
                Some(model.id(loops, vertex, &first))
            };
            for (index, diagram) in born.diagrams.iter().enumerate() {
                for (at, tree) in insertions(&model, loops, diagram, vertex, matching)? {
                    let terms = at_orders_of(diagram.vertices[at].interaction);
                    let projection = born_colour(&model, loops, vertex, &terms, &tree, colour)?;
                    let place = Place::Born {
                        diagram: index,
                        vertex: at,
                    };
                    found.push(CountertermDiagram::new(
                        &model, loops, vertex, &terms, tree, projection, place,
                    )?);
                }
            }
        }
        let legs = born.diagrams.first().map_or(&[][..], |d| &d.legs);
        Ok(Counterterms {
            loops: loops.clone(),
            allowed: allowed.clone(),
            external: legs.iter().map(|l| l.particle).collect(),
            diagrams: found,
        })
    }

    /// The diagrams: those in the place of a loop in the order of
    /// [`attach_counterterms`], then the insertions in the Born.
    pub fn diagrams(&self) -> &[CountertermDiagram] {
        &self.diagrams
    }

    /// The counterterm couplings at the parameter values of `tree` and `inputs`.
    ///
    /// The values are fixed here: bind again when `αs` or the scale moves.
    ///
    /// # Errors
    ///
    /// [`CountertermError::Scheme`] for any scheme but 't Hooft–Veltman's, and
    /// [`CountertermError::Evaluation`] as [`LoopModel::evaluate`].
    pub fn bind<'a>(
        &'a self,
        tree: &'a EvaluatedModel,
        inputs: LoopInputs,
    ) -> Result<BoundCounterterms<'a>, CountertermError> {
        if inputs.scheme != RegularisationScheme::THooftVeltman {
            return Err(CountertermError::Scheme(inputs.scheme));
        }
        let values = self.loops.evaluate(tree, inputs)?;
        Ok(BoundCounterterms {
            strengths: self
                .diagrams
                .iter()
                .map(|d| d.site.strengths(&values))
                .collect(),
            wavefunction_constant: self.wavefunction_constant(&values),
            counterterms: self,
            tree,
        })
    }

    fn wavefunction_constant(&self, values: &EvaluatedLoopModel) -> Laurent {
        self.external.iter().fold(Laurent::ZERO, |sum, &leg| {
            sum + values.half_delta_z(leg, QCD, &self.allowed)
        })
    }
}

/// The colour of a Born diagram with the counterterm vertex `vertex` as its first.
fn born_colour(
    model: &SiteModel,
    loops: &LoopModel,
    vertex: usize,
    terms: &[CtTerm],
    diagram: &Diagram,
    colour: &mut BornColor,
) -> Result<ColorProjection, CountertermError> {
    let definition = &loops.vertices[vertex];
    let used: BTreeSet<usize> = terms.iter().map(|t| t.color).collect();
    let structures = used
        .into_iter()
        .map(|c| (c, &definition.color[c]))
        .collect();
    check_propagator_reps(&model.ufo, &diagram.vertices, &diagram.props)
        .map_err(LoopColorError::from)?;
    let rays = &diagram.vertices[0].rays;
    let mut network = vec![NetworkVertex::new(
        &model.ufo,
        structures,
        &definition.particles,
        rays,
    )];
    let others = diagram.vertices[1..].iter();
    network.extend(others.map(|v| NetworkVertex::of(&model.ufo, v)));
    let strings = colorize_network(&network, diagram.props.len()).map_err(LoopColorError::from)?;
    Ok(colour.project(strings)?)
}

impl CountertermDiagram {
    fn new(
        model: &SiteModel,
        loops: &LoopModel,
        vertex: usize,
        terms: &[CtTerm],
        diagram: Diagram,
        projection: ColorProjection,
        place: Place,
    ) -> Result<CountertermDiagram, CountertermError> {
        let ufo = &model.ufo;
        let uncrossed = mixed_line_final_legs(&diagram, ufo);
        let (legs, bindings): (Vec<ExtLegInfo>, Vec<Option<LegAdjoint>>) = diagram
            .legs
            .iter()
            .map(|leg| {
                external_leg(
                    ufo,
                    leg.particle,
                    leg.leg_idx,
                    leg.charge,
                    leg.spin,
                    leg.incoming,
                    uncrossed.contains(&leg.leg_idx),
                )
            })
            .unzip();
        let ends = |v: VtxIdx| -> Vec<Option<LegAdjoint>> {
            let particles = &ufo.vertex_def(diagram.vertex(v).interaction).particles;
            particles
                .iter()
                .enumerate()
                .map(|(slot, &p)| {
                    let LegIdx(end) =
                        (ufo.particle(p).spin == 2).then(|| line_end(&diagram, ufo, v, slot))?;
                    bindings[end]
                })
                .collect()
        };
        let input = |ray: &Ray| match *ray {
            Ray::Leg(leg) => Input::Leg(leg.0),
            Ray::Prop { prop, end } => Input::Line(diagram.prop(prop).endpoints[1 - end].0 .0),
        };

        let site = Site::new(model, loops, vertex, terms, &ends(SITE))?;
        let site_inputs = diagram.vertex(SITE).rays.iter().map(input).collect();

        // Breadth first from the site, each vertex with the slot that leads back to it.
        let mut trees = Vec::new();
        let mut queue = VecDeque::from([(SITE, None)]);
        while let Some((v, output)) = queue.pop_front() {
            for (slot, ray) in diagram.vertex(v).rays.iter().enumerate() {
                if let (Ray::Prop { prop, end }, false) = (*ray, Some(slot) == output) {
                    let (next, back) = diagram.prop(prop).endpoints[1 - end];
                    queue.push_back((next, Some(back.0)));
                }
            }
            let Some(output) = output else { continue };
            let def = diagram.vertex(v);
            let Ray::Prop { prop, .. } = def.rays[output] else {
                unreachable!("a tree vertex leads to the site through a line")
            };
            let ends = ends(v);
            let by_colour = used_color_indices(ufo, def)
                .into_iter()
                .map(|colour| {
                    let rooted = RootedVertex::new(
                        ufo,
                        def.interaction,
                        colour,
                        def.flow_group,
                        output,
                        &ends,
                    )?;
                    Ok((colour as u8, rooted))
                })
                .collect::<Result<Vec<_>, NumeratorError>>()?;
            let inputs = def.rays.iter().enumerate();
            trees.push(TreeVertex {
                vertex: v.0,
                by_colour,
                inputs: inputs
                    .filter(|&(slot, _)| slot != output)
                    .map(|(_, ray)| input(ray))
                    .collect(),
                particle: diagram.prop(prop).particle,
                spacelike: diagram.prop(prop).is_spacelike(diagram.n_in),
            });
        }
        trees.reverse();

        Ok(CountertermDiagram {
            vertex: vertex_name(loops, vertex),
            place,
            projection,
            legs,
            trees,
            site,
            site_inputs,
            factor: f64::from(diagram.sign * propagator_phase_sign(&diagram, ufo))
                / diagram.symmetry_factor as f64,
        })
    }

    /// The currents entering the counterterm vertex, in slot order, for each chain of
    /// [`projection`](Self::projection), and what the vertex contracted with them is
    /// multiplied by.
    fn site_currents(
        &self,
        model: &EvaluatedModel,
        momenta: &[LorentzVector<f64>],
        helicities: &[i32],
        alter: &dyn Fn(&mut [WaveformSlot<f64>]),
    ) -> Vec<(f64, Vec<WaveformSlot<f64>>)> {
        assert_eq!(momenta.len(), self.legs.len(), "one momentum per leg");
        assert_eq!(helicities.len(), self.legs.len(), "one helicity per leg");
        let mut external: Vec<WaveformSlot<f64>> = self
            .legs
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
            .collect();
        alter(&mut external);
        let gather = |inputs: &[Input], lines: &[WaveformSlot<f64>]| -> Vec<WaveformSlot<f64>> {
            inputs
                .iter()
                .map(|input| match *input {
                    Input::Leg(leg) => external[leg],
                    Input::Line(v) => lines[v],
                })
                .collect()
        };
        let chains = self.projection.chains().iter();
        chains
            .map(|chain| {
                let mut lines = vec![WaveformSlot::Empty; self.trees.len() + 1];
                let mut factor = self.factor;
                for tree in &self.trees {
                    let rooted = tree.at(chain);
                    let current = rooted.current(model, &gather(&tree.inputs, &lines));
                    let width = if tree.spacelike {
                        0.0
                    } else {
                        model.width(tree.particle)
                    };
                    lines[tree.vertex] =
                        kernel::propagate_core(&current, model.mass(tree.particle), width);
                    factor *= f64::from(rooted.sign);
                }
                (factor, gather(&self.site_inputs, &lines))
            })
            .collect()
    }

    /// `K` per chain of [`projection`](Self::projection).
    fn evaluate(
        &self,
        model: &EvaluatedModel,
        strengths: &[Laurent],
        momenta: &[LorentzVector<f64>],
        helicities: &[i32],
        alter: &dyn Fn(&mut [WaveformSlot<f64>]),
    ) -> Vec<Laurent> {
        let currents = self.site_currents(model, momenta, helicities, alter);
        let chains = self.projection.chains().iter();
        chains
            .zip(currents)
            .map(|(chain, (factor, currents))| {
                let colour = usize::from(chain[0]);
                self.site.contract(strengths, colour, &currents) * factor
            })
            .collect()
    }
}

/// [`Counterterms`] at one set of parameter values.
pub struct BoundCounterterms<'a> {
    counterterms: &'a Counterterms,
    tree: &'a EvaluatedModel,
    strengths: Vec<Vec<Laurent>>,
    wavefunction_constant: Laurent,
}

impl BoundCounterterms<'_> {
    /// `K_chain` per diagram of [`Counterterms::diagrams`] and chain of its projection, at
    /// external `momenta` (physical, energies positive) and `helicities` in the order of
    /// the process's legs, with the external wavefunctions, by leg, changed by `alter`
    /// first.
    ///
    /// # Panics
    ///
    /// If either list does not have one entry per external leg.
    pub fn evaluate(
        &self,
        momenta: &[LorentzVector<f64>],
        helicities: &[i32],
        alter: &dyn Fn(&mut [WaveformSlot<f64>]),
    ) -> Vec<Vec<Laurent>> {
        self.counterterms
            .diagrams
            .iter()
            .zip(&self.strengths)
            .map(|(d, strengths)| d.evaluate(self.tree, strengths, momenta, helicities, alter))
            .collect()
    }

    /// `Σ_legs ½δZ`, what the external legs' wavefunction constants multiply the Born
    /// amplitude by.
    ///
    /// The constants are on shell. For a massless quark, and for a gluon with massless
    /// particles in its loops, the self-energy at `p² = 0` is scaleless and `δZ = 0`: its
    /// ultraviolet pole and its infrared one, which a single `ε` does not tell apart,
    /// cancel. So the sum vanishes unless a massive quark is an external leg or is allowed
    /// in the loops, where it gives the gluon a constant; with heavy quarks excluded, both
    /// that and their part of the coupling's counterterm are absent, and `αs` is the one of
    /// the light flavours alone.
    pub fn wavefunction_constant(&self) -> Laurent {
        self.wavefunction_constant
    }
}
