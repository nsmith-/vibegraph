//! One point of an FKS cross section, as a list of labelled contributions.
//!
//! [`FksProcess`] holds a process's Borns with their [sectors](super::sectors) and
//! compiled amplitudes; bound to its couplings ([`BoundFks`]) it turns a Born
//! configuration, a sector and the three uniforms of the radiation variables into
//! [`Contribution`]s. Nothing is summed, and no cut, scale or parton density is read: a
//! contribution names the configuration it lives on, the incoming partons and momentum
//! fractions its densities take, and its [coefficients](ScaleCoefficients) of 1,
//! `ln μR²/Q²` and `ln μF²/Q²`, with `Q` the Ellis–Sexton scale.
//!
//! # The weight
//!
//! A cross section is the average over the uniforms of
//!
//! ```text
//! Σ_contributions Θ(cuts) · c(μR, μF) · g_s(μR)^power · f_a(x₁, μF) f_b(x₂, μF)
//! ```
//!
//! in GeV⁻². The coefficients contain the measure of the Born, the emission's, the flux
//! `1/2ŝ`, spin and colour averages, symmetry factors and signs. The part on the Born's
//! kinematics is on every point; a sector's part is divided by the probability the
//! sector was picked with.
//!
//! # Normalisation
//!
//! Matrix elements are bound at `g_s = 1` and summed over spins and colours. The Born's
//! terms take the average over its own incoming partons and the identical-particle
//! factor of its own final state. The counter-events and the remnants take the same
//! average and the **real** final state's factor, the event the real process's average
//! and factor; all three take the number `ς` of sectors the one at hand stands for.

use std::collections::{BTreeMap, HashMap};
use std::f64::consts::PI;
use std::sync::Arc;

use thiserror::Error;

use super::copies::{copies, FlavourMap};
use super::limits::{
    self, partons, LinkedBorn, Measure, PointMeasures, Prefactors, Splitting, Subtraction,
};
use super::map::{Born, Emission, Kinematics, PointKinematics, RadiationMap};
use super::nbody::{self, ScaleCoefficients};
use super::remnant;
use super::sectors::{sectors, Sector, SectorError};
use super::sfunction::SectorFunction;
use crate::diagrams::DiagramSet;
use crate::hadronic::{initial_spin_color_average, outgoing_symmetry_factor};
use crate::helas::eval::{BoundAmplitude, ScratchSpace, SpinCorrelatedLeg, SpinCorrelationError};
use crate::helas::repr::lorentz::LorentzVector;
use crate::nlo::dipole::kernels::{FinalSplitting, InitialSplitting};
use crate::nlo::insertion::kernels::Parton;
use crate::nlo::insertion::BornPoint;
use crate::nlo::integrand::process::{
    born_orders, exchanged, legs_of, massless_quarks, restriction, NloError, PointCount,
    VirtualPoints,
};
use crate::nlo::subtraction::{
    CorrelatedBorn, Legs, RealSubprocess, Subprocesses, SubtractionError, GLUON,
};
use crate::nlo::virtuals::{VirtualAmplitude, VirtualProvider};
use crate::ufo::{EvaluatedModel, UFOModel};

type Momentum = LorentzVector<f64>;

/// The coupling order whose powers are divided out.
const QCD: &str = "QCD";

