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
//! and the one-loop amplitude are common to all. There the strata are groups of cells of
//! the integration's grid; here they have equal lengths in the variable that the grid is
//! over. Every weight of a single point counts as it would without folding, divided by
//! the number of points.
//!
//! # What the shower is told
//!
//! The scale an S event's shower starts at depends on the radiation. It is that of one of
//! the points, picked by the modulus of its whole weight (`update_shower_scale_Sevents_v2`,
//! `fks_singular.f`), and there of one sector as without folding
//! ([`MatchedWeights::sector_of_scale`]). Averaging therefore changes the distribution of
//! that scale at a Born point wherever points of different sign are averaged.

use super::{MatchedIntegrand, MatchedWeights, OneLoop, SampledBorn, Scratch};
use crate::nlo::events::{signed_pick, LeadingOrder};
use crate::nlo::fks::integrand::{DrawnBorn, FksChannel};
use crate::nlo::fxfx::weights::Reweighting;
use crate::nlo::mcatnlo::point::MatchedBorn;
use crate::nlo::mcatnlo::scale::EventKind;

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

    /// The radiation variables of every point, from the draw of one.
    fn strata(self, [xi, y, phi]: [f64; 3]) -> impl Iterator<Item = [f64; 3]> {
        let at = |stratum: usize, draw: f64, n: usize| (stratum as f64 + draw) / n as f64;
        (0..self.points()).map(move |point| {
            let (of_xi, rest) = (point % self.xi, point / self.xi);
            [
                at(of_xi, xi, self.xi),
                at(rest % self.y, y, self.y),
                at(rest / self.y, phi, self.phi),
            ]
        })
    }
}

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
        let (kind, channel) = self.channel(channel);
        let scratch = &mut *self.scratch.get_or_default().borrow_mut();
        let drawn = self.fks.draw_born(channel, u);
        self.fold(kind, channel, u, &drawn, OneLoop::Sampled, scratch, true)
    }

    /// `keep` as for [`MatchedIntegrand::evaluate`].
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fold(
        &self,
        kind: EventKind,
        channel: &FksChannel,
        u: &[f64],
        drawn: &DrawnBorn,
        one_loop: OneLoop,
        scratch: &mut Scratch,
        keep: bool,
    ) -> FoldedWeights {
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
        for radiation in folding.strata(radiation) {
            at[first..first + 3].copy_from_slice(&radiation);
            for &(share, pick) in &mothers {
                at[first + 3] = pick;
                let weights = self.evaluate(
                    kind, channel, &at, drawn, one_loop, &mut same, scratch, keep,
                );
                points.push((share / folding.points() as f64, weights));
            }
        }
        FoldedWeights { points }
    }
}

#[cfg(test)]
mod tests;
