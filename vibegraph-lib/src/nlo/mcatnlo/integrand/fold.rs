//! Several radiation points at one Born point, averaged into the weight of one S event.
//!
//! An S event shows its Born alone. The three radiation variables of its weight are
//! integrated over, so their average may be taken before the sign: where the weight
//! changes sign with the radiation, the modulus falls and with it the fraction of
//! negative events, and the cross section stays. An H event shows its radiation and is
//! not folded.
//!
//! # The points
//!
//! As aMC@NLO lays them out (`get_random_x_next_fold`, `mint_module.f90`): the range of
//! each variable is cut into `n` strata, one draw gives the same place in every one of
//! them, and every combination of strata is a point. The Born point, the leg that emits
//! and the one-loop amplitude are common to all. The strata are groups of cells of a grid
//! that is trained [without folding](MatchedIntegrand::train_strata), so that each has
//! about the same part of the variance; until then they have equal lengths.
//!
//! # What the shower is told
//!
//! The scale an S event's shower starts at depends on the radiation. It is that of one of
//! the points, picked by the modulus of its whole weight (`update_shower_scale_Sevents_v2`,
//! `fks_singular.f`), and there of one sector as without folding
//! ([`MatchedWeights::sector_of_scale`]). Averaging therefore changes the distribution of
//! that scale at a Born point wherever points of different sign are averaged.

use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use super::{MatchedIntegrand, MatchedWeights, OneLoop, SampledBorn, Scratch};
use crate::budget::adapt::Adapt;
use crate::hadronic::VEGAS_ALPHA_MAPPED;
use crate::nlo::events::{signed_pick, LeadingOrder};
use crate::nlo::fks::integrand::{Aim, DrawnBorn};
use crate::nlo::fxfx::weights::Reweighting;
use crate::nlo::mcatnlo::point::MatchedBorn;
use crate::nlo::mcatnlo::scale::EventKind;
use crate::unweight::ChannelIntegrand;
use crate::vegas::VegasConfig;

/// Into how many strata the range of each radiation variable of an S event is cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Folding {
    pub xi: usize,
    pub y: usize,
    pub phi: usize,
    /// Average over the legs of the Born that emit too, each with the probability it is
    /// drawn with otherwise. aMC@NLO draws one.
    pub every_mother: bool,
}

impl Default for Folding {
    /// One point.
    fn default() -> Self {
        Self::new(1, 1, 1)
    }
}

/// The energy, the angle and the azimuth, as in the run card's
/// [`folding`](crate::runcard::RunCard::folding).
impl From<[usize; 3]> for Folding {
    fn from([xi, y, phi]: [usize; 3]) -> Self {
        Self::new(xi, y, phi)
    }
}

impl Folding {
    pub const fn new(xi: usize, y: usize, phi: usize) -> Self {
        Self {
            xi,
            y,
            phi,
            every_mother: false,
        }
    }

    /// How often the radiation is drawn for one point, without the average over legs.
    pub fn points(&self) -> usize {
        self.xi * self.y * self.phi
    }

    /// The radiation variables of every point, from the draw of one, each point with its
    /// share in the average.
    fn points_at(
        self,
        [xi, y, phi]: [f64; 3],
        strata: Option<&Strata>,
    ) -> impl Iterator<Item = (f64, [f64; 3])> + '_ {
        let at = |stratum: usize, draw: f64, n: usize| (stratum as f64 + draw) / n as f64;
        (0..self.points()).map(move |point| {
            let (of_xi, rest) = (point % self.xi, point / self.xi);
            let mut radiation = [
                at(of_xi, xi, self.xi),
                at(rest % self.y, y, self.y),
                at(rest / self.y, phi, self.phi),
            ];
            let mut share = 1.0 / self.points() as f64;
            if let Some(strata) = strata {
                share *= strata.place(&mut radiation);
            }
            (share, radiation)
        })
    }
}

/// Per radiation variable, the edges of cells that have the same number of points.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Strata([Vec<f64>; 3]);

