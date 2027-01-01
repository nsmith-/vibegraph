//! The fixed-order cross section over FKS sectors.
//!
//! One point of the unit hypercube is a Born configuration, a sector and the three
//! radiation variables. The [point](super::point) made of them is a list of
//! contributions, each of which is counted by the cuts, takes its scales and reads its
//! densities on its **own** kinematics; their sum is the weight.
//!
//! The terms on Born kinematics, the counter-events and the remnants all have the final
//! state of the Born: a soft parton and a collinear pair are not resolved by an
//! infrared-safe observable. They pass or fail the cuts together and share their scales,
//! but not their momentum fractions. The event has the real final state. Where the Born
//! fails and the event passes, the event alone contributes.
//!
//! [Merged](FksIntegrand::merged) with other multiplicities, the two configurations are
//! clustered: each then has a cut, scales and a Sudakov factor of its own besides.

use std::cell::RefCell;
use std::f64::consts::PI;
use std::ops::Range;
use std::sync::Arc;

use thiserror::Error;
use thread_local::ThreadLocal;

use super::copies::FlavourMap;
use super::limits::Subtraction;
use super::point::{
    BornDrawn, BoundFks, Contribution, FksProcess, FksScratch, Needed, SectorDrawn, Term,
    VirtualSample,
};
use crate::budget::{integrate_channels, BlockAllocation, Budget, ConvergenceReport, StopSignal};
use crate::hadronic::{boost_z, FixedBeams, VEGAS_ALPHA_MAPPED};
use crate::helas::repr::lorentz::LorentzVector;
use crate::nlo::born_draw::{BornDraw, BornDrawError};
use crate::nlo::fxfx::cluster::FxfxError;
use crate::nlo::fxfx::weights::{
    subtract_first_order, Clustered, Merging, PointReweighting, Reweighting, Role,
};
use crate::nlo::integrand::observable::{
    FinalState, FinalStateBuffer, Observable, ObservableError, OutgoingLegs, RunCardCuts,
};
use crate::nlo::integrand::process::VirtualPoints;
use crate::nlo::integrand::Estimate;
use crate::nlo::subtraction::{is_coloured, Legs, SubtractionError};
use crate::pdf::PdfMember;
use crate::phasespace::GEV2_TO_PB;
use crate::proton::ProtonBeams;
use crate::runcard::RunCard;
use crate::sampler::{CoordRole, FrozenSampler};
use crate::unweight::ChannelIntegrand;
use crate::vegas::{IterationCombination, VegasConfig, VegasGrid};

mod training;

use training::OneLoopRatio;
pub(in crate::nlo) use training::{counts, sector_shares, surveyor};
pub use training::{OtherBorns, Survey, Trained};

type Momentum = LorentzVector<f64>;

/// The uniforms after the Born's: `ξ̂`, `y`, `φ` and the sector.
pub(in crate::nlo) const EMISSION_NDIM: usize = 4;

/// Why an FKS cross section cannot be set up.
#[derive(Debug, Error)]
pub enum FksIntegrandError {
    /// A parton of one beam and a lepton of the other, or a lepton pair at protons.
    #[error("the beams do not supply the incoming legs of '{0}'")]
    WrongBeams(Legs),
    #[error(
        "at beams without densities only two outgoing legs are drawn; '{0}' has another number"
    )]
    NotTwoOutgoing(Legs),
    #[error(transparent)]
    Draw(#[from] BornDrawError),
    #[error(transparent)]
    Observable(#[from] ObservableError),
    #[error(transparent)]
    Legs(#[from] SubtractionError),
}

/// Renormalisation and factorisation scale, GeV.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scales {
    pub mu_r: f64,
    pub mu_f: f64,
}

/// The scales as functions of a term and its configuration.
///
/// `momenta` are laboratory momenta: the Born's for the terms on its kinematics, the
/// counter-events and the remnants, the real ones for the event. An implementation has
/// to be infrared safe, and to give the event and its counter-events the same scales in
/// the limits, or they do not cancel. It is called for every contribution.
pub trait ScaleChoice: Send + Sync {
    fn scales(&self, term: Term, momenta: &FinalState) -> Scales;

    /// The Ellis–Sexton scale `Q` of a point, on which nothing depends, from its Born.
    fn ellis_sexton(&self, born: &FinalState) -> f64;
}

/// The same scales everywhere, GeV.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConstantScales {
    pub scales: Scales,
    pub ellis_sexton: f64,
}

impl ConstantScales {
    /// With `Q` at the renormalisation scale.
    pub fn new(scales: Scales) -> Self {
        Self {
            scales,
            ellis_sexton: scales.mu_r,
        }
    }
}

impl ScaleChoice for ConstantScales {
    fn scales(&self, _: Term, _: &FinalState) -> Scales {
        self.scales
    }

    fn ellis_sexton(&self, _: &FinalState) -> f64 {
        self.ellis_sexton
    }
}

/// `α_s(μR)`.
pub type Coupling = dyn Fn(f64) -> f64 + Send + Sync;

