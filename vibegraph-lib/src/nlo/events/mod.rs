//! Events of a next-to-leading-order cross section matched to a parton shower.
//!
//! A matched cross section is a sum of *parts*: the S events (Born kinematics)
//! and the H events (real-emission kinematics) of each Born multiplicity. Each
//! part's integrand takes either sign, is unweighted on its modulus, and gives
//! events of weight `±σ_abs` whose average is `σ`.
//!
//! [`EventIntegrand`] is what an integrand supplies for that. It is a
//! [`ChannelIntegrand`] whose channels are grouped into parts, and which can turn
//! an accepted point into an [`EventCandidate`]: the event's kinematics, flavours,
//! colour lines and scales. The rest works on any implementation:
//!
//! * [`integrate::integrate`] trains a grid per channel, measures `σ` and `σ_abs`
//!   per part, and stores them with the unweighting maxima in a
//!   [`artifact::MatchedArtifact`];
//! * [`crate::generate::matched::generate`] draws events from that artifact and
//!   writes the Les Houches file a shower reads.
//!
//! # The value, and which contribution an event shows
//!
//! At one point several contributions with different labels overlap: the flavour
//! combinations of the initial state, and for H events the real configurations
//! that share it. Their weights `w_i` can differ in sign. The event shows one of
//! them, and for every distribution of the labels to come out right contribution
//! `i` must appear with mean signed weight `w_i`. So the point is accepted on
//! `Σ|w|`, contribution `i` is picked with probability `|w_i|/Σ|w|`, and the event
//! takes *its* sign. [`signed_pick`] does this from one uniform draw, which an
//! integrand asks for through
//! [`scale_draw_ndim`](ChannelIntegrand::scale_draw_ndim): the draw follows the
//! grid's coordinates, is not adapted, and comes back with the accepted point, so
//! [`EventIntegrand::candidate`] finds the same contribution again.
//!
//! The value is therefore `sign(w_i)·Σ|w|`, whose mean over the draw is `Σw`. An
//! integrand that returned `Σw` and picked by modulus would give the right total
//! and wrong flavours wherever the signs differ.
//!
//! Contributions with the same labels, colour choices and momenta belong
//! together: add them before the pick, so that they cancel in the weight and not
//! between events. All S contributions of one flavour combination at one Born
//! point are such a set, whichever emission they come from.

pub mod artifact;
pub mod integrate;
mod record;

use crate::nlo::fxfx::scales::Matching;
use crate::nlo::mcatnlo::scale::EventKind;
use crate::unweight::ChannelIntegrand;

pub use record::CandidateError;

/// Uniform draws [`EventIntegrand::candidate`] is given for what the weight does
/// not depend on: the colour flow, the order of a gluon's two colour lines, the
/// shower's starting scale. They are independent of the point and of each other.
pub const LABEL_DRAWS: usize = 8;

/// One separately normalised part of a matched cross section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventPart {
    pub kind: EventKind,
    /// Light partons in the final state of the part's Born process: the `npNLO`
    /// of its events in a merged sample, the same for the S and the H events.
    pub born_multiplicity: u32,
    /// The part's channels, which follow the previous part's.
    pub channels: usize,
}

impl EventPart {
    /// `IDPRUP` of the part's events, and the `LPRUP` they belong to: the Born
    /// multiplicity in a merged sample, `0` for every event of an unmerged one.
    pub fn process_id(&self, merged: bool) -> i32 {
        if merged {
            self.born_multiplicity as i32
        } else {
            0
        }
    }
}

/// An integrand whose accepted points are events of a matched cross section.
///
/// The value at a point is `sign(w_i)·Σ|w|` for the contribution `i` that
/// [`signed_pick`] picks there (see the [module](self)), in GeV⁻² and including
/// the channel's weight, so that the channels sum to the cross section. It has to
/// be a function of the point alone: a value taken twice at one point is the same.
pub trait EventIntegrand: ChannelIntegrand + Sync {
    /// The parts, in channel order; their channel counts add up to
    /// [`channel_count`](ChannelIntegrand::channel_count).
    fn parts(&self) -> Vec<EventPart>;

    /// The weight `α_j` each channel's value includes, summing to one: how the
    /// integration first divides its points, and what a stored grid was trained
    /// under.
    fn channel_weights(&self) -> Vec<f64>;

    /// [`value_in_channel`](ChannelIntegrand::value_in_channel), and the leading-order
    /// weight at the same point, for an integrand that may lack one-loop amplitudes.
    fn value_and_leading_order(&self, channel: usize, u: &[f64]) -> (f64, LeadingOrder) {
        (self.value_in_channel(channel, u), LeadingOrder::default())
    }

