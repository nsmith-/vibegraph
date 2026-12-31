//! A process at next-to-leading order: its Born and real-emission subprocesses,
//! and their matrix elements at a phase-space point.
//!
//! Nothing here depends on the beams. [`NloProcess`] expands and compiles,
//! [`NloProcess::bind`] fixes the couplings, and the two bound types evaluate one
//! point each:
//!
//! * [`BoundBorn`] at Born kinematics: `B`, the correlated Borns the insertion
//!   operators read, and the finite sum of the one-loop amplitude and the
//!   insertion operator `I`;
//! * [`BoundReal`] at real-emission kinematics: `R·J − Σ D·J`, each dipole with the
//!   observable on its own mapped momenta (equation `sNLOppfin`).
//!
//! # Normalisation
//!
//! Values are summed over the colours and helicities of every leg. `average` of a
//! subprocess is the factor that turns them into the summand of a cross section: the
//! spin and colour average over its **own** incoming legs times the
//! identical-particle factor of its **own** final state. The dipoles take the real
//! subprocess's, never their Born's. Flux, phase space and parton densities are the
//! caller's. All powers of `αs` are inside, at the coupling given to `bind`.

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use thiserror::Error;

use super::super::dipole::cut::DipoleCut;
use super::super::dipole::kernels::InitialSplitting;
use super::super::dipole::kinematics::massless_dot;
use super::super::insertion::distribution::PlusDistribution;
use super::super::insertion::kernels::color_average_ratio;
use super::super::insertion::restriction::KRestriction;
use super::super::insertion::{BornPoint, LaurentCoefficients};
use super::super::subtraction::{
    is_coloured, particle_and_mass, BoundSubtraction, CorrelatedBorn, Legs, RealSubprocess,
    Subprocesses, SubtractionError, SubtractionScratch, GLUON,
};
use super::super::virtuals::{VirtualAmplitude, VirtualProvider, VirtualRefusal};
use super::observable::{FinalState, FinalStateBuffer, Observable, OutgoingLegs};
use crate::coupling::alphas::AlphaSSource;
use crate::diagrams::diagram::OnShell;
use crate::diagrams::DiagramSet;
use crate::hadronic::{initial_spin_color_average, outgoing_symmetry_factor};
use crate::helas::eval::{AmplitudeEvaluator, BoundAmplitude, ScratchSpace};
use crate::helas::repr::lorentz::LorentzVector;
use crate::ufo::{EvaluatedModel, UFOModel};

type Momentum = LorentzVector<f64>;

/// Points on which some `2 p_i·p_k` of two partons is below this fraction of `ŝ` are
/// left out of the real-emission part, matrix element and dipoles together.
///
/// Below about `1e-9` to `1e-10` rounding in the real matrix element, not the
/// dipoles, sets the size of the difference. What is dropped scales as the square
/// root of the cut.
pub const TECHNICAL_CUT: f64 = 1e-9;

/// Why a process has no next-to-leading-order cross section here.
#[derive(Debug, Error)]
pub enum NloError {
    #[error("the process has no Born subprocess")]
    NoBorn,
    #[error(transparent)]
    Virtual(#[from] VirtualRefusal),
    #[error(transparent)]
    Subtraction(#[from] SubtractionError),
    /// One power of `αs` relative to the Born is defined only for a Born with one.
    #[error(
        "Born diagrams have different coupling orders ({first} and {other}); fix them with \
         '==' in the process line"
    )]
    SeveralBornOrders { first: String, other: String },
    /// The subprocess is not the whole amplitude for its external legs, and the
    /// restriction has no counterpart in the real emission.
    #[error("'{subprocess}': {what} is not supported at next-to-leading order")]
    Restricted {
        subprocess: String,
        what: &'static str,
    },
    /// The dipole's integral would not be added back.
    #[error(
        "'{real}' radiates from the Born subprocess '{born}', which the process does not contain"
    )]
    MissingBorn { real: Legs, born: Legs },
}

/// `legs` with the two incoming ones exchanged.
pub(in crate::nlo) fn exchanged(legs: &Legs) -> Legs {
    let (incoming, outgoing) = legs.pdg().split_at(legs.n_in());
    let incoming: Vec<i64> = incoming.iter().rev().copied().collect();
    Legs::new(&incoming, outgoing)
}

