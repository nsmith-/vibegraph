//! The next-to-leading-order cross section as an integrand.
//!
//! At fixed scales,
//!
//! ```text
//! σ_NLO = ∫_m [ B + (V + ⟨I⟩)|_finite ] J_m
//!       + ∫_m ∫dx ⟨K + P⟩(x) J_m
//!       + ∫_{m+1} [ R J_{m+1} − Σ_d D_d J_m(mapped_d) ]
//! ```
//!
//! (equations `sNLOppfin`, `NLOppm`, `NLOppx`; `meefin` without incoming partons, when
//! the second line is absent), each folded with the parton densities. The [`Part`]s are
//! integrated as separate channels of one run and reported separately: each has its own
//! size, sign and expected error, and an error that compensates between them does not
//! show in their sum.
//!
//! * [`process`] expands a Born process and evaluates single points; it does not know
//!   the beams.
//! * [`observable`] is what a point is counted by: cuts on colour singlets and on jets.
//! * [`run_card`] is what a run card must say, and all that it may not.
//! * [`emission_map`] samples the real emission through the dipoles' variables.
//! * [`FixedBeamNlo`] puts them behind [`ChannelIntegrand`] for two colourless beams,
//!   [`proton::ProtonNlo`] for two protons.
//!
//! Equation labels are those of the LaTeX source of hep-ph/9605323.

pub(crate) mod emission_map;
pub mod observable;
pub mod process;
pub mod proton;
pub mod run_card;

use std::cell::RefCell;
use std::f64::consts::PI;
use std::fmt;
use std::sync::Arc;

use thiserror::Error;
use thread_local::ThreadLocal;

use self::emission_map::FinalFinalChannel;
use self::observable::{JetCuts, Observable, ObservableError, RunCardCuts};
use self::process::{
    BoundProcess, NloError, NloProcess, PointScratch, Renormalisation, VirtualPoints,
};
use super::dipole::cut::DipoleCut;
use super::subtraction::Legs;
use crate::budget::{integrate_channels, BlockAllocation, Budget, ConvergenceReport, StopSignal};
use crate::diagrams::resolve::particle_by_pdg;
use crate::diagrams::DiagramSet;
use crate::hadronic::{
    boost_z, channel_diagrams, iteration_totals, ChannelIntegration, FixedBeams, ShareResult,
    VEGAS_ALPHA_MAPPED,
};
use crate::helas::repr::lorentz::LorentzVector;
use crate::phasespace::channel::{Channel, MultiChannel};
use crate::phasespace::diagram_channel::DiagramChannel;
use crate::phasespace::GEV2_TO_PB;
use crate::runcard::RunCard;
use crate::sampler::CoordRole;
use crate::ufo::EvaluatedModel;
use crate::unweight::ChannelIntegrand;
use crate::vegas::{chi2_per_dof_about, IterationCombination, VegasConfig};

type Momentum = LorentzVector<f64>;

/// A separately integrated and reported piece of `σ_NLO`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// `B`: the leading-order cross section.
    Born,
    /// The finite `V + ⟨I⟩` at Born kinematics.
    OneLoop,
    /// `R − ΣD` at real-emission kinematics.
    Real,
    /// `⟨K + P⟩` at Born kinematics: what the parton densities' MS-bar collinear
    /// counterterm leaves of the initial-state dipoles. Zero without incoming partons.
    Collinear,
}

impl Part {
    pub const ALL: [Part; 4] = [Part::Born, Part::OneLoop, Part::Real, Part::Collinear];
}

impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Part::Born => "B",
            Part::OneLoop => "V + I",
            Part::Real => "R - sum D",
            Part::Collinear => "K + P",
        })
    }
}

/// A cross section and its error, in pb.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Estimate {
    pub value: f64,
    pub error: f64,
}

impl Estimate {
    /// The sum of independent estimates.
    pub fn sum(terms: impl IntoIterator<Item = Self>) -> Self {
        let (value, variance) = terms.into_iter().fold((0.0, 0.0), |(value, variance), t| {
            (value + t.value, variance + t.error * t.error)
        });
        Self {
            value,
            error: variance.sqrt(),
        }
    }
}

