//! What an integrand can learn before it is integrated: the shares of the phase-space
//! maps of each Born, and what stands in for its one-loop amplitude. Neither changes the
//! integral, for any values.

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rayon::prelude::*;

use super::{boost_z, BornDrawn, Draw, FksChannel, FksIntegrand, EMISSION_NDIM};
use crate::nlo::fks::limits::ALPHA_S_OVER_2PI;
use crate::nlo::fks::point::{FksScratch, Term};
use crate::nlo::integrand::observable::FinalStateBuffer;
use crate::phasespace::kleiss_pittau_step;
use crate::unweight::ChannelIntegrand;

/// How much is spent on it, for each Born.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Survey {
    /// Points of each of the rounds in which the shares move.
    pub points: usize,
    pub rounds: usize,
    /// Points with a one-loop amplitude.
    pub one_loop_points: usize,
}

/// The least share of a map, over an equal one. A map that a survey finds useless can be
/// the only one that covers a region the survey did not see.
const LEAST_SHARE: f64 = 0.1;

/// Where the streams of the generator start, out of reach of an integration's own.
const STREAMS: u64 = 1 << 63;

/// The most draws made for each point of [`Survey::one_loop_points`], which have to pass
/// the cuts.
const TRIES: usize = 100;

impl FksIntegrand<'_> {
    /// Train on points of its own. The integrals of trained integrands with different
    /// `seed`s are independent.
    pub fn train(&mut self, survey: Survey, seed: u64) {
        let borns = 0..self.draws.len();
        let channels: Vec<Vec<usize>> = (borns.clone())
            .map(|born| {
                let of_born = |c: &usize| self.channels[*c].born == born;
                (0..self.channels.len()).filter(of_born).collect()
            })
            .collect();
        let generator = |born: usize, round: usize| {
            let mut rng = ChaCha8Rng::seed_from_u64(seed);
            rng.set_stream(STREAMS | ((born as u64) << 16) | round as u64);
            rng
        };
        if self.settings.virtual_share < 1.0 {
            self.one_loop_ratios = (borns.clone().into_par_iter())
                .map(|born| {
                    let mut rng = generator(born, 0);
                    self.one_loop_ratio(&channels[born], survey.one_loop_points, &mut rng)
                })
                .collect();
        }
        for round in 1..=survey.rounds {
            let shares: Vec<Option<Vec<f64>>> = (borns.clone().into_par_iter())
                .map(|born| {
                    let mut rng = generator(born, round);
                    self.next_shares(&channels[born], survey.points, &mut rng)
                })
                .collect();
            for (draw, shares) in self.draws.iter_mut().zip(shares) {
                if let (Draw::Protons(draw), Some(shares)) = (draw, shares) {
                    draw.set_shares(shares);
                }
            }
        }
    }

    /// The shares of the maps of each Born, in the order of [`FksProcess::borns`].
    ///
    /// [`FksProcess::borns`]: crate::nlo::fks::point::FksProcess::borns
    pub fn map_shares(&self) -> Vec<&[f64]> {
        self.draws
            .iter()
            .map(|draw| match draw {
                Draw::Direction(_) => &[1.0][..],
                Draw::Protons(draw) => draw.shares(),
            })
            .collect()
    }

    /// A step of the shares of one Born towards the least variance of the whole weight,
    /// emission and all.
    fn next_shares(
        &self,
        channels: &[usize],
        points: usize,
        rng: &mut ChaCha8Rng,
    ) -> Option<Vec<f64>> {
        let Draw::Protons(draw) = &self.draws[self.channels[channels[0]].born] else {
            return None;
        };
        let shares = draw.shares();
        let mut variance = vec![0.0; shares.len()];
        for _ in 0..points {
            let mut pick: f64 = rng.random();
            let map = shares.iter().position(|share| {
                pick -= share;
                pick < 0.0
            });
            let map = map.unwrap_or(shares.len() - 1);
            let u: Vec<f64> = (0..draw.ndim() + EMISSION_NDIM)
                .map(|_| rng.random())
                .collect();
            let value = self.value_in_channel(channels[map], &u) / shares[map];
            if value == 0.0 || !value.is_finite() {
                continue;
            }
            let at = draw.draw(map, &u).configuration;
            let densities = draw.channel_densities(&at);
            let total = draw.density(&at);
            for (variance, density) in variance.iter_mut().zip(densities) {
                *variance += value * value * density / total;
            }
        }
        let next = kleiss_pittau_step(shares, &variance, 0.5)?;
        let least = LEAST_SHARE / next.len() as f64;
        Some(
            next.iter()
                .map(|share| least + (1.0 - LEAST_SHARE) * share)
                .collect(),
        )
    }

    /// The mean ratio of `V + I` to the Born, weighted with the Born's part of the cross
    /// section, over `points` points that pass the cuts.
    fn one_loop_ratio(&self, channels: &[usize], points: usize, rng: &mut ChaCha8Rng) -> f64 {
        let (mut sum, mut total, mut found) = (0.0, 0.0, 0);
        for _ in 0..points * TRIES {
            if found == points {
                break;
            }
            let channel = &self.channels[channels[rng.random_range(0..channels.len())]];
            let Some((weight, ratio)) = self.one_loop_point(channel, rng) else {
                continue;
            };
            found += 1;
            sum += weight * ratio;
            total += weight;
        }
        if total > 0.0 {
            sum / total
        } else {
            0.0
        }
    }

    /// The Born's weight at a random point of a channel, and the ratio of `V + I` to the
    /// Born there in units of `α_s/2π`.
    fn one_loop_point(&self, channel: &FksChannel, rng: &mut ChaCha8Rng) -> Option<(f64, f64)> {
        let Draw::Protons(draw) = &self.draws[channel.born] else {
            return None;
        };
        let u: Vec<f64> = (0..draw.ndim()).map(|_| rng.random()).collect();
        let drawn = draw.draw(channel.map, &u);
        let at = drawn.configuration;
        if drawn.weight == 0.0 {
            return None;
        }
        let beta = self.laboratory(at.x);
        let momenta: Vec<_> = (at.momenta.iter()).map(|p| boost_z(*p, beta)).collect();
        let mut buffer = FinalStateBuffer::default();
        let point = buffer.select(&channel.born_outgoing, &momenta);
        if !channel.observable.accepts(&point) {
            return None;
        }
        let q2 = self.scales.ellis_sexton(&point).powi(2);
        let mu_f = self.scales.scales(Term::Born, &point).mu_f;
        let born = BornDrawn {
            born: channel.born,
            momenta: &at.momenta,
            fractions: at.x,
            measure: drawn.weight,
        };
        let value = self.process.born_value(&born, &mut FksScratch::default());
        let exact = self.process.one_loop(&born, &value, q2)?;
        let near = self.process.near_one_loop(&born, &value, q2, 0.0);
        let ratio = (exact - near) / (ALPHA_S_OVER_2PI * value.summed());
        let term = &self.process.process().borns()[channel.born];
        let incoming = [term.legs().pdg()[0], term.legs().pdg()[1]];
        let luminosity = self.luminosity(term.copies(), incoming, at.x, mu_f);
        let s = at.sqrt_shat * at.sqrt_shat;
        let weight = (drawn.weight * value.summed() * luminosity / s).abs();
        (weight > 0.0 && ratio.is_finite()).then_some((weight, ratio))
    }
}