/// The renormalisation scale and the coupling at it, which belong together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Renormalisation {
    mu_r: f64,
    alpha_s: f64,
}

impl Renormalisation {
    /// `αs` of `source` at the fixed scale `mu_r` (GeV).
    pub fn at(source: &AlphaSSource, mu_r: f64) -> Self {
        Self {
            mu_r,
            alpha_s: source.eval(mu_r),
        }
    }

    pub fn mu_r(&self) -> f64 {
        self.mu_r
    }

    pub fn alpha_s(&self) -> f64 {
        self.alpha_s
    }
}

/// The massless quarks of the model at its parameter card: their PDG codes, each
/// flavour once. Their number is `n_f`.
pub fn massless_quarks(evaluated: &EvaluatedModel) -> Vec<i64> {
    let model = evaluated.model();
    model
        .particles
        .values()
        .filter(|p| p.pdg_code > 0 && p.color.abs() == 3 && p.spin == 2)
        .filter(|p| {
            model
                .particle_id(&p.name)
                .is_some_and(|id| evaluated.mass(id) == 0.0)
        })
        .map(|p| p.pdg_code)
        .collect()
}

/// `legs` with the outgoing ones sorted: equal for two orderings of one subprocess.
fn unordered(legs: &Legs) -> Legs {
    let (incoming, outgoing) = legs.pdg().split_at(legs.n_in());
    let mut outgoing = outgoing.to_vec();
    outgoing.sort_unstable();
    Legs::new(incoming, &outgoing)
}

/// Every subprocess with one more outgoing parton that has `born` as a soft or
/// collinear limit: each of the Born's partons is replaced by each pair a QCD vertex
/// splits it into, or, incoming, by each parton that splits into it.
///
/// The radiated parton is the last leg. Orderings of one subprocess can repeat.
pub(crate) fn real_emissions(
    born: &Legs,
    quarks: &[i64],
    model: &UFOModel,
) -> Result<Vec<Legs>, SubtractionError> {
    let (n_in, pdg) = (born.n_in(), born.pdg());
    let replaced = |leg: usize, by: i64, radiated: i64| {
        let mut legs = pdg.to_vec();
        legs[leg] = by;
        legs.push(radiated);
        Legs::new(&legs[..n_in], &legs[n_in..])
    };
    let mut reals = Vec::new();
    for (leg, &code) in pdg.iter().enumerate() {
        if !is_coloured(code, model)? {
            continue;
        }
        reals.push(replaced(leg, code, GLUON));
        let flavours = quarks.iter().flat_map(|&q| [q, -q]);
        match (code == GLUON, leg < n_in) {
            (true, true) => reals.extend(flavours.map(|q| replaced(leg, q, q))),
            (true, false) => reals.extend(quarks.iter().map(|&q| replaced(leg, q, -q))),
            (false, true) => reals.push(replaced(leg, GLUON, -code)),
            (false, false) => {}
        }
    }
    Ok(reals)
}

/// The collinear remainder one pair of beam partons leaves at a Born subprocess's
/// kinematics: the insertion operators `K` and `P` of the incoming legs these beam
/// partons differ from the Born's in, or of every coloured one where they do not.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CollinearTerm {
    /// The real subprocess that has the same beam partons, the radiated one last.
    legs: Legs,
    /// The Born's incoming legs with a remainder, and what splits into each.
    splittings: Vec<(usize, InitialSplitting)>,
    average: f64,
}

impl CollinearTerm {
    pub fn legs(&self) -> &Legs {
        &self.legs
    }

    pub fn splittings(&self) -> &[(usize, InitialSplitting)] {
        &self.splittings
    }

    /// The factor every value of the term takes: the average over the colours and
    /// spins of its **own** beam partons, times the identical-particle factor of the
    /// Born.
    pub fn average(&self) -> f64 {
        self.average
    }
}