/// Why a process has no FKS cross section here.
#[derive(Debug, Error)]
pub enum FksError {
    #[error(transparent)]
    Process(#[from] NloError),
    #[error(transparent)]
    Sectors(#[from] SectorError),
    #[error(transparent)]
    Spin(#[from] SpinCorrelationError),
    #[error("the Born '{0}' has no diagram at its coupling orders")]
    NoBornDiagram(Legs),
}

impl From<SubtractionError> for FksError {
    fn from(error: SubtractionError) -> Self {
        Self::Process(error.into())
    }
}

fn restricted(set: &DiagramSet, what: &'static str) -> NloError {
    NloError::Restricted {
        subprocess: set.label(),
        what,
    }
}

/// Refuse a process line that takes some of the diagrams of `full`.
fn refuse_selection(set: &DiagramSet, full: &CorrelatedBorn) -> Result<(), NloError> {
    if full.diagrams().diagrams.len() == set.diagrams.len() {
        Ok(())
    } else {
        Err(restricted(set, "a selection among the diagrams"))
    }
}

/// `evaluated` at `g_s = 1`.
fn without_coupling(evaluated: &EvaluatedModel) -> Result<EvaluatedModel, SubtractionError> {
    let mut evaluated = evaluated.clone();
    evaluated
        .set_alpha_s(1.0 / (4.0 * PI))
        .map_err(|_| SubtractionError::NoStrongCoupling)?;
    Ok(evaluated)
}

/// What a sector's pair comes from.
fn splitting(sector: &Sector) -> Splitting {
    let (i, j) = (sector.i_pdg() == GLUON, sector.j_pdg() == GLUON);
    match (sector.is_initial(), i, j) {
        (true, true, false) => Splitting::Initial(InitialSplitting::QuarkToQuark),
        (true, true, true) => Splitting::Initial(InitialSplitting::GluonToGluon),
        (true, false, true) => Splitting::Initial(InitialSplitting::GluonToQuark),
        (true, false, false) => Splitting::Initial(InitialSplitting::QuarkToGluon),
        (false, true, false) => Splitting::Final(FinalSplitting::QuarkGluon),
        (false, true, true) => Splitting::Final(FinalSplitting::GluonGluon),
        (false, false, _) => Splitting::Final(FinalSplitting::QuarkAntiquark),
    }
}

/// A sector with what its terms need.
#[derive(Debug)]
pub struct SectorTerm {
    sector: Sector,
    splitting: Splitting,
    function: SectorFunction,
    /// Index into [`FksProcess::reals`].
    real: usize,
    /// The mother, if she is a gluon.
    gluon: Option<SpinCorrelatedLeg>,
    /// What the event's summed `|M|²` takes: `ς` times the real process's average.
    event_factor: f64,
    /// What the summed Born takes in the counter-events and remnants.
    counter_factor: f64,
}

impl SectorTerm {
    pub fn sector(&self) -> &Sector {
        &self.sector
    }

    pub fn splitting(&self) -> Splitting {
        self.splitting
    }

    /// Index into [`FksProcess::reals`]; sectors of one real process share it.
    pub(in crate::nlo) fn real(&self) -> usize {
        self.real
    }

    pub fn function(&self) -> &SectorFunction {
        &self.function
    }

    /// What the summed Born takes in the counter-events, the remnants and a shower's
    /// counterterm: the average over its incoming partons, the identical-particle factor
    /// of the real process and `ς`.
    pub fn counter_factor(&self) -> f64 {
        self.counter_factor
    }
}

/// A Born subprocess, for one assignment of its incoming partons to the beams.
#[derive(Debug)]
pub struct BornTerm {
    legs: Legs,
    born: Arc<CorrelatedBorn>,
    one_loop: Box<dyn VirtualAmplitude>,
    partons: Vec<Option<Parton>>,
    /// Over its incoming partons, with its identical-particle factor.
    average: f64,
    sectors: Vec<SectorTerm>,
    copies: Vec<FlavourMap>,
}

impl BornTerm {
    pub fn legs(&self) -> &Legs {
        &self.legs
    }

    pub fn correlated(&self) -> &CorrelatedBorn {
        &self.born
    }

    pub fn sectors(&self) -> &[SectorTerm] {
        &self.sectors
    }

    /// The renamings of the flavours that take it to every Born it stands for, the
    /// identity first. A contribution has the partons of the first and is to be counted
    /// once with the densities of each.
    pub fn copies(&self) -> &[FlavourMap] {
        &self.copies
    }

    /// What each leg is to QCD; `None` for a colourless one.
    pub fn partons(&self) -> &[Option<Parton>] {
        &self.partons
    }

    /// The number of outgoing partons.
    pub fn outgoing_partons(&self) -> usize {
        self.partons[2..].iter().flatten().count()
    }
}

/// A process expanded into Borns and sectors, and compiled.
pub struct FksProcess {
    /// At `g_s = 1`.
    evaluated: EvaluatedModel,
    n_f: u32,
    born_power: u32,
    borns: Vec<BornTerm>,
    reals: Vec<Arc<RealSubprocess>>,
}

impl FksProcess {
    /// Expand the Born process that `born` enumerates; a set that stands for both
    /// assignments of its incoming partons to the beams gives two Borns.
    ///
    /// The masses of `evaluated` are final; its strong coupling is not used.
    ///
    /// # Errors
    ///
    /// A massive coloured leg; a Born `provider` has no one-loop amplitude for; Borns of
    /// more than one coupling order; a line that selects part of an amplitude.
    pub fn new(
        born: &[DiagramSet],
        evaluated: &EvaluatedModel,
        provider: &dyn VirtualProvider,
    ) -> Result<Self, FksError> {
        let (all, orders) = Self::expand(born, evaluated.model())?;
        let process = Self::of_borns(&all, &|_| true, &orders, evaluated, provider)?;
        for set in born {
            let legs = legs_of(set, evaluated.model());
            if let Some(full) = process.borns.iter().find(|b| b.legs == legs) {
                refuse_selection(set, &full.born)?;
            }
        }
        Ok(process)
    }

    /// As [`new`](Self::new), with one Born for all that differ from it by the names of
    /// their flavours only ([`BornTerm::copies`]). It has fewer amplitudes to evaluate,
    /// the one-loop ones above all, and the same cross section.
    pub fn folded(
        born: &[DiagramSet],
        evaluated: &EvaluatedModel,
        provider: &dyn VirtualProvider,
    ) -> Result<Self, FksError> {
        let (all, orders) = Self::expand(born, evaluated.model())?;
        let evaluated = &without_coupling(evaluated)?;
        let mut subprocesses = Subprocesses::new(evaluated, &orders);
        let compiled = all
            .iter()
            .map(|legs| {
                let born = subprocesses.born(legs)?;
                let born = born.ok_or_else(|| FksError::NoBornDiagram(legs.clone()))?;
                Ok((legs.clone(), born))
            })
            .collect::<Result<Vec<_>, FksError>>()?;
        for set in born {
            let legs = legs_of(set, evaluated.model());
            if let Some((_, full)) = compiled.iter().find(|(l, _)| *l == legs) {
                refuse_selection(set, full)?;
            }
        }
        let folded = copies(&compiled, &massless_quarks(evaluated), evaluated)?;
        let wanted = |legs: &Legs| folded.iter().any(|c| c.born == *legs);
        let mut process = Self::of_borns(&all, &wanted, &orders, evaluated, provider)?;
        for (term, copies) in process.borns.iter_mut().zip(folded) {
            assert_eq!(term.legs, copies.born);
            term.copies = copies.maps;
        }
        Ok(process)
    }

    /// The Borns of a process line, both assignments of the incoming partons to the
    /// beams, and their coupling orders.
    fn expand(
        born: &[DiagramSet],
        model: &UFOModel,
    ) -> Result<(Vec<Legs>, BTreeMap<String, u32>), FksError> {
        let mut all = Vec::new();
        for set in born {
            if let Some(what) = restriction(set) {
                return Err(restricted(set, what).into());
            }
            let legs = legs_of(set, model);
            let other = set.mirrored.then(|| exchanged(&legs));
            all.push(legs);
            all.extend(other);
        }
        Ok((all, born_orders(born, model)?))
    }

    /// For the Borns `all`, both assignments of the incoming partons to the beams listed,
    /// at the exact coupling orders `orders`.
    ///
    /// The sectors of one Born depend on the whole list. Only those that `wanted` accepts
    /// are compiled and kept.
    pub fn of_borns(
        all: &[Legs],
        wanted: &dyn Fn(&Legs) -> bool,
        orders: &BTreeMap<String, u32>,
        evaluated: &EvaluatedModel,
        provider: &dyn VirtualProvider,
    ) -> Result<Self, FksError> {
        let evaluated = without_coupling(evaluated)?;
        let model = evaluated.model();
        let quarks = massless_quarks(&evaluated);
        let mut subprocesses = Subprocesses::new(&evaluated, orders);
        let mut reals: Vec<Arc<RealSubprocess>> = Vec::new();
        let mut index: HashMap<Legs, usize> = HashMap::new();
        let mut borns = Vec::new();
        for found in sectors(all, &quarks)? {
            let legs = found.born;
            if !wanted(&legs) {
                continue;
            }
            let born = subprocesses
                .born(&legs)?
                .ok_or_else(|| FksError::NoBornDiagram(legs.clone()))?;
            let one_loop = provider
                .amplitude(born.diagrams(), &evaluated)
                .map_err(NloError::from)?;
            let evaluator = born.evaluator();
            let average = initial_spin_color_average(evaluator, model, &evaluated)
                * outgoing_symmetry_factor(evaluator);
            let mut terms = Vec::new();
            for sector in found.sectors {
                let real = match index.get(&sector.real) {
                    Some(&known) => known,
                    None => {
                        reals.push(subprocesses.real(&sector.real)?);
                        index.insert(sector.real.clone(), reals.len() - 1);
                        reals.len() - 1
                    }
                };
                let real_evaluator = reals[real].evaluator();
                let splitting = splitting(&sector);
                let gluon = (splitting.mother() == Parton::Gluon)
                    .then(|| evaluator.spin_correlated_leg(sector.j))
                    .transpose()?;
                terms.push(SectorTerm {
                    splitting,
                    function: SectorFunction::new(&sector),
                    real,
                    gluon,
                    event_factor: sector.multiplicity
                        * initial_spin_color_average(real_evaluator, model, &evaluated)
                        * outgoing_symmetry_factor(real_evaluator),
                    counter_factor: sector.multiplicity * sector.identical_ratio * average,
                    sector,
                });
            }
            borns.push(BornTerm {
                partons: partons(born.correlations().pairs(), legs.pdg().len()),
                legs,
                born,
                one_loop,
                average,
                sectors: terms,
                copies: vec![FlavourMap::IDENTITY],
            });
        }
        if borns.is_empty() {
            return Err(NloError::NoBorn.into());
        }
        Ok(Self {
            n_f: quarks.len() as u32,
            born_power: orders.get(QCD).copied().unwrap_or(0),
            evaluated,
            borns,
            reals,
        })
    }

    /// The model at `g_s = 1`.
    pub fn evaluated(&self) -> &EvaluatedModel {
        &self.evaluated
    }

    pub fn borns(&self) -> &[BornTerm] {
        &self.borns
    }

    /// The distinct real processes of all sectors.
    pub(in crate::nlo) fn reals(&self) -> &[Arc<RealSubprocess>] {
        &self.reals
    }

    /// Massless quark flavours, in the splittings and in the running of the coupling.
    pub fn n_f(&self) -> u32 {
        self.n_f
    }

    /// The number of real-emission amplitudes, each compiled once.
    pub fn real_count(&self) -> usize {
        self.reals.len()
    }

    /// The power of `g_s²` in the Born matrix element.
    pub fn born_power(&self) -> u32 {
        self.born_power
    }

    /// The compiled amplitudes with the process's couplings.
    pub fn bind(&self) -> BoundFks<'_> {
        BoundFks {
            process: self,
            borns: self
                .borns
                .iter()
                .map(|b| BoundAmplitude::bind(b.born.evaluator(), &self.evaluated))
                .collect(),
            reals: self
                .reals
                .iter()
                .map(|r| BoundAmplitude::bind(r.evaluator(), &self.evaluated))
                .collect(),
            virtual_points: PointCount::default(),
        }
    }
}

/// A configuration of a point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Configuration {
    Born,
    Event,
    Soft,
    Collinear,
    SoftCollinear,
}

/// What a contribution is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Term {
    Born,
    /// The finite part of the one-loop amplitude.
    Virtual,
    /// The integrated counterterms and the logarithms of the scales.
    Integrated,
    Event,
    /// Minus the soft counterterm.
    Soft,
    /// Minus the collinear counterterm.
    Collinear,
    /// Plus the soft-collinear counterterm.
    SoftCollinear,
    /// The [remnant](super::remnant) on the collinear configuration.
    CollinearRemnant,
    /// The [remnant](super::remnant) on the soft-collinear configuration.
    SoftCollinearRemnant,
}

