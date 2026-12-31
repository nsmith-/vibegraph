//! A draw of Born configurations at two proton beams, partons in the final state
//! included.
//!
//! [`BornDraw`] maps the unit hypercube to both momentum fractions and the partonic
//! final state of one Born subprocess: a colourless system (a lepton pair, a boson)
//! and any number of massless partons. The weight it returns is the measure alone,
//!
//! ```text
//! dx₀ dx₁ dΦ_n / dⁿu,   dΦ_n = (2π)⁴ δ⁴(P − Σp) Π d³p/((2π)³ 2E),
//! ```
//!
//! split over the channels of a multichannel combination. Matrix element, flux,
//! averages, densities of the partons and cuts are the caller's.
//!
//! # Support
//!
//! The density is positive on the whole Born phase space on which the colourless
//! system's invariant mass lies in the given window, partons soft or collinear to a
//! beam or to each other included. A subtracted calculation needs that: a real
//! configuration that passes a jet cut can project onto a Born with a parton below it.
//!
//! The scale of a jet cut enters as a *shape*. Below it the density of a transfer to
//! a beam stops following the propagator's `1/|t|` and goes flat, and partonic energies
//! too low for the partons to reach the scale get a small fixed share of the points.
//! Neither is an edge.

use std::f64::consts::PI;

use thiserror::Error;

use super::subtraction::{particle_and_mass, Legs, SubtractionError};
use crate::diagrams::DiagramSet;
use crate::hadronic::channel_diagrams;
use crate::helas::repr::lorentz::LorentzVector;
use crate::phasespace::channel::{ScaledChannel, ScaledMultiChannel};
use crate::phasespace::diagram_channel::{AngleShape, DiagramChannel};
use crate::phasespace::maps::pole_in_tau;
use crate::proton::{log_tau, outer_point, TauMixture, OUTER_NDIM};
use crate::sampler::CoordRole;
use crate::ufo::EvaluatedModel;

type Momentum = LorentzVector<f64>;

/// The pole a transfer to a beam is drawn against, as a fraction of the squared shaping
/// scale.
///
/// A larger one serves the region above the scale at the expense of the one below: at a
/// scale of 20 GeV, going from `0.01` over `0.05` to `0.25` takes the relative error per
/// point of `g u > e+ e- u` with `pT > 20 GeV` from 1.07 over 1.05 to 1.03, and that of its
/// Born cross section at `1 < pT < 2 GeV` from 9 over 14 to 26 (toy parton densities).
const POLE_FRACTION: f64 = 0.1;

/// The share of the points drawn at partonic energies too low for every parton to reach
/// the shaping scale.
const SOFT_SHARE: f64 = 0.1;

/// Why a Born subprocess cannot be drawn.
#[derive(Debug, Error)]
pub enum BornDrawError {
    #[error("'{0}' does not have two incoming legs")]
    NotTwoBeams(Legs),
    #[error("leg {leg} of '{legs}' is a parton of mass {mass} GeV; only massless ones are drawn")]
    MassiveParton { legs: Legs, leg: usize, mass: f64 },
    #[error("nothing bounds the invariant mass of the colourless final state of '{0}' from below")]
    NoMassFloor(Legs),
    #[error("'{legs}' needs a colourless mass of {low} GeV and may have at most {high} GeV")]
    EmptyWindow { legs: Legs, low: f64, high: f64 },
    #[error(transparent)]
    Leg(#[from] SubtractionError),
}

/// A Born configuration: the momentum fraction of each incoming leg and the momenta.
#[derive(Clone, Debug)]
pub struct BornConfiguration {
    /// Of the Born's incoming legs, in their order.
    pub x: [f64; 2],
    /// The partonic centre-of-mass energy, GeV.
    pub sqrt_shat: f64,
    /// Incoming first, in the partonic centre of mass with leg 0 along `+z`.
    pub momenta: Vec<Momentum>,
}

/// A drawn configuration with its weight.
#[derive(Clone, Debug)]
pub struct DrawnBorn {
    pub configuration: BornConfiguration,
    /// `dx₀ dx₁ dΦ_n` per unit of the uniforms, times the share of the channel that drew
    /// it. The averages over the channels add up to the integral. Zero where the
    /// colourless system's mass is outside its window.
    pub weight: f64,
}

/// How `τ = ŝ/s` is drawn.
enum EnergyMap {
    /// One outgoing particle on its mass shell.
    Fixed(f64),
    /// With a Breit–Wigner at each resonance of the whole final state.
    Resonant(TauMixture),
    Shaped(ShapedTau),
}

/// A density in `τ` over `[low, high]`: above `knee` half `1/τ` and half `1/τ²`, below it
/// [`SOFT_SHARE`] of the points at `1/τ`. All of them at `1/τ` where the knee is not
/// inside the range.
struct ShapedTau {
    low: f64,
    high: f64,
    knee: Option<f64>,
}

impl ShapedTau {
    fn draw(&self, u: f64) -> f64 {
        let Some(knee) = self.knee else {
            return log_tau(self.low, self.high, u);
        };
        if u < SOFT_SHARE {
            return log_tau(self.low, knee, u / SOFT_SHARE);
        }
        let v = 2.0 * (u - SOFT_SHARE) / (1.0 - SOFT_SHARE);
        if v < 1.0 {
            log_tau(knee, self.high, v)
        } else {
            1.0 / (1.0 / knee - (v - 1.0) * (1.0 / knee - 1.0 / self.high))
        }
    }