/// The [`CollinearTerm`]s of `born`, whose own average is `average`, over the massless
/// flavours `quarks`: one for each pair of beam partons.
fn collinear_terms(
    born: &Legs,
    average: f64,
    quarks: &[i64],
    model: &UFOModel,
) -> Result<Vec<CollinearTerm>, SubtractionError> {
    let (incoming, outgoing) = born.pdg().split_at(born.n_in());
    let mut terms: Vec<CollinearTerm> = Vec::new();
    for (leg, &code) in incoming.iter().enumerate() {
        if !is_coloured(code, model)? {
            continue;
        }
        // The beam's parton, the splitting, and the parton left in the final state.
        let feeds: Vec<(i64, InitialSplitting, i64)> = if code == GLUON {
            std::iter::once((GLUON, InitialSplitting::GluonToGluon, GLUON))
                .chain(
                    quarks
                        .iter()
                        .flat_map(|&q| [q, -q])
                        .map(|q| (q, InitialSplitting::QuarkToGluon, q)),
                )
                .collect()
        } else {
            vec![
                (code, InitialSplitting::QuarkToQuark, GLUON),
                (GLUON, InitialSplitting::GluonToQuark, -code),
            ]
        };
        for (beam, kind, radiated) in feeds {
            let mut beams = incoming.to_vec();
            beams[leg] = beam;
            let legs = Legs::new(&beams, &[outgoing, &[radiated]].concat());
            match terms.iter_mut().find(|t| t.legs == legs) {
                Some(term) => term.splittings.push((leg, kind)),
                None => terms.push(CollinearTerm {
                    legs,
                    splittings: vec![(leg, kind)],
                    average: average / color_average_ratio(kind),
                }),
            }
        }
    }
    Ok(terms)
}

fn average(evaluator: &AmplitudeEvaluator, evaluated: &EvaluatedModel) -> f64 {
    initial_spin_color_average(evaluator, evaluated.model(), evaluated)
        * outgoing_symmetry_factor(evaluator)
}

/// A Born subprocess with everything its Born-kinematics terms need.
#[derive(Debug)]
pub struct BornSubprocess {
    legs: Legs,
    born: Arc<CorrelatedBorn>,
    one_loop: Box<dyn VirtualAmplitude>,
    outgoing: OutgoingLegs,
    average: f64,
    mirrored: bool,
    collinear: Vec<CollinearTerm>,
}

impl BornSubprocess {
    pub fn legs(&self) -> &Legs {
        &self.legs
    }

    pub fn correlated(&self) -> &CorrelatedBorn {
        &self.born
    }

    /// The factor every value of the subprocess takes, see the [module](self).
    pub fn average(&self) -> f64 {
        self.average
    }

    /// Whether the subprocess stands for both assignments of its incoming legs to
    /// the two beams ([`DiagramSet::mirrored`]).
    pub fn mirrored(&self) -> bool {
        self.mirrored
    }

    /// What factorising the initial-state singularities leaves at Born kinematics.
    pub(crate) fn collinear(&self) -> &[CollinearTerm] {
        &self.collinear
    }
}

/// A real-emission subprocess with its dipoles.
#[derive(Debug)]
pub struct RealTerm {
    real: Arc<RealSubprocess>,
    /// The outgoing legs of the real subprocess and of every dipole's Born.
    outgoing: OutgoingLegs,
    born_outgoing: Vec<OutgoingLegs>,
    coloured: Vec<usize>,
    average: f64,
    mirrored: bool,
}

impl RealTerm {
    pub fn legs(&self) -> &Legs {
        self.real.legs()
    }

    pub(crate) fn subprocess(&self) -> &RealSubprocess {
        &self.real
    }

    /// The factor every value of the subprocess takes, see the [module](self).
    pub fn average(&self) -> f64 {
        self.average
    }

    /// Whether the subprocess stands for both assignments of its incoming legs to
    /// the two beams, as all the Borns of its dipoles then do.
    pub fn mirrored(&self) -> bool {
        self.mirrored
    }
}

/// A process expanded to next-to-leading order in QCD and compiled.
pub struct NloProcess {
    evaluated: EvaluatedModel,
    quarks: Vec<i64>,
    born: Vec<BornSubprocess>,
    real: Vec<RealTerm>,
}