/// One [`Part`] summed over its subprocesses.
#[derive(Clone, Copy, Debug)]
pub struct PartResult {
    pub part: Part,
    pub sigma: Estimate,
    /// `Σ|w|`: the integral of the modulus, pb.
    pub modulus: f64,
    /// Whether the kept iterations of the part agree with each other.
    pub chi2_per_dof: Option<f64>,
}

/// One part of one subprocess.
#[derive(Clone, Debug)]
pub struct Term {
    pub part: Part,
    pub subprocess: Legs,
    pub sigma: Estimate,
}

/// A completed next-to-leading-order integration.
///
/// Its numbers mean something only if [`ConvergenceReport::kept_iterations`] of
/// `report` is not zero.
#[derive(Clone, Debug)]
pub struct NloCrossSection {
    /// In the order of [`Part::ALL`].
    pub parts: [PartResult; Part::ALL.len()],
    /// The same split by subprocess.
    pub terms: Vec<Term>,
    /// The points of [`Part::OneLoop`], those of discarded iterations included. One without
    /// a value counts as zero in the sums above, whose errors do not know what it left out.
    pub virtual_points: VirtualPoints,
    pub report: ConvergenceReport,
}

impl NloCrossSection {
    pub fn part(&self, part: Part) -> &PartResult {
        &self.parts[part as usize]
    }

    /// `σ_LO`.
    pub fn lo(&self) -> Estimate {
        self.part(Part::Born).sigma
    }

    /// The Born-kinematics part, `B + V + ⟨I⟩ + ⟨K + P⟩`.
    pub fn born_kinematics(&self) -> Estimate {
        Estimate::sum(
            [Part::Born, Part::OneLoop, Part::Collinear].map(|part| self.part(part).sigma),
        )
    }

    /// `σ_NLO − σ_LO`.
    pub fn correction(&self) -> Estimate {
        self.correction_of(|_| true)
    }

    /// The part of [`correction`](Self::correction) from the subprocesses `select`
    /// accepts. The two incoming legs of a term's [`Legs`] are the partons drawn from
    /// the beams, in the collinear part too, so the initial states separate.
    pub fn correction_of(&self, select: impl Fn(&Legs) -> bool) -> Estimate {
        Estimate::sum(
            self.terms
                .iter()
                .filter(|t| t.part != Part::Born && select(&t.subprocess))
                .map(|t| t.sigma),
        )
    }

    /// `σ_NLO`.
    pub fn nlo(&self) -> Estimate {
        Estimate::sum(self.parts.iter().map(|p| p.sigma))
    }

    /// `σ_NLO/σ_LO`. The parts are independent samples, so only the correction
    /// carries the error of the ratio.
    pub fn k_factor(&self) -> Estimate {
        let lo = self.lo();
        let correction = self.correction();
        let ratio = correction.value / lo.value;
        Estimate {
            value: 1.0 + ratio,
            error: (correction.error / lo.value).hypot(ratio * lo.error / lo.value),
        }
    }

    /// Collect a run of [`integrate_channels`] whose channel `j` samples the part and
    /// subprocess `labels[j]` and splits its value over the shares of
    /// [`split_by_sign`].
    pub(crate) fn collect(
        labels: &[(Part, Legs)],
        channels: &[ChannelIntegration],
        virtual_points: VirtualPoints,
        report: ConvergenceReport,
    ) -> Self {
        let estimate = |c: &ChannelIntegration| Estimate {
            value: c.result.integral * GEV2_TO_PB,
            error: c.result.std_dev * GEV2_TO_PB,
        };
        let mut terms: Vec<Term> = Vec::new();
        for ((part, legs), channel) in labels.iter().zip(channels) {
            let sigma = estimate(channel);
            match terms
                .iter_mut()
                .find(|t| t.part == *part && t.subprocess == *legs)
            {
                Some(term) => term.sigma = Estimate::sum([term.sigma, sigma]),
                None => terms.push(Term {
                    part: *part,
                    subprocess: legs.clone(),
                    sigma,
                }),
            }
        }
        let modulus = |part: Part| {
            let share = |k: usize| {
                report
                    .shares
                    .get(k)
                    .map_or(0.0, |s: &ShareResult| s.integral)
            };
            (share(2 * part as usize) - share(2 * part as usize + 1)) * GEV2_TO_PB
        };
        let parts = Part::ALL.map(|part| {
            let own = || {
                labels
                    .iter()
                    .zip(channels)
                    .filter(move |((p, _), _)| *p == part)
                    .map(|(_, c)| c)
            };
            let totals = iteration_totals(own().map(|c| c.kept.as_slice()));
            let center = own().map(|c| c.result.integral).sum();
            PartResult {
                part,
                sigma: Estimate::sum(own().map(estimate)),
                modulus: modulus(part),
                chi2_per_dof: chi2_per_dof_about(&totals, center),
            }
        });
        Self {
            parts,
            terms,
            virtual_points,
            report,
        }
    }
}

