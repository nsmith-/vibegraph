//! What a point is counted by: a function of its colourless final-state momenta.
//!
//! The subtraction is finite only for an infrared-safe observable: one whose value
//! on a real point tends to its value on the Born point as a parton goes soft or
//! collinear. There is no jet algorithm here, so partons are not offered to an
//! observable at all. The colourless legs are the same, in the same order, in a real
//! subprocess and in each of its reduced Borns, and their mapped momenta tend to the
//! real ones in every limit, so any function of them qualifies.

use thiserror::Error;

use super::super::subtraction::{Legs, SubtractionError};
use crate::cuts::{CutError, Cuts, ExternalLeg};
use crate::diagrams::resolve::particle_by_pdg;
use crate::helas::repr::lorentz::LorentzVector;
use crate::runcard::RunCard;
use crate::ufo::EvaluatedModel;

type Momentum = LorentzVector<f64>;

/// Whether a point counts.
///
/// `colourless` are the outgoing colour-singlet momenta in the laboratory frame, in
/// leg order: the real ones for the real matrix element, and for each dipole those
/// of the Born point it is mapped to.
pub trait Observable: Send + Sync {
    fn accepts(&self, colourless: &[Momentum]) -> bool;

    /// Bounds on the invariant mass of the whole colourless final state (GeV): no
    /// point outside them is accepted. They may be wider than the accepted region;
    /// they are the range the partonic energy is sampled in at hadron beams.
    fn mass_range(&self) -> [f64; 2] {
        [0.0, f64::INFINITY]
    }
}

impl<F: Fn(&[Momentum]) -> bool + Send + Sync> Observable for F {
    fn accepts(&self, colourless: &[Momentum]) -> bool {
        self(colourless)
    }
}

/// Positions of the outgoing colour singlets among `legs`.
pub(super) fn colourless_legs(
    legs: &Legs,
    evaluated: &EvaluatedModel,
) -> Result<Vec<usize>, SubtractionError> {
    let mut found = Vec::new();
    for (leg, &pdg) in legs.pdg().iter().enumerate().skip(legs.n_in()) {
        let particle = particle_by_pdg(evaluated.model(), pdg)
            .ok_or(SubtractionError::UnknownParticle(pdg))?;
        if particle.color == 1 {
            found.push(leg);
        }
    }
    Ok(found)
}

/// An active run-card cut on a parton.
#[derive(Clone, Copy, Debug, PartialEq, Error)]
#[error("{field} = {value} (set {off})")]
pub struct PartonCut {
    pub field: &'static str,
    pub value: f64,
    /// The value that switches the cut off.
    pub off: i32,
}

/// Why a run card's cuts cannot define an NLO cross section.
#[derive(Debug, Error)]
pub enum ObservableError {
    /// Every field that has to change.
    #[error(
        "the run card cuts on partons, which is not infrared safe at next-to-leading order \
         without a jet algorithm: {}",
        .0.iter().map(PartonCut::to_string).collect::<Vec<_>>().join(", ")
    )]
    PartonCuts(Vec<PartonCut>),
    #[error(transparent)]
    Cuts(#[from] CutError),
    #[error(transparent)]
    Legs(#[from] SubtractionError),
}

/// Lower bounds that act on a parton, off at zero and below. `dsqrt_shat` is among
/// them because the partonic invariant mass includes the collinear radiation of an
/// incoming parton.
const PARTON_MINIMA: &[&str] = &[
    "ptj",
    "ptb",
    "ej",
    "eb",
    "etajmin",
    "etabmin",
    "drjj",
    "drbb",
    "drbj",
    "draj",
    "drjl",
    "drab",
    "drbl",
    "mmjj",
    "mmbb",
    "xptj",
    "xptb",
    "ptj1min",
    "ptj2min",
    "ptj3min",
    "ptj4min",
    "htjmin",
    "ihtmin",
    "ht2min",
    "ht3min",
    "ht4min",
    "deltaeta",
    "ktdurham",
    "ptlund",
    "xqcut",
    "dsqrt_shat",
];

/// Upper bounds that act on a parton, off at any negative value.
const PARTON_MAXIMA: &[&str] = &[
    "etaj",
    "etab",
    "ptjmax",
    "ptbmax",
    "ejmax",
    "ebmax",
    "drjjmax",
    "drbbmax",
    "drbjmax",
    "drajmax",
    "drjlmax",
    "drabmax",
    "drblmax",
    "mmjjmax",
    "mmbbmax",
    "ptj1max",
    "ptj2max",
    "ptj3max",
    "ptj4max",
    "htjmax",
    "ihtmax",
    "ht2max",
    "ht3max",
    "ht4max",
    "dsqrt_shatmax",
];

/// Every active cut of `rc` that acts on a parton.
///
/// A field counts whether or not the process has a leg of its class: the card is
/// refused as written.
pub fn parton_cuts(rc: &RunCard) -> Vec<PartonCut> {
    let active = |fields: &'static [&'static str], off: i32, on: fn(f64) -> bool| {
        fields
            .iter()
            .map(move |&field| PartonCut {
                field,
                value: rc.float(field),
                off,
            })
            .filter(move |cut| on(cut.value))
    };
    active(PARTON_MINIMA, 0, |v| v > 0.0)
        .chain(active(PARTON_MAXIMA, -1, |v| v >= 0.0))
        .collect()
}