impl NloProcess {
    /// Expand the Born process that `born` enumerates.
    ///
    /// `born` is what the ordinary enumeration returns for the Born process line.
    /// The real subprocesses are the [`real_emissions`] of every Born subprocess at
    /// the massless quark flavours of `evaluated`, each once, at one more power of
    /// `QCD`. The masses of `evaluated` are final; its `αs` is not used.
    ///
    /// # Errors
    ///
    /// A massive coloured leg, whatever `provider` covers; a Born subprocess `provider`
    /// has no one-loop amplitude for; Borns of more than one coupling order; or a line
    /// that selects part of an amplitude (decay chains, excluded particles, polarised
    /// legs, squared orders).
    pub fn new(
        born: &[DiagramSet],
        evaluated: &EvaluatedModel,
        provider: &dyn VirtualProvider,
    ) -> Result<Self, NloError> {
        let model = evaluated.model();
        for set in born {
            refuse_massive_partons(&legs_of(set, model), evaluated)?;
        }
        let orders = born_orders(born, model)?;
        let quarks = massless_quarks(evaluated);
        let mut subprocesses = Subprocesses::new(evaluated, &orders);

        let mut borns: Vec<BornSubprocess> = Vec::new();
        for set in born {
            let restricted = |what| NloError::Restricted {
                subprocess: set.label(),
                what,
            };
            if let Some(what) = restriction(set) {
                return Err(restricted(what));
            }
            let one_loop = provider.amplitude(set, evaluated)?;
            let legs = legs_of(set, model);
            let compiled = subprocesses
                .born(&legs)?
                .filter(|full| full.diagrams().diagrams.len() == set.diagrams.len())
                .ok_or_else(|| restricted("a selection among the diagrams"))?;
            let average = average(compiled.evaluator(), evaluated);
            borns.push(BornSubprocess {
                outgoing: OutgoingLegs::of(&legs, evaluated)?,
                average,
                mirrored: set.mirrored,
                collinear: collinear_terms(&legs, average, &quarks, model)?,
                legs,
                born: compiled,
                one_loop,
            });
        }

        let known: Vec<Legs> = borns.iter().map(|b| unordered(&b.legs)).collect();
        let mut seen: Vec<Legs> = Vec::new();
        let mut reals = Vec::new();
        for born in &borns {
            for legs in real_emissions(&born.legs, &quarks, model)? {
                let key = unordered(&legs);
                if seen.contains(&key) {
                    continue;
                }
                seen.push(key);
                let real = subprocesses.real(&legs)?;
                for dipole in real.dipoles() {
                    let found = known.iter().position(|k| *k == unordered(&dipole.born));
                    let mirrored = found.map(|n| borns[n].mirrored);
                    if mirrored == Some(born.mirrored) {
                        continue;
                    }
                    // Either the Born itself is absent, or its exchanged ordering is
                    // while the real subprocess has one.
                    let missing = match mirrored {
                        None => dipole.born.clone(),
                        Some(_) => exchanged(&dipole.born),
                    };
                    return Err(NloError::MissingBorn {
                        real: legs,
                        born: missing,
                    });
                }
                reals.push(real_term(real, born.mirrored, evaluated)?);
            }
        }
        Ok(Self {
            evaluated: evaluated.clone(),
            quarks,
            born: borns,
            real: reals,
        })
    }

    pub fn evaluated(&self) -> &EvaluatedModel {
        &self.evaluated
    }

    pub fn born(&self) -> &[BornSubprocess] {
        &self.born
    }

    pub fn real(&self) -> &[RealTerm] {
        &self.real
    }

    /// The number of outgoing partons of the Born of `legs`, one of the process's Born
    /// or real subprocesses.
    pub(crate) fn born_partons(&self, legs: &Legs) -> usize {
        let real = self.real.iter().find(|term| term.legs() == legs);
        let born = self.born.iter().find(|born| born.legs == *legs);
        match (real, born) {
            (Some(term), _) => term.outgoing.partons.len() - 1,
            (None, Some(born)) => born.outgoing.partons.len(),
            (None, None) => panic!("'{legs}' is no subprocess of the process"),
        }
    }

