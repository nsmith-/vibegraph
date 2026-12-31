//! What a point is counted by: a function of its outgoing momenta.
//!
//! The subtraction is finite only for an infrared-safe observable: one whose value
//! on a real point tends to its value on the Born point as a parton goes soft or
//! collinear. The colourless legs are the same, in the same order, in a real
//! subprocess and in each of its reduced Borns, and their mapped momenta tend to the
//! real ones in every limit, so any function of them qualifies. The partons differ in
//! number, and only a function of the hard [jets](crate::jets) they form does.
//!
//! [`RunCardCuts`] is the observable of a run card: its cuts on colour singlets, and
//! `ptj` and `etaj` as cuts on jets. Every other cut on a parton is refused.

use thiserror::Error;

use super::super::subtraction::{is_coloured, particle_and_mass, Legs, SubtractionError, GLUON};
use crate::cuts::{CutError, Cuts, ExternalLeg};
use crate::helas::repr::lorentz::LorentzVector;
use crate::jets::{pseudorapidity, transverse_momentum, Algorithm, BadRadius, JetDefinition};
use crate::runcard::RunCard;
use crate::ufo::EvaluatedModel;

type Momentum = LorentzVector<f64>;

/// The outgoing momenta of a point in the laboratory frame: the real ones for the real
/// matrix element, and for each dipole those of the Born point it is mapped to.
#[derive(Clone, Copy, Debug)]
pub struct FinalState<'a> {
    /// The colour singlets, in leg order.
    pub colourless: &'a [Momentum],
    /// The partons, in leg order: one more on a real point than on a Born one. Their
    /// order and number say nothing infrared safe.
    pub partons: &'a [Momentum],
}

/// Whether a point counts. A function of the colourless momenta alone is one, given as a
/// closure.
///
/// An implementation that reads the partons has to be infrared safe in them.
pub trait Observable: Send + Sync {
    fn accepts(&self, point: &FinalState) -> bool;

    /// Bounds on the invariant mass of the whole colourless final state (GeV): no
    /// point outside them is accepted. They may be wider than the accepted region;
    /// they are the range the partonic energy is sampled in at hadron beams.
    fn mass_range(&self) -> [f64; 2] {
        [0.0, f64::INFINITY]
    }
}

impl<F: Fn(&[Momentum]) -> bool + Send + Sync> Observable for F {
    fn accepts(&self, point: &FinalState) -> bool {
        self(point.colourless)
    }
}

/// Positions of the outgoing legs of a subprocess, by colour.
#[derive(Clone, Debug, Default)]
pub(in crate::nlo) struct OutgoingLegs {
    pub colourless: Vec<usize>,
    pub partons: Vec<usize>,
}

impl OutgoingLegs {
    pub fn of(legs: &Legs, evaluated: &EvaluatedModel) -> Result<Self, SubtractionError> {
        let mut found = Self::default();
        for (leg, &pdg) in legs.pdg().iter().enumerate().skip(legs.n_in()) {
            if is_coloured(pdg, evaluated.model())? {
                found.partons.push(leg);
            } else {
                found.colourless.push(leg);
            }
        }
        Ok(found)
    }
}

/// Reusable storage of a [`FinalState`].
#[derive(Debug, Default)]
pub(in crate::nlo) struct FinalStateBuffer {
    colourless: Vec<Momentum>,
    partons: Vec<Momentum>,
}

impl FinalStateBuffer {
    /// The outgoing legs `legs` of `momenta`.
    pub fn select(&mut self, legs: &OutgoingLegs, momenta: &[Momentum]) -> FinalState<'_> {
        let pick = |out: &mut Vec<Momentum>, legs: &[usize]| {
            out.clear();
            out.extend(legs.iter().map(|&leg| momenta[leg]));
        };
        pick(&mut self.colourless, &legs.colourless);
        pick(&mut self.partons, &legs.partons);
        FinalState {
            colourless: &self.colourless,
            partons: &self.partons,
        }
    }
}

/// An active run-card cut on a parton that has no counterpart on jets here.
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
        "the run card cuts on partons, which is not infrared safe at next-to-leading order; \
         only ptj and etaj act on jets: {}",
        .0.iter().map(PartonCut::to_string).collect::<Vec<_>>().join(", ")
    )]
    PartonCuts(Vec<PartonCut>),
    #[error(transparent)]
    Jets(#[from] JetCardError),
    #[error(transparent)]
    Cuts(#[from] CutError),
    #[error(transparent)]
    Legs(#[from] SubtractionError),
}

/// Why a run card's `ptj`, `etaj`, `jetalgo` and `jetradius` define no jets.
#[derive(Clone, Copy, Debug, PartialEq, Error)]
pub enum JetCardError {
    #[error("jetalgo = {0} is no jet algorithm; set 1 (kT), 0 (Cambridge/Aachen) or -1 (anti-kT)")]
    Algorithm(f64),
    #[error("jetradius: {0}")]
    Radius(#[from] BadRadius),
    /// A soft parton can be one of the jets counted.
    #[error(
        "etaj = {0} acts on jets, and without a minimum ptj a jet can be arbitrarily soft, which \
         is not infrared safe; set ptj to a positive value or etaj = -1"
    )]
    RapidityAlone(f64),
    /// `ptj` would act on some of the massless partons only, and a jet algorithm that
    /// leaves one of them out is not infrared safe.
    #[error(
        "the process radiates or contains a massless quark (PDG code {pdg}) that maxjetflavor = \
         {maxjetflavor} keeps out of the jets; set maxjetflavor = {}", .pdg.abs()
    )]
    MasslessQuarkOutsideJets { pdg: i64, maxjetflavor: i64 },
}

