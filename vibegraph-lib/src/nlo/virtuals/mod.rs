//! One-loop virtual corrections, behind a provider interface.
//!
//! A [`VirtualProvider`] is asked once per Born subprocess whether it has the
//! one-loop amplitude, and answers with a [`VirtualAmplitude`] to evaluate at
//! every phase-space point or with a [`VirtualRefusal`] that says what is
//! missing. [`QuarkLineProvider`] knows one closed form;
//! [`OneLoopProvider`](crate::oneloop::amplitude::provider::OneLoopProvider) computes the
//! loop diagrams.
//!
//! # Normalisation
//!
//! A [`VirtualAmplitude`] returns the coefficients of `1/ε²`, `1/ε` and 1 in
//! `2 Re⟨M₀|M₁⟩`, colour- and helicity-**summed** like `BoundAmplitude::eval_m2`,
//! after factoring
//!
//! ```text
//! (αs/2π) · (4π)^ε / Γ(1−ε)
//! ```
//!
//! in conventional dimensional regularisation (CDR, `d = 4 − 2ε`), with the
//! ultraviolet poles removed in the MS-bar scheme. `μR` stays inside the
//! coefficients. This is the convention of
//! [`BornPoint::i_operator`](super::insertion::BornPoint::i_operator), so the two
//! add coefficient by coefficient: the poles cancel and the finite parts are the
//! Born-kinematics correction of equation `meefin`. An amplitude in another
//! regularisation scheme, such as dimensional reduction, must be converted first
//! (equation `mscheme`). The Born is the `d`-dimensional one in
//! both; its `O(ε)` terms cancel in the sum and are dropped on both sides.
//!
//! Equation labels are those of the LaTeX source of hep-ph/9605323.

pub mod left_out;
pub mod quark_loops;

use std::f64::consts::PI;
use std::fmt::{self, Debug};

use thiserror::Error;

use crate::diagrams::diagram::{Diagram, LegIdx, Ray};
use crate::diagrams::DiagramSet;
use crate::helas::LorentzVector;
use crate::nlo::dipole::kernels::C_F;
use crate::nlo::dipole::kinematics::massless_dot;
use crate::nlo::insertion::LaurentCoefficients;
use crate::ufo::lorentz::{LorentzOp, LorentzStructure, LorentzTerm};
use crate::ufo::particles::ParticleId;
use crate::ufo::{EvaluatedModel, UFOModel};

/// UFO spin codes, `2s + 1`.
const SPIN_HALF: i32 = 2;
const SPIN_ONE: i32 = 3;

/// A source of one-loop QCD amplitudes.
pub trait VirtualProvider: Send + Sync {
    /// The one-loop amplitude of the Born subprocess `born`, or why there is none.
    ///
    /// Asked once per subprocess, before any integration. The answer holds for
    /// the masses and couplings of `model`; a later change of `αs` does not affect
    /// it.
    fn amplitude(
        &self,
        born: &DiagramSet,
        model: &EvaluatedModel,
    ) -> Result<Box<dyn VirtualAmplitude>, VirtualRefusal>;
}

/// The one-loop amplitude of one Born subprocess.
pub trait VirtualAmplitude: Debug + Send + Sync {
    /// `2 Re⟨M₀|M₁⟩` in the normalisation of the module's introduction.
    ///
    /// `momenta` are the physical momenta of every leg, incoming first, in the
    /// subprocess's order; `born` is `eval_m2` there; `mu_r2` is `μR²`.
    fn interference(
        &self,
        momenta: &[LorentzVector<f64>],
        born: f64,
        mu_r2: f64,
    ) -> LaurentCoefficients;

    /// A bound on the rounding error of every coefficient of
    /// [`interference`](Self::interference) at the same arguments: infinite where it gives
    /// no value but `NaN`, and zero, the default, for a closed form.
    ///
    /// It may cost as much as the value itself.
    fn rounding_bound(&self, momenta: &[LorentzVector<f64>], born: f64, mu_r2: f64) -> f64 {
        let _ = (momenta, born, mu_r2);
        0.0
    }

    /// The quarks whose closed loops belong to the amplitude at this order and are left out
    /// of it, as particles of the model it was asked for with. None, the default, where it
    /// has every loop there is.
    fn quarks_left_out(&self) -> Vec<ParticleId> {
        Vec::new()
    }
}

/// A Born subprocess no provider has a one-loop amplitude for.
#[derive(Clone, Debug, PartialEq, Error)]
#[error("no one-loop amplitude for '{subprocess}': {reason}{}", .reason.scope())]
pub struct VirtualRefusal {
    /// The subprocess, `u u~ > z z`.
    pub subprocess: String,
    pub reason: OutsideClass,
}