/// What the partons come from.
#[derive(Clone, Copy)]
pub enum Beams<'a> {
    /// Colourless particles at fixed energies.
    Fixed(FixedBeams),
    Protons {
        beams: ProtonBeams,
        densities: &'a PdfMember,
    },
}

/// Which sectors a point evaluates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SectorChoice {
    /// One, picked by a uniform of its own, to which the integrator's grid adapts. The
    /// probabilities are equal until [trained](FksIntegrand::train).
    #[default]
    Draw,
    /// All of them, at the same radiation variables.
    Sum,
}

/// How a cross section is computed. The defaults are aMC@NLO's subtraction, and no jet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub subtraction: Subtraction,
    pub sectors: SectorChoice,
    /// The least transverse momentum the cuts ask of every parton of the Born, as a jet
    /// of the event; 0 without such a cut. It bounds the partonic energy of an event
    /// from below, and shapes the draw of the Born.
    pub jet_pt: f64,
    /// Emissions with `ξ̂` or `(1 − y)`, as a fraction of its range, below this are left
    /// out, events and counter-events together. The map has its own bounds of `10⁻⁶` and
    /// `5·10⁻⁷`; what they leave out is added back in its measure.
    pub technical_cut: f64,
    /// The share of the points that evaluate the one-loop amplitude, in `(0, 1]`. Below 1
    /// the others take what is [near](VirtualSample) it, and the difference at a point that
    /// evaluates it is divided by the share. The integral does not depend on it.
    pub virtual_share: f64,
    /// Whether emissions from a parton of a proton have a draw of their own
    /// (`from_a_beam`), rather than that of all others. The integral does not depend on it.
    pub beam_draw: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            subtraction: Subtraction::default(),
            sectors: SectorChoice::default(),
            jet_pt: 0.0,
            technical_cut: 0.0,
            virtual_share: 1.0,
            beam_draw: true,
        }
    }
}

/// How a Born is drawn.
enum Draw {
    /// The direction of the first of two outgoing legs, at this energy.
    Direction(f64),
    Protons(BornDraw),
}

impl Draw {
    pub(in crate::nlo) fn ndim(&self) -> usize {
        match self {
            Self::Direction(_) => 2,
            Self::Protons(draw) => draw.ndim(),
        }
    }
}

/// What a Born is drawn for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::nlo) enum Aim {
    /// To pass the cuts itself.
    Born,
    /// An event with one more parton, which can pass where the Born does not.
    Event,
}

/// One Born, drawn by one of its phase-space maps.
pub(in crate::nlo) struct FksChannel {
    pub born: usize,
    /// Of the Born's [`Draw`].
    pub(in crate::nlo) map: usize,
    pub tau_min: f64,
    pub observable: Arc<dyn Observable>,
    pub born_outgoing: OutgoingLegs,
    /// Of every real process of the Born: the Born's legs and one more parton.
    pub real_outgoing: OutgoingLegs,
}

/// The share of the Borns of a trained integrand that are drawn without the grid of their
/// map.
const UNGRIDDED_SHARE: f64 = 0.1;

/// A Born configuration that a channel drew.
pub(in crate::nlo) struct DrawnBorn {
    pub momenta: Vec<Momentum>,
    pub fractions: [f64; 2],
    /// Of [`BornDrawn::measure`]; zero outside of phase space.
    pub measure: f64,
}

/// Turns the contributions of a point into weights. Those of one configuration follow
/// each other, and share their densities and coupling.
pub(in crate::nlo) struct Weigher<'t> {
    copies: &'t [FlavourMap],
    /// What `luminosities` belongs to: partons, fractions and factorisation scale.
    densities: Option<([i64; 2], [f64; 2], f64)>,
    /// `f_a(x₁) f_b(x₂)` of each copy.
    luminosities: Vec<f64>,
    coupling: Option<(f64, f64)>,
}

impl<'t> Weigher<'t> {
    /// For the contributions of a Born with these [`copies`](BornTerm::copies).
    pub fn new(copies: &'t [FlavourMap]) -> Self {
        Self {
            copies,
            densities: None,
            luminosities: vec![0.0; copies.len()],
            coupling: None,
        }
    }

    /// The weight of `c` at `scales`, GeV⁻², with `q2` the square of the Ellis–Sexton
    /// scale its coefficients are for, summed over the copies.
    pub fn weight(
        &mut self,
        integrand: &FksIntegrand,
        c: &Contribution,
        scales: Scales,
        q2: f64,
    ) -> f64 {
        let (common, luminosities) = self.of_copies(integrand, c, scales, q2);
        common * luminosities.iter().sum::<f64>()
    }