    /// The number of massless quark flavours.
    pub fn n_f(&self) -> u32 {
        self.quarks.len() as u32
    }

    /// Fix the couplings: `αs` is moved to `renormalisation`'s before any amplitude is
    /// bound, and its scale is the one `V` and `I` are both evaluated at.
    pub(crate) fn bind(
        &self,
        renormalisation: Renormalisation,
    ) -> Result<BoundProcess<'_>, NloError> {
        let mut evaluated = self.evaluated.clone();
        evaluated
            .set_alpha_s(renormalisation.alpha_s)
            .map_err(|_| SubtractionError::NoStrongCoupling)?;
        Ok(BoundProcess {
            born: self
                .born
                .iter()
                .map(|subprocess| BoundBorn {
                    subprocess,
                    amplitude: BoundAmplitude::bind(subprocess.born.evaluator(), &evaluated),
                    renormalisation,
                    n_f: self.n_f(),
                    dipole_cut: DipoleCut::default(),
                    count: PointCount::default(),
                })
                .collect(),
            real: self
                .real
                .iter()
                .map(|term| {
                    Ok(BoundReal {
                        term,
                        subtraction: term.real.bind(&evaluated)?,
                        technical_cut: TECHNICAL_CUT,
                    })
                })
                .collect::<Result<_, SubtractionError>>()?,
        })
    }
}

fn real_term(
    real: Arc<RealSubprocess>,
    mirrored: bool,
    evaluated: &EvaluatedModel,
) -> Result<RealTerm, NloError> {
    let outgoing = OutgoingLegs::of(real.legs(), evaluated)?;
    let model = evaluated.model();
    Ok(RealTerm {
        born_outgoing: real
            .dipoles()
            .iter()
            .map(|d| OutgoingLegs::of(&d.born, evaluated))
            .collect::<Result<_, _>>()?,
        coloured: (0..real.legs().pdg().len())
            .filter(|&leg| is_coloured(real.legs().pdg()[leg], model).unwrap_or(false))
            .collect(),
        average: average(real.evaluator(), evaluated),
        outgoing,
        mirrored,
        real,
    })
}

/// What `set` leaves out of the full amplitude for its legs, if its own record says.
pub(in crate::nlo) fn restriction(set: &DiagramSet) -> Option<&'static str> {
    if set.polarizations.iter().any(Option::is_some) {
        Some("a polarised leg")
    } else if set.squared_orders.is_some() {
        Some("a squared-order selection")
    } else if set.madgraph_symmetry.is_some()
        || set
            .diagrams
            .iter()
            .any(|d| d.props.iter().any(|p| p.onshell == OnShell::Forced))
    {
        Some("a decay chain")
    } else {
        None
    }
}

pub(in crate::nlo) fn legs_of(set: &DiagramSet, model: &UFOModel) -> Legs {
    let pdg = |names: &[String]| -> Vec<i64> {
        names
            .iter()
            .map(|name| {
                let id = model
                    .particle_id(name)
                    .expect("an enumerated leg is a particle of the model");
                model.particle(id).pdg_code
            })
            .collect()
    };
    Legs::new(&pdg(&set.particles_in), &pdg(&set.particles_out))
}

/// Refuse a coloured leg with a mass: the dipoles and their integrals are those of
/// massless partons.
fn refuse_massive_partons(legs: &Legs, evaluated: &EvaluatedModel) -> Result<(), SubtractionError> {
    for (leg, &pdg) in legs.pdg().iter().enumerate() {
        let (particle, mass) = particle_and_mass(pdg, evaluated)?;
        if particle.color != 1 && mass != 0.0 {
            return Err(SubtractionError::MassiveParton {
                legs: legs.clone(),
                leg,
                pdg,
                mass,
            });
        }
    }
    Ok(())
}