/// The condition of a provider that a Born subprocess fails: of [`QuarkLineProvider`],
/// except [`OneLoop`](Self::OneLoop).
///
/// Legs, diagrams and vertices are named for a reader of the message: legs by
/// 1-based position and particle, diagrams by 1-based position in the set,
/// vertices by their UFO name.
#[derive(Clone, Debug, PartialEq, Error)]
pub enum OutsideClass {
    /// There is nothing to read the structure from.
    #[error("the subprocess has no diagrams")]
    NoDiagrams,
    /// More coloured legs exchange gluons with each other, which adds box and
    /// higher loops with their own colour structures.
    #[error("it has {} coloured external legs ({}), not two", .0.len(), list(.0))]
    ColouredLegs(Vec<NamedLeg>),
    /// Gluons, squarks and leptoquarks have other vertex corrections than a
    /// quark.
    #[error("its coloured legs ({}) are not a quark and an antiquark", list(.0))]
    NotAQuarkPair(Vec<NamedLeg>),
    /// A mass changes the form factor, its poles, and the dipoles that cancel
    /// them.
    #[error("the quark on leg {leg} is massive ({mass} GeV)")]
    MassiveQuark { leg: NamedLeg, mass: f64 },
    /// A Born amplitude with a power of `g_s` has loops beyond a vertex
    /// correction and needs the renormalisation of `αs`.
    #[error("diagram {diagram} has QCD order {order}, not zero")]
    QcdOrder { diagram: usize, order: i64 },
    /// Two vertices on the quark line put a loop around the propagator between
    /// them: a self-energy, vertex corrections with an off-shell leg and a box,
    /// none of them a multiple of the Born.
    #[error("in diagram {diagram} the quark and the antiquark do not meet at one vertex")]
    SeparateVertices { diagram: usize },
    /// A contact interaction of the quark line with several particles has other
    /// Lorentz structures than a current.
    #[error("in diagram {diagram} the quark line's vertex {vertex} has {legs} legs, not three")]
    ContactVertex {
        diagram: usize,
        vertex: String,
        legs: usize,
    },
    /// The form factor belongs to a conserved current. A scalar's has another
    /// finite part and an anomalous dimension.
    #[error(
        "in diagram {diagram} the quark line couples at {vertex} to {particle}, which is not a \
         colourless vector boson"
    )]
    NotAVectorBoson {
        diagram: usize,
        vertex: String,
        particle: String,
    },
    /// A dipole or derivative coupling is corrected by a different, separately
    /// renormalised form factor.
    #[error(
        "in diagram {diagram} the quark line's vertex {vertex} has the Lorentz structure \
         '{structure}', which is not γ^μ with chiral projectors"
    )]
    NotAVectorCoupling {
        diagram: usize,
        vertex: String,
        structure: String,
    },
    /// The provider that computes the loop diagrams refuses it, for this reason
    /// ([`LoopAmplitudeRefusal`](crate::oneloop::amplitude::LoopAmplitudeRefusal)).
    #[error("{0}")]
    OneLoop(String),
}

impl OutsideClass {
    /// What the provider that refused does cover, as the end of the message.
    fn scope(&self) -> &'static str {
        match self {
            OutsideClass::OneLoop(_) => "",
            _ => {
                "; the analytic virtual provider covers one massless quark line joined once to a \
                 colourless vector boson"
            }
        }
    }
}

/// An external leg as a message names it: `3 (u)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedLeg {
    /// Position in the subprocess, from 1.
    pub position: usize,
    pub particle: String,
}

impl fmt::Display for NamedLeg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.position, self.particle)
    }
}

fn list(legs: &[NamedLeg]) -> String {
    let names: Vec<String> = legs.iter().map(NamedLeg::to_string).collect();
    names.join(", ")
}