impl Term {
    pub const ALL: [Self; 9] = [
        Self::Born,
        Self::Virtual,
        Self::Integrated,
        Self::Event,
        Self::Soft,
        Self::Collinear,
        Self::SoftCollinear,
        Self::CollinearRemnant,
        Self::SoftCollinearRemnant,
    ];

    pub fn configuration(self) -> Configuration {
        match self {
            Self::Born | Self::Virtual | Self::Integrated => Configuration::Born,
            Self::Event => Configuration::Event,
            Self::Soft => Configuration::Soft,
            Self::Collinear | Self::CollinearRemnant => Configuration::Collinear,
            Self::SoftCollinear | Self::SoftCollinearRemnant => Configuration::SoftCollinear,
        }
    }
}

/// One term of a point.
///
/// The momenta of its [configuration](Term::configuration) are in the frame of the
/// Born's, the partonic centre of mass of the **Born**, for the event and the
/// counter-events alike. For an emission off an incoming leg that is not the centre of
/// mass of the event. One boost, with the Born's `½ ln(x̄₁/x̄₂)`, takes all of them to
/// the laboratory.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contribution {
    pub term: Term,
    /// The sector it belongs to; `None` for the terms on Born kinematics.
    pub sector: Option<usize>,
    /// The partons whose densities it takes: of the real process, or for the terms on
    /// Born kinematics of the Born.
    pub incoming: [i64; 2],
    /// Where it takes them.
    pub fractions: [f64; 2],
    pub coefficients: ScaleCoefficients,
    /// The power of `g_s` (not of `α_s`) that multiplies the coefficients.
    pub coupling_power: u32,
}

