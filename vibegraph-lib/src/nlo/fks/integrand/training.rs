//! What an integrand can learn before it is integrated: the shares of the phase-space
//! maps of each Born, and what stands in for its one-loop amplitude. Neither changes the
//! integral, for any values.

use nalgebra::{DMatrix, DVector};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{
    boost_z, drawn_share, Aim, Beams, BornDrawn, Draw, DrawnBorn, FksChannel, FksIntegrand,
    Momentum, Scales, EMISSION_NDIM,
};
use crate::hadronic::VEGAS_ALPHA_MAPPED;
use crate::nlo::dipole::kinematics::massless_dot;
use crate::nlo::fks::limits::ALPHA_S_OVER_2PI;
use crate::nlo::fks::point::{BoundFks, FksScratch, Term};
use crate::nlo::integrand::observable::FinalStateBuffer;
use crate::phasespace::kleiss_pittau_step;
use crate::sampler::{fill_uniforms, AdaptiveSampler, Refine};
use crate::unweight::ChannelIntegrand;
use crate::vegas::{VegasConfig, VegasGrid};

/// How much is spent on it, for each Born.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Survey {
    /// Points of each of the rounds in which the shares move.
    pub points: usize,
    pub rounds: usize,
    /// Points of each of the [`GRID_ROUNDS`] in which the grid of a phase-space map adapts
    /// to the Born, for each [`Aim`]. They take the Born alone, some ten times faster than
    /// the points of the shares.
    pub grid_points: usize,
    /// Points with a one-loop amplitude.
    pub one_loop_points: usize,
}

/// What [`FksIntegrand::train`] found, for an integrand of the same process to have again.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Trained {
    /// Of the maps of each Born.
    shares: Vec<Vec<f64>>,
    /// Of the sectors of each Born.
    sector_shares: Vec<Vec<f64>>,
    born_grids: Option<[Vec<VegasGrid>; 2]>,
    one_loop_ratios: Vec<OneLoopRatio>,
}

/// The rounds in which the grids of the phase-space maps adapt.
pub const GRID_ROUNDS: usize = 6;

/// What was learnt does not fit the Borns of an integrand.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error("the Born processes, their phase-space maps and sectors are not those of the training")]
pub struct OtherBorns;

/// The least share of a map, over an equal one. A map that a survey finds useless can be
/// the only one that covers a region the survey did not see.
const LEAST_SHARE: f64 = 0.1;

/// The same of a sector.
const LEAST_SECTOR_SHARE: f64 = 0.2;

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

/// The generator of one round of one Born.
pub(in crate::nlo) fn surveyor(seed: u64, born: usize, round: usize) -> ChaCha8Rng {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    rng.set_stream(STREAMS | ((born as u64) << 16) | round as u64);
    rng
}

/// What a round of points says of the shares of one Born.
struct Step {
    maps: Option<Vec<f64>>,
    /// Of every sector: the mean square of the weight of its emission, up to a factor.
    squares: Vec<f64>,
}

/// Shares with the part `least` of them equal.
fn with_least(least: f64, shares: impl ExactSizeIterator<Item = f64>) -> Vec<f64> {
    let equal = least / shares.len() as f64;
    shares.map(|share| equal + (1.0 - least) * share).collect()
}

/// How many shares there are of each Born.
pub(in crate::nlo) fn counts<T: AsRef<[f64]>>(shares: &[T]) -> Vec<usize> {
    shares.iter().map(|of| of.as_ref().len()).collect()
}

/// The shares of sectors of least variance, each as the root of its mean square.
pub(in crate::nlo) fn sector_shares(squares: &[f64]) -> Option<Vec<f64>> {
    let total: f64 = squares.iter().map(|square| square.sqrt()).sum();
    (total > 0.0 && total.is_finite()).then(|| {
        let shares = squares.iter().map(|square| square.sqrt() / total);
        with_least(LEAST_SECTOR_SHARE, shares)
    })
}