    /// The same as a common factor and the luminosity of each copy.
    pub fn of_copies(
        &mut self,
        integrand: &FksIntegrand,
        c: &Contribution,
        scales: Scales,
        q2: f64,
    ) -> (f64, &[f64]) {
        let at = (c.incoming, c.fractions, scales.mu_f);
        if self.densities.replace(at) != Some(at) {
            let (incoming, x, mu_f) = at;
            integrand.luminosities(self.copies, incoming, x, mu_f, &mut self.luminosities);
        }
        let g2 = match self.coupling {
            Some((mu_r, g2)) if mu_r == scales.mu_r => g2,
            _ => 4.0 * PI * (integrand.alpha_s)(scales.mu_r),
        };
        self.coupling = Some((scales.mu_r, g2));
        let coefficient =
            c.coefficients
                .at(scales.mu_r * scales.mu_r, scales.mu_f * scales.mu_f, q2);
        let common = coefficient * g2.powi((c.coupling_power / 2) as i32);
        (common, &self.luminosities)
    }
}

/// A contribution with what it was evaluated at.
#[derive(Clone, Copy, Debug)]
pub struct Weighted {
    /// Its coefficients contain the Sudakov factor of a merged point.
    pub contribution: Contribution,
    pub scales: Scales,
    /// Its part of the weight, GeV⁻².
    pub weight: f64,
}

#[derive(Default)]
struct Scratch {
    fks: FksScratch,
    at_born: FinalStateBuffer,
    at_event: FinalStateBuffer,
    contributions: Vec<Contribution>,
    weighted: Vec<Weighted>,
    /// One over the probability with which the point asked for a one-loop amplitude, if it
    /// did and there was no value; 0 otherwise.
    lost: f64,
}

/// `σ_NLO` of a process over its FKS sectors, one channel for each Born and phase-space
/// map.
pub struct FksIntegrand<'a> {
    process: BoundFks<'a>,
    beams: Beams<'a>,
    scales: Arc<dyn ScaleChoice>,
    alpha_s: Arc<Coupling>,
    settings: Settings,
    merging: Option<Arc<Merging>>,
    /// Of every Born of the process.
    draws: Vec<Draw>,
    /// Of every Born: the probabilities of its sectors under [`SectorChoice::Draw`].
    sector_shares: Vec<Vec<f64>>,
    /// The density of the uniforms of each channel's Born, for each [`Aim`]; uniform until
    /// [trained](Self::train).
    born_grids: Option<[Vec<VegasGrid>; 2]>,
    /// Of every Born: the `ratio` of [`VirtualSample::Near`].
    one_loop_ratios: Vec<OneLoopRatio>,
    channels: Vec<FksChannel>,
    scratch: ThreadLocal<RefCell<Scratch>>,
}

/// The cuts of a Born of a process.
pub type CutsOf<'a> = dyn Fn(&Legs) -> Result<Arc<dyn Observable>, ObservableError> + 'a;

/// A group of terms that is finite by itself at fixed subtraction parameters, or at fixed
/// `Q`. Only their sum has a meaning independent of these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Virtual,
    Integrated,
    /// The events minus the counter-events.
    Real,
    Remnants,
}

impl Part {
    pub const ALL: [Self; 4] = [Self::Virtual, Self::Integrated, Self::Real, Self::Remnants];

    /// `None` for the Born.
    fn of(term: Term) -> Option<Self> {
        match term {
            Term::Born => None,
            Term::Virtual => Some(Self::Virtual),
            Term::Integrated => Some(Self::Integrated),
            Term::Event | Term::Soft | Term::Collinear | Term::SoftCollinear => Some(Self::Real),
            Term::CollinearRemnant | Term::SoftCollinearRemnant => Some(Self::Remnants),
        }
    }
}

/// The shares of a value: the Born, the correction, the parts of the correction, the
/// modulus of the whole, and the Born where the one-loop amplitude has no value.
pub(in crate::nlo) const SHARES: usize = 4 + Part::ALL.len();
const MODULUS: usize = SHARES - 2;
const LOST: usize = SHARES - 1;

/// One Born's part of a [`FksCrossSection`], pb.
#[derive(Clone, Copy, Debug)]
pub struct BornCrossSection {
    pub nlo: Estimate,
    /// Of the same points as [`nlo`](Self::nlo).
    pub lo: Estimate,
}

/// The integral of the weight, pb.
#[derive(Clone, Debug)]
pub struct FksCrossSection {
    pub nlo: Estimate,
    /// Of the same points as [`nlo`](Self::nlo).
    pub lo: Estimate,
    /// `σ_NLO − σ_LO`, of the same points too.
    pub correction: Estimate,
    /// What the correction is made of, in the order of [`Part::ALL`]; of the same points,
    /// so that their errors do not add in quadrature.
    pub parts: [Estimate; Part::ALL.len()],
    /// Of each Born of the process with the radiation off it, in the order of
    /// [`FksProcess::borns`](super::point::FksProcess::borns), over all the flavours it
    /// stands for. Every one is finite, but the partition of the real emission
    /// decides how much of that each Born has. They are independent of each other.
    pub borns: Vec<BornCrossSection>,
    /// The integral of the weight's modulus.
    pub modulus: f64,
    /// The points that asked for a one-loop amplitude, those of discarded iterations
    /// included. One without a value has what is [near](VirtualSample) it instead, or
    /// zero where every point asks, and the errors above do not know of it.
    pub virtual_points: VirtualPoints,
    /// The part of [`lo`](Self::lo) from where the one-loop amplitude has no value.
    pub lo_without_virtual: Estimate,
    pub report: ConvergenceReport,
}