/// Lower bounds that act on a parton, off at zero and below. `dsqrt_shat` is among
/// them because the partonic invariant mass includes the collinear radiation of an
/// incoming parton.
const PARTON_MINIMA: &[&str] = &[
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

/// Every active cut of `rc` that acts on a parton and not on [jets](JetCuts).
///
/// A field counts whether or not the process has a leg of its class: the card is
/// refused as written.
pub(crate) fn parton_cuts(rc: &RunCard) -> Vec<PartonCut> {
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
        let colourless: Vec<ExternalLeg> = OutgoingLegs::of(legs, evaluated)?
            .colourless
            .into_iter()
            .map(|leg| {
                let pdg = legs.pdg()[leg];
                let (_, mass) = particle_and_mass(pdg, evaluated)?;
                Ok(ExternalLeg::outgoing(pdg as i32, mass))
            })
            .collect::<Result<_, SubtractionError>>()?;
        Ok(Self {
            cuts: Cuts::compile(rc, &colourless)?,
            mass_range: mass_range(rc, &colourless),
        })
    }
}

impl Observable for ColourlessCuts {
    fn accepts(&self, point: &FinalState) -> bool {
        self.cuts.pass(point.colourless)
    }

    fn mass_range(&self) -> [f64; 2] {
        self.mass_range
    }
}

/// The jets a run card counts: those of its algorithm and radius with at least `ptj` of
/// transverse momentum and, where `etaj` is not negative, at most `etaj` of absolute
/// pseudorapidity.
///
/// The fields are read as aMC@NLO's `cuts.f` reads them (`passcuts_jets`, and
/// `fastjetfortran_madfks_core.cc` for the pseudorapidity). At leading order `etaj` acts
/// on rapidity, which is the same for a massless parton but not for a jet of two.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JetCuts {
    definition: JetDefinition,
    pt_min: f64,
    eta_max: Option<f64>,
}

impl JetCuts {
    /// `None` for a card that cuts on no jet: `ptj` at zero or below, `etaj` negative. Its
    /// `jetalgo` and `jetradius` are not read then. `None` too for a card that merges
    /// multiplicities, whose `ptj` is the cut of the
    /// [merging](crate::nlo::fxfx::cut::MergingCut).
    pub fn from_card(rc: &RunCard) -> Result<Option<Self>, JetCardError> {
        if rc.merges_next_to_leading() {
            return Ok(None);
        }
        let (pt_min, eta) = (rc.float("ptj"), rc.float("etaj"));
        let eta_max = (eta >= 0.0).then_some(eta);
        if !(pt_min > 0.0) {
            return match eta_max {
                Some(eta) => Err(JetCardError::RapidityAlone(eta)),
                None => Ok(None),
            };
        }
        let algorithm = match rc.float("jetalgo") {
            1.0 => Algorithm::Kt,
            0.0 => Algorithm::CambridgeAachen,
            -1.0 => Algorithm::AntiKt,
            other => return Err(JetCardError::Algorithm(other)),
        };
        Ok(Some(Self {
            definition: JetDefinition::new(algorithm, rc.float("jetradius"))?,
            pt_min,
            eta_max,
        }))
    }

    pub fn definition(&self) -> JetDefinition {
        self.definition
    }

    /// The number of jets of `partons` that pass.
    pub fn count(&self, partons: &[Momentum]) -> usize {
        self.definition
            .cluster(partons)
            .jet_momenta()
            .filter(|jet| {
                transverse_momentum(jet) >= self.pt_min
                    && self
                        .eta_max
                        .is_none_or(|max| pseudorapidity(jet).abs() <= max)
            })
            .count()
    }
}

/// A run card's cuts on a subprocess: [`ColourlessCuts`], and at least as many jets that
/// pass its [`JetCuts`] as the Born process has partons.
///
/// The jets are those of the momenta a point is evaluated at, all outgoing partons
/// clustered together. Requiring the Born's number keeps every Born parton resolved, on
/// a dipole's mapped momenta too, which is what the subtraction needs of an observable.
#[derive(Debug)]
pub struct RunCardCuts {
    colourless: ColourlessCuts,
    jets: Option<(JetCuts, usize)>,
}

impl RunCardCuts {
    /// For the subprocess `legs`, a Born or a real one, of a process whose Born has
    /// `born_partons` outgoing partons.
    ///
    /// # Errors
    ///
    /// What [`ColourlessCuts::compile`] and [`JetCuts::from_card`] refuse, and a massless
    /// quark that the card's `maxjetflavor` does not count as a jet's.
    pub fn compile(
        rc: &RunCard,
        legs: &Legs,
        born_partons: usize,
        evaluated: &EvaluatedModel,
    ) -> Result<Self, ObservableError> {
        let colourless = ColourlessCuts::compile(rc, legs, evaluated)?;
        let jets = JetCuts::from_card(rc)?.filter(|_| born_partons > 0);
        if jets.is_some() {
            for leg in OutgoingLegs::of(legs, evaluated)?.partons {
                let pdg = legs.pdg()[leg];
                if pdg != GLUON && pdg.abs() > rc.maxjetflavor {
                    return Err(JetCardError::MasslessQuarkOutsideJets {
                        pdg,
                        maxjetflavor: rc.maxjetflavor,
                    }
                    .into());
                }
            }
        }
        Ok(Self {
            colourless,
            jets: jets.map(|cuts| (cuts, born_partons)),
        })
    }
}

impl Observable for RunCardCuts {
    fn accepts(&self, point: &FinalState) -> bool {
        self.colourless.accepts(point)
            && (self.jets.as_ref())
                .is_none_or(|(cuts, at_least)| cuts.count(point.partons) >= *at_least)
    }

    fn mass_range(&self) -> [f64; 2] {
        self.colourless.mass_range()
    }
}
