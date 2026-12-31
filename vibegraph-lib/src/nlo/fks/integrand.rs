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
use std::sync::Arc;

use thiserror::Error;
use thread_local::ThreadLocal;

use super::limits::Subtraction;
use super::point::{
    BornDrawn, BoundFks, Contribution, FksProcess, FksScratch, Needed, SectorDrawn, Term,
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
use crate::nlo::integrand::Estimate;
use crate::nlo::subtraction::{is_coloured, Legs, SubtractionError};
use crate::pdf::PdfMember;
use crate::phasespace::GEV2_TO_PB;
use crate::proton::ProtonBeams;
use crate::runcard::RunCard;
use crate::sampler::CoordRole;
use crate::unweight::ChannelIntegrand;
use crate::vegas::{IterationCombination, VegasConfig};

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
    /// One, picked with equal probabilities by a uniform of its own, to which the
    /// integrator's grid adapts.
    #[default]
    Draw,
    /// All of them, at the same radiation variables.
    Sum,
}

/// How a cross section is computed. The defaults are aMC@NLO's subtraction, and no jet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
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
}

/// How a channel draws its Born.
pub(in crate::nlo) enum Draw {
    /// The direction of the first of two outgoing legs, at this energy.
    Direction(f64),
    Protons(Arc<BornDraw>),
}

impl Draw {
    pub(in crate::nlo) fn ndim(&self) -> usize {
        match self {
            Self::Direction(_) => 2,
            Self::Protons(draw) => draw.ndim(),
        }
    }
}

/// One Born, drawn by one of its phase-space maps.
pub(in crate::nlo) struct FksChannel {
    pub born: usize,
    pub draw: Draw,
    /// Of `draw`.
    map: usize,
    pub tau_min: f64,
    pub observable: Arc<dyn Observable>,
    pub born_outgoing: OutgoingLegs,
    /// Of every real process of the Born: the Born's legs and one more parton.
    pub real_outgoing: OutgoingLegs,
}

impl FksChannel {
    /// The Born at the first uniforms of `u`.
    pub(in crate::nlo) fn born(&self, u: &[f64]) -> DrawnBorn {
        match &self.draw {
            Draw::Direction(sqrt_s) => {
                let (momenta, measure) = back_to_back(*sqrt_s, u[0], u[1]);
                DrawnBorn {
                    momenta,
                    fractions: [1.0; 2],
                    measure,
                }
            }
            Draw::Protons(draw) => {
                let drawn = draw.draw(self.map, u);
                DrawnBorn {
                    momenta: drawn.configuration.momenta,
                    fractions: drawn.configuration.x,
                    measure: drawn.weight,
                }
            }
        }
    }
}

/// A Born configuration that a channel drew.
pub(in crate::nlo) struct DrawnBorn {
    pub momenta: Vec<Momentum>,
    pub fractions: [f64; 2],
    /// Of [`BornDrawn::measure`]; zero outside of phase space.
    pub measure: f64,
}

/// Turns the contributions of a point into weights. Those of one configuration follow
/// each other, and share their densities and coupling.
#[derive(Default)]
pub(in crate::nlo) struct Weigher {
    densities: Option<([i64; 2], [f64; 2], f64, f64)>,
    coupling: Option<(f64, f64)>,
}