impl<'a> FksIntegrand<'a> {
    /// With a run card's cuts ([`RunCardCuts`]) and its `ptj` as
    /// [`Settings::jet_pt`]. Its energies and scales are not read.
    pub fn new(
        process: &'a FksProcess,
        beams: Beams<'a>,
        scales: Arc<dyn ScaleChoice>,
        alpha_s: Arc<Coupling>,
        settings: Settings,
        rc: &RunCard,
    ) -> Result<Self, FksIntegrandError> {
        let evaluated = process.evaluated();
        let cuts = |legs: &Legs| -> Result<Arc<dyn Observable>, ObservableError> {
            let partons = OutgoingLegs::of(legs, evaluated)?.partons.len();
            Ok(Arc::new(RunCardCuts::compile(
                rc, legs, partons, evaluated,
            )?))
        };
        let settings = Settings {
            jet_pt: rc.float("ptj").max(0.0),
            ..settings
        };
        Self::with_cuts(process, beams, scales, alpha_s, settings, &cuts)
    }

    /// With any infrared-safe observable. It has to require a hard jet for every parton
    /// of the Born.
    pub fn with_cuts(
        process: &'a FksProcess,
        beams: Beams<'a>,
        scales: Arc<dyn ScaleChoice>,
        alpha_s: Arc<Coupling>,
        settings: Settings,
        cuts: &CutsOf,
    ) -> Result<Self, FksIntegrandError> {
        let evaluated = process.evaluated();
        let mut channels = Vec::new();
        let mut draws = Vec::new();
        for (index, born) in process.borns().iter().enumerate() {
            let legs = born.legs();
            let coloured = |leg: usize| is_coloured(legs.pdg()[leg], evaluated.model());
            let want = matches!(beams, Beams::Protons { .. });
            if coloured(0)? != want || coloured(1)? != want {
                return Err(FksIntegrandError::WrongBeams(legs.clone()));
            }
            let observable = cuts(legs)?;
            let born_outgoing = OutgoingLegs::of(legs, evaluated)?;
            let mut real_outgoing = born_outgoing.clone();
            real_outgoing.partons.push(legs.pdg().len());
            let mut push = |map, tau_min| {
                channels.push(FksChannel {
                    born: index,
                    map,
                    tau_min,
                    observable: observable.clone(),
                    born_outgoing: born_outgoing.clone(),
                    real_outgoing: real_outgoing.clone(),
                });
            };
            match &beams {
                Beams::Fixed(beams) => {
                    if legs.pdg().len() != 4 {
                        return Err(FksIntegrandError::NotTwoOutgoing(legs.clone()));
                    }
                    push(0, 0.0);
                    draws.push(Draw::Direction(beams.sqrt_s()));
                }
                Beams::Protons { beams, .. } => {
                    let sqrt_s = beams.sqrt_s();
                    let window = observable.mass_range();
                    let set = born.correlated().diagrams();
                    let draw =
                        BornDraw::new(set, legs, evaluated, sqrt_s, window, settings.jet_pt)?;
                    let least = window[0] + settings.jet_pt * born.outgoing_partons() as f64;
                    for map in 0..draw.channel_count() {
                        let tau_min = (least / sqrt_s).powi(2);
                        push(map, tau_min);
                    }
                    draws.push(Draw::Protons(draw));
                }
            }
        }
        Ok(Self {
            process: process.bind(),
            beams,
            scales,
            alpha_s,
            settings,
            merging: None,
            sector_shares: (process.borns().iter())
                .map(|born| equal_shares(born.sectors().len()))
                .collect(),
            born_grids: None,
            one_loop_ratios: vec![OneLoopRatio::default(); draws.len()],
            draws,
            channels,
            scratch: ThreadLocal::new(),
        })
    }

    /// The part of this multiplicity in a sample merged by FxFx: the
    /// [merging](crate::nlo::fxfx::weights) sets the scales, multiplies the Sudakov
    /// factors, subtracts their first order and cuts, on top of the cuts given before.
    ///
    /// Those should be on the colourless legs alone
    /// ([`ColourlessCuts`](crate::nlo::integrand::observable::ColourlessCuts)), and
    /// [`Settings::jet_pt`] the merging's `ptj`. Of the scale choice only the
    /// Ellis–Sexton scale is used.
    pub fn merged(mut self, merging: Arc<Merging>) -> Self {
        self.merging = Some(merging);
        self
    }

    /// The scales and the Sudakov factor of a configuration that passes the merging cut.
    ///
    /// # Panics
    /// Where the clustering or the quadrature of the exponent fails, which none does at
    /// finite momenta. Leaving the point out would bias the integral silently.
    fn reweighted(
        &self,
        merging: &Merging,
        clustered: Result<Clustered, FxfxError>,
    ) -> Option<Reweighting> {
        let (reweighting, passes) = self.reweighting(merging, clustered, |passes| passes)?;
        passes.then_some(reweighting)
    }