/// How a point takes the one-loop amplitude, which costs more than all else in it.
///
/// Something near it that is cheap can be taken everywhere and the difference at a
/// fraction of the points only, divided by that fraction: over the points that is the
/// amplitude, whatever stands in for it. The better it does the smaller the variance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VirtualSample {
    Exact,
    /// What is near it. `ratio` is that of the finite `V + I` to the Born, with `I` the
    /// dipoles' insertion operator, in units of `α_s/2π`.
    Near {
        ratio: f64,
    },
    /// The same, and the difference over the probability with which a point has it.
    Corrected {
        ratio: f64,
        probability: f64,
    },
}

/// A Born configuration to be evaluated.
#[derive(Clone, Copy, Debug)]
pub struct BornDrawn<'a> {
    /// Index into [`FksProcess::borns`].
    pub born: usize,
    /// In the partonic centre of mass, incoming legs first, leg 0 along `+z`.
    pub momenta: &'a [Momentum],
    pub fractions: [f64; 2],
    /// `dx₁ dx₂ dΦ_n` per unit of the uniforms, all powers of `2π` included.
    pub measure: f64,
}

/// A sector with its radiation variables.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SectorDrawn {
    /// Index into [`BornTerm::sectors`].
    pub sector: usize,
    /// With which the sector was picked.
    pub probability: f64,
    /// The uniforms of `ξ̂`, `y` and `φ`.
    pub radiation: [f64; 3],
    /// See [`RadiationMap::point`].
    pub tau_min: f64,
}

