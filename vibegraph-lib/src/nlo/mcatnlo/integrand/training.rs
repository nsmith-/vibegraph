//! What a matched integrand can learn before it is integrated: what its
//! [fixed-order](MatchedIntegrand::fixed_order) integrand learns, and the shares of the
//! groups of sectors, for S and for H events. None of it changes an integral.

use rand::Rng;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use super::fold::{SameBorn, Strata};
use super::{EventKind, MatchedIntegrand, OneLoop, Scratch};
use crate::nlo::fks::integrand::{
    counts, drawn_share, sector_shares, surveyor, OtherBorns, Survey, Trained, EMISSION_NDIM,
};

/// What [`MatchedIntegrand::train`] found, for an integrand of the same process to have
/// again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrainedEvents {
    fixed_order: Trained,
    /// Of S and of H, per Born.
    group_shares: [Vec<Vec<f64>>; 2],
    /// Of the S events of each channel, where they are folded.
    strata: Vec<Option<Strata>>,
}

const KINDS: [EventKind; 2] = [EventKind::S, EventKind::H];

impl MatchedIntegrand<'_> {
    /// Train on points of its own: the [fixed-order](super::FksIntegrand::train) integrand
    /// first, then the draw of the leg that emits, then the strata of a fold.
    pub fn train(&mut self, survey: Survey, seed: u64) {
        self.fks.train(survey, seed);
        let borns = self.borns.len();
        let channels: Vec<Vec<usize>> = (0..borns)
            .map(|born| {
                let all = self.fks.channels().iter().enumerate();
                all.filter(|(_, c)| c.born == born).map(|c| c.0).collect()
            })
            .collect();
        let mut squares: [Vec<Vec<f64>>; 2] = (self.group_shares.each_ref())
            .map(|borns| borns.iter().map(|of| vec![0.0; of.len()]).collect());
        for round in 1..=survey.rounds {
            for kind in KINDS {
                // The rounds after those of the fixed-order integrand.
                let round = survey.rounds * (1 + kind as usize) + round;
                let steps: Vec<Vec<f64>> = (0..borns)
                    .into_par_iter()
                    .map(|born| {
                        let mut rng = surveyor(seed, born, round);
                        self.emission_squares(kind, &channels[born], survey.points, &mut rng)
                    })
                    .collect();
                for (born, step) in steps.into_iter().enumerate() {
                    let squares = &mut squares[kind as usize][born];
                    for (sum, square) in squares.iter_mut().zip(step) {
                        *sum += square;
                    }
                    if let Some(shares) = sector_shares(squares) {
                        self.group_shares[kind as usize][born] = shares;
                    }
                }
            }
        }
        self.train_strata(seed);
    }

    /// Of every group of a Born with the fixed-order `channels`: the mean square of the
    /// weight of its emission, up to a common factor.
    fn emission_squares(
        &self,
        kind: EventKind,
        channels: &[usize],
        points: usize,
        rng: &mut impl Rng,
    ) -> Vec<f64> {
        let scratch = &mut Scratch::default();
        let born = self.fks.channels()[channels[0]].born;
        let shares = &self.group_shares[kind as usize][born];
        let map_shares = self.fks.map_shares()[born];
        let mut squares = vec![0.0; shares.len()];
        for _ in 0..points {
            let map = drawn_share(map_shares, rng.random());
            let channel = &self.fks.channels()[channels[map]];
            let ndim = self.fks.born_ndim(channel) + EMISSION_NDIM;
            let u: Vec<f64> = (0..ndim).map(|_| rng.random()).collect();
            let drawn = self.fks.draw_born(channel, &u);
            let same = &mut SameBorn::default();
            let one_loop = OneLoop::StandIn;
            let weights = self.evaluate(kind, channel, &u, &drawn, one_loop, same, scratch, false);
            let of_sectors = weights.sectors.iter().flat_map(|s| &s.weights);
            let emission = of_sectors.sum::<f64>() / map_shares[map];
            let group = drawn_share(shares, u[ndim - 1]);
            if emission.is_finite() {
                if let Some(square) = squares.get_mut(group) {
                    *square += emission * emission * shares[group];
                }
            }
        }
        squares
    }

    /// What the training found.
    pub fn trained(&self) -> TrainedEvents {
        TrainedEvents {
            fixed_order: self.fks.trained(),
            group_shares: self.group_shares.clone(),
            strata: self.strata.clone(),
        }
    }

    /// Put back what an integrand of the same process, beams and cuts was
    /// [trained](Self::train) to. The value of a point depends on it.
    pub fn restore(&mut self, trained: &TrainedEvents) -> Result<(), OtherBorns> {
        let counts = |shares: &[Vec<Vec<f64>>; 2]| shares.each_ref().map(|of| counts(of));
        if counts(&trained.group_shares) != counts(&self.group_shares)
            || trained.strata.len() != self.strata.len()
        {
            return Err(OtherBorns);
        }
        self.fks.restore(&trained.fixed_order)?;
        self.group_shares = trained.group_shares.clone();
        self.strata = trained.strata.clone();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    use super::*;
    use crate::nlo::fks::integrand::equal_shares;
    use crate::nlo::fks::jet_tests::{densities, process};
    use crate::nlo::fks::point::FksProcess;
    use crate::nlo::mcatnlo::integrand_tests::with_loops;
    use crate::unweight::ChannelIntegrand;

    /// The emission of each group times the probability it is drawn with adds up to the
    /// same for trained shares and for equal ones, and S and H have their own.
    ///
    /// Catches a probability that is not the one a group is drawn with and shares of the
    /// other kind of event or another Born. Blind to shares that are not the best.
    #[test]
    fn groups_drawn_by_their_shares_add_up() {
        let (sets, evaluated, provider) = process("p p > e+ e- j");
        let process = FksProcess::folded(&sets, &evaluated, &provider).unwrap();
        let pdf = densities();
        let mut trained = with_loops(&process, &pdf, 0.1);
        let survey = Survey {
            points: 300,
            rounds: 2,
            one_loop_points: 30,
        };
        trained.train(survey, 1);
        let mut equal = with_loops(&process, &pdf, 0.1);
        equal.restore(&trained.trained()).unwrap();
        for shares in equal.group_shares.iter_mut().flatten() {
            *shares = equal_shares(shares.len());
        }
        let [of_s, of_h] = &trained.group_shares;
        assert!(of_s.iter().zip(of_h).all(|(s, h)| s != h));

        let emission = |integrand: &MatchedIntegrand, channel: usize, u: &mut [f64]| {
            let fixed_order = integrand.fks.channels().len();
            let born = integrand.fks.channels()[channel % fixed_order].born;
            let pick = u.len() - 2;
            let (mut sum, mut size, mut below) = (0.0, 0.0, 0.0);
            for share in &integrand.group_shares[channel / fixed_order][born] {
                u[pick] = below + share / 2.0;
                let weights = integrand.weights(channel, u);
                let part: f64 = weights.sectors.iter().flat_map(|s| &s.weights).sum();
                sum += share * part;
                size += share * part.abs();
                below += share;
            }
            assert!((below - 1.0).abs() < 1e-12);
            (sum, size)
        };
        let mut rng = ChaCha8Rng::seed_from_u64(3);
        let mut compared = [0; 2];
        for n in 0..400 {
            let channel = n % trained.channel_count();
            let ndim = trained.channel_grid_ndim(channel);
            let mut u: Vec<f64> = (0..=ndim).map(|_| rng.random()).collect();
            let (got, size) = emission(&trained, channel, &mut u);
            let (want, _) = emission(&equal, channel, &mut u);
            assert!((got - want).abs() <= 1e-10 * size, "{got} against {want}");
            compared[2 * channel / trained.channel_count()] += usize::from(size > 0.0);
        }
        assert!(compared.iter().all(|&n| n > 50), "{compared:?}");
    }
}