/// The analytic one-loop correction of a massless quark line joined once to a
/// colourless vector boson: the quark form factor times the Born.
///
/// # What is admitted
///
/// The decision is read from the diagrams and from the model's vertices, never
/// from particle names. **Every** diagram of the subprocess must qualify, because
/// the interference is a multiple of `B` only if all diagrams share one factor.
///
/// * Exactly two external legs are coloured, a quark and an antiquark in the
///   all-incoming reading (spin ½, a triplet and an antitriplet), so that the one
///   gluon of the loop has only them to end on. They may differ in flavour.
/// * Both masses are zero at the bound parameter card.
/// * Every diagram has QCD order zero: the only loop is then the gluon across the
///   quark line, and no renormalisation of `αs` enters.
/// * In every diagram the two legs meet at one vertex, with one more leg, a
///   colour-singlet spin-1 particle.
/// * Every Lorentz structure of that vertex that has a coupling is `γ^μ` times
///   chirality matrices. A massless quark's form factor is the same for both
///   chiralities, `γ⁵` anticommuting.
///
/// The rest of the diagram is then colourless and is not looked at. Whether the
/// vector is external or a propagator, and which flavours it changes, does not
/// matter.
///
/// A subprocess with **no** coloured external leg is admitted with a virtual of
/// zero, provided its diagrams have QCD order zero: a gluon has nothing to end on
/// at this order, and the insertion operator of no legs is zero as well.
///
/// # The amplitude
///
/// With `L = ln(μR²/Q²)` and `Q² = 2 p_q·p_q̄ > 0`, in units of `C_F B`:
///
/// ```text
///                              1/ε²   1/ε       finite
/// both outgoing or incoming     −2    −3 − 2L   −8 + π² − 3L − L²
/// one incoming, one outgoing    −2    −3 − 2L   −8      − 3L − L²
/// ```
///
/// The paper prints the time-like form factor in `m21loop` and the space-like one
/// in the deep-inelastic example that follows, both multiplied by
/// `(4πμ²/Q²)^ε/Γ(1−ε)`. Here `(μ²/Q²)^ε = 1 + εL + ½ε²L²` is expanded into the
/// coefficients. The `π²` is the real part of the continuation from space-like to
/// time-like, `L → L + iπ`.
#[derive(Clone, Copy, Debug, Default)]
pub struct QuarkLineProvider;

impl QuarkLineProvider {
    /// The admission decision and, where it is positive, the amplitude.
    pub fn admit(
        &self,
        born: &DiagramSet,
        model: &EvaluatedModel,
    ) -> Result<QuarkFormFactor, VirtualRefusal> {
        classify(born, model).map_err(|reason| VirtualRefusal {
            subprocess: born.label(),
            reason,
        })
    }
}

impl VirtualProvider for QuarkLineProvider {
    fn amplitude(
        &self,
        born: &DiagramSet,
        model: &EvaluatedModel,
    ) -> Result<Box<dyn VirtualAmplitude>, VirtualRefusal> {
        Ok(Box::new(self.admit(born, model)?))
    }
}

/// The one-loop correction of a subprocess [`QuarkLineProvider`] admitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuarkFormFactor {
    /// No external leg is coloured: there is no `O(αs)` correction.
    Colourless,
    /// The quark pair annihilates or is produced: `(p_q + p_q̄)² = Q² > 0`.
    TimeLike { legs: [usize; 2] },
    /// The quark is scattered: `(p_q − p_q')² = −Q² < 0`.
    SpaceLike { legs: [usize; 2] },
}

impl VirtualAmplitude for QuarkFormFactor {
    fn interference(
        &self,
        momenta: &[LorentzVector<f64>],
        born: f64,
        mu_r2: f64,
    ) -> LaurentCoefficients {
        let ([i, k], constant) = match *self {
            QuarkFormFactor::Colourless => return LaurentCoefficients::default(),
            QuarkFormFactor::TimeLike { legs } => (legs, -8.0 + PI * PI),
            QuarkFormFactor::SpaceLike { legs } => (legs, -8.0),
        };
        let q2 = 2.0 * massless_dot(&momenta[i], &momenta[k]);
        let log = (mu_r2 / q2).ln();
        let unit = C_F * born;
        LaurentCoefficients {
            double_pole: -2.0 * unit,
            single_pole: (-3.0 - 2.0 * log) * unit,
            finite: (constant - 3.0 * log - log * log) * unit,
        }
    }
}