/// Which parts of a sector's emission are evaluated: those whose configuration passes
/// the cuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Needed {
    pub event: bool,
    /// The counter-events and remnants, which all project onto the Born.
    pub counter_events: bool,
}

impl Needed {
    pub const ALL: Self = Self {
        event: true,
        counter_events: true,
    };
}

/// Reusable workspace of a [`BoundFks`].
#[derive(Debug, Default)]
pub struct FksScratch {
    amplitude: ScratchSpace<f64>,
    contracted: Vec<f64>,
}

/// The Born matrix element at a configuration, at `g_s = 1`, summed over spins and
/// colours.
#[derive(Clone, Debug)]
pub struct BornValue {
    born: f64,
    linked: Vec<f64>,
}

impl VirtualSample {
    /// The number of points that one asking for the amplitude in this way stands for.
    pub fn points_for_one(self) -> f64 {
        match self {
            Self::Exact | Self::Near { .. } => 1.0,
            Self::Corrected { probability, .. } => probability.recip(),
        }
    }
}

impl BornValue {
    /// `B`.
    pub fn born(&self) -> f64 {
        self.born
    }
}

/// A point with all its contributions.
#[derive(Clone, Debug)]
pub struct FksPoint {
    pub kinematics: PointKinematics,
    pub contributions: Vec<Contribution>,
}

impl FksPoint {
    /// The configuration of the emission, absent where the draw has none. The Born's own
    /// is the one the point was made from.
    pub fn configuration(&self, at: Configuration) -> Option<&Kinematics> {
        match at {
            Configuration::Born => None,
            Configuration::Event => self.kinematics.event.as_ref(),
            Configuration::Soft => self.kinematics.soft.as_ref(),
            Configuration::Collinear => self.kinematics.collinear.as_ref(),
            Configuration::SoftCollinear => self.kinematics.soft_collinear.as_ref(),
        }
    }
}

/// A process with its amplitudes bound at `g_s = 1`.
pub struct BoundFks<'a> {
    process: &'a FksProcess,
    /// In the order of [`FksProcess::borns`].
    borns: Vec<BoundAmplitude<'a, f64>>,
    reals: Vec<BoundAmplitude<'a, f64>>,
    virtual_points: PointCount,
}