/// The one coupling-order tuple of every Born diagram. Every order of the model is
/// named, at zero where no vertex carries it, so the real emission cannot pick up
/// one the Born does not have.
pub(in crate::nlo) fn born_orders(
    born: &[DiagramSet],
    model: &UFOModel,
) -> Result<BTreeMap<String, u32>, NloError> {
    let mut found: Option<BTreeMap<String, u32>> = None;
    let text = |orders: &BTreeMap<String, u32>| {
        let terms: Vec<String> = orders
            .iter()
            .filter(|&(_, &n)| n > 0)
            .map(|(name, n)| format!("{name}={n}"))
            .collect();
        terms.join(" ")
    };
    for set in born {
        for diagram in &set.diagrams {
            let mut orders: BTreeMap<String, u32> = model
                .order_hierarchy
                .keys()
                .map(|name| (name.clone(), 0))
                .collect();
            for (name, n) in diagram.coupling_orders(model) {
                let n = u32::try_from(n).map_err(|_| NloError::Restricted {
                    subprocess: set.label(),
                    what: "a negative coupling order",
                })?;
                orders.insert(name, n);
            }
            match &found {
                None => found = Some(orders),
                Some(first) if *first != orders => {
                    return Err(NloError::SeveralBornOrders {
                        first: text(first),
                        other: text(&orders),
                    })
                }
                Some(_) => {}
            }
        }
    }
    found.ok_or(NloError::NoBorn)
}

/// Every subprocess at fixed couplings.
pub(crate) struct BoundProcess<'a> {
    /// In the order of [`NloProcess::born`].
    pub born: Vec<BoundBorn<'a>>,
    /// In the order of [`NloProcess::real`].
    pub real: Vec<BoundReal<'a>>,
}

impl BoundProcess<'_> {
    /// Restrict the dipoles and, in [`BoundBorn::one_loop`], what is added back for
    /// them. For incoming partons [`BoundBorn::collinear`] does not change; what is
    /// added back there is [`BoundBorn::collinear_restriction`].
    pub fn set_dipole_cut(&mut self, cut: DipoleCut) {
        for born in &mut self.born {
            born.dipole_cut = cut;
        }
        for real in &mut self.real {
            real.subtraction.set_cut(cut);
        }
    }

    /// The calls of [`BoundBorn::one_loop`] since the process was bound.
    pub fn virtual_points(&self) -> VirtualPoints {
        self.born.iter().map(|born| born.count.read()).sum()
    }
}

/// Reusable workspace of a point evaluation, one per thread.
#[derive(Debug, Default)]
pub(crate) struct PointScratch {
    born: ScratchSpace<f64>,
    correlated: Vec<f64>,
    real: SubtractionScratch,
    outgoing: FinalStateBuffer,
}

/// How many points the one-loop amplitudes were asked for, and at how many of them the
/// provider had no value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VirtualPoints {
    pub evaluated: u64,
    /// Those among them that the provider gave up, which then contribute nothing.
    pub without_value: u64,
}

impl VirtualPoints {
    /// The points without a value as a fraction of all, zero of none.
    pub fn lost(&self) -> f64 {
        self.without_value as f64 / self.evaluated.max(1) as f64
    }

    /// The points counted after `earlier` was read.
    pub(in crate::nlo) fn since(&self, earlier: VirtualPoints) -> VirtualPoints {
        VirtualPoints {
            evaluated: self.evaluated - earlier.evaluated,
            without_value: self.without_value - earlier.without_value,
        }
    }
}

impl std::iter::Sum for VirtualPoints {
    fn sum<I: Iterator<Item = Self>>(all: I) -> Self {
        all.fold(Self::default(), |sum, n| VirtualPoints {
            evaluated: sum.evaluated + n.evaluated,
            without_value: sum.without_value + n.without_value,
        })
    }
}

/// [`VirtualPoints`] counted from several threads.
#[derive(Debug, Default)]
pub(in crate::nlo) struct PointCount {
    evaluated: AtomicU64,
    without_value: AtomicU64,
}

impl PointCount {
    pub fn read(&self) -> VirtualPoints {
        VirtualPoints {
            evaluated: self.evaluated.load(Ordering::Relaxed),
            without_value: self.without_value.load(Ordering::Relaxed),
        }
    }