    fn density(&self, tau: f64) -> f64 {
        let log = |low: f64, high: f64| 1.0 / (tau * (high / low).ln());
        match self.knee {
            None => log(self.low, self.high),
            Some(knee) if tau < knee => SOFT_SHARE * log(self.low, knee),
            Some(knee) => {
                let square = 1.0 / (tau * tau * (1.0 / knee - 1.0 / self.high));
                0.5 * (1.0 - SOFT_SHARE) * (log(knee, self.high) + square)
            }
        }
    }
}

/// The map from the unit hypercube to the Born configurations of one subprocess.
///
/// It has one channel for each distinct phase-space map among the Born's diagrams, all
/// of [`ndim`](Self::ndim) dimensions and with one draw of the energy and rapidity in
/// common. An outer integrand samples each channel over its own grid, appends its
/// variables to the channel's, and adds the channels up; the density a weight is made of
/// is the combined one, so any channel's point carries the same `weight/share`.
pub struct BornDraw {
    energy: EnergyMap,
    final_state: ScaledMultiChannel<f64>,
    /// The hadronic invariant.
    s: f64,
    /// The positions of the colourless legs among all legs.
    colourless: Vec<usize>,
    /// The window of the colourless system's invariant mass squared.
    window: [f64; 2],
    /// `(2π)^{4−3n}`.
    two_pi_powers: f64,
}

impl BornDraw {
    /// For the subprocess `legs` with the diagrams `set`, at beams of hadronic
    /// centre-of-mass energy `sqrt_s`.
    ///
    /// `colourless_mass` is the window of the invariant mass of all colourless outgoing
    /// legs, outside of which nothing is drawn; its lower edge has to be positive unless
    /// they have masses. `scale` (GeV) is where the partons' transverse momentum is
    /// expected to be cut; it shapes the density and bounds nothing.
    pub fn new(
        set: &DiagramSet,
        legs: &Legs,
        evaluated: &EvaluatedModel,
        sqrt_s: f64,
        colourless_mass: [f64; 2],
        scale: f64,
    ) -> Result<Self, BornDrawError> {
        if legs.n_in() != 2 {
            return Err(BornDrawError::NotTwoBeams(legs.clone()));
        }
        let s = sqrt_s * sqrt_s;
        let n_out = legs.pdg().len() - 2;
        let mut colourless = Vec::new();
        let mut threshold = 0.0;
        for (leg, &pdg) in legs.pdg().iter().enumerate() {
            let (particle, mass) = particle_and_mass(pdg, evaluated)?;
            if particle.color != 1 && mass != 0.0 {
                return Err(BornDrawError::MassiveParton {
                    legs: legs.clone(),
                    leg,
                    mass,
                });
            }
            if particle.color == 1 && leg >= 2 {
                colourless.push(leg);
                threshold += mass;
            }
        }
        let partons = n_out - colourless.len();
        let low = colourless_mass[0].max(threshold);
        let high = colourless_mass[1].min(sqrt_s);
        if colourless.is_empty() || !(low > 0.0) {
            return Err(BornDrawError::NoMassFloor(legs.clone()));
        }
        let on_shell = colourless.len() == 1;
        if low > high || (on_shell && low > threshold) || (!on_shell && low == high) {
            return Err(BornDrawError::EmptyWindow {
                legs: legs.clone(),
                low,
                high,
            });
        }
        let window = [low * low, high * high];

        let diagrams = channel_diagrams(&set.diagrams, evaluated);
        let energy = if n_out == 1 {
            EnergyMap::Fixed(window[0] / s)
        } else {
            let range = [
                window[0] / s,
                if partons == 0 { window[1] / s } else { 1.0 },
            ];
            let mut others = 0;
            let mut poles: Vec<((f64, f64), usize)> = Vec::new();
            for diagram in &diagrams {
                let pole = DiagramChannel::<f64>::whole_state_resonance(diagram, evaluated)
                    .filter(|&(mass, _)| pole_in_tau(mass, s, range[0], range[1]));
                match pole {
                    None => others += 1,
                    Some(pole) => match poles.iter_mut().find(|(known, _)| *known == pole) {
                        Some((_, n)) => *n += 1,
                        None => poles.push((pole, 1)),
                    },
                }
            }
            match TauMixture::from_counts(others, poles, s, range[0], range[1]) {
                Some(mixture) => EnergyMap::Resonant(mixture),
                None => {
                    let knee = lowest_energy(low, partons, scale).powi(2) / s;
                    EnergyMap::Shaped(ShapedTau {
                        low: range[0],
                        high: range[1],
                        knee: (knee > range[0] && knee < range[1]).then_some(knee),
                    })
                }
            }
        };

        // Slots count the outgoing legs from zero.
        let singlet: u64 = colourless.iter().map(|leg| 1 << (leg - 2)).sum();
        let holds_singlet = |slots: u64| slots & singlet == singlet;
        let mut channels: Vec<Box<dyn ScaledChannel<f64>>> = Vec::new();
        let mut known = Vec::new();
        for diagram in diagrams {
            // The energy a channel is built at is not read by a draw at `ŝ`.
            let channel = DiagramChannel::from_diagram(diagram, evaluated, sqrt_s)
                .with_pole_floor(POLE_FRACTION * scale * scale)
                .with_timelike_floors(&|slots| if holds_singlet(slots) { window[0] } else { 0.0 })
                .with_forced_windows(&|slots| (slots == singlet).then_some((window[0], window[1])))
                .with_split_angles(&|_, _| Some(AngleShape::Soft), &|slots| {
                    if holds_singlet(slots) {
                        low
                    } else {
                        0.0
                    }
                })
                .with_symmetric_pairs();
            let identity = channel.map_identity();
            if !known.contains(&identity) {
                known.push(identity);
                channels.push(Box::new(channel));
            }
        }
        Ok(Self {
            energy,
            final_state: ScaledMultiChannel::uniform(channels),
            s,
            colourless,
            window,
            two_pi_powers: (2.0 * PI).powi(4 - 3 * n_out as i32),
        })
    }