impl<'a> BoundFks<'a> {
    pub fn process(&self) -> &'a FksProcess {
        self.process
    }

    /// The one-loop amplitudes evaluated since the process was bound.
    pub fn virtual_points(&self) -> VirtualPoints {
        self.virtual_points.read()
    }

    /// All contributions of a point: those on Born kinematics and those of one sector.
    /// `q2` is the square of the Ellis–Sexton scale.
    pub fn point(
        &self,
        born: &BornDrawn,
        sector: &SectorDrawn,
        parameters: &Subtraction,
        q2: f64,
        scratch: &mut FksScratch,
    ) -> FksPoint {
        let mut contributions = Vec::new();
        let value = self.born_value(born, scratch);
        self.born_terms(born, &value, parameters, q2, &mut contributions);
        let kinematics = self.kinematics(born, sector);
        self.sector_terms(
            born,
            Some(&value),
            sector,
            &kinematics,
            Needed::ALL,
            parameters,
            q2,
            scratch,
            &mut contributions,
        );
        FksPoint {
            kinematics,
            contributions,
        }
    }

    /// The event and its counter-events.
    pub fn kinematics(&self, born: &BornDrawn, drawn: &SectorDrawn) -> PointKinematics {
        let sector = &self.process.borns[born.born].sectors[drawn.sector].sector;
        let configuration = Born {
            momenta: born.momenta,
            fractions: born.fractions,
        };
        RadiationMap::new(configuration, sector.j).point(drawn.radiation, drawn.tau_min)
    }

    /// The Born alone.
    pub(super) fn born_alone(&self, born: &BornDrawn, scratch: &mut FksScratch) -> f64 {
        self.borns[born.born].eval_m2(born.momenta, &mut scratch.amplitude)
    }

    /// The Born with its colour links, which the terms on Born kinematics and the
    /// counter-events share.
    pub fn born_value(&self, born: &BornDrawn, scratch: &mut FksScratch) -> BornValue {
        let correlations = self.process.borns[born.born].born.correlations();
        let mut linked = vec![0.0; correlations.pairs().len()];
        let value = self.borns[born.born].eval_color_correlated_m2(
            correlations,
            born.momenta,
            &mut scratch.amplitude,
            &mut linked,
        );
        BornValue {
            born: value,
            linked,
        }
    }

    fn linked<'b>(&'b self, at: &BornDrawn<'b>, value: &'b BornValue) -> LinkedBorn<'b> {
        LinkedBorn {
            momenta: at.momenta,
            n_in: 2,
            partons: &self.process.borns[at.born].partons,
            born: value.born,
            linked: &value.linked,
        }
    }

    /// The integrated counterterms, without the average and the measure.
    pub(super) fn integrated(
        &self,
        born: &BornDrawn,
        value: &BornValue,
        parameters: &Subtraction,
        q2: f64,
    ) -> ScaleCoefficients {
        let FksProcess {
            n_f, born_power, ..
        } = *self.process;
        nbody::integrated(&self.linked(born, value), parameters, q2, n_f, born_power)
    }

    /// The terms on Born kinematics. The virtual is zero, and counted, where the provider
    /// has no value ([`virtual_points`](Self::virtual_points)); returns whether it had one.
    pub fn born_terms(
        &self,
        born: &BornDrawn,
        value: &BornValue,
        parameters: &Subtraction,
        q2: f64,
        out: &mut Vec<Contribution>,
    ) -> bool {
        self.born_terms_sampled(born, value, parameters, q2, VirtualSample::Exact, out)
    }

    /// [`born_terms`](Self::born_terms) with the one-loop amplitude as `sample` says.
    /// Returns whether it had its value or was not asked for.
    pub fn born_terms_sampled(
        &self,
        born: &BornDrawn,
        value: &BornValue,
        parameters: &Subtraction,
        q2: f64,
        sample: VirtualSample,
        out: &mut Vec<Contribution>,
    ) -> bool {
        let term = &self.process.borns[born.born];
        let s = (born.momenta[0].e() + born.momenta[1].e()).powi(2);
        let factor = born.measure * term.average / (2.0 * s);
        let mut has_value = true;
        let mut exact = || {
            let found = self.one_loop(born, value, q2);
            has_value = found.is_some();
            found
        };
        let near = |ratio: f64| self.near_one_loop(born, value, q2, ratio);
        let one_loop = match sample {
            VirtualSample::Exact => exact().unwrap_or(0.0),
            VirtualSample::Near { ratio } => near(ratio),
            VirtualSample::Corrected { ratio, probability } => {
                let near = near(ratio);
                // A point without a value is one without a correction to `near`.
                near + exact().map_or(0.0, |exact| (exact - near) / probability)
            }
        };
        let integrated = self.integrated(born, value, parameters, q2);
        let power = 2 * self.process.born_power;
        out.extend(
            [
                (Term::Born, constant(value.born), power),
                (Term::Virtual, constant(one_loop), power + 2),
                (Term::Integrated, integrated, power + 2),
            ]
            .map(|(kind, coefficients, coupling_power)| Contribution {
                term: kind,
                sector: None,
                incoming: incoming(&term.legs),
                fractions: born.fractions,
                coefficients: coefficients * factor,
                coupling_power,
            }),
        );
        has_value
    }

    /// The one-loop amplitude over `g_s²`, without the average and the measure; `None` where
    /// the provider announces that it has no value. Every call is counted.
    pub(super) fn one_loop(&self, born: &BornDrawn, value: &BornValue, q2: f64) -> Option<f64> {
        let amplitude = self.process.borns[born.born].one_loop.as_ref();
        (self.virtual_points)
            .interference(amplitude, born.momenta, value.born, q2)
            .map(|v| nbody::of_interference(&v))
    }

    /// What stands in for the one-loop amplitude: minus the finite part of the dipoles'
    /// insertion operator, which has its logarithms, plus `ratio` times the Born.
    pub(super) fn near_one_loop(
        &self,
        born: &BornDrawn,
        value: &BornValue,
        q2: f64,
        ratio: f64,
    ) -> f64 {
        let point = BornPoint {
            pairs: self.process.borns[born.born].born.correlations().pairs(),
            momenta: born.momenta,
            born: value.born,
            correlated: &value.linked,
        };
        let insertion = point.i_operator(q2, self.process.n_f).finite;
        limits::ALPHA_S_OVER_2PI * (ratio * value.born - insertion)
    }

    /// The terms of one sector: the event, the counter-events that are active at the
    /// point, and the remnants. A term that is identically zero, as the soft one of a
    /// sector whose `i` is a quark, is left out.
    ///
    /// `value` is [`born_value`](Self::born_value) at the same Born.
    ///
    /// # Panics
    /// If counter-events are needed and `value` is `None`.
    #[allow(clippy::too_many_arguments)]
    pub fn sector_terms(
        &self,
        born: &BornDrawn,
        value: Option<&BornValue>,
        drawn: &SectorDrawn,
        kinematics: &PointKinematics,
        needed: Needed,
        parameters: &Subtraction,
        q2: f64,
        scratch: &mut FksScratch,
        out: &mut Vec<Contribution>,
    ) {
        let Some(event) = &kinematics.event else {
            return;
        };
        let term = &self.process.borns[born.born].sectors[drawn.sector];
        let kind = term.splitting;
        let common = born.measure / drawn.probability;
        let one_minus_y = event.emission.one_minus_y;
        let measures = measures(kinematics, one_minus_y, common);
        let f = parameters.prefactors(kind, &measures);
        if needed.event {
            let value = constant(f.real * self.event_value(born, drawn, event, scratch));
            out.push(self.emission(Term::Event, born.born, drawn.sector, event, value));
        }
        if !needed.counter_events {
            return;
        }
        let value = value.expect("the counter-events need the Born");
        let active = CounterEvents {
            soft: f.soft != 0.0,
            collinear: f.collinear != 0.0,
            soft_collinear: f.soft_collinear != 0.0,
        };
        let limits = self.sector_limits(born, value, drawn, kinematics, active, scratch);
        self.counter_terms(
            value, drawn, born.born, kinematics, &limits, &measures, &f, parameters, q2, out,
        );
    }

    /// The counter-events and the remnants, from the
    /// [limits](Self::sector_limits) and the prefactors `f` of the point.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::nlo) fn counter_terms(
        &self,
        value: &BornValue,
        drawn: &SectorDrawn,
        born: usize,
        kinematics: &PointKinematics,
        limits: &CounterEvents<Option<f64>>,
        measures: &PointMeasures,
        f: &Prefactors,
        parameters: &Subtraction,
        q2: f64,
        out: &mut Vec<Contribution>,
    ) {
        let term = &self.process.borns[born].sectors[drawn.sector];
        let mut push = |kind: Term, at: &Kinematics, coefficients: ScaleCoefficients| {
            out.push(self.emission(kind, born, drawn.sector, at, coefficients));
        };
        let b = value.born * term.counter_factor;
        let active = |factor: f64, limit: Option<f64>| limit.filter(|_| factor != 0.0);
        if let (Some(at), Some(limit)) = (&kinematics.soft, active(f.soft, limits.soft)) {
            push(Term::Soft, at, constant(-f.soft * limit));
        }
        if let (Some(at), Some(limit)) =
            (&kinematics.collinear, active(f.collinear, limits.collinear))
        {
            push(Term::Collinear, at, constant(-f.collinear * limit));
            if let Splitting::Initial(kind) = term.splitting {
                let remnant = remnant::collinear(parameters, kind, measures, q2, b);
                push(Term::CollinearRemnant, at, remnant);
            }
        }
        if let (Some(at), Some(limit)) = (
            &kinematics.soft_collinear,
            active(f.soft_collinear, limits.soft_collinear),
        ) {
            push(Term::SoftCollinear, at, constant(f.soft_collinear * limit));
            if let Splitting::Initial(kind) = term.splitting {
                let remnant = remnant::soft_collinear(parameters, kind, measures, q2, b);
                push(Term::SoftCollinearRemnant, at, remnant);
            }
        }
    }

    /// A contribution of a sector on the configuration `at`.
    pub(in crate::nlo) fn emission(
        &self,
        term: Term,
        born: usize,
        sector: usize,
        at: &Kinematics,
        coefficients: ScaleCoefficients,
    ) -> Contribution {
        Contribution {
            term,
            sector: Some(sector),
            incoming: incoming(&self.process.borns[born].sectors[sector].sector.real),
            fractions: at.real.fractions,
            coefficients,
            coupling_power: 2 * self.process.born_power + 2,
        }
    }

    /// `S ξ²(1−y)|M|²` of the real process at the event, with its average and symmetry
    /// factors, at `g_s = 1`: what the prefactor `f_R` multiplies.
    pub(in crate::nlo) fn event_value(
        &self,
        born: &BornDrawn,
        drawn: &SectorDrawn,
        event: &Kinematics,
        scratch: &mut FksScratch,
    ) -> f64 {
        let term = &self.process.borns[born.born].sectors[drawn.sector];
        let momenta = &event.real.momenta;
        let m2 = self.reals[term.real].eval_m2(momenta, &mut scratch.amplitude);
        let Emission {
            xi, one_minus_y, ..
        } = event.emission;
        term.function.event(momenta) * xi * xi * one_minus_y * m2 * term.event_factor
    }

    /// `S σ̂` at the counter-events of a sector that `active` asks for, with the Born's
    /// average and the symmetry factors, at `g_s = 1`: what the prefactors `f_S`, `f_C`
    /// and `f_SC` multiply. A limit is absent if the point has no such configuration or
    /// the matrix element no such singularity.
    pub(in crate::nlo) fn sector_limits(
        &self,
        born: &BornDrawn,
        value: &BornValue,
        drawn: &SectorDrawn,
        kinematics: &PointKinematics,
        active: CounterEvents<bool>,
        scratch: &mut FksScratch,
    ) -> CounterEvents<Option<f64>> {
        let term = &self.process.borns[born.born].sectors[drawn.sector];
        let kind = term.splitting;
        let b = value.born * term.counter_factor;
        fn wanted(at: &Option<Kinematics>, on: bool) -> Option<&Kinematics> {
            at.as_ref().filter(|_| on)
        }
        let gluon = kind.emits_a_gluon();
        let soft = wanted(&kinematics.soft, active.soft && gluon).map(|soft| {
            let direction = &soft.real.direction;
            let linked = self.linked(born, value);
            let one_minus_y = soft.emission.one_minus_y;
            let sigma = limits::soft(&linked, term.sector.j, direction, one_minus_y);
            sigma * term.counter_factor * term.function.soft(born.momenta, direction)
        });
        let collinear = wanted(&kinematics.collinear, active.collinear).map(|collinear| {
            let real = &collinear.real;
            let z = if kind.is_initial() {
                1.0 - collinear.emission.xi
            } else {
                let (e_i, e_j) = (
                    real.momenta[term.sector.i()].e(),
                    real.momenta[term.sector.j].e(),
                );
                e_j / (e_i + e_j)
            };
            let along_q = self
                .born_along(born, value, drawn.sector, &real.transverse, scratch)
                .map(|along| term.counter_factor * along);
            limits::collinear(kind, z, real.s_hat, b, along_q)
                * term.function.collinear(&real.momenta)
        });
        let soft_collinear = wanted(&kinematics.soft_collinear, active.soft_collinear && gluon)
            .map(|limit| {
                limits::soft_collinear(kind, limit.real.s_hat, b) * term.function.soft_collinear()
            });
        CounterEvents {
            soft,
            collinear,
            soft_collinear,
        }
    }

    /// The Born with the spin of a sector's mother contracted with the unit vector
    /// `direction`; `None` for a mother that is no gluon.
    pub(in crate::nlo) fn born_along(
        &self,
        born: &BornDrawn,
        value: &BornValue,
        sector: usize,
        direction: &Momentum,
        scratch: &mut FksScratch,
    ) -> Option<f64> {
        let term = &self.process.borns[born.born];
        let leg = term.sectors[sector].gluon.as_ref()?;
        scratch.contracted.resize(value.linked.len(), 0.0);
        Some(self.borns[born.born].eval_spin_correlated_m2(
            term.born.correlations(),
            leg,
            direction,
            born.momenta,
            &mut scratch.amplitude,
            &mut scratch.contracted,
        ))
    }

    /// `JAMP2` of every colour flow of the Born at a configuration, written to `out`.
    pub(in crate::nlo) fn born_jamp2(
        &self,
        born: &BornDrawn,
        scratch: &mut FksScratch,
        out: &mut Vec<f64>,
    ) {
        let bound = &self.borns[born.born];
        out.resize(
            self.process.borns[born.born].born.evaluator().n_flows(),
            0.0,
        );
        bound.eval_jamp2(born.momenta, &mut scratch.amplitude, out);
    }
}