impl Weigher {
    /// The weight of `c` at `scales`, GeV⁻², with `q2` the square of the Ellis–Sexton
    /// scale its coefficients are for.
    pub fn weight(
        &mut self,
        integrand: &FksIntegrand,
        c: &Contribution,
        scales: Scales,
        q2: f64,
    ) -> f64 {
        let luminosity = match self.densities {
            Some((incoming, x, mu_f, l))
                if (incoming, x, mu_f) == (c.incoming, c.fractions, scales.mu_f) =>
            {
                l
            }
            _ => integrand.luminosity(c.incoming, c.fractions, scales.mu_f),
        };
        self.densities = Some((c.incoming, c.fractions, scales.mu_f, luminosity));
        let g2 = match self.coupling {
            Some((mu_r, g2)) if mu_r == scales.mu_r => g2,
            _ => 4.0 * PI * (integrand.alpha_s)(scales.mu_r),
        };
        self.coupling = Some((scales.mu_r, g2));
        let coefficient =
            c.coefficients
                .at(scales.mu_r * scales.mu_r, scales.mu_f * scales.mu_f, q2);
        coefficient * g2.powi((c.coupling_power / 2) as i32) * luminosity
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
    channels: Vec<FksChannel>,
    scratch: ThreadLocal<RefCell<Scratch>>,
}

/// The cuts of a Born of a process.
pub type CutsOf<'a> = dyn Fn(&Legs) -> Result<Arc<dyn Observable>, ObservableError> + 'a;

/// The integral of the weight, pb.
#[derive(Clone, Debug)]
pub struct FksCrossSection {
    pub nlo: Estimate,
    /// Of the same points as [`nlo`](Self::nlo).
    pub lo: Estimate,
    /// `σ_NLO − σ_LO`, of the same points too.
    pub correction: Estimate,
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
            let mut push = |draw, map, tau_min| {
                channels.push(FksChannel {
                    born: index,
                    draw,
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
                    push(Draw::Direction(beams.sqrt_s()), 0, 0.0);
                }
                Beams::Protons { beams, .. } => {
                    let sqrt_s = beams.sqrt_s();
                    let window = observable.mass_range();
                    let set = born.correlated().diagrams();
                    let draw = Arc::new(BornDraw::new(
                        set,
                        legs,
                        evaluated,
                        sqrt_s,
                        window,
                        settings.jet_pt,
                    )?);
                    let least = window[0] + settings.jet_pt * born.outgoing_partons() as f64;
                    for map in 0..draw.channel_count() {
                        let tau_min = (least / sqrt_s).powi(2);
                        push(Draw::Protons(draw.clone()), map, tau_min);
                    }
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
        let share = |n: usize| {
            let share = report.shares.get(n);
            share.map_or(Estimate::default(), |s| in_pb(s.integral, s.std_dev))
        };
        let (lo, correction) = (share(0), share(1));
        FksCrossSection {
            nlo: Estimate::sum(
                channels
                    .iter()
                    .map(|c| in_pb(c.result.integral, c.result.std_dev)),
            ),
            lo,
            correction,
            report,
        }
    }

    /// The contributions of the point `u` of a channel that pass the cuts, with their
    /// weights. Their sum is [`value_in_channel`](ChannelIntegrand::value_in_channel).
    pub fn weighted(&self, channel: usize, u: &[f64]) -> Vec<Weighted> {
        let scratch = &mut *self.scratch.get_or_default().borrow_mut();
        self.evaluate(&self.channels[channel], u, scratch);
        scratch.weighted.clone()
    }

    /// `f_a(x₁) f_b(x₂)`; 1 for colourless beams.
    fn luminosity(&self, incoming: [i64; 2], x: [f64; 2], mu_f: f64) -> f64 {
        match self.beams {
            Beams::Fixed(_) => 1.0,
            Beams::Protons { densities, .. } => {
                let density = |leg: usize| {
                    // A fraction at its upper limit can round to just above one.
                    let x = x[leg].min(1.0);
                    densities.xfx_q2(incoming[leg] as i32, x, mu_f * mu_f) / x
                };
                density(0) * density(1)
            }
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

    fn evaluate(&self, channel: &FksChannel, u: &[f64], scratch: &mut Scratch) {
        let Scratch {
            fks,
            at_born,
            at_event,
            contributions,
            weighted,
        } = scratch;
        weighted.clear();
        contributions.clear();
        let ndim = channel.draw.ndim();
        let DrawnBorn {
            momenta,
            fractions,
            measure,
        } = channel.born(u);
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
        let parameters = &self.settings.subtraction;
        let value = born_passes.then(|| {
            let value = self.process.born_value(&born, fks);
            self.process
                .born_terms(&born, &value, parameters, q2, contributions);
            if let Some(s) = &s {
                subtract_first_order(contributions.iter_mut(), &s.sudakov);
            }
            value
        });

        let [r_xi, r_y, r_phi, pick] = [0, 1, 2, 3].map(|n| u[ndim + n]);
        let n = self.process.process().borns()[channel.born].sectors().len();
        let drawn = |sector: usize, probability: f64| SectorDrawn {
            sector,
            probability,
            radiation: [r_xi, r_y, r_phi],
            tau_min: channel.tau_min,
        };
        let (sectors, probability) = match self.settings.sectors {
            SectorChoice::Draw => {
                let one = ((pick * n as f64) as usize).min(n.saturating_sub(1));
                (one..(one + 1).min(n), 1.0 / n as f64)
            }
            SectorChoice::Sum => (0..n, 1.0),
        };
        let cut = self.settings.technical_cut;
        let resolved = r_xi * r_xi >= cut && r_y * r_y >= cut;
        // The scales and the Sudakov factor of each contribution.
        let on_born = |c: &Contribution| match merging {
            Some(_) => PointReweighting { s, h: None }.of(Role::from(c.term)),
            None => (self.scales.scales(c.term, &at_born), 1.0),
        };
        let mut reweighted: Vec<(Scales, f64)> = contributions.iter().map(on_born).collect();
        for sector in sectors.filter(|_| resolved) {
            let drawn = drawn(sector, probability);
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
                let h = self.reweighted(merging, merging.event(channel.born, sector, real))?;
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

        let mut weigher = Weigher::default();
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
        self.channels[channel].draw.ndim() + EMISSION_NDIM
    }

    fn coordinate_roles(&self, channel: usize) -> Vec<CoordRole> {
        let channel = &self.channels[channel];
        let mut roles = match &channel.draw {
            Draw::Direction(_) => vec![CoordRole::Polar, CoordRole::Azimuth],
            Draw::Protons(draw) => draw.roles(channel.map),
        };
        roles.extend([CoordRole::Flat; EMISSION_NDIM]);
        roles
    }

    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        let mut shares = [0.0; 2];
        self.value_in_channel_shared(channel, u, &mut shares)
    }

    /// The Born, and the correction to it.
    fn share_count(&self) -> usize {
        2
    }

    fn value_in_channel_shared(&self, channel: usize, u: &[f64], shares: &mut [f64]) -> f64 {
        let scratch = &mut *self.scratch.get_or_default().borrow_mut();
        self.evaluate(&self.channels[channel], u, scratch);
        let mut sums = [0.0; 2];
        for w in &scratch.weighted {
            sums[usize::from(w.contribution.term != Term::Born)] += w.weight;
        }
        for (share, sum) in shares.iter_mut().zip(sums) {
            *share += sum;
        }
        sums[0] + sums[1]
    }
}