    /// The same whether or not the configuration passes the cut, with the verdict, where
    /// `wanted` of the verdict holds.
    pub(in crate::nlo) fn reweighting(
        &self,
        merging: &Merging,
        clustered: Result<Clustered, FxfxError>,
        wanted: impl FnOnce(bool) -> bool,
    ) -> Option<(Reweighting, bool)> {
        let clustered = clustered.unwrap_or_else(|e| panic!("the clustering of a point: {e}"));
        let passes = clustered.cut.passes;
        wanted(passes).then(|| {
            let reweighting = (merging.reweighting(&clustered, &*self.alpha_s))
                .unwrap_or_else(|e| panic!("the Sudakov factor of a point: {e}"));
            (reweighting, passes)
        })
    }

    pub(in crate::nlo) fn merging(&self) -> Option<&Arc<Merging>> {
        self.merging.as_ref()
    }

    pub fn process(&self) -> &BoundFks<'a> {
        &self.process
    }

    pub(in crate::nlo) fn channels(&self) -> &[FksChannel] {
        &self.channels
    }

    pub(in crate::nlo) fn scale_choice(&self) -> &dyn ScaleChoice {
        self.scales.as_ref()
    }

    /// `α_s(μR)`.
    pub(in crate::nlo) fn alpha_s(&self, mu_r: f64) -> f64 {
        (self.alpha_s)(mu_r)
    }

    pub(in crate::nlo) fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Integrate every channel in one run.
    pub fn integrate(&self, budget: Budget, seed: u64, stop: &StopSignal) -> FksCrossSection {
        let n = self.channels.len();
        let earlier = self.process.virtual_points();
        let (channels, _, report) = integrate_channels(
            self,
            &vec![1.0 / n as f64; n],
            &VegasConfig::new(VEGAS_ALPHA_MAPPED),
            IterationCombination::default(),
            budget,
            BlockAllocation::Neyman,
            seed,
            stop,
        );
        let in_pb = |value: f64, error: f64| Estimate {
            value: value * GEV2_TO_PB,
            error: error * GEV2_TO_PB,
        };
        let of_born = |born: usize, n: usize| {
            let share = report.shares.get(SHARES * born + n);
            share.map_or(Estimate::default(), |s| in_pb(s.integral, s.std_dev))
        };
        let borns = 0..self.draws.len();
        let share = |n: usize| Estimate::sum(borns.clone().map(|born| of_born(born, n)));
        let (lo, correction) = (share(0), share(1));
        let of_channels = |born: Option<usize>| {
            let wanted = self.channels.iter().zip(&channels);
            Estimate::sum(
                wanted
                    .filter(|(channel, _)| born.is_none_or(|b| channel.born == b))
                    .map(|(_, c)| in_pb(c.result.integral, c.result.std_dev)),
            )
        };
        FksCrossSection {
            nlo: of_channels(None),
            borns: (borns.clone())
                .map(|born| BornCrossSection {
                    nlo: of_channels(Some(born)),
                    lo: of_born(born, 0),
                })
                .collect(),
            lo,
            correction,
            parts: Part::ALL.map(|part| share(2 + part as usize)),
            modulus: share(MODULUS).value,
            lo_without_virtual: share(LOST),
            virtual_points: self.process.virtual_points().since(earlier),
            report,
        }
    }

    /// The contributions of the point `u` of a channel that pass the cuts, with their
    /// weights. Their sum is [`value_in_channel`](ChannelIntegrand::value_in_channel).
    pub fn weighted(&self, channel: usize, u: &[f64]) -> Vec<Weighted> {
        let scratch = &mut *self.scratch.get_or_default().borrow_mut();
        self.evaluate(channel, u, scratch);
        scratch.weighted.clone()
    }

    /// The uniforms that the Born of a channel takes.
    pub(in crate::nlo) fn born_ndim(&self, channel: &FksChannel) -> usize {
        self.draws[channel.born].ndim()
    }

    /// The Born of a channel at the first uniforms of `u`.
    ///
    /// The density that a weight is made of is the one of all maps together, without
    /// their grids. So nothing but [`UNGRIDDED_SHARE`] bounds the weight of a point that
    /// the grid of its own map makes rare.
    pub(in crate::nlo) fn draw_born(&self, channel: usize, u: &[f64], aim: Aim) -> DrawnBorn {
        let map = &self.channels[channel];
        let Some(grids) = &self.born_grids else {
            return self.map_born(map, u);
        };
        let grid = &grids[aim as usize][channel];
        let mut of_map = u[..grid.ndim()].to_vec();
        if of_map[0] < UNGRIDDED_SHARE {
            of_map[0] /= UNGRIDDED_SHARE;
        } else {
            let mut of_grid = of_map.clone();
            of_grid[0] = (of_grid[0] - UNGRIDDED_SHARE) / (1.0 - UNGRIDDED_SHARE);
            let _: f64 = grid.draw(&of_grid, &mut of_map);
        }
        let of_grid: f64 = grid.jacobian_factors(&of_map).iter().product();
        let drawn = self.map_born(map, &of_map);
        DrawnBorn {
            measure: drawn.measure / (UNGRIDDED_SHARE + (1.0 - UNGRIDDED_SHARE) / of_grid),
            ..drawn
        }
    }

    /// The Born that the map of a channel makes of `u`.
    fn map_born(&self, channel: &FksChannel, u: &[f64]) -> DrawnBorn {
        match &self.draws[channel.born] {
            Draw::Direction(sqrt_s) => {
                let (momenta, measure) = back_to_back(*sqrt_s, u[0], u[1]);
                DrawnBorn {
                    momenta,
                    fractions: [1.0; 2],
                    measure,
                }
            }
            Draw::Protons(draw) => {
                let drawn = draw.draw(channel.map, u);
                DrawnBorn {
                    momenta: drawn.configuration.momenta,
                    fractions: drawn.configuration.x,
                    measure: drawn.weight,
                }
            }
        }
    }

    /// `f_a(x₁) f_b(x₂)` summed over the copies; their number for colourless beams.
    fn luminosity(&self, copies: &[FlavourMap], incoming: [i64; 2], x: [f64; 2], mu_f: f64) -> f64 {
        let mut of_copies = vec![0.0; copies.len()];
        self.luminosities(copies, incoming, x, mu_f, &mut of_copies);
        of_copies.iter().sum()
    }

    /// `f_a(x₁) f_b(x₂)` of each copy; 1 for colourless beams.
    fn luminosities(
        &self,
        copies: &[FlavourMap],
        incoming: [i64; 2],
        x: [f64; 2],
        mu_f: f64,
        out: &mut [f64],
    ) {
        match self.beams {
            Beams::Fixed(_) => out.fill(1.0),
            Beams::Protons { densities, .. } => {
                // A fraction at its upper limit can round to just above one.
                let x = x.map(|x| x.min(1.0));
                let density = |leg: usize, pdg: i64| {
                    densities.xfx_q2(pdg as i32, x[leg], mu_f * mu_f) / x[leg]
                };
                for (out, copy) in out.iter_mut().zip(copies) {
                    let [a, b] = copy.incoming(incoming);
                    *out = density(0, a) * density(1, b);
                }
            }
        }
    }

    /// How a point takes its one-loop amplitude: a function of the point, so that a
    /// repeated evaluation repeats it.
    pub(in crate::nlo) fn virtual_sample(
        &self,
        born: &BornDrawn,
        q2: f64,
        r_phi: f64,
    ) -> VirtualSample {
        let probability = self.settings.virtual_share;
        if probability >= 1.0 {
            return VirtualSample::Exact;
        }
        let ratio = self.one_loop_ratios[born.born].at(&self.process, born, q2);
        // The digits of the azimuth's uniform below the millionth are as good as another
        // uniform, and no grid adapts to them: one that did would move the points to where
        // the amplitude is evaluated.
        const DIGITS: f64 = (1u32 << 20) as f64;
        if (r_phi * DIGITS).fract() < probability {
            VirtualSample::Corrected { ratio, probability }
        } else {
            VirtualSample::Near { ratio }
        }
    }

    /// The velocity that takes the frame of a point's momenta to the laboratory. It is
    /// the same for the event and the counter-events of one Born.
    pub(in crate::nlo) fn laboratory(&self, fractions: [f64; 2]) -> f64 {
        match self.beams {
            Beams::Fixed(beams) => beams.lab_beta(),
            Beams::Protons { beams, .. } => {
                let [e_1, e_2] = beams.energies();
                let (along, against) = (fractions[0] * e_1, fractions[1] * e_2);
                (along - against) / (along + against)
            }
        }
    }

    fn evaluate(&self, channel: usize, u: &[f64], scratch: &mut Scratch) {
        let Scratch {
            fks,
            at_born,
            at_event,
            contributions,
            weighted,
            lost,
        } = scratch;
        *lost = 0.0;
        weighted.clear();
        contributions.clear();
        let DrawnBorn {
            momenta,
            fractions,
            measure,
        } = self.draw_born(channel, u, Aim::Event);
        let channel = &self.channels[channel];
        let ndim = self.born_ndim(channel);
        if measure == 0.0 {
            return;
        }
        let born = BornDrawn {
            born: channel.born,
            momenta: &momenta,
            fractions,
            measure,
        };
        let beta = self.laboratory(fractions);
        let in_laboratory = |momenta: &[Momentum]| -> Vec<Momentum> {
            momenta.iter().map(|p| boost_z(*p, beta)).collect()
        };

        let at_born = at_born.select(&channel.born_outgoing, &in_laboratory(&momenta));
        let merging = self.merging.as_deref();
        let mut born_passes = channel.observable.accepts(&at_born);
        let s = merging
            .filter(|_| born_passes)
            .and_then(|merging| self.reweighted(merging, merging.born(channel.born, &momenta)));
        born_passes &= merging.is_none() || s.is_some();
        // The coefficients of an event have no logarithm, so without its Born `Q` is free.
        let q2 = if born_passes {
            self.scales.ellis_sexton(&at_born).powi(2)
        } else {
            1.0
        };
        let [r_xi, r_y, r_phi, pick] = [0, 1, 2, 3].map(|n| u[ndim + n]);
        let parameters = &self.settings.subtraction;
        let value = born_passes.then(|| {
            let value = self.process.born_value(&born, fks);
            let sample = self.virtual_sample(&born, q2, r_phi);
            let has_value = (self.process).born_terms_sampled(
                &born,
                &value,
                parameters,
                q2,
                sample,
                contributions,
            );
            if !has_value {
                *lost = sample.points_for_one();
            }
            if let Some(s) = &s {
                subtract_first_order(contributions.iter_mut(), &s.sudakov);
            }
            value
        });

        let term = &self.process.process().borns()[channel.born];
        let n = term.sectors().len();
        let drawn = |sector: usize, probability: f64| {
            let j = term.sectors()[sector].sector().j;
            let ([r_xi, r_y], slope) = match self.beams {
                Beams::Protons { .. } if j < 2 && self.settings.beam_draw => {
                    from_a_beam([r_xi, r_y], fractions[j])
                }
                _ => ([r_xi, r_y], 1.0),
            };
            SectorDrawn {
                sector,
                probability: probability / slope,
                radiation: [r_xi, r_y, r_phi],
                tau_min: channel.tau_min,
            }
        };
        let (sectors, probability) = match self.settings.sectors {
            SectorChoice::Draw => {
                let shares = &self.sector_shares[channel.born];
                let one = drawn_share(shares, pick);
                (one..(one + 1).min(n), shares.get(one).map_or(1.0, |s| *s))
            }
            SectorChoice::Sum => (0..n, 1.0),
        };
        let cut = self.settings.technical_cut;
        let resolved = |drawn: &SectorDrawn| {
            let [r_xi, r_y, _] = drawn.radiation;
            r_xi * r_xi >= cut && r_y * r_y >= cut
        };
        // The scales and the Sudakov factor of each contribution.
        let on_born = |c: &Contribution| match merging {
            Some(_) => PointReweighting { s, h: None }.of(Role::from(c.term)),
            None => (self.scales.scales(c.term, &at_born), 1.0),
        };
        let mut reweighted: Vec<(Scales, f64)> = contributions.iter().map(on_born).collect();
        let sectors = sectors.map(|sector| drawn(sector, probability));
        for drawn in sectors.filter(resolved) {
            let kinematics = self.process.kinematics(&born, &drawn);
            let of_the_event = kinematics.event.as_ref().and_then(|event| {
                let momenta = in_laboratory(&event.real.momenta);
                let point = at_event.select(&channel.real_outgoing, &momenta);
                if !channel.observable.accepts(&point) {
                    return None;
                }
                let Some(merging) = merging else {
                    return Some((self.scales.scales(Term::Event, &point), 1.0));
                };
                let real = &event.real.momenta;
                let h =
                    self.reweighted(merging, merging.event(channel.born, drawn.sector, real))?;
                Some(PointReweighting { s, h: Some(h) }.of(Role::Real))
            });
            let needed = Needed {
                event: of_the_event.is_some(),
                counter_events: value.is_some(),
            };
            self.process.sector_terms(
                &born,
                value.as_ref(),
                &drawn,
                &kinematics,
                needed,
                parameters,
                q2,
                fks,
                contributions,
            );
            reweighted.extend(contributions[reweighted.len()..].iter().map(|c| {
                match (c.term, of_the_event) {
                    (Term::Event, Some(event)) => event,
                    _ => on_born(c),
                }
            }));
        }

        let mut weigher = Weigher::new(term.copies());
        weighted.extend(contributions.iter().zip(reweighted).map(|(c, at)| {
            let (scales, sudakov) = at;
            let mut contribution = *c;
            contribution.coefficients = c.coefficients * sudakov;
            Weighted {
                contribution,
                scales,
                weight: weigher.weight(self, &contribution, scales, q2),
            }
        }));
    }
}