/// Something for each of the three counter-events of a point.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::nlo) struct CounterEvents<T> {
    pub soft: T,
    pub collinear: T,
    pub soft_collinear: T,
}

/// The measures of a point's kinematics, each with `common` in its Jacobian: the Born's
/// measure over the probability of the sector.
pub(in crate::nlo) fn measures(
    kinematics: &PointKinematics,
    one_minus_y: f64,
    common: f64,
) -> PointMeasures {
    let measure = |configuration: &Option<Kinematics>| {
        configuration.as_ref().map_or(Measure::ABSENT, |k| Measure {
            xi: k.emission.xi,
            xi_max: k.xi_max,
            range: k.width,
            jacobian: k.measure * common,
            s: k.real.s_hat,
        })
    };
    PointMeasures {
        one_minus_y,
        event: measure(&kinematics.event),
        soft: measure(&kinematics.soft),
        collinear: measure(&kinematics.collinear),
        soft_collinear: measure(&kinematics.soft_collinear),
    }
}

pub(in crate::nlo) fn constant(constant: f64) -> ScaleCoefficients {
    ScaleCoefficients {
        constant,
        ..Default::default()
    }
}

fn incoming(legs: &Legs) -> [i64; 2] {
    [legs.pdg()[0], legs.pdg()[1]]
}