impl Strata {
    /// Take uniforms to where the cells are, and give the determinant of the derivatives.
    fn place(&self, uniforms: &mut [f64; 3]) -> f64 {
        let mut jacobian = 1.0;
        for (u, edges) in uniforms.iter_mut().zip(&self.0) {
            let cells = (edges.len() - 1) as f64;
            let cell = ((*u * cells) as usize).min(edges.len() - 2);
            let width = edges[cell + 1] - edges[cell];
            *u = edges[cell] + (*u * cells - cell as f64) * width;
            jacobian *= cells * width;
        }
        jacobian
    }
}

/// Points of each iteration that trains the strata of a channel.
const STRATA_POINTS: usize = 2000;
const STRATA_ITERATIONS: usize = 5;

/// What the points at one Born have in common, filled by the first of them.
#[derive(Default)]
pub(super) struct SameBorn {
    /// Whether the Born passes the cuts, and with merging what it multiplies its terms by.
    pub accepted: Option<(bool, Option<Reweighting>)>,
    /// `None` in it where the Born fails the cuts.
    pub value: Option<Option<MatchedBorn>>,
    /// The terms on Born kinematics alone, before they are spread over the radiation. One
    /// decision on evaluating the one-loop amplitude holds for all points.
    pub terms: Option<MatchedWeights>,
}

/// The weights at a point of the hypercube: of one radiation point, or of those that an S
/// event is the average of.
#[derive(Clone, Debug)]
pub struct FoldedWeights {
    /// Each as it would be without folding, with its share in the average. Never empty.
    pub points: Vec<(f64, MatchedWeights)>,
}

impl FoldedWeights {
    /// The signed weight.
    pub fn sum(&self) -> f64 {
        (self.points.iter())
            .map(|(share, point)| share * point.sum())
            .sum()
    }

    pub(super) fn leading_order(&self) -> LeadingOrder {
        let mean = |of: fn(&LeadingOrder) -> f64| {
            let of_points = self.points.iter();
            of_points
                .map(|(share, p)| share * of(&p.leading_order))
                .sum()
        };
        LeadingOrder {
            all: mean(|l| l.all),
            without_virtual: mean(|l| l.without_virtual),
        }
    }

    /// The average of an S event for each of the `copies`, with the terms on Born
    /// kinematics that `born` gives.
    fn of_copies(&self, copies: usize, born: impl Fn(&MatchedWeights) -> &Vec<f64>) -> Vec<f64> {
        let mut mean = vec![0.0; copies];
        for (share, point) in &self.points {
            for (mean, weight) in mean.iter_mut().zip(point.of_copies(born(point), copies)) {
                *mean += share * weight;
            }
        }
        mean
    }

    /// The weights an event is picked from by [`signed_pick`]: of each of the `copies` for
    /// S, and for H of each copy in the first sector, then in the next.
    pub(super) fn picked_from(&self, kind: EventKind, copies: usize) -> Vec<f64> {
        match kind {
            EventKind::S => self.of_copies(copies, |point| &point.born),
            EventKind::H => {
                let sectors = &self.points[0].1.sectors;
                (sectors.iter().flat_map(|s| &s.weights).copied()).collect()
            }
        }
    }

    /// An estimate of the modulus that the point's events have with the one-loop amplitude
    /// evaluated, as the weights themselves are one of their sum.
    pub(super) fn modulus(&self, kind: EventKind, copies: usize) -> f64 {
        let size = |weights: Vec<f64>| weights.iter().map(|w| w.abs()).sum::<f64>();
        let with = |of: fn(&SampledBorn) -> &Vec<f64>| {
            size(self.of_copies(copies, |point| {
                point.sampled.as_ref().map_or(&point.born, of)
            }))
        };
        match &self.points[0].1.sampled {
            None => size(self.picked_from(kind, copies)),
            Some(sampled) => {
                let near = with(|sampled| &sampled.with_stand_in);
                let evaluated = with(|sampled| &sampled.evaluated);
                near + (evaluated - near) / sampled.probability
            }
        }
    }