pub(in crate::nlo) fn equal_shares(n: usize) -> Vec<f64> {
    vec![1.0 / n as f64; n]
}

/// The one of `shares`, which add up to one, that the uniform `pick` falls into.
pub(in crate::nlo) fn drawn_share(shares: &[f64], mut pick: f64) -> usize {
    let found = shares.iter().position(|share| {
        pick -= share;
        pick < 0.0
    });
    found.unwrap_or(shares.len().saturating_sub(1))
}

/// The uniforms of `ξ̂` and of `y` for an emission from a parton of the proton with the
/// Born fraction `x`, as functions of two others, and the determinant of their derivatives.
///
/// The recoil against a collinear emission moves the jets by the order of `√(1 − y)`, so
/// that is the probability that a cut keeps the event and not its counter-events, or these
/// alone. What it keeps grows as `1/(1 − y)`. With `1 − y` the square of a uniform the
/// variance of such points diverges, logarithmically; with a higher power it does not.
///
/// The counter-events of an emission near the beam grow like that too, until its angle is
/// well below that of the most forward parton of the Born, which can be 0.01. A weight
/// there goes as the inverse of `v`, and the power sets how small `v` is.
pub(in crate::nlo) fn from_a_beam([u, v]: [f64; 2], x: f64) -> ([f64; 2], f64) {
    const POWER: f64 = 2.5;
    let (r_xi, slope) = towards_the_endpoint(u, x);
    let r_y = v.powf(POWER);
    ([r_xi, r_y], slope * POWER * v.powf(POWER - 1.0))
}