    /// The number of channels.
    pub fn channel_count(&self) -> usize {
        self.final_state.channels().len()
    }

    /// The number of uniforms of a draw, the same in every channel: `3n − 2` for `n`
    /// outgoing legs. For a single one the first is not read.
    pub fn ndim(&self) -> usize {
        OUTER_NDIM + self.final_state.channel_ndim()
    }

    /// What each uniform of `channel` is drawn into.
    pub fn roles(&self, channel: usize) -> Vec<CoordRole> {
        let mut roles = vec![CoordRole::Tau, CoordRole::Rapidity];
        roles.extend(self.final_state.channel_roles(channel));
        roles
    }

    /// Each channel's share of the combined density. They start out equal.
    pub fn shares(&self) -> &[f64] {
        self.final_state.alphas()
    }

    /// Replace the shares, which have to be positive and add up to one.
    ///
    /// # Panics
    ///
    /// If they do not, or are not one per channel.
    pub fn set_shares(&mut self, shares: Vec<f64>) {
        self.final_state.set_alphas(shares);
    }

    /// The configuration `channel` maps `u` to. Its weight is
    /// `share/`[`density`](Self::density).
    ///
    /// # Panics
    ///
    /// If `u` is shorter than [`ndim`](Self::ndim) or `channel` out of range.
    pub fn draw(&self, channel: usize, u: &[f64]) -> DrawnBorn {
        let tau = match &self.energy {
            EnergyMap::Fixed(tau) => *tau,
            EnergyMap::Resonant(mixture) => mixture.draw(u[0]).0,
            EnergyMap::Shaped(shaped) => shaped.draw(u[0]),
        };
        let outer = outer_point(tau, None, u[1], self.s);
        let sqrt_shat = outer.sqrt_shat;
        let drawn = self
            .final_state
            .draw_in_channel_at(channel, sqrt_shat, &u[OUTER_NDIM..self.ndim()])
            .momenta;
        let half = 0.5 * sqrt_shat;
        let mut momenta = Vec::with_capacity(2 + drawn.len());
        momenta.push(Momentum::new(half, 0.0, 0.0, half));
        momenta.push(Momentum::new(half, 0.0, 0.0, -half));
        momenta.extend(drawn);
        let configuration = BornConfiguration {
            x: [outer.x1, outer.x2],
            sqrt_shat,
            momenta,
        };
        let density = self.density(&configuration);
        DrawnBorn {
            weight: if density > 0.0 {
                self.shares()[channel] / density
            } else {
                0.0
            },
            configuration,
        }
    }

