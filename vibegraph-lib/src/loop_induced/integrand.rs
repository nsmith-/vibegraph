//! `σ` of a loop-induced process at two proton beams, for two outgoing particles.
//!
//! ```text
//! σ = Σ ∫ dτ/τ dy x₁f₁(x₁) x₂f₂(x₂) 1/(2ŝ) |M̄|² p/(8π√ŝ) dcosθ
//! ```
//!
//! Each group of subprocesses with one squared amplitude has one channel, whose map reads
//! the cuts: `τ` is drawn flat in its logarithm above the least invariant mass they leave,
//! and the direction flat in the pseudorapidity it has in the centre of mass, within the
//! range where the transverse momentum of the pair is above its minimum. Both follow the
//! shape of exchanges at large `ŝ`, and VEGAS the rest. Nothing of it follows a resonance:
//! an amplitude with a narrow one in `ŝ` needs a map of its own.
//!
//! Three outgoing particles need more than a wider map. Their amplitudes have propagators
//! outside the loops, each a peak in an invariant, and a channel is needed for each set of
//! them: the trees left of the loop diagrams when the loop is shrunk to a point.
//!
//! Both beam orderings of a subprocess that has two are summed on each point, as in
//! [`crate::proton`]: the exchange is a rotation by `π` that the amplitude does not notice,
//! and a factorisation scale belongs to a parton and not to a beam.

use std::f64::consts::PI;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use thiserror::Error;

use super::process::{breakup_momentum, two_body, InducedGroup, InducedProcess, InducedSubprocess};
use crate::budget::{integrate_channels, BlockAllocation, Budget, ConvergenceReport, StopSignal};
use crate::coupling::alphas::AlphaSSource;
use crate::coupling::scales::{ClosedForms, EventScales, ScaleChoice, ScaleError, ScaleEvent};
use crate::cuts::{CutError, Cuts, ExternalLeg};
use crate::hadronic::{boost_z, iteration_totals, VEGAS_ALPHA_MAPPED};
use crate::helas::repr::lorentz::LorentzVector;
use crate::nlo::integrand::Estimate;
use crate::pdf::{flavor_slot, PdfMember};
use crate::phasespace::GEV2_TO_PB;
use crate::proton::{beam_rows, exchange_into, log_tau, outer_point, ProtonBeams};
use crate::runcard::RunCard;
use crate::sampler::CoordRole;
use crate::unweight::ChannelIntegrand;
use crate::vegas::{chi2_per_dof_about, IterationCombination, VegasConfig};

type Momentum = LorentzVector<f64>;

/// Why a loop-induced process cannot be integrated under a run card.
#[derive(Debug, Error)]
pub enum InducedIntegrandError {
    #[error("'{0}' has an incoming particle that is no parton of a proton")]
    NotAParton(String),
    #[error(
        "nothing keeps the outgoing parton of '{0}' away from the beams, where its cross \
         section diverges; set a minimum transverse momentum on either outgoing particle"
    )]
    Unbounded(String),
    #[error(
        "nothing bounds the invariant mass of the final state of '{0}' from below; set a \
         minimum transverse momentum on either outgoing particle"
    )]
    NoMassFloor(String),
    #[error("'{subprocess}' needs at least {mass} GeV, and the beams have {sqrt_s} GeV")]
    OutOfReach {
        subprocess: String,
        mass: f64,
        sqrt_s: f64,
    },
    /// The clustering reads the propagators of a tree-level diagram.
    #[error(
        "dynamical_scale_choice = -1 takes the scale from a clustering along tree diagrams, \
         which a loop-induced process does not have; set dynamical_scale_choice = 3 (half the \
         sum of the transverse masses) or first_transverse_mass (that of the first outgoing \
         particle), or fix the scales with fixed_ren_scale, \
         fixed_fac_scale1 and fixed_fac_scale2, and leave matching off (ickkw = 0)"
    )]
    ClusteredScale,
    #[error("run card scale prescription: {0}")]
    Scale(#[from] ScaleError),
    #[error(transparent)]
    Cuts(#[from] CutError),
}

/// The scales of an event, from its momenta in the partonic centre of mass: the two
/// incoming first, then the outgoing in the order of the subprocess' legs. `None` leaves the
/// event out.
pub type EventScale = dyn Fn(&[Momentum; 4]) -> Option<EventScales> + Send + Sync;

/// A subprocess with what the run card makes of it.
struct Member {
    subprocess: InducedSubprocess,
    /// The places of the two incoming partons in a row of densities.
    slots: [usize; 2],
    cuts: Cuts,
}

struct Channel<'a> {
    group: &'a InducedGroup,
    members: Vec<Member>,
    /// The share of the first member.
    first_share: usize,
    /// The range of `τ`.
    tau: [f64; 2],
    /// The least transverse momentum of the pair.
    pt_min: f64,
}