/// The uniform of `ξ̂`, whose square it is, as a function of another uniform `u`, and its
/// derivative, for an emission from a parton of the proton with the Born fraction `x`.
///
/// `ln(1 − ξ)` at `y = 1` goes as `u²` from 0 to its end at `ln x`. The densities and the
/// splitting to a gluon grow towards small `1 − ξ`, over all the orders of magnitude down
/// to `x`, which a uniform in `√ξ̂` leaves to its last few per cent.
fn towards_the_endpoint(u: f64, x: f64) -> (f64, f64) {
    let range = -x.ln();
    if u <= 0.0 || range <= 0.0 {
        return (u, 1.0);
    }
    let xi_hat = (-range * u * u).exp_m1() / (-range).exp_m1();
    let slope = 2.0 * u * range * (-range * u * u).exp() / -(-range).exp_m1();
    let r = xi_hat.sqrt();
    (r, slope / (2.0 * r))
}

/// Two massless legs in the direction of two uniforms, with
/// `dΦ₂ = d cos θ dφ/(32π²)` per unit of them; incoming legs first.
fn back_to_back(sqrt_s: f64, u: f64, v: f64) -> (Vec<Momentum>, f64) {
    let half = 0.5 * sqrt_s;
    let cos = 2.0 * u - 1.0;
    let sin = 2.0 * (u * (1.0 - u)).sqrt();
    let (sin_phi, cos_phi) = (2.0 * PI * v).sin_cos();
    let (x, y, z) = (half * sin * cos_phi, half * sin * sin_phi, half * cos);
    let momenta = vec![
        Momentum::new(half, 0.0, 0.0, half),
        Momentum::new(half, 0.0, 0.0, -half),
        Momentum::new(half, x, y, z),
        Momentum::new(half, -x, -y, -z),
    ];
    (momenta, 1.0 / (8.0 * PI))
}