    /// The point whose shower scale an S event of a flavour copy takes, at the uniform
    /// `draw`; the only one without folding.
    pub fn point_of_scale(&self, copy: usize, draw: f64) -> &MatchedWeights {
        let weights: Vec<f64> = (self.points.iter())
            .map(|(share, p)| share * p.of_copies(&p.born, copy + 1)[copy])
            .collect();
        &self.points[signed_pick(&weights, draw).map_or(0, |pick| pick.index)].1
    }
}

impl MatchedIntegrand<'_> {
    /// [`weights`](MatchedIntegrand::weights) with the average of an S event.
    pub fn folded_weights(&self, channel: usize, u: &[f64]) -> FoldedWeights {
        let scratch = &mut *self.scratch.get_or_default().borrow_mut();
        let (drawn, _) = self.draw_born(channel, u, scratch);
        self.fold(channel, u, &drawn, OneLoop::Sampled, scratch, true)
    }

    /// Cut the range of every radiation variable of the S events into strata that each
    /// have about the same part of the variance, by a grid that adapts to the events
    /// without folding, as aMC@NLO's does. Nothing where nothing is folded. It changes
    /// no integral.
    pub(super) fn train_strata(&mut self, seed: u64) {
        if self.folding.points() == 1 {
            return;
        }
        let trained = (0..self.fks.channels().len())
            .into_par_iter()
            .map(|index| {
                let channel = &self.fks.channels()[index];
                let roles = self.coordinate_roles(index);
                let mut grid = VegasConfig::new(VEGAS_ALPHA_MAPPED).grid(&roles);
                let scratch = &mut Scratch::default();
                let weight = |u: &[f64]| {
                    let drawn = self.fks.draw_born(index, u, Aim::Born);
                    let same = &mut SameBorn::default();
                    let one_loop = OneLoop::StandIn;
                    let kind = EventKind::S;
                    let weights =
                        self.evaluate(kind, channel, u, &drawn, one_loop, same, scratch, false);
                    let of_copies = weights.of_copies(&weights.born, self.copies(channel).len());
                    of_copies.iter().map(|w| w.abs()).sum()
                };
                let mut rng = ChaCha8Rng::seed_from_u64(seed);
                rng.set_stream(index as u64);
                grid.adapt(weight, STRATA_POINTS, STRATA_ITERATIONS, &mut rng);
                let first = self.fks.born_ndim(channel);
                Some(Strata([0, 1, 2].map(|n| grid.xi()[first + n].clone())))
            })
            .collect();
        self.strata = trained;
    }

    /// The point `u` of the channel `index`; `keep` as for [`MatchedIntegrand::evaluate`].
    pub(super) fn fold(
        &self,
        index: usize,
        u: &[f64],
        drawn: &DrawnBorn,
        one_loop: OneLoop,
        scratch: &mut Scratch,
        keep: bool,
    ) -> FoldedWeights {
        let (kind, channel) = self.channel(index);
        let mut same = SameBorn::default();
        let folding = match kind {
            EventKind::S => self.folding,
            EventKind::H => Folding::default(),
        };
        let first = self.fks.born_ndim(channel);
        let (radiation, pick) = ([0, 1, 2].map(|n| u[first + n]), u[first + 3]);
        // The uniforms that pick each mother, with its share.
        let mothers: Vec<(f64, f64)> = if folding.every_mother {
            let mut below = 0.0;
            let shares = &self.group_shares[kind as usize][channel.born];
            (shares.iter())
                .map(|&share| {
                    below += share;
                    (share, below - 0.5 * share)
                })
                .collect()
        } else {
            vec![(1.0, pick)]
        };
        let mut at = u.to_vec();
        let mut points = Vec::with_capacity(folding.points() * mothers.len());
        let strata = match folding.points() {
            1 => None,
            _ => self.strata[index].as_ref(),
        };
        for (of_point, radiation) in folding.points_at(radiation, strata) {
            at[first..first + 3].copy_from_slice(&radiation);
            for &(share, pick) in &mothers {
                at[first + 3] = pick;
                let weights = self.evaluate(
                    kind, channel, &at, drawn, one_loop, &mut same, scratch, keep,
                );
                points.push((share * of_point, weights));
            }
        }
        FoldedWeights { points }
    }
}

#[cfg(test)]
mod tests;