/// A two-body point before its densities.
struct Drawn {
    x: [f64; 2],
    momenta: [Momentum; 4],
    /// `dτ/τ dy dΦ₂/(2ŝ)` per unit of the uniforms.
    weight: f64,
}

/// `σ` of a loop-induced process at two proton beams, one channel for each of the
/// [groups](InducedProcess::groups) of the process.
pub struct InducedIntegrand<'a> {
    channels: Vec<Channel<'a>>,
    shares: usize,
    pdf: &'a PdfMember,
    beams: ProtonBeams,
    alpha_s: &'a AlphaSSource,
    /// The coupling the amplitudes are evaluated at.
    alpha_s_amplitude: f64,
    scales: Arc<EventScale>,
    evaluated: AtomicU64,
    without_value: AtomicU64,
}

/// What one subprocess adds to the cross section, both beam orderings together.
#[derive(Clone, Debug)]
pub struct SubprocessSigma {
    pub subprocess: InducedSubprocess,
    /// In pb.
    pub sigma: Estimate,
}

/// The result of [`InducedIntegrand::integrate`], in pb.
#[derive(Clone, Debug)]
pub struct InducedCrossSection {
    pub sigma: Estimate,
    pub chi2_per_dof: Option<f64>,
    /// In the order of the groups and their subprocesses, all from the same points.
    pub subprocesses: Vec<SubprocessSigma>,
    /// The points an amplitude was asked for at, over every iteration of the run.
    pub points: u64,
    /// Those among them that had none of two digits, which contribute nothing.
    pub without_value: u64,
    pub report: ConvergenceReport,
}

impl InducedCrossSection {
    /// The points without an amplitude as a fraction of all.
    pub fn lost(&self) -> f64 {
        self.without_value as f64 / self.points.max(1) as f64
    }
}

impl<'a> InducedIntegrand<'a> {
    /// With the cuts, the beams and the scales of `rc`. The scales are fixed or one of the
    /// closed forms checked at proton beams.
    pub fn new(
        process: &'a InducedProcess,
        pdf: &'a PdfMember,
        alpha_s: &'a AlphaSSource,
        rc: &RunCard,
    ) -> Result<Self, InducedIntegrandError> {
        let choice = ScaleChoice::from_run_card_for(rc, ClosedForms::HadronBeams)?;
        if choice.needs_channels() {
            return Err(InducedIntegrandError::ClusteredScale);
        }
        let scales = move |p: &[Momentum; 4]| {
            let [a, b, c, d] = p.map(|p| [p.e(), p.px(), p.py(), p.pz()]);
            let event = ScaleEvent {
                incoming: [a, b],
                outgoing: &[c, d],
            };
            choice.scales(&event).ok()
        };
        Self::with_scales(process, pdf, alpha_s, rc, Arc::new(scales))
    }

    /// [`new`](Self::new) with any function of the momenta for the scales, and those of
    /// `rc` not read.
    pub fn with_scales(
        process: &'a InducedProcess,
        pdf: &'a PdfMember,
        alpha_s: &'a AlphaSSource,
        rc: &RunCard,
        scales: Arc<EventScale>,
    ) -> Result<Self, InducedIntegrandError> {
        let beams = ProtonBeams::from_run_card(rc);
        let mut channels = Vec::new();
        let mut shares = 0;
        for group in process.groups() {
            let channel = Channel::new(group, shares, beams.sqrt_s(), rc)?;
            shares += channel.members.len();
            channels.push(channel);
        }
        Ok(Self {
            channels,
            shares,
            pdf,
            beams,
            alpha_s,
            alpha_s_amplitude: process.alpha_s(),
            scales,
            evaluated: AtomicU64::new(0),
            without_value: AtomicU64::new(0),
        })
    }

    /// The boost along the beams from the centre of mass to the laboratory, for momentum
    /// fractions `x` of the partons of beam 1 and beam 2.
    fn boost(&self, x: [f64; 2]) -> f64 {
        let [e1, e2] = self.beams.energies();
        let (plus, minus) = (x[0] * e1, x[1] * e2);
        (plus - minus) / (plus + minus)
    }