impl ChannelIntegrand for FksIntegrand<'_> {
    fn channel_count(&self) -> usize {
        self.channels.len()
    }

    fn channel_grid_ndim(&self, channel: usize) -> usize {
        self.draws[self.channels[channel].born].ndim() + EMISSION_NDIM
    }

    fn coordinate_roles(&self, channel: usize) -> Vec<CoordRole> {
        let channel = &self.channels[channel];
        let mut roles = match &self.draws[channel.born] {
            Draw::Direction(_) => vec![CoordRole::Polar, CoordRole::Azimuth],
            Draw::Protons(draw) => draw.roles(channel.map),
        };
        roles.extend([CoordRole::Flat; EMISSION_NDIM]);
        roles
    }

    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        self.shares(channel, u).0
    }

    fn share_count(&self) -> usize {
        SHARES * self.draws.len()
    }

    /// Every Born has [`SHARES`] of its own.
    fn share_window(&self, channel: usize) -> Range<usize> {
        let first = SHARES * self.channels[channel].born;
        first..first + SHARES
    }

    fn value_in_channel_shared(&self, channel: usize, u: &[f64], shares: &mut [f64]) -> f64 {
        let (value, sums) = self.shares(channel, u);
        for (share, sum) in shares[self.share_window(channel)].iter_mut().zip(sums) {
            *share += sum;
        }
        value
    }
}

impl FksIntegrand<'_> {
    /// The value and its shares. The first two, the Born and the correction to it, are the
    /// split of the value; the others read the same point once more.
    fn shares(&self, channel: usize, u: &[f64]) -> (f64, [f64; SHARES]) {
        let scratch = &mut *self.scratch.get_or_default().borrow_mut();
        self.evaluate(channel, u, scratch);
        let mut sums = [0.0; SHARES];
        for w in &scratch.weighted {
            match Part::of(w.contribution.term) {
                None => sums[0] += w.weight,
                Some(part) => {
                    sums[1] += w.weight;
                    sums[2 + part as usize] += w.weight;
                }
            }
        }
        let value = sums[0] + sums[1];
        sums[MODULUS] = value.abs();
        sums[LOST] = sums[0] * scratch.lost;
        (value, sums)
    }
}