/// Integrate every channel of `integrand`, which evaluates `process`, in one run and
/// collect the parts, `labels` naming each channel's.
fn integrate_labelled(
    integrand: &(impl ChannelIntegrand + Sync),
    process: &BoundProcess,
    labels: &[(Part, Legs)],
    budget: Budget,
    seed: u64,
    stop: &StopSignal,
) -> NloCrossSection {
    let n = labels.len();
    let earlier = process.virtual_points();
    let (channels, _, report) = integrate_channels(
        integrand,
        &vec![1.0 / n as f64; n],
        &VegasConfig::new(VEGAS_ALPHA_MAPPED),
        IterationCombination::default(),
        budget,
        BlockAllocation::Neyman,
        seed,
        stop,
    );
    let virtual_points = process.virtual_points().since(earlier);
    NloCrossSection::collect(labels, &channels, virtual_points, report)
}

/// The number of shares of [`split_by_sign`].
pub(crate) const SIGN_SHARES: usize = 2 * Part::ALL.len();

/// Add `value` to the share of its part and sign: the positive share of part `p` is
/// `2p`, the negative one `2p + 1`. Their integrals differ by the part's `∫|w|`.
pub(crate) fn split_by_sign(part: Part, value: f64, shares: &mut [f64]) {
    if value != 0.0 {
        shares[2 * part as usize + usize::from(value < 0.0)] += value;
    }
}

/// Why a fixed-beam calculation cannot be set up.
#[derive(Debug, Error)]
pub enum FixedBeamError {
    /// Radiation off an incoming parton needs parton densities to absorb its
    /// collinear singularity.
    #[error(
        "'{0}' has a coloured beam; at next-to-leading order its collinear singularity needs \
         parton densities"
    )]
    ColouredBeam(Legs),
    /// A quark and an antiquark cannot be soft or collinear at a fixed energy; with a third
    /// parton some pair can, unless a cut asks for as many jets as there are partons.
    #[error(
        "'{0}' has more than two outgoing partons, so its leading-order cross section diverges \
         without a cut on jets; set ptj to a positive value, with jetalgo and jetradius"
    )]
    UnresolvedPartons(Legs),
    #[error(transparent)]
    Process(#[from] NloError),
    #[error(transparent)]
    Observable(#[from] ObservableError),
}

/// The observable of each subprocess, real ones included.
pub type ObservableOf<'a> = dyn Fn(&Legs) -> Result<Arc<dyn Observable>, ObservableError> + 'a;

/// One integration channel: a map of one phase space, for one part of one
/// subprocess.
struct NloChannel {
    part: Part,
    /// Index into [`BoundProcess::born`] or [`BoundProcess::real`].
    subprocess: usize,
    map: Arc<MultiChannel<f64>>,
    /// Which of the map's channels draws the points.
    draw: usize,
    /// Flux, average and `(2π)^{4−3n}`.
    factor: f64,
    observable: Arc<dyn Observable>,
}

/// `σ_NLO` of a process with two colourless beams at fixed energies, sampled per
/// channel.
///
/// Every subprocess has its own channels, one per phase-space map and part. The Born
/// maps follow the Born's own diagrams; the real-emission ones are each dipole's
/// emission on top of them ([`FinalFinalChannel`]).
pub struct FixedBeamNlo<'a> {
    process: BoundProcess<'a>,
    incoming: [Momentum; 2],
    /// Velocity along `z` from the centre of mass, where the maps draw, to the
    /// laboratory.
    lab_beta: f64,
    channels: Vec<NloChannel>,
    scratch: ThreadLocal<RefCell<PointScratch>>,
}