    /// [`interference`](VirtualAmplitude::interference) at one more point. `None` where
    /// the provider announces, by an infinite bound, that its `NaN` is no value. Any
    /// other `NaN` is an error of the provider and is returned as it is.
    pub fn interference(
        &self,
        one_loop: &dyn VirtualAmplitude,
        momenta: &[Momentum],
        born: f64,
        mu_r2: f64,
    ) -> Option<LaurentCoefficients> {
        let v = one_loop.interference(momenta, born, mu_r2);
        self.evaluated.fetch_add(1, Ordering::Relaxed);
        if (v.double_pole + v.single_pole + v.finite).is_nan()
            && one_loop.rounding_bound(momenta, born, mu_r2) == f64::INFINITY
        {
            self.without_value.fetch_add(1, Ordering::Relaxed);
            return None;
        }
        Some(v)
    }
}

/// A Born subprocess at fixed couplings and renormalisation scale.
pub(crate) struct BoundBorn<'a> {
    subprocess: &'a BornSubprocess,
    amplitude: BoundAmplitude<'a, f64>,
    renormalisation: Renormalisation,
    n_f: u32,
    dipole_cut: DipoleCut,
    count: PointCount,
}

impl<'a> BoundBorn<'a> {
    pub fn subprocess(&self) -> &'a BornSubprocess {
        self.subprocess
    }

    /// Whether the observable accepts the point.
    pub fn accepts(
        &self,
        momenta: &[Momentum],
        observable: &dyn Observable,
        scratch: &mut PointScratch,
    ) -> bool {
        observable.accepts(&self.final_state(momenta, scratch))
    }

    /// The outgoing momenta among `momenta`: what an observable is given.
    pub fn final_state<'s>(
        &self,
        momenta: &[Momentum],
        scratch: &'s mut PointScratch,
    ) -> FinalState<'s> {
        scratch.outgoing.select(&self.subprocess.outgoing, momenta)
    }

    /// `B` and its colour correlations at `momenta` (incoming first, any frame): the
    /// input of the insertion operators.
    pub fn point<'s>(
        &'s self,
        momenta: &'s [Momentum],
        scratch: &'s mut PointScratch,
    ) -> BornPoint<'s> {
        let correlations = self.subprocess.born.correlations();
        let pairs = correlations.pairs();
        scratch.correlated.resize(pairs.len(), 0.0);
        let born = self.amplitude.eval_color_correlated_m2(
            correlations,
            momenta,
            &mut scratch.born,
            &mut scratch.correlated,
        );
        BornPoint {
            pairs,
            momenta,
            born,
            correlated: &scratch.correlated,
        }
    }

    /// The finite `V + ⟨B|I|B⟩`, `αs/2π` included (equations `finpp`, `meefin`).
    ///
    /// The provider and the operator are given one Born value and one scale. Their
    /// poles are asserted to cancel in debug builds, to the accuracy the provider states
    /// ([`rounding_bound`](VirtualAmplitude::rounding_bound)).
    ///
    /// `None` where the provider [has no value](PointCount::interference). Every call is
    /// counted ([`BoundProcess::virtual_points`]).
    pub fn one_loop(&self, point: &BornPoint) -> Option<f64> {
        let mu_r2 = self.renormalisation.mu_r.powi(2);
        let one_loop = self.subprocess.one_loop.as_ref();
        let v = (self.count).interference(one_loop, point.momenta, point.born, mu_r2)?;
        let i = point.i_operator(mu_r2, self.n_f);
        debug_assert!(
            self.poles_cancel(point, &v, &i),
            "the poles of {:?} and {i:?} do not cancel for '{}'",
            v,
            self.subprocess.legs
        );
        let restriction = point.i_restriction(&self.dipole_cut, self.n_f);
        Some(self.renormalisation.alpha_s / (2.0 * PI) * (v.finite + i.finite + restriction))
    }

    /// Whether the poles of `v` and `i` add up to zero within the rounding of either.
    fn poles_cancel(
        &self,
        point: &BornPoint,
        v: &LaurentCoefficients,
        i: &LaurentCoefficients,
    ) -> bool {
        // A closed form is at 1e-15 of the double pole; each logarithm adds its own size.
        let within = |bound: f64| {
            let double = 1e-10 * i.double_pole.abs();
            let single = 1e-10 * (i.double_pole.abs() + i.single_pole.abs());
            (v.double_pole + i.double_pole).abs() <= double + bound
                && (v.single_pole + i.single_pole).abs() <= single + bound
        };
        // The bound is asked for only where it matters, because it can cost a second virtual.
        within(0.0) || {
            let mu_r2 = self.renormalisation.mu_r.powi(2);
            let one_loop = &self.subprocess.one_loop;
            let bound = one_loop.rounding_bound(point.momenta, point.born, mu_r2);
            // No comparison holds for a `NaN`.
            within(bound)
        }
    }

    /// `⟨B| K + P |B⟩` of the incoming leg `leg` at factorisation scale `mu_f`,
    /// `αs/2π` included (equations `kdefhad`, `pdefpp`).
    pub fn collinear(
        &self,
        point: &BornPoint,
        leg: usize,
        splitting: InitialSplitting,
        mu_f: f64,
    ) -> PlusDistribution {
        let k = point.k_operator(leg, splitting, self.n_f);
        let p = point.p_operator(leg, splitting, mu_f * mu_f, self.n_f);
        (k + p) * (self.renormalisation.alpha_s / (2.0 * PI))
    }

    /// What the restriction of the dipoles adds to [`collinear`](Self::collinear) at
    /// `x < 1`, `αs/2π` included; zero without a restriction.
    pub fn collinear_restriction(
        &self,
        point: &BornPoint,
        leg: usize,
        splitting: InitialSplitting,
    ) -> KRestriction {
        point.k_restriction(leg, splitting, &self.dipole_cut, self.n_f)
            * (self.renormalisation.alpha_s / (2.0 * PI))
    }
}

