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

use super::{MatchedIntegrand, MatchedWeights, Scratch};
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
    /// Average over the legs of the Born that emit too, rather than draw one. aMC@NLO
    /// draws one.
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
    /// The weight of each term on Born kinematics before it is spread over the radiation,
    /// with whether it is the leading-order one, and whether there was a one-loop
    /// amplitude.
    pub terms: Option<(Vec<(f64, bool)>, bool)>,
}

/// The weights at a point of the hypercube: of one radiation point, or of those that an S
/// event is the average of.
#[derive(Clone, Debug)]
pub struct FoldedWeights {
    /// Each as it would be without folding. Never empty.
    pub points: Vec<MatchedWeights>,
}

impl FoldedWeights {
    /// The signed weight.
    pub fn sum(&self) -> f64 {
        self.points.iter().map(MatchedWeights::sum).sum::<f64>() / self.points.len() as f64
    }

    pub(super) fn leading_order(&self) -> LeadingOrder {
        let mean = |of: fn(&LeadingOrder) -> f64| {
            let sum: f64 = self.points.iter().map(|p| of(&p.leading_order)).sum();
            sum / self.points.len() as f64
        };
        LeadingOrder {
            all: mean(|l| l.all),
            without_virtual: mean(|l| l.without_virtual),
        }
    }

    /// The weights an event is picked from by [`signed_pick`].
    pub(super) fn picked_from(&self, kind: EventKind) -> Vec<f64> {
        match kind {
            EventKind::S => vec![self.sum()],
            EventKind::H => self.points[0].sectors.iter().map(|s| s.weight).collect(),
        }
    }

    /// The point whose shower scale an S event takes, at the uniform `draw`; the only one
    /// without folding.
    pub fn point_of_scale(&self, draw: f64) -> &MatchedWeights {
        let sums: Vec<f64> = self.points.iter().map(MatchedWeights::sum).collect();
        &self.points[signed_pick(&sums, draw).map_or(0, |pick| pick.index)]
    }
}

impl MatchedIntegrand<'_> {
    /// [`weights`](MatchedIntegrand::weights) with the average of an S event.
    pub fn folded_weights(&self, channel: usize, u: &[f64]) -> FoldedWeights {
        let (kind, channel) = self.channel(channel);
        let scratch = &mut *self.scratch.get_or_default().borrow_mut();
        let drawn = self.fks.draw_born(channel, u);
        self.fold(kind, channel, u, &drawn, scratch, true)
    }

    /// `keep` as for [`MatchedIntegrand::evaluate`].
    pub(super) fn fold(
        &self,
        kind: EventKind,
        channel: &FksChannel,
        u: &[f64],
        drawn: &DrawnBorn,
        scratch: &mut Scratch,
        keep: bool,
    ) -> FoldedWeights {
        let mut same = SameBorn::default();
        let folding = match kind {
            EventKind::S => self.folding,
            EventKind::H => Folding::default(),
        };
        let first = self.fks.born_ndim(channel);
        let mothers = match folding.every_mother {
            true => self.borns[channel.born].groups.len().max(1),
            false => 1,
        };
        let mut at = u.to_vec();
        let mut points = Vec::with_capacity(folding.points() * mothers);
        for radiation in folding.strata([0, 1, 2].map(|n| u[first + n])) {
            at[first..first + 3].copy_from_slice(&radiation);
            for mother in 0..mothers {
                if folding.every_mother {
                    at[first + 3] = (mother as f64 + 0.5) / mothers as f64;
                }
                points.push(self.evaluate(kind, channel, &at, drawn, &mut same, scratch, keep));
            }
        }
        FoldedWeights { points }
    }
}