    /// The combined density of the channels at a configuration, however it was
    /// reached, per unit of `dx₀ dx₁ dΦ_n`: the inverse of the weight of a point drawn
    /// from all of them. Zero outside the colourless mass window, and infinite only where
    /// the measure vanishes, as at a threshold.
    ///
    /// For a single outgoing particle it is the density along the mass shell, per unit
    /// of `dx₀ dx₁ 2π δ(x₀x₁s − M²)`, and is not checked to be asked for on it.
    pub fn density(&self, at: &BornConfiguration) -> f64 {
        self.outer_density(at)
            .map_or(0.0, |outer| outer * self.final_state_density(at))
    }

    /// The density of each channel by itself, whose average with the
    /// [`shares`](Self::shares) is [`density`](Self::density).
    pub fn channel_densities(&self, at: &BornConfiguration) -> Vec<f64> {
        let channels = self.final_state.channels();
        let Some(outer) = self.outer_density(at) else {
            return vec![0.0; channels.len()];
        };
        channels
            .iter()
            .map(|channel| outer * channel.density_at(at.sqrt_shat, &at.momenta[2..]))
            .collect()
    }

    fn final_state_density(&self, at: &BornConfiguration) -> f64 {
        self.final_state.density_at(at.sqrt_shat, &at.momenta[2..])
    }

    /// The factors of the density that the channels have in common, or `None` outside
    /// the support.
    fn outer_density(&self, at: &BornConfiguration) -> Option<f64> {
        if !self.in_window(&at.momenta) {
            return None;
        }
        let tau = at.x[0] * at.x[1];
        let in_tau = match &self.energy {
            EnergyMap::Fixed(_) => self.s,
            EnergyMap::Resonant(mixture) => mixture.density(tau),
            EnergyMap::Shaped(shaped) => shaped.density(tau),
        };
        // The rapidity is flat over a range of `−ln τ`.
        Some(in_tau / (-tau.ln() * self.two_pi_powers))
    }

    fn in_window(&self, momenta: &[Momentum]) -> bool {
        let [first, second, rest @ ..] = &self.colourless[..] else {
            // One particle is on its mass shell.
            return true;
        };
        let sum = [second]
            .into_iter()
            .chain(rest)
            .fold(momenta[*first], |sum, &leg| {
                let p = &momenta[leg];
                Momentum::new(
                    sum.e() + p.e(),
                    sum.px() + p.px(),
                    sum.py() + p.py(),
                    sum.pz() + p.pz(),
                )
            });
        let slack = WINDOW_SLACK * sum.e() * sum.e();
        let m2 = sum.m2();
        m2 >= self.window[0] - slack && m2 <= self.window[1] + slack
    }
}

/// Rounding of an invariant rebuilt from momenta, relative to the squared energy: a point
/// drawn at an edge of the window is inside it.
const WINDOW_SLACK: f64 = 1e-12;

/// The lowest partonic energy at which `partons` partons can all have transverse momentum
/// `scale` beside a system of mass `mass`.
fn lowest_energy(mass: f64, partons: usize, scale: f64) -> f64 {
    match partons {
        0 => mass,
        1 => scale + scale.hypot(mass),
        n => n as f64 * scale + mass,
    }
}

#[cfg(test)]
mod tests;