    /// The event at a point of non-zero value. `u` is the point as
    /// [`value_in_channel`](ChannelIntegrand::value_in_channel) was given it, the
    /// draws after the grid's coordinates included.
    fn candidate(
        &self,
        channel: usize,
        u: &[f64],
        labels: &[f64; LABEL_DRAWS],
    ) -> Result<EventCandidate, CandidateError>;
}

/// The modulus of the leading-order weight of a point, or its integral.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LeadingOrder {
    pub all: f64,
    /// Where the provider had no one-loop amplitude to go with it.
    pub without_virtual: f64,
}

impl LeadingOrder {
    pub fn new(weight: f64, has_virtual: bool) -> Self {
        let all = weight.abs();
        Self {
            all,
            without_virtual: if has_virtual { 0.0 } else { all },
        }
    }
}

/// The contribution an event shows, and the value of its point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SignedPick {
    pub index: usize,
    /// `sign(w_index)·Σ|w|`.
    pub value: f64,
}

/// Pick one of the contributions `weights` with probability `|w_i|/Σ|w|`, by the
/// uniform `draw`; `None` where every weight is zero.
pub fn signed_pick(weights: &[f64], draw: f64) -> Option<SignedPick> {
    let total: f64 = weights.iter().map(|w| w.abs()).sum();
    let mut left = draw * total;
    let mut picked = None;
    for (index, w) in weights.iter().enumerate().filter(|(_, w)| **w != 0.0) {
        picked = Some(SignedPick {
            index,
            value: total.copysign(*w),
        });
        left -= w.abs();
        if left < 0.0 {
            break;
        }
    }
    picked
}

/// An external leg of an [`EventCandidate`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CandidateLeg {
    pub pdg: i32,
    /// `ICOLUP`: the colour and anticolour line of the physical particle, `0` for
    /// none. A line's label appears on exactly two legs.
    pub color: [i32; 2],
    /// `[E, px, py, pz]` in the laboratory frame, an incoming leg's as the
    /// particle carries it.
    pub momentum: [f64; 4],
    pub mass: f64,
}

/// A colourless resonance an event lists between its incoming and outgoing legs.
#[derive(Clone, Debug, PartialEq)]
pub struct CandidateResonance {
    pub pdg: i32,
    /// Its decay products, as indices into [`EventCandidate::outgoing`].
    pub daughters: Vec<usize>,
}

/// Everything about one event but its weight, which the accept/reject pass gives
/// it, and its Born multiplicity, which is its part's.
#[derive(Clone, Debug, PartialEq)]
pub struct EventCandidate {
    pub incoming: [CandidateLeg; 2],
    pub outgoing: Vec<CandidateLeg>,
    pub resonances: Vec<CandidateResonance>,
    /// `SCALUP`: the scale the shower starts from.
    pub scale: f64,
    /// Per outgoing leg, what the shower-side merging does with it. Required in a
    /// merged sample, unread otherwise.
    pub matching: Vec<Matching>,
    pub alpha_qed: f64,
    pub alpha_qcd: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each contribution is picked on its share of the modulus and carries its own
    /// sign, so the mean value over the draw is the signed sum and each
    /// contribution's own mean is its weight.
    ///
    /// Blind to what the weights stand for.
    #[test]
    fn the_pick_gives_every_contribution_its_signed_weight() {
        let weights = [0.5, -0.25, 0.0, 1.0, -0.05];
        let n = 180_000;
        let mut mean = [0.0; 5];
        for k in 0..n {
            let pick = signed_pick(&weights, (k as f64 + 0.5) / n as f64).unwrap();
            assert!((pick.value.abs() - 1.8).abs() < 1e-12);
            mean[pick.index] += pick.value / n as f64;
        }
        for (got, want) in mean.iter().zip(weights) {
            assert!((got - want).abs() < 2e-5, "{got} against {want}");
        }
    }

    #[test]
    fn a_draw_at_the_end_of_its_range_picks_a_contribution_of_non_zero_weight() {
        for draw in [0.0, 1.0 - f64::EPSILON / 2.0, 1.0] {
            let pick = signed_pick(&[0.0, 0.1, -0.2, 0.0], draw).unwrap();
            assert!([1, 2].contains(&pick.index), "{draw}: {pick:?}");
        }
        assert_eq!(signed_pick(&[0.0, 0.0], 0.5), None);
        assert_eq!(signed_pick(&[], 0.5), None);
    }
}
