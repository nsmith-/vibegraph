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

/// Why a run card's cuts cannot define an NLO cross section.
#[derive(Debug, Error)]
pub enum ObservableError {
    /// The fields are listed with their values, every one that has to change.
    #[error(
        "the run card cuts on partons ({}), which is not infrared safe at next-to-leading order \
         without a jet algorithm; switch these cuts off",
        .0.iter().map(|(name, value)| format!("{name} = {value}")).collect::<Vec<_>>().join(", ")
    )]
    PartonCuts(Vec<(&'static str, f64)>),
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
fn parton_cuts(rc: &RunCard) -> Vec<(&'static str, f64)> {
    let active = |names: &'static [&'static str], on: fn(f64) -> bool| {
        names
            .iter()
            .map(|&name| (name, rc.float(name)))
            .filter(move |&(_, value)| on(value))
    };
    active(PARTON_MINIMA, |v| v > 0.0)
        .chain(active(PARTON_MAXIMA, |v| v >= 0.0))
        .collect()
}

/// A run card's cuts, compiled over the outgoing colour singlets of a subprocess.
#[derive(Debug)]
pub struct ColourlessCuts(Cuts);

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
        Ok(Self(Cuts::compile(rc, &colourless)?))
    }
}

impl Observable for ColourlessCuts {
    fn accepts(&self, colourless: &[Momentum]) -> bool {
        self.0.pass(colourless)
    }
}