/// The least of `p_T²` and `min(p_T²) ΔR²` among the partons, infinite without any.
fn lowest_kt2(partons: &[usize], momenta: &[Momentum]) -> f64 {
    let pt2 = |p: &Momentum| p.px() * p.px() + p.py() * p.py();
    let rapidity = |p: &Momentum| 0.5 * ((p.e() + p.pz()) / (p.e() - p.pz())).ln();
    let mut lowest = f64::INFINITY;
    for (n, &k) in partons.iter().enumerate() {
        let p = &momenta[k];
        lowest = lowest.min(pt2(p));
        for q in partons[..n].iter().map(|&l| &momenta[l]) {
            let between = (p.px() * q.px() + p.py() * q.py()) / (pt2(p) * pt2(q)).sqrt();
            let azimuth = between.clamp(-1.0, 1.0).acos();
            let distance = (rapidity(p) - rapidity(q)).powi(2) + azimuth * azimuth;
            lowest = lowest.min(pt2(p).min(pt2(q)) * distance);
        }
    }
    lowest
}

impl FksIntegrand<'_> {
    /// Train on points of its own. The integrals of trained integrands with different
    /// `seed`s are independent.
    pub fn train(&mut self, survey: Survey, seed: u64) {
        self.born_grids = None;
        let borns = 0..self.draws.len();
        let channels: Vec<Vec<usize>> = (borns.clone())
            .map(|born| {
                let of_born = |c: &usize| self.channels[*c].born == born;
                (0..self.channels.len()).filter(of_born).collect()
            })
            .collect();
        if self.settings.virtual_share < 1.0 {
            self.one_loop_ratios = (borns.clone().into_par_iter())
                .map(|born| {
                    let mut rng = surveyor(seed, born, 0);
                    self.one_loop_ratio(&channels[born], survey.one_loop_points, &mut rng)
                })
                .collect();
        }
        // The mean squares of the emission's weight in each sector.
        let mut squares: Vec<Vec<f64>> = (self.sector_shares.iter())
            .map(|sectors| vec![0.0; sectors.len()])
            .collect();
        for round in 1..=survey.rounds {
            let steps: Vec<Option<Step>> = (borns.clone().into_par_iter())
                .map(|born| {
                    let mut rng = surveyor(seed, born, round);
                    self.step(&channels[born], survey.points, &mut rng)
                })
                .collect();
            for (born, step) in steps.into_iter().enumerate() {
                let Some(step) = step else { continue };
                if let (Draw::Protons(draw), Some(maps)) = (&mut self.draws[born], step.maps) {
                    draw.set_shares(maps);
                }
                for (sum, square) in squares[born].iter_mut().zip(step.squares) {
                    *sum += square;
                }
                if let Some(shares) = sector_shares(&squares[born]) {
                    self.sector_shares[born] = shares;
                }
            }
        }
        if survey.grid_points > 0 && matches!(self.beams, Beams::Protons { .. }) {
            self.born_grids = Some([Aim::Born, Aim::Event].map(|aim| {
                (0..self.channels.len())
                    .into_par_iter()
                    .map(|channel| self.born_grid(channel, aim, survey.grid_points, seed))
                    .collect()
            }));
        }
    }

    /// A grid adapted to the Born of a channel.
    fn born_grid(&self, channel: usize, aim: Aim, points: usize, seed: u64) -> VegasGrid {
        let ndim = self.born_ndim(&self.channels[channel]);
        let roles = &self.coordinate_roles(channel)[..ndim];
        let mut grid = VegasConfig::new(VEGAS_ALPHA_MAPPED).grid(roles);
        let stream = self.grid_stream(channel, aim);
        let scratch = &mut FksScratch::default();
        let mut r = vec![0.0; ndim];
        let mut u = vec![0.0; ndim];
        let mut bins = vec![0; ndim];
        let mut record = vec![0; ndim];
        for round in 0..GRID_ROUNDS {
            let mut rng = surveyor(seed, stream, round);
            let mut found = grid.accumulator();
            for _ in 0..points {
                fill_uniforms(&mut rng, &mut r);
                let jacobian = grid.draw_recorded(&r, &mut u, &mut bins);
                AdaptiveSampler::<f64>::unpack(&grid, &bins, 0, &mut record);
                let drawn = self.map_born(&self.channels[channel], &u);
                let size = self.size_of(channel, &drawn, aim, scratch);
                grid.accumulate(&mut found, size * jacobian, &record);
            }
            grid.refine(&found, points);
        }
        grid
    }

    /// Whether it was trained to draw Borns by their size.
    pub(in crate::nlo) fn has_born_grids(&self) -> bool {
        self.born_grids.is_some()
    }

    /// The sizes of `points` Borns drawn in a channel, zeros included.
    pub(in crate::nlo) fn sizes(
        &self,
        channel: usize,
        aim: Aim,
        points: usize,
        seed: u64,
    ) -> Vec<f64> {
        // The round after those of its grid.
        let stream = self.grid_stream(channel, aim);
        let mut rng = surveyor(seed, stream, GRID_ROUNDS);
        let scratch = &mut FksScratch::default();
        let mut u = vec![0.0; self.born_ndim(&self.channels[channel])];
        let sizes = (0..points).map(|_| {
            fill_uniforms(&mut rng, &mut u);
            self.size_of(channel, &self.draw_born(channel, &u, aim), aim, scratch)
        });
        sizes.collect()
    }

    /// Where the generators of the grid of a channel start, after those of the Borns.
    fn grid_stream(&self, channel: usize, aim: Aim) -> usize {
        self.draws.len() + 2 * channel + aim as usize
    }

    /// The size of the weights at a Born, up to a factor.
    ///
    /// Where the cuts reject it but an event from it may pass, that is the Born without a
    /// Sudakov factor times the lesser of one and `k_T²` over the square of the jets'
    /// `p_T`: the emission has to be the harder parton there, and the share of the sector
    /// in which it is the unresolved one falls like that.
    pub(in crate::nlo) fn size_of(
        &self,
        channel: usize,
        drawn: &DrawnBorn,
        aim: Aim,
        scratch: &mut FksScratch,
    ) -> f64 {
        if drawn.measure == 0.0 {
            return 0.0;
        }
        let channel = &self.channels[channel];
        let beta = self.laboratory(drawn.fractions);
        let momenta: Vec<_> = (drawn.momenta.iter().map(|p| boost_z(*p, beta))).collect();
        let mut buffer = FinalStateBuffer::default();
        let point = buffer.select(&channel.born_outgoing, &momenta);
        let passes = channel.observable.accepts(&point);
        let (scales, factor) = match self.merging.as_deref() {
            _ if !passes && aim == Aim::Born => return 0.0,
            None => (self.scales.scales(Term::Born, &point), 1.0),
            Some(merging) => {
                let clustered = merging.born(channel.born, &drawn.momenta);
                match self.reweighted(merging, clustered) {
                    Some(s) => (s.scales, s.sudakov.factor()),
                    None if aim == Aim::Born => return 0.0,
                    None => {
                        let mu = self.settings.jet_pt.max(1.0);
                        (Scales { mu_r: mu, mu_f: mu }, 1.0)
                    }
                }
            }
        };
        let hardness = lowest_kt2(&channel.born_outgoing.partons, &momenta);
        let below = (hardness / self.settings.jet_pt.powi(2)).min(1.0);
        let born = BornDrawn {
            born: channel.born,
            momenta: &drawn.momenta,
            fractions: drawn.fractions,
            measure: drawn.measure,
        };
        let term = &self.process.process().borns()[channel.born];
        let incoming = [term.legs().pdg()[0], term.legs().pdg()[1]];
        let luminosity = self.luminosity(term.copies(), incoming, drawn.fractions, scales.mu_f);
        let coupling = (self.alpha_s)(scales.mu_r).powi(term.outgoing_partons() as i32);
        let s = 4.0 * drawn.momenta[0].e() * drawn.momenta[1].e();
        let value = self.process.born_alone(&born, scratch);
        (drawn.measure * value * luminosity * coupling * factor * below / s).abs()
    }

    /// What the training found.
    pub fn trained(&self) -> Trained {
        Trained {
            shares: self.map_shares().iter().map(|of| of.to_vec()).collect(),
            sector_shares: self.sector_shares.clone(),
            born_grids: self.born_grids.clone(),
            one_loop_ratios: self.one_loop_ratios.clone(),
        }
    }

    /// Put back what an integrand of the same process, beams and cuts was
    /// [trained](Self::trained) to. The value of a point depends on it.
    pub fn restore(&mut self, trained: &Trained) -> Result<(), OtherBorns> {
        if counts(&trained.shares) != counts(&self.map_shares())
            || counts(&trained.sector_shares) != counts(&self.sector_shares)
            || trained.one_loop_ratios.len() != self.draws.len()
            || !(trained.born_grids.iter().flatten()).all(|grids| self.fits(grids))
        {
            return Err(OtherBorns);
        }
        for (draw, shares) in self.draws.iter_mut().zip(&trained.shares) {
            if let Draw::Protons(draw) = draw {
                draw.set_shares(shares.clone());
            }
        }
        self.sector_shares = trained.sector_shares.clone();
        self.born_grids = trained.born_grids.clone();
        self.one_loop_ratios = trained.one_loop_ratios.clone();
        Ok(())
    }

    /// Whether there is a grid for every channel, over the uniforms of its Born.
    fn fits(&self, grids: &[VegasGrid]) -> bool {
        grids.len() == self.channels.len()
            && (grids.iter().zip(&self.channels)).all(|(g, c)| g.ndim() == self.born_ndim(c))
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

    /// A step of the shares of the maps of one Born towards the least variance of the whole
    /// weight, emission and all, and what its sectors contribute to it.
    fn step(&self, channels: &[usize], points: usize, rng: &mut ChaCha8Rng) -> Option<Step> {
        let born = self.channels[channels[0]].born;
        let sectors = &self.sector_shares[born];
        let mut squares = vec![0.0; sectors.len()];
        let Draw::Protons(draw) = &self.draws[self.channels[channels[0]].born] else {
            return None;
        };
        let shares = draw.shares();
        let mut variance = vec![0.0; shares.len()];
        for _ in 0..points {
            let map = drawn_share(shares, rng.random());
            let u: Vec<f64> = (0..draw.ndim() + EMISSION_NDIM)
                .map(|_| rng.random())
                .collect();
            let weighted = self.weighted(channels[map], &u);
            let value = weighted.iter().map(|w| w.weight).sum::<f64>() / shares[map];
            if value == 0.0 || !value.is_finite() {
                continue;
            }
            let of_sector = weighted.iter().filter(|w| w.contribution.sector.is_some());
            let emission = of_sector.map(|w| w.weight).sum::<f64>() / shares[map];
            let sector = drawn_share(sectors, u[u.len() - 1]);
            if let Some(square) = squares.get_mut(sector) {
                *square += emission * emission * sectors[sector];
            }
            let at = draw.draw(map, &u).configuration;
            let densities = draw.channel_densities(&at);
            let total = draw.density(&at);
            for (variance, density) in variance.iter_mut().zip(densities) {
                *variance += value * value * density / total;
            }
        }
        let maps = kleiss_pittau_step(shares, &variance, 0.5)
            .map(|next| with_least(LEAST_SHARE, next.into_iter()));
        Some(Step { maps, squares })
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
    use crate::nlo::fks::integrand::{SectorChoice, Settings};
    use crate::nlo::fks::jet_tests::{densities, integrand, process};
    use crate::nlo::fks::point::FksProcess;
    use crate::unweight::ChannelIntegrand;

    /// The Born drawn through the grids of a training integrates to the same as without
    /// them, with less variance; those for events reach below the jet cut, and those for
    /// Borns do not waste points there.
    ///
    /// Catches a missing or doubled determinant, a grid of another channel or aim, and
    /// grids that learnt nothing. Blind to a grid that is not the best, and to a region
    /// with much less than a per cent of the integral.
    #[test]
    fn grids_of_the_born_change_its_variance_and_not_its_integral() {
        let (sets, evaluated, provider) = process("p p > e+ e- j");
        let process = FksProcess::folded(&sets, &evaluated, &provider).unwrap();
        let pdf = densities();
        let untrained = integrand(&process, &pdf, Settings::default());
        let mut trained = integrand(&process, &pdf, Settings::default());
        let survey = Survey {
            points: 0,
            rounds: 0,
            grid_points: 2000,
            one_loop_points: 1,
        };
        trained.train(survey, 1);
        let scratch = &mut FksScratch::default();
        // The mean, its error and the root of the mean square of the Born's size, and the
        // part of the mean from Borns below the jet cut.
        let mut sample = |of: &FksIntegrand, channel: usize, aim: Aim| {
            let mut rng = ChaCha8Rng::seed_from_u64(channel as u64);
            let n = 20_000;
            let (mut sum, mut square, mut below) = (0.0, 0.0, 0.0);
            for _ in 0..n {
                let u: Vec<f64> = (0..of.channel_grid_ndim(channel))
                    .map(|_| rng.random())
                    .collect();
                let drawn = of.draw_born(channel, &u, aim);
                let size = of.size_of(channel, &drawn, aim, scratch);
                sum += size;
                square += size * size;
                let pt = drawn.momenta.last().unwrap();
                if pt.px().hypot(pt.py()) < of.settings.jet_pt {
                    below += size;
                }
            }
            let (mean, square) = (sum / n as f64, square / n as f64);
            let error = ((square - mean * mean) / n as f64).sqrt();
            (mean, error, square.sqrt(), below / sum)
        };
        let mut pulls = Vec::new();
        for channel in 0..trained.channels.len() {
            for aim in [Aim::Born, Aim::Event] {
                let (flat, flat_error, flat_root, _) = sample(&untrained, channel, aim);
                let (mean, error, root, below) = sample(&trained, channel, aim);
                let pull = (mean - flat) / flat_error.hypot(error);
                let rest = |root: f64, mean: f64| (root / mean).powi(2) - 1.0;
                let gain = rest(flat_root, flat) / rest(root, mean);
                println!("{channel} {aim:?}: {mean:.4e} {pull:+.2} variance /{gain:.1} {below:.3}");
                assert!(pull.abs() < 4.5, "channel {channel} {aim:?}: {pull}");
                assert!(gain > 2.0, "channel {channel} {aim:?}: {gain}");
                assert_eq!(below > 0.0, aim == Aim::Event, "channel {channel}: {below}");
                pulls.push(pull * pull);
            }
        }
        let chi2 = pulls.iter().sum::<f64>() / pulls.len() as f64;
        assert!(chi2 < 2.0, "{chi2}");
    }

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

    /// The emission in each sector times the probability it is drawn with, after a
    /// training, adds up to the emission in all of them.
    ///
    /// Catches a probability that is not the one a sector is drawn with, and one that
    /// training left out.
    #[test]
    fn sectors_drawn_by_their_shares_add_up() {
        let (sets, evaluated, provider) = process("p p > e+ e- j");
        let process = FksProcess::folded(&sets, &evaluated, &provider).unwrap();
        let pdf = densities();
        let mut drawn = integrand(&process, &pdf, Settings::default());
        let survey = Survey {
            points: 200,
            rounds: 2,
            grid_points: 100,
            one_loop_points: 0,
        };
        drawn.train(survey, 1);
        let emission = |integrand: &FksIntegrand, channel: usize, u: &[f64]| -> f64 {
            let weighted = integrand.weighted(channel, u);
            let of_sector = weighted.iter().filter(|w| w.contribution.sector.is_some());
            of_sector.map(|w| w.weight).sum()
        };
        let mut rng = ChaCha8Rng::seed_from_u64(3);
        let mut compared = 0;
        for n in 0..300 {
            let channel = n % drawn.channel_count();
            let mut u: Vec<f64> = (0..drawn.channel_grid_ndim(channel))
                .map(|_| rng.random())
                .collect();
            drawn.settings.sectors = SectorChoice::Sum;
            let want = emission(&drawn, channel, &u);
            drawn.settings.sectors = SectorChoice::Draw;
            let shares = &drawn.sector_shares[drawn.channels[channel].born];
            assert!((shares.iter().sum::<f64>() - 1.0).abs() < 1e-12);
            assert!(shares
                .iter()
                .any(|s| (s * shares.len() as f64 - 1.0).abs() > 0.1));
            let (mut got, mut size, mut below) = (0.0, 0.0, 0.0);
            for share in shares {
                *u.last_mut().unwrap() = below + share / 2.0;
                let part = share * emission(&drawn, channel, &u);
                got += part;
                size += part.abs();
                below += share;
            }
            assert!((got - want).abs() <= 1e-10 * size, "{got} against {want}");
            compared += usize::from(size > 0.0);
        }
        assert!(compared > 100, "{compared}");
    }
}