impl<'a> FixedBeamNlo<'a> {
    /// `rc` supplies the cuts, which may act on colourless legs and on jets
    /// ([`RunCardCuts`]). A Born of more than two outgoing partons needs a cut on jets.
    /// Energies and scales of the card are not read: they are `beams`
    /// and `renormalisation`.
    pub fn new(
        process: &'a NloProcess,
        beams: FixedBeams,
        renormalisation: Renormalisation,
        rc: &RunCard,
    ) -> Result<Self, FixedBeamError> {
        let evaluated = process.evaluated();
        let jets = JetCuts::from_card(rc).map_err(ObservableError::from)?;
        if jets.is_none() {
            for born in process.born() {
                let legs = born.legs();
                if process.born_partons(legs) > 2 {
                    return Err(FixedBeamError::UnresolvedPartons(legs.clone()));
                }
            }
        }
        Self::with_observables(process, beams, renormalisation, &|legs| {
            let partons = process.born_partons(legs);
            Ok(Arc::new(RunCardCuts::compile(
                rc, legs, partons, evaluated,
            )?))
        })
    }

    /// With any observable in place of a card's cuts.
    pub fn with_observables(
        process: &'a NloProcess,
        beams: FixedBeams,
        renormalisation: Renormalisation,
        observable: &ObservableOf,
    ) -> Result<Self, FixedBeamError> {
        let evaluated = process.evaluated();
        let sqrt_s = beams.sqrt_s();
        let bound = process.bind(renormalisation)?;
        let mut channels = Vec::new();
        for (subprocess, born) in process.born().iter().enumerate() {
            let legs = born.legs();
            refuse_coloured_beams(legs, evaluated)?;
            let map = Arc::new(MultiChannel::uniform(
                born_maps(born.correlated().diagrams(), evaluated, sqrt_s)
                    .into_iter()
                    .map(|c| Box::new(c) as Box<dyn Channel<f64>>)
                    .collect(),
            ));
            let observable = observable(legs)?;
            for part in [Part::Born, Part::OneLoop] {
                for draw in 0..map.alphas().len() {
                    channels.push(NloChannel {
                        part,
                        subprocess,
                        map: map.clone(),
                        draw,
                        factor: cross_section_factor(legs, born.average(), &beams),
                        observable: observable.clone(),
                    });
                }
            }
        }
        for (subprocess, term) in process.real().iter().enumerate() {
            let legs = term.legs();
            let mut maps: Vec<Box<dyn Channel<f64>>> = Vec::new();
            for (n, dipole) in term.subprocess().dipoles().iter().enumerate() {
                let diagrams = term.subprocess().born_of(n).diagrams();
                for born in born_maps(diagrams, evaluated, sqrt_s) {
                    let map = FinalFinalChannel::new(dipole, Box::new(born))
                        .expect("without coloured beams every dipole is final-final");
                    maps.push(Box::new(map));
                }
            }
            let map = Arc::new(MultiChannel::uniform(maps));
            let observable = observable(legs)?;
            for draw in 0..map.alphas().len() {
                channels.push(NloChannel {
                    part: Part::Real,
                    subprocess,
                    map: map.clone(),
                    draw,
                    factor: cross_section_factor(legs, term.average(), &beams),
                    observable: observable.clone(),
                });
            }
        }
        Ok(Self {
            process: bound,
            incoming: beams.momenta(),
            lab_beta: beams.lab_beta(),
            channels,
            scratch: ThreadLocal::new(),
        })
    }

    /// Replace the [technical cut](process::TECHNICAL_CUT) of the real part.
    pub fn set_technical_cut(&mut self, fraction: f64) {
        for real in &mut self.process.real {
            real.set_technical_cut(fraction);
        }
    }

    /// Restrict the dipoles' phase space, and their integrals with it. `σ_NLO` does
    /// not depend on it; how it is shared between the one-loop and real parts does.
    pub fn set_dipole_cut(&mut self, cut: DipoleCut) {
        self.process.set_dipole_cut(cut);
    }

    /// Integrate every part in one run. The result is in pb.
    pub fn integrate(&self, budget: Budget, seed: u64, stop: &StopSignal) -> NloCrossSection {
        integrate_labelled(self, &self.process, &self.labels(), budget, seed, stop)
    }

