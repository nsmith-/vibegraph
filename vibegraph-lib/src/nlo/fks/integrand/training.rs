//! What an integrand can learn before it is integrated: the shares of the phase-space
//! maps of each Born, and what stands in for its one-loop amplitude. Neither changes the
//! integral, for any values.

use nalgebra::{DMatrix, DVector};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{boost_z, BornDrawn, Draw, FksChannel, FksIntegrand, EMISSION_NDIM};
use crate::nlo::dipole::kinematics::massless_dot;
use crate::nlo::fks::limits::ALPHA_S_OVER_2PI;
use crate::nlo::fks::point::{BoundFks, FksScratch, Term};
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

/// What [`FksIntegrand::train`] found, for an integrand of the same process to have again.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Trained {
    /// Of the maps of each Born.
    shares: Vec<Vec<f64>>,
    one_loop_ratios: Vec<OneLoopRatio>,
}

/// What was learnt does not fit the Borns of an integrand.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error("the Born processes and their phase-space maps are not those of the training")]
pub struct OtherBorns;

/// The least share of a map, over an equal one. A map that a survey finds useless can be
/// the only one that covers a region the survey did not see.
const LEAST_SHARE: f64 = 0.1;

/// The weight of the squared coefficients in the fit of the ratio, over the mean diagonal
/// element of its matrix.
const RIDGE: f64 = 1e-6;

/// Where the streams of the generator start, out of reach of an integration's own.
const STREAMS: u64 = 1 << 63;

/// The most draws made for each point of [`Survey::one_loop_points`], which have to pass
/// the cuts.
const TRIES: usize = 100;

/// The ratio of the finite `V + I` to the Born, in units of `α_s/2π`, that stands in for
/// the true one: a constant and a multiple of `ln(|s_kl|/Q²)` for each pair of coloured
/// legs. `I` has the double logarithms of `V`; what is left at invariants far from `Q²` are
/// single ones. Zero until it is fitted.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct OneLoopRatio(Vec<f64>);

/// A point of the fit.
struct RatioPoint {
    weight: f64,
    ratio: f64,
    terms: Vec<f64>,
}

impl OneLoopRatio {
    /// What the coefficients multiply.
    fn terms(process: &BoundFks, born: &BornDrawn, q2: f64) -> Vec<f64> {
        let correlated = process.process().borns()[born.born].correlated();
        let legs = correlated.correlations().pairs().legs();
        let pairs =
            (legs.iter().enumerate()).flat_map(|(n, &k)| legs[..n].iter().map(move |&l| (l, k)));
        std::iter::once(1.0)
            .chain(pairs.map(|(l, k)| {
                (2.0 * massless_dot(&born.momenta[l], &born.momenta[k]) / q2)
                    .max(f64::MIN_POSITIVE)
                    .ln()
            }))
            .collect()
    }

    pub(super) fn at(&self, process: &BoundFks, born: &BornDrawn, q2: f64) -> f64 {
        if self.0.is_empty() {
            return 0.0;
        }
        let terms = Self::terms(process, born, q2);
        self.0.iter().zip(terms).map(|(c, t)| c * t).sum()
    }