/// A real-emission subprocess at fixed couplings.
pub(crate) struct BoundReal<'a> {
    term: &'a RealTerm,
    subtraction: BoundSubtraction<'a>,
    technical_cut: f64,
}

impl<'a> BoundReal<'a> {
    pub fn term(&self) -> &'a RealTerm {
        self.term
    }

    /// Replace [`TECHNICAL_CUT`], to show a result does not depend on it.
    pub fn set_technical_cut(&mut self, fraction: f64) {
        self.technical_cut = fraction;
    }

    /// Whether the point is outside the [`TECHNICAL_CUT`].
    pub fn resolved(&self, momenta: &[Momentum]) -> bool {
        let threshold = self.technical_cut * (momenta[0] + momenta[1]).m2();
        let coloured = &self.term.coloured;
        coloured.iter().enumerate().all(|(n, &i)| {
            coloured[n + 1..]
                .iter()
                .all(|&k| 2.0 * massless_dot(&momenta[i], &momenta[k]) > threshold)
        })
    }

    /// `R·J(real) − Σ_d D_d·J(mapped_d)` at `momenta` (incoming first, in the frame
    /// `observable` reads); zero inside the technical cut.
    pub fn eval(
        &self,
        momenta: &[Momentum],
        observable: &dyn Observable,
        scratch: &mut PointScratch,
    ) -> f64 {
        let measure = |p: &FinalState| f64::from(u8::from(observable.accepts(p)));
        self.eval_weighted(momenta, &measure, scratch)
    }

    /// [`eval`](Self::eval) with any weight in the place of `J`: a function of the
    /// outgoing momenta, called once on the real ones and once on each dipole's.
    pub fn eval_weighted(
        &self,
        momenta: &[Momentum],
        weight: &dyn Fn(&FinalState) -> f64,
        scratch: &mut PointScratch,
    ) -> f64 {
        if !self.resolved(momenta) {
            return 0.0;
        }
        let mut value = 0.0;
        let w = weight(&scratch.outgoing.select(&self.term.outgoing, momenta));
        if w != 0.0 {
            value += w * self.subtraction.eval_real(momenta, &mut scratch.real);
        }
        let dipoles = self.subtraction.eval_dipoles(momenta, &mut scratch.real);
        for (dipole, legs) in dipoles.iter().zip(&self.term.born_outgoing) {
            let point = scratch.outgoing.select(legs, &dipole.momenta);
            value -= weight(&point) * dipole.value;
        }
        value
    }
}