fn classify(
    born: &DiagramSet,
    evaluated: &EvaluatedModel,
) -> Result<QuarkFormFactor, OutsideClass> {
    let model: &UFOModel = evaluated.model();
    let Some(first) = born.diagrams.first() else {
        return Err(OutsideClass::NoDiagrams);
    };
    let named = |leg: usize| NamedLeg {
        position: leg + 1,
        particle: born
            .particles_in
            .iter()
            .chain(&born.particles_out)
            .nth(leg)
            .cloned()
            .unwrap_or_default(),
    };
    // As its vertex sees the leg: an outgoing quark is an antitriplet here.
    let particle = |leg: usize| model.particle(first.legs[leg].particle);

    let coloured: Vec<usize> = (0..first.n_ext())
        .filter(|&leg| particle(leg).color != 1)
        .collect();
    let legs = match coloured[..] {
        [] => None,
        [i, k] => Some([i, k]),
        _ => {
            return Err(OutsideClass::ColouredLegs(
                coloured.into_iter().map(named).collect(),
            ))
        }
    };
    if let Some([i, k]) = legs {
        let quarks = [i, k].iter().all(|&leg| particle(leg).spin == SPIN_HALF);
        let colours = (particle(i).color, particle(k).color);
        if !quarks || !matches!(colours, (3, -3) | (-3, 3)) {
            return Err(OutsideClass::NotAQuarkPair(vec![named(i), named(k)]));
        }
        for leg in [i, k] {
            let mass = evaluated.mass(first.legs[leg].particle);
            if mass != 0.0 {
                return Err(OutsideClass::MassiveQuark {
                    leg: named(leg),
                    mass,
                });
            }
        }
    }
    for (index, diagram) in born.diagrams.iter().enumerate() {
        let number = index + 1;
        let order = diagram
            .coupling_orders(model)
            .get("QCD")
            .copied()
            .unwrap_or(0);
        if order != 0 {
            return Err(OutsideClass::QcdOrder {
                diagram: number,
                order,
            });
        }
        if let Some(legs) = legs {
            check_quark_line(diagram, number, legs, model)?;
        }
    }
    Ok(match legs {
        None => QuarkFormFactor::Colourless,
        Some(legs) => {
            let incoming = |leg: usize| leg < first.n_in;
            if incoming(legs[0]) == incoming(legs[1]) {
                QuarkFormFactor::TimeLike { legs }
            } else {
                QuarkFormFactor::SpaceLike { legs }
            }
        }
    })
}

/// Whether the external legs `quarks` meet at one vector-current vertex of
/// `diagram`, which messages call `number`.
fn check_quark_line(
    diagram: &Diagram,
    number: usize,
    quarks: [usize; 2],
    model: &UFOModel,
) -> Result<(), OutsideClass> {
    let slot = |rays: &[Ray], leg: usize| rays.iter().position(|&ray| ray == Ray::Leg(LegIdx(leg)));
    let Some((vertex, slots)) = diagram.vertices.iter().find_map(|vertex| {
        let slots = [
            slot(&vertex.rays, quarks[0])?,
            slot(&vertex.rays, quarks[1])?,
        ];
        Some((vertex, slots))
    }) else {
        return Err(OutsideClass::SeparateVertices { diagram: number });
    };
    let definition = model.vertex_def(vertex.interaction);
    let name = || definition.name.clone();
    if vertex.rays.len() != 3 {
        return Err(OutsideClass::ContactVertex {
            diagram: number,
            vertex: name(),
            legs: vertex.rays.len(),
        });
    }
    let third = 3 - slots[0] - slots[1];
    let boson = model.particle(definition.particles[third]);
    if boson.color != 1 || boson.spin != SPIN_ONE {
        return Err(OutsideClass::NotAVectorBoson {
            diagram: number,
            vertex: name(),
            particle: boson.name.clone(),
        });
    }
    for &(_, index) in definition.couplings.keys() {
        let structure = model.lorentz_struct(definition.lorentz[index]);
        if !is_vector_current(structure, slots, third) {
            return Err(OutsideClass::NotAVectorCoupling {
                diagram: number,
                vertex: name(),
                structure: structure.structure.clone(),
            });
        }
    }
    Ok(())
}

/// Whether every term of `structure` is `γ^μ` between the spinors at slots
/// `quarks`, with `μ` the index of slot `vector`, times chirality matrices.
fn is_vector_current(structure: &LorentzStructure, quarks: [usize; 2], vector: usize) -> bool {
    let [i, k] = quarks.map(|slot| slot as isize);
    !structure.expr.is_empty()
        && structure.expr.iter().all(|term| {
            is_vector_chain(term, i, k, vector as isize)
                || is_vector_chain(term, k, i, vector as isize)
        })
}

/// Whether the operators of `term` are one matrix product from spinor index
/// `bra` to spinor index `ket`, all of them, with a single `γ^μ`, `μ = vector`,
/// among chirality matrices.
fn is_vector_chain(term: &LorentzTerm, bra: isize, ket: isize, vector: isize) -> bool {
    let mut left: Vec<&LorentzOp> = term.ops.iter().collect();
    let mut cursor = bra;
    let mut gammas = 0;
    while cursor != ket {
        let Some(at) = left
            .iter()
            .position(|op| op.spinor_pair().is_some_and(|(row, _)| row == cursor))
        else {
            return false;
        };
        match *left.swap_remove(at) {
            LorentzOp::Gamma { mu, j, .. } if mu == vector => {
                gammas += 1;
                cursor = j;
            }
            LorentzOp::ProjM { j, .. }
            | LorentzOp::ProjP { j, .. }
            | LorentzOp::Gamma5 { j, .. }
            | LorentzOp::Identity { j, .. } => cursor = j,
            _ => return false,
        }
    }
    gammas == 1 && left.is_empty()
}

#[cfg(test)]
mod tests;