    fn fit(points: &[RatioPoint]) -> Self {
        let Some(first) = points.first() else {
            return Self::default();
        };
        let n = first.terms.len();
        let mut matrix = DMatrix::<f64>::zeros(n, n);
        let mut right = DVector::<f64>::zeros(n);
        for point in points {
            let terms = DVector::from_column_slice(&point.terms);
            matrix.ger(point.weight, &terms, &terms, 1.0);
            right.axpy(point.weight * point.ratio, &terms, 1.0);
        }
        // The invariants of three partons add up to a constant, and few points may not fix
        // every coefficient: a little weight on small ones decides.
        let least = RIDGE * matrix.trace() / n as f64;
        for k in 0..n {
            matrix[(k, k)] += least;
        }
        match matrix.lu().solve(&right) {
            Some(found) if found.iter().all(|c| c.is_finite()) => {
                Self(found.iter().copied().collect())
            }
            _ => Self::default(),
        }
    }
}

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

    /// What the training found.
    pub fn trained(&self) -> Trained {
        Trained {
            shares: self.map_shares().iter().map(|of| of.to_vec()).collect(),
            one_loop_ratios: self.one_loop_ratios.clone(),
        }
    }

    /// Put back what an integrand of the same process, beams and cuts was
    /// [trained](Self::trained) to. The value of a point depends on it.
    pub fn restore(&mut self, trained: &Trained) -> Result<(), OtherBorns> {
        let maps = |shares: &[&[f64]]| shares.iter().map(|of| of.len()).collect::<Vec<_>>();
        let theirs: Vec<&[f64]> = trained.shares.iter().map(Vec::as_slice).collect();
        if maps(&theirs) != maps(&self.map_shares())
            || trained.one_loop_ratios.len() != self.draws.len()
        {
            return Err(OtherBorns);
        }
        for (draw, shares) in self.draws.iter_mut().zip(&trained.shares) {
            if let Draw::Protons(draw) = draw {
                draw.set_shares(shares.clone());
            }
        }
        self.one_loop_ratios = trained.one_loop_ratios.clone();
        Ok(())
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

    /// The ratio of `V + I` to the Born that comes nearest to it over `points` points that
    /// pass the cuts, by least squares with the Born's part of the cross section for weights.
    fn one_loop_ratio(
        &self,
        channels: &[usize],
        points: usize,
        rng: &mut ChaCha8Rng,
    ) -> OneLoopRatio {
        let mut found = Vec::new();
        for _ in 0..points * TRIES {
            if found.len() == points {
                break;
            }
            let channel = &self.channels[channels[rng.random_range(0..channels.len())]];
            found.extend(self.one_loop_point(channel, rng));
        }
        OneLoopRatio::fit(&found)
    }

    /// A random point of a channel for the fit of the ratio.
    fn one_loop_point(&self, channel: &FksChannel, rng: &mut ChaCha8Rng) -> Option<RatioPoint> {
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
        let (mu_f, sudakov) = match self.merging.as_deref() {
            None => (self.scales.scales(Term::Born, &point).mu_f, 1.0),
            Some(merging) => {
                let s = self.reweighted(merging, merging.born(channel.born, &at.momenta))?;
                (s.scales.mu_f, s.sudakov.factor())
            }
        };
        let born = BornDrawn {
            born: channel.born,
            momenta: &at.momenta,
            fractions: at.x,
            measure: drawn.weight,
        };
        let value = self.process.born_value(&born, &mut FksScratch::default());
        let exact = self.process.one_loop(&born, &value, q2)?;
        let near = self.process.near_one_loop(&born, &value, q2, 0.0);
        let ratio = (exact - near) / (ALPHA_S_OVER_2PI * value.born());
        let term = &self.process.process().borns()[channel.born];
        let incoming = [term.legs().pdg()[0], term.legs().pdg()[1]];
        let luminosity = self.luminosity(term.copies(), incoming, at.x, mu_f);
        let s = at.sqrt_shat * at.sqrt_shat;
        let weight = (drawn.weight * value.born() * luminosity * sudakov / s).abs();
        (weight > 0.0 && ratio.is_finite()).then(|| RatioPoint {
            weight,
            ratio,
            terms: OneLoopRatio::terms(&self.process, &born, q2),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nlo::fks::integrand::Settings;
    use crate::nlo::fks::jet_tests::{densities, integrand, process};
    use crate::nlo::fks::point::FksProcess;

    /// What the fitted ratio leaves of the one-loop amplitude at points it was not fitted
    /// to, in the square that enters the variance, against the best constant ratio.
    ///
    /// Catches invariants of the wrong legs or in the wrong order, and a fit that follows
    /// its few points. A bad ratio costs time and changes no result, so nothing else would
    /// show it.
    #[test]
    fn the_fitted_ratio_leaves_little_of_the_one_loop_amplitude() {
        let (sets, evaluated, provider) = process("p p > e+ e- j");
        let process = FksProcess::folded(&sets, &evaluated, &provider).unwrap();
        let pdf = densities();
        let integrand = integrand(&process, &pdf, Settings::default());
        for (born, term) in process.borns().iter().enumerate() {
            let channels: Vec<usize> = (0..integrand.channels.len())
                .filter(|c| integrand.channels[*c].born == born)
                .collect();
            let mut rng = ChaCha8Rng::seed_from_u64(born as u64);
            let mut points = |n: usize| {
                let mut found = Vec::new();
                while found.len() < n {
                    let channel = &integrand.channels[channels[found.len() % channels.len()]];
                    found.extend(integrand.one_loop_point(channel, &mut rng));
                }
                found
            };
            let fitted = OneLoopRatio::fit(&points(200));
            let others = points(300);
            let total: f64 = others.iter().map(|p| p.weight).sum();
            let mean = others.iter().map(|p| p.weight * p.ratio).sum::<f64>() / total;
            let left = |ratio: &dyn Fn(&RatioPoint) -> f64| -> f64 {
                let of = |p: &RatioPoint| (p.weight * (p.ratio - ratio(p))).powi(2);
                others.iter().map(of).sum()
            };
            let of_fit = |p: &RatioPoint| p.terms.iter().zip(&fitted.0).map(|(t, c)| t * c).sum();
            let share = left(&of_fit) / left(&|_| mean);
            println!("{}: {share:.3}", term.legs());
            assert!(share < 0.3, "{}: {share}", term.legs());
        }
    }
}