    /// How many beam orderings of `member` pass its cuts at `drawn`.
    fn accepted(&self, member: &Member, drawn: &Drawn) -> u32 {
        let passes = |momenta: &[Momentum], x: [f64; 2]| {
            let beta = self.boost(x);
            let laboratory: Vec<Momentum> = momenta.iter().map(|p| boost_z(*p, beta)).collect();
            member.cuts.pass(&laboratory)
        };
        let [x0, x1] = drawn.x;
        let mut accepted = u32::from(passes(&drawn.momenta, [x0, x1]));
        if member.subprocess.mirrored {
            let mut exchanged = Vec::with_capacity(4);
            exchange_into(&drawn.momenta, &mut exchanged);
            accepted += u32::from(passes(&exchanged, [x1, x0]));
        }
        accepted
    }

    /// The value of a point in GeV⁻², with each member's part added to its share.
    fn value(&self, channel: &Channel, u: &[f64], shares: &mut [f64]) -> f64 {
        let Some(drawn) = channel.draw(u, self.beams.sqrt_s()) else {
            return 0.0;
        };
        let accepted: Vec<u32> = (channel.members.iter())
            .map(|member| self.accepted(member, &drawn))
            .collect();
        if accepted.iter().all(|&n| n == 0) {
            return 0.0;
        }
        let Some(scales) = (self.scales)(&drawn.momenta) else {
            return 0.0;
        };
        let rows = beam_rows(self.pdf, drawn.x[0], drawn.x[1], scales.mu_f);
        let parts: Vec<f64> = (channel.members.iter())
            .zip(&accepted)
            .map(|(member, &n)| {
                let [a, b] = member.slots;
                f64::from(n) * member.subprocess.symmetry * rows[0][a] * rows[1][b]
            })
            .collect();
        if parts.iter().all(|&part| part == 0.0) {
            return 0.0;
        }
        self.evaluated.fetch_add(1, Ordering::Relaxed);
        let amplitude = channel.group.amplitude();
        let Ok(squared) = amplitude.squared(&drawn.momenta) else {
            self.without_value.fetch_add(1, Ordering::Relaxed);
            return 0.0;
        };
        let coupling = (self.alpha_s.eval(scales.mu_r) / self.alpha_s_amplitude)
            .powi(amplitude.alpha_s_power() as i32);
        let common = drawn.weight * amplitude.average() * squared * coupling;
        let mut total = 0.0;
        for (k, part) in parts.iter().enumerate() {
            let value = common * part;
            total += value;
            if let Some(share) = shares.get_mut(channel.first_share + k) {
                *share += value;
            }
        }
        total
    }

    pub fn integrate(&self, budget: Budget, seed: u64, stop: &StopSignal) -> InducedCrossSection {
        let n = self.channels.len();
        let count = |n: &AtomicU64| n.load(Ordering::Relaxed);
        let before = [count(&self.evaluated), count(&self.without_value)];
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
        let picobarn = |value: f64, error: f64| Estimate {
            value: value * GEV2_TO_PB,
            error: error * GEV2_TO_PB,
        };
        let center: f64 = channels.iter().map(|c| c.result.integral).sum();
        let variance: f64 = channels.iter().map(|c| c.result.std_dev.powi(2)).sum();
        let totals = iteration_totals(channels.iter().map(|c| c.kept.as_slice()));
        let members = self.channels.iter().flat_map(|c| &c.members);
        InducedCrossSection {
            sigma: picobarn(center, variance.sqrt()),
            chi2_per_dof: chi2_per_dof_about(&totals, center),
            subprocesses: members
                .zip(&report.shares)
                .map(|(member, share)| SubprocessSigma {
                    subprocess: member.subprocess.clone(),
                    sigma: picobarn(share.integral, share.std_dev),
                })
                .collect(),
            points: count(&self.evaluated) - before[0],
            without_value: count(&self.without_value) - before[1],
            report,
        }
    }
}

