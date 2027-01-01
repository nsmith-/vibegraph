//! Several Born multiplicities in one run.
//!
//! A merged cross section is the sum over the number of partons in the Born process, each
//! integrated and unweighted apart from the others. [`Multiplicities`] puts one
//! integrand per multiplicity side by side: its channels are theirs one after another, so
//! each keeps its own maps, grids and dimensions, and the budget divides itself between
//! all of them.

use std::ops::Range;

use thiserror::Error;

use crate::nlo::events::{
    CandidateError, EventCandidate, EventIntegrand, EventPart, PointValue, LABEL_DRAWS,
};
use crate::sampler::CoordRole;
use crate::unweight::ChannelIntegrand;
use crate::vegas::VegasConfig;

/// Why integrands cannot stand side by side.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum MultiplicitiesError {
    #[error("a sum over multiplicities needs one")]
    Empty,
    #[error("the multiplicities take {0} and {1} draws besides their grids'")]
    Draws(usize, usize),
}

/// One integrand per Born multiplicity.
#[derive(Clone, Debug)]
pub struct Multiplicities<I> {
    members: Vec<I>,
    /// Where each member's channels and shares begin, and where the last one's end.
    channels: Vec<usize>,
    shares: Vec<usize>,
}

fn offsets(counts: impl Iterator<Item = usize>) -> Vec<usize> {
    let ends = counts.scan(0, |end, count| {
        *end += count;
        Some(*end)
    });
    std::iter::once(0).chain(ends).collect()
}

impl<I: ChannelIntegrand> Multiplicities<I> {
    pub fn new(members: Vec<I>) -> Result<Self, MultiplicitiesError> {
        let first = members.first().ok_or(MultiplicitiesError::Empty)?;
        let draws = first.scale_draw_ndim();
        for other in members.iter().map(I::scale_draw_ndim) {
            if other != draws {
                return Err(MultiplicitiesError::Draws(draws, other));
            }
        }
        Ok(Self {
            channels: offsets(members.iter().map(I::channel_count)),
            shares: offsets(members.iter().map(I::share_count)),
            members,
        })
    }

    pub fn members(&self) -> &[I] {
        &self.members
    }

    /// For a change that leaves each member's channels and dimensions as they are.
    pub(in crate::nlo) fn members_mut(&mut self) -> &mut [I] {
        &mut self.members
    }

    /// The channels of member `n`.
    pub fn channels_of(&self, n: usize) -> Range<usize> {
        self.channels[n]..self.channels[n + 1]
    }

    /// The [shares](ChannelIntegrand::share_count) of member `n`.
    pub fn shares_of(&self, n: usize) -> Range<usize> {
        self.shares[n]..self.shares[n + 1]
    }

    /// The member a channel belongs to, and which of its channels that is.
    fn locate(&self, channel: usize) -> (usize, usize) {
        let member = self.channels[1..].partition_point(|&end| end <= channel);
        (member, channel - self.channels[member])
    }
}

impl<I: ChannelIntegrand> ChannelIntegrand for Multiplicities<I> {
    fn channel_count(&self) -> usize {
        self.channels[self.members.len()]
    }

    fn channel_grid_ndim(&self, channel: usize) -> usize {
        let (member, channel) = self.locate(channel);
        self.members[member].channel_grid_ndim(channel)
    }

    fn scale_draw_ndim(&self) -> usize {
        self.members[0].scale_draw_ndim()
    }

    fn keeps_negative_values(&self) -> bool {
        self.members.iter().all(I::keeps_negative_values)
    }

    fn min_refine_accepted(&self) -> usize {
        let of_each = self.members.iter().map(I::min_refine_accepted);
        of_each.max().unwrap_or_default()
    }

    fn coordinate_roles(&self, channel: usize) -> Vec<CoordRole> {
        let (member, channel) = self.locate(channel);
        self.members[member].coordinate_roles(channel)
    }

    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        let (member, channel) = self.locate(channel);
        self.members[member].value_in_channel(channel, u)
    }

    fn share_count(&self) -> usize {
        self.shares[self.members.len()]
    }

    fn share_window(&self, channel: usize) -> Range<usize> {
        let (member, channel) = self.locate(channel);
        let first = self.shares[member];
        let window = self.members[member].share_window(channel);
        first + window.start..first + window.end
    }

    fn value_in_channel_shared(&self, channel: usize, u: &[f64], shares: &mut [f64]) -> f64 {
        let (member, channel) = self.locate(channel);
        let own = &mut shares[self.shares_of(member)];
        self.members[member].value_in_channel_shared(channel, u, own)
    }
}

/// The parts of every member, each with the Born multiplicity it states itself.
impl<I: EventIntegrand> EventIntegrand for Multiplicities<I> {
    fn parts(&self) -> Vec<EventPart> {
        self.members.iter().flat_map(I::parts).collect()
    }

    /// Each member's own, divided by their number. A value contains its member's weight
    /// and not this division, which only shares out the first points of an integration.
    fn channel_weights(&self) -> Vec<f64> {
        let n = self.members.len() as f64;
        let of_each = self.members.iter().flat_map(I::channel_weights);
        of_each.map(|weight| weight / n).collect()
    }

    /// The bounds of every member's.
    fn grid_config(&self) -> VegasConfig {
        let configs = self.members.iter().map(I::grid_config);
        let all = configs.reduce(|mut all, config| {
            let bounds = config.max_bin_width_by_role;
            all.max_bin_width_by_role.extend(bounds);
            all
        });
        all.expect("a member")
    }

    fn point(&self, channel: usize, u: &[f64]) -> PointValue {
        let (member, channel) = self.locate(channel);
        self.members[member].point(channel, u)
    }

    fn event_value(&self, channel: usize, u: &[f64]) -> f64 {
        let (member, channel) = self.locate(channel);
        self.members[member].event_value(channel, u)
    }

    fn envelope(&self, channel: usize, u: &[f64]) -> f64 {
        let (member, channel) = self.locate(channel);
        self.members[member].envelope(channel, u)
    }

    fn candidate(
        &self,
        channel: usize,
        u: &[f64],
        labels: &[f64; LABEL_DRAWS],
    ) -> Result<EventCandidate, CandidateError> {
        let (member, channel) = self.locate(channel);
        self.members[member].candidate(channel, u, labels)
    }
}