/// A run card's cuts, compiled over the outgoing colour singlets of a subprocess.
#[derive(Debug)]
pub struct ColourlessCuts {
    cuts: Cuts,
    mass_range: [f64; 2],
}

/// What the invariant-mass cuts of `rc` and the masses of the `colourless` legs, all of
/// the colourless final state, say about its total invariant mass.
///
/// [`Cuts::shat_min`] is no substitute: it also reads transverse-momentum cuts, as
/// bounds on energies in the rest frame of the legs it was compiled for. A pair that
/// recoils against a radiated parton is not at rest, and passes a transverse cut at any
/// mass.
fn mass_range(rc: &RunCard, colourless: &[ExternalLeg]) -> [f64; 2] {
    let charged = |l: &ExternalLeg| matches!(l.pdg.abs(), 11 | 13 | 15);
    let neutrino = |l: &ExternalLeg| matches!(l.pdg.abs(), 12 | 14 | 16);
    let mut floor: f64 = colourless.iter().map(|l| l.mass).sum();
    let mut ceiling = f64::INFINITY;
    // Each window acts on part of the final state, which bounds the whole from below;
    // from above only where the part is the whole.
    let mut window = |low: f64, high: f64, all: bool| {
        floor = floor.max(low);
        if all && high >= 0.0 {
            ceiling = ceiling.min(high);
        }
    };
    let opposite = |a: &ExternalLeg, b: &ExternalLeg| charged(a) && a.pdg == -b.pdg;
    if (colourless.iter().enumerate())
        .any(|(n, a)| colourless[n + 1..].iter().any(|b| opposite(a, b)))
    {
        let all = colourless.len() == 2;
        window(rc.float("mmll"), rc.float("mmllmax"), all);
    }
    if colourless.iter().any(|l| charged(l) || neutrino(l)) {
        let all = colourless.iter().all(|l| charged(l) || neutrino(l));
        window(rc.float("mmnl"), rc.float("mmnlmax"), all);
    }
    [floor, ceiling]
}

impl ColourlessCuts {
    /// # Errors
    ///
    /// An active cut on a parton, or anything [`Cuts::compile`] refuses.
    pub fn compile(
        rc: &RunCard,
        legs: &Legs,
        evaluated: &EvaluatedModel,
    ) -> Result<Self, ObservableError> {
        let on_partons = parton_cuts(rc);
        if !on_partons.is_empty() {
            return Err(ObservableError::PartonCuts(on_partons));
        }
        let model = evaluated.model();
        let colourless: Vec<ExternalLeg> = colourless_legs(legs, evaluated)?
            .into_iter()
            .map(|leg| {
                let pdg = legs.pdg()[leg];
                let mass = particle_by_pdg(model, pdg)
                    .and_then(|p| model.particle_id(&p.name))
                    .map_or(0.0, |id| evaluated.mass(id));
                ExternalLeg::outgoing(pdg as i32, mass)
            })
            .collect();
        Ok(Self {
            cuts: Cuts::compile(rc, &colourless)?,
            mass_range: mass_range(rc, &colourless),
        })
    }
}

impl Observable for ColourlessCuts {
    fn accepts(&self, colourless: &[Momentum]) -> bool {
        self.cuts.pass(colourless)
    }

    fn mass_range(&self) -> [f64; 2] {
        self.mass_range
    }
}