impl<'a> Channel<'a> {
    fn new(
        group: &'a InducedGroup,
        first_share: usize,
        sqrt_s: f64,
        rc: &RunCard,
    ) -> Result<Self, InducedIntegrandError> {
        let model = group.amplitude().model();
        let particles = group.amplitude().external_particles();
        let masses = group.masses();
        let mut members = Vec::new();
        for subprocess in group.subprocesses() {
            let pdg: Vec<i32> = subprocess.pdg.iter().map(|&p| p as i32).collect();
            let slot = |pdg: i32| {
                flavor_slot(pdg)
                    .ok_or_else(|| InducedIntegrandError::NotAParton(subprocess.label.clone()))
            };
            let legs = [
                ExternalLeg::incoming(pdg[0], 0.0),
                ExternalLeg::incoming(pdg[1], 0.0),
                ExternalLeg::outgoing(pdg[2], masses[0]),
                ExternalLeg::outgoing(pdg[3], masses[1]),
            ];
            members.push(Member {
                slots: [slot(pdg[0])?, slot(pdg[1])?],
                cuts: Cuts::compile(rc, &legs)?,
                subprocess: subprocess.clone(),
            });
        }
        let least = |of: fn(&Cuts) -> f64| {
            (members.iter().map(|m| of(&m.cuts))).fold(f64::INFINITY, f64::min)
        };
        // Both outgoing particles have the transverse momentum of the pair's axis, so the
        // larger of their minima holds for it.
        let pt_min = least(Cuts::spacelike_floor).sqrt();
        let label = || group.subprocesses()[0].label.clone();
        let ufo = model.model();
        let soft = (particles[2..].iter().zip(masses))
            .any(|(&p, mass)| ufo.particle(p).color != 1 && mass == 0.0);
        if soft && pt_min == 0.0 {
            return Err(InducedIntegrandError::Unbounded(label()));
        }
        let transverse: f64 = masses.iter().map(|m| m.hypot(pt_min)).sum();
        let low = least(Cuts::shat_min).max(transverse * transverse);
        if !(low > 0.0) {
            return Err(InducedIntegrandError::NoMassFloor(label()));
        }
        let high = (members.iter().map(|m| m.cuts.shat_max())).fold(0.0, f64::max);
        let s = sqrt_s * sqrt_s;
        let tau = [low / s, (high / s).min(1.0)];
        if tau[0] >= tau[1] {
            return Err(InducedIntegrandError::OutOfReach {
                subprocess: label(),
                mass: low.sqrt(),
                sqrt_s,
            });
        }
        Ok(Self {
            group,
            members,
            first_share,
            tau,
            pt_min,
        })
    }

    fn draw(&self, u: &[f64], sqrt_s: f64) -> Option<Drawn> {
        let s = sqrt_s * sqrt_s;
        let [low, high] = self.tau;
        let outer = outer_point(log_tau(low, high, u[0]), Some((high / low).ln()), u[1], s);
        let shat = outer.sqrt_shat * outer.sqrt_shat;
        let masses = self.group.masses();
        let p = breakup_momentum(shat, masses)?;
        let (cosine, jacobian) = direction(u[2], self.pt_min / p)?;
        let phase_space = p / (8.0 * PI * outer.sqrt_shat) * jacobian;
        Some(Drawn {
            x: [outer.x1, outer.x2],
            momenta: two_body(shat, masses, cosine)?,
            weight: outer.jac * phase_space / (2.0 * shat),
        })
    }
}

/// The cosine of a direction whose sine is at least `sine`, flat in its pseudorapidity, and
/// the derivative of the cosine; flat in the cosine itself where `sine` is zero. `None` where
/// there is no such direction.
fn direction(u: f64, sine: f64) -> Option<(f64, f64)> {
    let v = 2.0 * u - 1.0;
    if sine == 0.0 {
        return Some((v, 2.0));
    }
    if sine >= 1.0 {
        return None;
    }
    let largest = (1.0 / sine).acosh();
    let cosh = (v * largest).cosh();
    Some(((v * largest).tanh(), 2.0 * largest / (cosh * cosh)))
}

impl ChannelIntegrand for InducedIntegrand<'_> {
    fn channel_count(&self) -> usize {
        self.channels.len()
    }

    fn channel_grid_ndim(&self, _channel: usize) -> usize {
        3
    }

    fn coordinate_roles(&self, _channel: usize) -> Vec<CoordRole> {
        vec![CoordRole::Tau, CoordRole::Rapidity, CoordRole::Polar]
    }

    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        self.value(&self.channels[channel], u, &mut [])
    }

    fn share_count(&self) -> usize {
        self.shares
    }

    fn share_window(&self, channel: usize) -> std::ops::Range<usize> {
        let channel = &self.channels[channel];
        channel.first_share..channel.first_share + channel.members.len()
    }

    fn value_in_channel_shared(&self, channel: usize, u: &[f64], shares: &mut [f64]) -> f64 {
        self.value(&self.channels[channel], u, shares)
    }
}

#[cfg(test)]
mod tests;