    /// The part and the subprocess of every channel.
    fn labels(&self) -> Vec<(Part, Legs)> {
        self.channels
            .iter()
            .map(|c| {
                let legs = match c.part {
                    Part::Born | Part::OneLoop => {
                        self.process.born[c.subprocess].subprocess().legs()
                    }
                    Part::Real => self.process.real[c.subprocess].term().legs(),
                    Part::Collinear => unreachable!("colourless beams"),
                };
                (c.part, legs.clone())
            })
            .collect()
    }
}

/// The distinct maps of a Born phase space among the integration configurations of
/// its diagrams. A photon and a `Z` in the same place at fixed energy, say, are one
/// map.
fn born_maps(
    set: &DiagramSet,
    evaluated: &EvaluatedModel,
    sqrt_s: f64,
) -> Vec<DiagramChannel<f64>> {
    let mut maps: Vec<DiagramChannel<f64>> = Vec::new();
    for diagram in channel_diagrams(&set.diagrams, evaluated) {
        let map = DiagramChannel::from_diagram(diagram, evaluated, sqrt_s);
        if maps.iter().all(|known| known.map_key() != map.map_key()) {
            maps.push(map);
        }
    }
    maps
}

/// Everything between a summed squared amplitude times an invariant volume `R_n` and
/// a cross section in GeV⁻².
fn cross_section_factor(legs: &Legs, average: f64, beams: &FixedBeams) -> f64 {
    beams.inverse_flux() * average * two_pi_powers(legs)
}

/// `(2π)^{4−3n}` for the `n` outgoing `legs`.
fn two_pi_powers(legs: &Legs) -> f64 {
    let n = (legs.pdg().len() - legs.n_in()) as i32;
    (2.0 * PI).powi(4 - 3 * n)
}

fn refuse_coloured_beams(legs: &Legs, evaluated: &EvaluatedModel) -> Result<(), FixedBeamError> {
    let coloured = legs.pdg()[..legs.n_in()]
        .iter()
        .any(|&pdg| particle_by_pdg(evaluated.model(), pdg).is_none_or(|p| p.color != 1));
    if coloured || legs.n_in() != 2 {
        return Err(FixedBeamError::ColouredBeam(legs.clone()));
    }
    Ok(())
}

impl ChannelIntegrand for FixedBeamNlo<'_> {
    fn channel_count(&self) -> usize {
        self.channels.len()
    }

    fn channel_grid_ndim(&self, channel: usize) -> usize {
        self.channels[channel].map.channel_ndim()
    }

    fn coordinate_roles(&self, channel: usize) -> Vec<CoordRole> {
        let channel = &self.channels[channel];
        channel.map.channel_roles(channel.draw)
    }

    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        let channel = &self.channels[channel];
        let drawn = channel.map.draw_in_channel(channel.draw, u).momenta;
        let mut momenta = Vec::with_capacity(2 + drawn.len());
        momenta.extend(self.incoming);
        momenta.extend_from_slice(&drawn);
        if self.lab_beta != 0.0 {
            for p in &mut momenta {
                *p = boost_z(*p, self.lab_beta);
            }
        }
        let observable = channel.observable.as_ref();
        let scratch = &mut *self.scratch.get_or_default().borrow_mut();
        let value = match channel.part {
            Part::Collinear => unreachable!("colourless beams"),
            Part::Born | Part::OneLoop => {
                let born = &self.process.born[channel.subprocess];
                if !born.accepts(&momenta, observable, scratch) {
                    return 0.0;
                }
                let point = born.point(&momenta, scratch);
                if channel.part == Part::Born {
                    point.born
                } else {
                    born.one_loop(&point).unwrap_or(0.0)
                }
            }
            Part::Real => self.process.real[channel.subprocess].eval(&momenta, observable, scratch),
        };
        if value == 0.0 {
            return 0.0;
        }
        value * channel.factor * channel.map.channel_weight(channel.draw, &drawn)
    }

    fn share_count(&self) -> usize {
        SIGN_SHARES
    }

    fn value_in_channel_shared(&self, channel: usize, u: &[f64], shares: &mut [f64]) -> f64 {
        let value = self.value_in_channel(channel, u);
        split_by_sign(self.channels[channel].part, value, shares);
        value
    }
}

#[cfg(test)]
mod jet_tests;
#[cfg(test)]
pub(super) mod tests;

#[cfg(test)]
mod loop_accuracy_tests;
