//! Accept/reject unweighting of a converged multichannel integration.
//!
//! The integral is estimated channel by channel — one VEGAS grid per channel,
//! each trained on `∫ dΦ f·αⱼgⱼ/g` with the channel frozen — so unweighting is
//! done channel by channel too: a trial draws a channel, draws a point against
//! that channel's frozen grid, and is accepted with probability
//! `min(1, |wⱼ(x)|/w_maxⱼ)`.
//!
//! # Weights of either sign
//!
//! An integrand may be negative. Maxima, acceptance and overweights are then all
//! statements about `|w|`, and an accepted point carries the sign of its weight,
//! so the sample is distributed as `|f|` and its signed weights add up to `∫f`.
//! Below, `σ` in an acceptance is therefore the absolute cross section `∫|f|`,
//! which is the cross section itself where nothing is negative. What the signs
//! cost is [`UnweightStats::negative_weight_share`]: at a negative share `s` of
//! `∫|f|`, `σ = (1 − 2s)·∫|f|`, and `N` events measure it as well as
//! `(1 − 2s)²·N` positive ones would.
//!
//! An integrand whose events cannot be written with a sign says so by
//! [`ChannelIntegrand::keeps_negative_values`], and its negative points are then
//! rejected like vanishing ones.
//!
//! # Why the channel is drawn `∝ w_maxⱼ`
//!
//! The kept events must carry cross section `∝ σⱼ` across channels, since that is
//! what the physical cross section is decomposed into. A trial in channel `j`
//! carries mean weight `σⱼ/w_maxⱼ` in units of that channel's maximum, so drawing
//! the channel with probability `qⱼ` accumulates weight at a rate
//! `∝ qⱼ·σⱼ/w_maxⱼ` — which is `∝ σⱼ` exactly when `qⱼ ∝ w_maxⱼ`. Any other
//! choice needs a compensating per-event weight and so stops being an unweighted
//! sample; drawing `∝ σⱼ`, in particular, over-populates the channels whose
//! maximum is small relative to their integral. Summing that rate gives
//!
//! ```text
//! Σⱼ qⱼ·σⱼ/w_maxⱼ = (Σⱼ σⱼ) / (Σⱼ w_maxⱼ) = σ / Σⱼ w_maxⱼ
//! ```
//!
//! the largest acceptance any channel-selection rule can reach, and what makes the
//! largest channel's share of `Σⱼ w_maxⱼ` — not the channel count — the predictor
//! of what splitting the integral buys. It is the realised acceptance when nothing
//! sits above the maxima, and an upper bound on it otherwise, since a trial above
//! its channel's maximum is one event rather than the `w/w_max` its weight is
//! worth.
//!
//! # `w_max` is an estimate, so overweights are expected
//!
//! Each `w_maxⱼ` is read off the weights a finite frozen scan on channel `j`'s
//! grid happened to see ([`MaxRule`] is the rule that reads it). Points above it
//! are not an error condition: they are kept with a weight `> 1`, which leaves the
//! estimator unbiased, and are counted two ways —
//! [`overweight_fraction`](UnweightStats::overweight_fraction) and
//! [`overweight_weight_share`](UnweightStats::overweight_weight_share). The share
//! is the load-bearing one: a handful of points carrying a large part of the cross
//! section is the classic silent unweighting failure, and a rate alone cannot see
//! it.

use std::sync::atomic::{AtomicU64, Ordering};

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rayon::prelude::*;

use crate::artifact::StoredChannelMaximum;
use crate::budget::StopSignal;
use crate::coupling::scales::with_tile_memos;
use crate::helas::eval::{Lanes, SupportedLanes};
use crate::phasespace::rng::{SubStream, SCALE_DRAW_STREAM_BASE};
use crate::progress;
use crate::sampler::{draw_from_rng, CoordRole, FrozenSampler};
use crate::select::select_index;
use crate::vegas::{LaneWidth, VegasGrid};

pub mod blocks;
#[cfg(test)]
pub(crate) mod signed_tests;

/// The RNG stream the per-channel weight scans run on, offset by channel index so
/// each channel's scan is independent of the others and of the event generation.
const SCAN_STREAM_BASE: u64 = 0x0057_4D41;

/// Draws a channel's scan takes between two reads of a stop request: an atomic
/// load per 1024 integrand evaluations, which a scan of a cheap integrand
/// covers in well under a millisecond.
const SCAN_STOP_STRIDE: usize = 1024;

/// How many points the frozen scan spends on one channel.
///
/// The scan's budget is not the integration's: what the scan has to resolve is the
/// upper tail of the weight distribution over the channel's own grid, not how much
/// of the cross section the channel carries, so a budget that gives a good `σ` says
/// nothing about how good the maxima are.
///
/// How much a larger budget buys depends on which [`MaxRule`] reads the maxima off
/// it. Under [`MaxRule::Extremum`] it buys a move along a trade-off curve rather
/// than a convergence: every extra draw can only raise a maximum, which moves cross
/// section from above `w_max` to below it — fewer and smaller overweight events —
/// while raising `Σⱼ w_maxⱼ` and so lowering the acceptance `σ / Σⱼ w_maxⱼ` that
/// sets what an event costs. On the 24-channel `p p → ℓ⁺ℓ⁻ j` grids the two move
/// together over more than two decades of budget: `Σⱼ w_maxⱼ` grows as `n^0.51`
/// from 10³ to 2.6·10⁵ draws per channel with no plateau, the signature of a Pareto
/// weight tail of index ≈ 2, and the share of `σ` above the maxima falls only as
/// `n^-0.46`. There is no budget at which those maxima settle. Under a truncating
/// rule the maximum is a quantile of the same distribution and does converge, and
/// the budget buys the precision of the quantile instead of a point on the curve.
///
/// The two variants choose the *allocation* across channels.
/// [`PerChannel`](Self::PerChannel) costs `channels × points` and is a function of
/// the decomposition alone; [`IntegrationShare`](Self::IntegrationShare) gives a
/// channel holding a per-mille of `σ` a per-mille of the points, which starves the
/// narrow channels whose maxima are hardest to find. On those same grids the two
/// land on the same curve to within the scan's own seed-to-seed spread (±20% on
/// `Σⱼ w_maxⱼ` over five seeds), so the allocation is the much weaker lever of the
/// two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanBudget {
    /// Every channel scans on the same number of points, whatever the integration
    /// budget was and whatever share of it the channel received.
    PerChannel(usize),
    /// Each channel scans on the points the integration spent on it per iteration.
    IntegrationShare,
    /// Each channel scans on this many times the points the integration spent
    /// on it per iteration: [`IntegrationShare`](Self::IntegrationShare) with
    /// the budget raised uniformly, which keeps the allocation's shape.
    ScaledShare(usize),
}

impl ScanBudget {
    /// The draws a channel gets, given the `channel_neval` the integration spent
    /// on it per iteration.
    pub fn draws_for(self, channel_neval: usize) -> usize {
        match self {
            ScanBudget::PerChannel(n) => n,
            ScanBudget::IntegrationShare => channel_neval,
            ScanBudget::ScaledShare(k) => k * channel_neval,
        }
    }

    /// What the scan will cost in integrand evaluations, over channels whose
    /// per-iteration integration budgets are `channel_nevals`.
    pub fn total_draws(self, channel_nevals: impl IntoIterator<Item = usize>) -> usize {
        channel_nevals.into_iter().map(|n| self.draws_for(n)).sum()
    }
}

/// The share of a scan's summed weight MadGraph leaves above the maximum
/// (`trunc_max` in `Template/LO/SubProcesses/unwgt.f`, declared in
/// `madgraph/iolibs/template_files/madevent_run_config.inc`).
pub const DEFAULT_EXCESS_SHARE: f64 = 0.01;

/// The truncation share the unit-weight strategy uses unless one is named.
///
/// A unit-weight file writes the share above the maxima as copies of an event,
/// and each copy costs a downstream chain a full detector simulation while
/// adding no independent statistic, which dwarfs what the generation saves.
/// Measured on a 16-channel `e+ e- > u u~ g g` grid and a two-part
/// `p p > e+ e- (j)` sum, ten scan seeds each: 0.01 leaves 1.29% and 1.02% of
/// the records copies, 0.003 leaves 0.68% and 0.36%, at 0.72 and 0.63 of the
/// acceptance.
pub const UNIT_EXCESS_SHARE: f64 = 0.003;

// The unit strategy truncates deeper than MadGraph, never shallower.
const _: () = assert!(UNIT_EXCESS_SHARE < DEFAULT_EXCESS_SHARE);

/// How a channel's maximum weight is read off the weights its frozen scan saw.
///
/// [`Extremum`](Self::Extremum) takes the largest of them — the smallest maximum
/// under which every scanned point would have been accepted with probability at
/// most one. It is also an extremum estimate over a Pareto weight tail of index
/// ≈ 2, so it never settles: on the `p p → ℓ⁺ℓ⁻ j` grids `Σⱼ w_maxⱼ` grows as
/// `n^0.51` over more than two decades of scan budget, and the acceptance
/// `σ / Σⱼ w_maxⱼ` falls with it.
///
/// [`Truncated`](Self::Truncated) stops chasing the extremum and *chooses* how
/// much of the channel's cross section is allowed to sit above the maximum: it
/// takes the lowest scanned weight that still leaves less than `excess_share` of
/// the scan's summed weight above it. This is MadGraph's rule (`unwgt.f`, the
/// `trunc_max` ladder), and it turns a quantity that diverges with the budget into
/// one the caller sets.
///
/// Neither rule biases the estimator: a point above the maximum is kept at weight
/// `w/w_max > 1` rather than clipped, so `Σ` weights is the same integral either
/// way. What the choice moves is the acceptance — and, in the other direction, how
/// lumpy the resulting sample is, since an event carrying weight `> 1` stands for
/// more than one event's worth of cross section.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MaxRule {
    /// The largest weight the scan saw.
    Extremum,
    /// The lowest scanned weight leaving less than `excess_share` of the scan's
    /// summed weight above it.
    Truncated { excess_share: f64 },
}

impl Default for MaxRule {
    fn default() -> Self {
        MaxRule::Truncated {
            excess_share: DEFAULT_EXCESS_SHARE,
        }
    }
}

impl MaxRule {
    /// The truncated rule at `excess_share`, or `None` when that is not a share
    /// below one. A share of exactly zero is [`Extremum`](Self::Extremum), which is
    /// what the ladder degenerates to.
    pub fn truncated(excess_share: f64) -> Option<Self> {
        if !(0.0..1.0).contains(&excess_share) {
            return None;
        }
        Some(if excess_share == 0.0 {
            MaxRule::Extremum
        } else {
            MaxRule::Truncated { excess_share }
        })
    }

    /// The share of the summed weight this rule leaves above the maximum; zero for
    /// [`Extremum`](Self::Extremum).
    pub(crate) fn excess_share(self) -> f64 {
        match self {
            MaxRule::Extremum => 0.0,
            MaxRule::Truncated { excess_share } => excess_share,
        }
    }

    /// Apply the rule to the moduli of one channel's non-zero scanned weights,
    /// which must be sorted ascending. An empty scan has no maximum and yields zero.
    fn apply(self, weights: &[f64]) -> f64 {
        let n = weights.len();
        if n == 0 {
            return 0.0;
        }
        let share = self.excess_share();
        let total: f64 = weights.iter().sum();
        // Descend from the largest weight, lowering the candidate maximum while the
        // cross section left above it — `Σ_{w > wᵢ} (w − wᵢ)`, accumulated as
        // `above − wᵢ·(count above)` — is still under `share` of the total. The
        // loop leaves `i` one step past the last candidate that satisfied that, so
        // the step back is what selects it. The two largest weights are never
        // candidates, so a scan of two points or fewer yields its extremum.
        let mut above = 0.0f64;
        let mut i = n;
        while i > 2 && above - weights[i - 1] * ((n - i) as f64) < total * share {
            above += weights[i - 1];
            i -= 1;
        }
        if i < n {
            i += 1;
        }
        weights[i - 1]
    }
}

/// An integrand whose integral is split into channels, each sampled over its own
/// coordinates with the channel frozen.
///
/// This is the seam the unweighting pass needs and nothing more: it never sees
/// momenta, cuts or matrix elements, so the same accept/reject loop drives any
/// channel decomposition (and a single-channel integrand is the one-term case).
pub trait ChannelIntegrand {
    /// The number of channels the integral is split across.
    fn channel_count(&self) -> usize;

    /// The dimension of `channel`'s grid — the channel being frozen, this
    /// excludes any channel-selection coordinate. Channels of one phase space
    /// share it; a sum over final-state multiplicities has one per multiplicity.
    fn channel_grid_ndim(&self, channel: usize) -> usize;

    /// Uniforms the integrand consumes *after* its channel's grid coordinates,
    /// which the grid therefore does not adapt over. Zero for an integrand whose
    /// value is a function of the map's coordinates alone.
    ///
    /// The pass fills them from a stream of its own and carries them in the
    /// accepted point, so a reconstruction at the same coordinates reproduces the
    /// value the trial was accepted on — including whatever the integrand did
    /// with them.
    fn scale_draw_ndim(&self) -> usize {
        0
    }

    /// Whether a point of negative value is an event of negative weight, as an
    /// accept/reject pass takes it unless told otherwise.
    ///
    /// `false` has the pass reject such points as it does vanishing ones, and so
    /// sample the positive part of the integrand alone. That is for an integrand
    /// that is meant to be non-negative and draws its events' labels from
    /// positive weights, which a point of negative total has none of: tree-level
    /// `|M|²` under parton densities that dip below zero.
    fn keeps_negative_values(&self) -> bool {
        true
    }

    /// Whether the integrand is known, from the structure of the process and not
    /// from sampled values, to take one value at every point of its domain.
    ///
    /// An integration may then draw once and stop: a grid refined on a constant
    /// integrand only follows the sampling noise of the iteration it was refined
    /// from. `false` makes no claim.
    fn is_constant(&self) -> bool {
        false
    }

    /// The `channel`-th term's integrand at
    /// `u ∈ [0,1]^(channel_grid_ndim(channel) + scale_draw_ndim)`, weighted by that
    /// channel's `αⱼ`, so the terms sum to the full integral. Points the cuts
    /// reject return exactly `0.0`.
    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64;

    /// How many parts [`value_in_channel_shared`](Self::value_in_channel_shared)
    /// splits a value into. Zero for an integrand that splits nothing.
    fn share_count(&self) -> usize {
        0
    }

    /// The parts of [`share_count`](Self::share_count) that channel
    /// `channel`'s points can write: every part outside it is zero at every one
    /// of its points, so an integration need only sum and keep these. The whole
    /// split unless an integrand knows better.
    fn share_window(&self, channel: usize) -> std::ops::Range<usize> {
        let _ = channel;
        0..self.share_count()
    }

    /// [`value_in_channel`](Self::value_in_channel), with the value split over
    /// [`share_count`](Self::share_count) parts added into `shares` (which the
    /// caller zeroes): the parts sum to the value, to rounding, and a point of
    /// value zero leaves every part at zero. An integration accumulates each
    /// part's integral from the same points as the value's.
    fn value_in_channel_shared(&self, channel: usize, u: &[f64], shares: &mut [f64]) -> f64 {
        let _ = shares;
        self.value_in_channel(channel, u)
    }

    /// [`value_in_channel`](Self::value_in_channel) at a window of
    /// consecutive packs of `N` points of one channel, in point order: pack `p`
    /// is `u[p·d..(p + 1)·d]`, where `d = u.len() / out.len()` is the point's
    /// coordinate count, `u[p·d + i][k]` is coordinate `i` of its point `k`,
    /// and `out[p][k]` receives that point's value. A point's value depends on
    /// that point and on the jet memos the share tile's earlier points left
    /// ([`with_tile_memos`]), which the evaluation reads and updates in point
    /// order; never on how the tile's points are grouped into windows or lanes.
    ///
    /// The first `live` points (at least 1) are the window's; only the last
    /// pack holds others, padding lanes whose coordinates are a copy of that
    /// pack's lane 0. A padding lane's `out` is unspecified and the caller
    /// discards it, and the integrand applies no side effect for it.
    ///
    /// A window holds at most `LANE_WINDOW` (256)
    /// points, all of one share tile of one chunk of one block: a window never
    /// crosses a tile or chunk boundary, and the caller draws its points, pushes their values into the
    /// grid and adds their shares to the block's tally in point order. The
    /// integrand owns every other side effect of a point: census, fault and
    /// fallback counts advance for the live points only, in point order, so a
    /// window leaves the integrand's state as its points evaluated one at a
    /// time would. Inside a window the integrand may evaluate the points in
    /// any grouping (an implementation that drops the points a cut rejects
    /// and packs the rest anew is one), as long as each value lands at its
    /// own point's `out[p][k]` and the side effects replay in point order.
    /// The carried jet memos are such a side effect: each memo role's
    /// clusterings run in point order ([`MemoRole`](crate::coupling::scales::MemoRole)).
    /// Neither a point's value nor the integrand's state may depend on the
    /// window's size: the same points as one window or as several give the
    /// same bits.
    ///
    /// The provided body evaluates each live point through `value_in_channel`,
    /// so its values are the scalar ones bit for bit, and sets padding to zero.
    fn value_in_channel_lanes<const N: usize>(
        &self,
        channel: usize,
        u: &[[f64; N]],
        live: usize,
        out: &mut [[f64; N]],
    ) where
        Lanes<N>: SupportedLanes<N>,
    {
        let d = u.len() / out.len();
        let mut point = vec![0.0; d];
        for (p, out) in out.iter_mut().enumerate() {
            let pack_live = live.saturating_sub(p * N).min(N);
            out[pack_live..].fill(0.0);
            for (k, o) in out[..pack_live].iter_mut().enumerate() {
                for (q, coord) in point.iter_mut().zip(&u[p * d..(p + 1) * d]) {
                    *q = coord[k];
                }
                *o = self.value_in_channel(channel, &point);
            }
        }
    }

    /// [`value_in_channel_shared`](Self::value_in_channel_shared) at a window
    /// of packs of one channel, laid out as in
    /// [`value_in_channel_lanes`](Self::value_in_channel_lanes):
    /// `shares[p·s + j][k]` is part `j` of pack `p`'s point `k`, where
    /// `s = shares.len() / out.len()`, added into an array the caller zeroes.
    ///
    /// Padding lanes are as there: their value and shares are unspecified and
    /// they apply no side effect.
    ///
    /// The provided body evaluates each live point through
    /// `value_in_channel_shared`, and leaves padding at zero.
    fn value_in_channel_shared_lanes<const N: usize>(
        &self,
        channel: usize,
        u: &[[f64; N]],
        live: usize,
        shares: &mut [[f64; N]],
        out: &mut [[f64; N]],
    ) where
        Lanes<N>: SupportedLanes<N>,
    {
        let packs = out.len();
        let (d, s) = (u.len() / packs, shares.len() / packs);
        let mut point = vec![0.0; d];
        let mut parts = vec![0.0; s];
        for (p, out) in out.iter_mut().enumerate() {
            let pack_live = live.saturating_sub(p * N).min(N);
            out[pack_live..].fill(0.0);
            let shares = &mut shares[p * s..(p + 1) * s];
            for (k, o) in out[..pack_live].iter_mut().enumerate() {
                for (q, coord) in point.iter_mut().zip(&u[p * d..(p + 1) * d]) {
                    *q = coord[k];
                }
                *o = self.value_in_channel_shared(channel, &point, &mut parts);
                for (share, part) in shares.iter_mut().zip(&mut parts) {
                    share[k] += *part;
                    *part = 0.0;
                }
            }
        }
    }

    /// The role of each of `channel`'s grid coordinates, in coordinate order
    /// (`channel_grid_ndim(channel)` of them): what a sampler configuration
    /// addresses a coordinate by. [`CoordRole::Flat`] on every coordinate
    /// unless the integrand knows its map's layout.
    fn coordinate_roles(&self, channel: usize) -> Vec<CoordRole> {
        vec![CoordRole::Flat; self.channel_grid_ndim(channel)]
    }

    /// The fewest points a channel must accept in an iteration for an
    /// integration to refine its grid on them
    /// ([`MIN_REFINE_ACCEPTED`](crate::budget::MIN_REFINE_ACCEPTED) unless set).
    fn min_refine_accepted(&self) -> usize {
        crate::budget::MIN_REFINE_ACCEPTED
    }

    /// How many points an integration's iterations hand
    /// [`value_in_channel_lanes`](Self::value_in_channel_lanes) at once
    /// (`integrate --lanes`); [`LaneWidth::One`] evaluates one point at a time
    /// through [`value_in_channel`](Self::value_in_channel).
    fn lane_width(&self) -> LaneWidth {
        LaneWidth::One
    }
}

/// A weight scan in which no channel found a usable weight: every draw of
/// every channel carried zero weight, or the maxima did not sum to a finite
/// positive number. An integration that carries no weight is refused before it
/// is banked, so this is a scan too small for the share of each channel's grid
/// the cuts accept: one point per channel on `e+ e- > mu+ mu-` whose `ptl` leaves
/// a narrow band of polar angle misses it on about one seed in five.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "the weight scan found no usable weight: {nonzero} of {draws} draws over {channels} \
     channel(s) carried weight, so nothing can be generated. The scan's draws missed the \
     region the cuts accept; scan on more points per channel"
)]
pub struct NoUsableWeight {
    channels: usize,
    draws: usize,
    nonzero: usize,
}

/// What a frozen scan of one channel's grid found.
#[derive(Debug, Clone)]
pub(crate) struct ChannelScan {
    /// The maximum of `|w|` the scan's [`MaxRule`] set, in the integrand's own units — what
    /// the accept/reject pass normalises this channel against. Zero when the scan
    /// found no point passing the cuts.
    pub(crate) w_max: f64,
    /// The largest `|w|` seen. Equal to `w_max` under [`MaxRule::Extremum`] and
    /// above it under a truncating rule, so the ratio of the two is how much
    /// acceptance the truncation bought in this channel.
    pub(crate) w_peak: f64,
    /// Points with a non-zero weight — a channel whose grid mostly lands outside
    /// the cuts shows up here.
    pub(crate) nonzero: usize,
    /// Hill's estimate of the weight tail's index from the scan's
    /// [`HILL_TAIL_POINTS`] largest weights ([`hill_tail_index`]); `None` under
    /// [`MaxRule::Extremum`], which keeps no weights, or with too few non-zero
    /// ones.
    pub(crate) tail_index: Option<f64>,
}

/// How many of a scan's largest weights its tail index is estimated from.
pub(crate) const HILL_TAIL_POINTS: usize = 20;

/// Hill's estimator of a Pareto tail's index from the `k` largest of `sorted`
/// (ascending, positive) weights: `k / Σᵢ ln(wᵢ / w₍ₖ₊₁₎)`, the threshold being
/// the largest weight not among them.
///
/// An index `a` means `P(w > x) ∝ x⁻ᵃ` far out, so the weight's variance is
/// finite only for `a > 2` and its mean only for `a > 1`. `None` with `k` or
/// fewer weights, or when the top `k + 1` are all equal.
pub(crate) fn hill_tail_index(sorted: &[f64], k: usize) -> Option<f64> {
    let n = sorted.len();
    if k == 0 || n <= k {
        return None;
    }
    let threshold = sorted[n - k - 1];
    if !(threshold > 0.0) {
        return None;
    }
    let h = sorted[n - k..]
        .iter()
        .map(|&w| (w / threshold).ln())
        .sum::<f64>()
        / k as f64;
    (h > 0.0).then(|| 1.0 / h)
}

/// Running counts of an accept/reject pass.
///
/// Weights are counted as the dimensionless ratio `r = |w|/w_maxⱼ` of the channel
/// the trial was taken in, which is what makes trials in different channels
/// comparable: with the channel drawn `∝ w_maxⱼ`, `E[r] = ∫|f|/Σⱼ w_maxⱼ`, so sums
/// of `r` are absolute cross sections in units of `Σⱼ w_maxⱼ`. The trials of
/// negative weight are counted again on their own, which is what the signed sums
/// and the two signs' shares come from. Everything but `event_weight_sum` is a
/// count or a sum of moduli.
#[derive(Debug, Clone, Default)]
pub struct UnweightStats {
    pub trials: u64,
    pub accepted: u64,
    /// Trials whose weight was exactly zero — outside the cuts, or a vanishing
    /// matrix element — or negative under an integrand that
    /// [keeps no negative value](ChannelIntegrand::keeps_negative_values).
    pub(crate) vanishing: u64,
    /// `Σ r` over every trial.
    pub(crate) ratio_sum: f64,
    /// `Σ r` over the trials of negative weight.
    pub(crate) negative_ratio_sum: f64,
    /// `Σ ± max(1, r)` over the accepted trials — the event weights the sample
    /// carries, with their signs.
    pub event_weight_sum: f64,
    /// Accepted trials of negative weight.
    pub accepted_negative: u64,
    /// `Σ max(1, r)` over them: the modulus of what they add to
    /// `event_weight_sum`.
    pub(crate) negative_event_weight_sum: f64,
    /// Trials with `r > 1`.
    pub(crate) overweight: u64,
    /// `Σ r` restricted to those trials.
    pub(crate) overweight_ratio_sum: f64,
    /// `Σ (r − 1)` over them: the part of the cross section that would be lost by
    /// truncating events at `w_max` instead of keeping them overweight.
    pub(crate) excess_sum: f64,
    /// The largest `r` seen, i.e. how far past its channel's maximum the pass got.
    pub ratio_max: f64,
    /// The [`HEAVIEST_KEPT`] overweight trials with the largest `r`, heaviest
    /// first: where the tail the overweight share measures comes from.
    pub(crate) heaviest: Vec<HeavyTrial>,
}

/// How many of a pass's heaviest overweight trials [`UnweightStats::heaviest`]
/// keeps.
pub(crate) const HEAVIEST_KEPT: usize = 8;

/// One overweight trial, kept whole so the point can be rebuilt and taken apart:
/// its weight is `jacobian · value`, and `ratio` is that weight's modulus over its
/// channel's `w_max`.
#[derive(Debug, Clone)]
pub(crate) struct HeavyTrial {
    /// The modulus of the trial's weight over its channel's `w_max`.
    pub(crate) ratio: f64,
    /// The channel the trial was drawn in.
    pub(crate) channel: usize,
    /// The trial's coordinates, grid part then trailing uniforms, as
    /// [`ChannelIntegrand::value_in_channel`] read them.
    pub(crate) u: Vec<f64>,
    /// The frozen grid's Jacobian at the point, `1/p(u)` of the VEGAS density.
    pub(crate) jacobian: f64,
    /// The integrand's value at the point, already carrying the channel's `αⱼ`.
    pub(crate) value: f64,
}

impl UnweightStats {
    /// Accepted events per trial.
    pub fn efficiency(&self) -> f64 {
        ratio(self.accepted as f64, self.trials as f64)
    }

    /// Trials that exceeded their channel's maximum, as a fraction of all trials.
    pub fn overweight_fraction(&self) -> f64 {
        ratio(self.overweight as f64, self.trials as f64)
    }

    /// The share of the absolute cross section carried by those trials.
    ///
    /// This is the number that reveals a silent overweight tail: a rate can be
    /// negligible while a few points carry a large fraction of the integral.
    pub fn overweight_weight_share(&self) -> f64 {
        ratio(self.overweight_ratio_sum, self.ratio_sum)
    }

    /// The share of the absolute cross section that lives *above* `w_max` — what capping
    /// event weights at 1 would discard.
    pub fn excess_share(&self) -> f64 {
        ratio(self.excess_sum, self.ratio_sum)
    }

    /// The mean weight of a kept event, signs included; `1` when no trial ever
    /// went overweight or negative.
    pub fn mean_event_weight(&self) -> f64 {
        ratio(self.event_weight_sum, self.accepted as f64)
    }

    /// `Σ max(1, r)` over the accepted trials: the modulus of the event weights
    /// the sample carries.
    pub fn event_abs_weight_sum(&self) -> f64 {
        self.event_weight_sum + 2.0 * self.negative_event_weight_sum
    }

    /// The share of the absolute cross section `∫|f|` that is of negative
    /// weight, over every trial: `s` in `σ = (1 − 2s)·∫|f|`.
    pub fn negative_weight_share(&self) -> f64 {
        ratio(self.negative_ratio_sum, self.ratio_sum)
    }

    /// The share of the absolute cross section that is of positive weight, over
    /// every trial.
    pub fn positive_weight_share(&self) -> f64 {
        ratio(self.ratio_sum - self.negative_ratio_sum, self.ratio_sum)
    }

    /// The kept events of negative weight, as a fraction of the kept events.
    /// [`negative_weight_share`](Self::negative_weight_share) where nothing is
    /// overweight, since an event above its maximum counts once here whatever
    /// its weight.
    pub fn negative_event_fraction(&self) -> f64 {
        ratio(self.accepted_negative as f64, self.accepted as f64)
    }

    /// Add `later`'s counts to these, as if its trials had followed this pass's
    /// own: the sums add, the largest ratio is the larger of the two, and the
    /// heaviest trials are merged with this pass's ahead of `later`'s at equal
    /// ratio, which is where a single pass over both would have put them.
    pub fn absorb(&mut self, later: &UnweightStats) {
        self.trials += later.trials;
        self.accepted += later.accepted;
        self.vanishing += later.vanishing;
        self.ratio_sum += later.ratio_sum;
        self.negative_ratio_sum += later.negative_ratio_sum;
        self.event_weight_sum += later.event_weight_sum;
        self.accepted_negative += later.accepted_negative;
        self.negative_event_weight_sum += later.negative_event_weight_sum;
        self.overweight += later.overweight;
        self.overweight_ratio_sum += later.overweight_ratio_sum;
        self.excess_sum += later.excess_sum;
        self.ratio_max = self.ratio_max.max(later.ratio_max);
        for heavy in &later.heaviest {
            self.keep_if_heavy(|| heavy.clone(), heavy.ratio);
        }
    }

    /// Keep `trial` if it is among the [`HEAVIEST_KEPT`] heaviest so far.
    fn keep_if_heavy(&mut self, trial: impl FnOnce() -> HeavyTrial, r: f64) {
        let full = self.heaviest.len() == HEAVIEST_KEPT;
        if full && self.heaviest.last().is_some_and(|h| h.ratio >= r) {
            return;
        }
        let at = self.heaviest.partition_point(|h| h.ratio >= r);
        self.heaviest.insert(at, trial());
        self.heaviest.truncate(HEAVIEST_KEPT);
    }
}

fn ratio(num: f64, den: f64) -> f64 {
    if den > 0.0 {
        num / den
    } else {
        0.0
    }
}

/// One accepted point: the channel it was drawn in, the grid coordinates it was
/// drawn at, and the weight it carries.
///
/// The coordinates are what regenerates the point's momenta, at the same `u` and
/// so with the same weight the trial was accepted on. The weight is `1` for an
/// ordinary event and `|w|/w_max > 1` for one above its channel's maximum, and is
/// negative where the integrand is: `−1`, or `w/w_max < −1`.
#[derive(Debug, Clone)]
pub struct AcceptedPoint {
    pub channel: usize,
    pub u: Vec<f64>,
    pub weight: f64,
}

/// The modulus of the weight `w` as an accept/reject pass reads it: `|w|`, and
/// zero for a negative weight where the integrand
/// [keeps none](ChannelIntegrand::keeps_negative_values).
fn event_modulus<I: ChannelIntegrand>(integrand: &I, w: f64) -> f64 {
    if w < 0.0 && !integrand.keeps_negative_values() {
        0.0
    } else {
        w.abs()
    }
}

/// One channel's frozen grid and the maximum weight the accept/reject pass
/// normalises it against.
#[derive(Debug, Clone)]
struct UnweightChannel<G> {
    grid: G,
    w_max: f64,
    scan: ChannelScan,
}

/// Scan one channel's frozen grid, and hand back the channel together with the
/// trailing-uniform stream the trials go on to draw from.
///
/// The channel index keys both streams, so a channel's scan is a function of the
/// seed, the grid and its own draw count — never of what its neighbours got or of
/// which thread ran it.
fn scan_channel<I: ChannelIntegrand, G: FrozenSampler<f64>>(
    integrand: &I,
    grid: &G,
    draws: usize,
    j: usize,
    seed: u64,
    rule: MaxRule,
    stop: Option<&StopSignal>,
) -> Option<(UnweightChannel<G>, SubStream)> {
    let ndim = integrand.channel_grid_ndim(j);
    let scale_ndim = integrand.scale_draw_ndim();
    let mut u = vec![0.0; ndim + scale_ndim];
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    rng.set_stream(SCAN_STREAM_BASE + j as u64);
    let mut trailing = SubStream::from_stream(seed, SCALE_DRAW_STREAM_BASE + j as u64);
    let mut w_peak = 0.0f64;
    let mut nonzero = 0usize;
    // A truncating rule reads the whole weight distribution, not just its top, so
    // the non-zero weights are held; the extremum rule needs none of them.
    let mut weights: Vec<f64> = Vec::new();
    let keep = rule != MaxRule::Extremum;
    // The scan is one sequential stream per channel, so one set of carried jet
    // memos over it is fixed by the seed alone.
    let stopped = with_tile_memos(|| {
        for i in 0..draws {
            if i % SCAN_STOP_STRIDE == 0 && stop.is_some_and(StopSignal::requested) {
                return true;
            }
            let jac = draw_from_rng(grid, &mut rng, &mut u[..ndim]);
            trailing.fill_uniforms(&mut u[ndim..]);
            let w = event_modulus(integrand, jac * integrand.value_in_channel(j, &u));
            if w > 0.0 {
                nonzero += 1;
                w_peak = w_peak.max(w);
                if keep {
                    weights.push(w);
                }
            }
        }
        false
    });
    if stopped {
        return None;
    }
    let (w_max, tail_index) = if keep {
        weights.sort_by(f64::total_cmp);
        (
            rule.apply(&weights),
            hill_tail_index(&weights, HILL_TAIL_POINTS),
        )
    } else {
        (w_peak, None)
    };
    Some((
        UnweightChannel {
            grid: grid.clone(),
            w_max,
            scan: ChannelScan {
                w_max,
                w_peak,
                nonzero,
                tail_index,
            },
        },
        trailing,
    ))
}

/// Accept/reject event generation over frozen per-channel VEGAS grids.
///
/// Built by [`scan`](Self::scan), which estimates every channel's maximum weight,
/// then driven one trial at a time by [`trial`](Self::trial) or one event at a
/// time by [`next_event`](Self::next_event). The statistics accumulate across
/// calls and are read from [`stats`](Self::stats).
#[derive(Debug, Clone)]
pub struct Unweighter<G = VegasGrid> {
    channels: Vec<UnweightChannel<G>>,
    /// The channel-selection weights, `∝ w_maxⱼ`.
    select_weights: Vec<f64>,
    total_w_max: f64,
    stats: UnweightStats,
    /// Reused coordinate buffer for a trial draw, as long as the widest channel's
    /// point: the drawn channel's grid coordinates followed by the integrand's
    /// trailing uniforms fill its leading part.
    u: Vec<f64>,
    /// How many of `u`'s trailing coordinates the grid does not supply.
    scale_ndim: usize,
    /// One stream per channel for those trailing uniforms, opened at the scan and
    /// carried on into the trials, so no trailing draw is ever replayed and the
    /// caller's own generator supplies none of them.
    scale_draw: Vec<SubStream>,
}

impl<G: FrozenSampler<f64> + 'static> Unweighter<G> {
    /// Estimate each channel's maximum weight by a frozen scan on its own grid.
    ///
    /// `channels` supplies each channel's trained grid together with the number of
    /// scan draws to spend on it; [`ScanBudget`] is the vocabulary for choosing
    /// those counts and carries what a budget buys. Each channel scans on its own
    /// RNG stream off `seed`, so a channel's estimate does not depend on how many
    /// draws its neighbours got.
    ///
    /// A channel whose scan finds nothing (every draw cut away) gets `w_max = 0`
    /// and is never selected; [`empty_channels`](Self::empty_channels) reports it,
    /// because its term is then missing from the generated sample even though it is
    /// present in the banked cross section.
    ///
    /// The maxima come off the default [`MaxRule`];
    /// [`scan_with`](Self::scan_with) takes another.
    pub fn scan<'g, I: ChannelIntegrand + Sync>(
        integrand: &I,
        channels: impl IntoIterator<Item = (&'g G, usize)>,
        seed: u64,
    ) -> Self {
        Self::scan_with(integrand, channels, seed, MaxRule::default())
    }

    /// [`scan`](Self::scan) under an explicit [`MaxRule`].
    ///
    /// The channels are scanned in parallel. Each one is a pure function of its own
    /// two streams and of nothing another channel touches, so the result is the same
    /// whatever the thread count is — including the maxima, which depend on the
    /// weights a channel saw and not on the order they arrived in.
    ///
    /// # Panics
    ///
    /// Where no channel's scan finds a weight ([`NoUsableWeight`]).
    pub fn scan_with<'g, I: ChannelIntegrand + Sync>(
        integrand: &I,
        channels: impl IntoIterator<Item = (&'g G, usize)>,
        seed: u64,
        rule: MaxRule,
    ) -> Self {
        Self::try_scan_with(integrand, channels, seed, rule).unwrap_or_else(|e| panic!("{e}"))
    }

    /// [`scan_with`](Self::scan_with), refusing a scan in which no channel found a
    /// usable weight — every draw cut away, or no finite maximum — since nothing
    /// can then be generated.
    pub(crate) fn try_scan_with<'g, I: ChannelIntegrand + Sync>(
        integrand: &I,
        channels: impl IntoIterator<Item = (&'g G, usize)>,
        seed: u64,
        rule: MaxRule,
    ) -> Result<Self, NoUsableWeight> {
        Ok(
            Self::try_scan_stoppable(integrand, channels, seed, rule, None)?
                .expect("a scan no signal can stop runs to the end"),
        )
    }

    /// [`try_scan_with`](Self::try_scan_with), abandoned once `stop` is
    /// raised: `Ok(None)` where it was, read before every
    /// [`SCAN_STOP_STRIDE`]-th draw of every channel. A scan that is not stopped
    /// draws exactly what an unstoppable one does.
    pub(crate) fn try_scan_stoppable<'g, I: ChannelIntegrand + Sync>(
        integrand: &I,
        channels: impl IntoIterator<Item = (&'g G, usize)>,
        seed: u64,
        rule: MaxRule,
        stop: Option<&StopSignal>,
    ) -> Result<Option<Self>, NoUsableWeight> {
        let scale_ndim = integrand.scale_draw_ndim();
        let specs: Vec<(&G, usize)> = channels.into_iter().collect();
        for (j, (grid, _)) in specs.iter().enumerate() {
            let ndim = integrand.channel_grid_ndim(j);
            assert_eq!(
                grid.ndim(),
                ndim,
                "channel {j}'s grid is over {} coordinates, the integrand's channel over {ndim}",
                grid.ndim()
            );
        }
        let widest = specs.iter().map(|(g, _)| g.ndim()).max().unwrap_or(0);
        let _span = tracing::info_span!("weight_scan").entered();
        let total = specs.len() as u64;
        let finished = AtomicU64::new(0);
        let scanned: Option<Vec<(UnweightChannel<G>, SubStream)>> = specs
            .par_iter()
            .enumerate()
            .map(|(j, &(grid, draws))| {
                let out = scan_channel(integrand, grid, draws, j, seed, rule, stop)?;
                let tail = out
                    .0
                    .scan
                    .tail_index
                    .map_or(String::new(), |a| format!(", tail index {a:.3}"));
                tracing::debug!(
                    "channel {j}: w_max {:.6e}, peak {:.6e}, {} of {draws} draws non-zero{tail}",
                    out.0.scan.w_max,
                    out.0.scan.w_peak,
                    out.0.scan.nonzero
                );
                // The scan runs in parallel, so this counts completions rather than
                // positions: `done` rises monotonically, but not in channel order.
                let done = finished.fetch_add(1, Ordering::Relaxed) + 1;
                progress::step(progress::stage::WEIGHT_SCAN, done, Some(total));
                Some(out)
            })
            .collect();
        let Some(scanned) = scanned else {
            return Ok(None);
        };
        let (built, scale_draw): (Vec<UnweightChannel<G>>, Vec<SubStream>) =
            scanned.into_iter().unzip();
        let u = vec![0.0; widest + scale_ndim];
        assert_eq!(
            built.len(),
            integrand.channel_count(),
            "one grid per channel is required"
        );
        let select_weights: Vec<f64> = built.iter().map(|c| c.w_max).collect();
        let total_w_max: f64 = select_weights.iter().sum();
        if !(total_w_max > 0.0 && total_w_max.is_finite()) {
            return Err(NoUsableWeight {
                channels: built.len(),
                draws: specs.iter().map(|&(_, draws)| draws).sum(),
                nonzero: built.iter().map(|c| c.scan.nonzero).sum(),
            });
        }
        Ok(Some(Unweighter {
            channels: built,
            select_weights,
            total_w_max,
            stats: UnweightStats::default(),
            u,
            scale_ndim,
            scale_draw,
        }))
    }

    /// An unweighter over `grids` normalised against maxima a previous scan
    /// found ([`StoredChannelMaximum`], one per channel in channel order),
    /// without scanning.
    ///
    /// The trailing-uniform streams open on `seed` at their start. A scan would
    /// have advanced them by its own draws; here no scan drew from them, and the
    /// stored maxima came from a scan on another seed, so no trailing draw is
    /// replayed either way.
    ///
    /// Refused where the maxima sum to nothing usable ([`NoUsableWeight`]).
    pub(crate) fn from_stored<'g, I: ChannelIntegrand>(
        integrand: &I,
        grids: impl IntoIterator<Item = &'g G>,
        stored: &[StoredChannelMaximum],
        seed: u64,
    ) -> Result<Self, NoUsableWeight> {
        let scale_ndim = integrand.scale_draw_ndim();
        let grids: Vec<&G> = grids.into_iter().collect();
        assert_eq!(
            grids.len(),
            integrand.channel_count(),
            "one grid per channel is required"
        );
        assert_eq!(
            stored.len(),
            grids.len(),
            "one stored maximum per channel is required"
        );
        let built: Vec<UnweightChannel<G>> = grids
            .iter()
            .zip(stored)
            .enumerate()
            .map(|(j, (grid, m))| {
                let ndim = integrand.channel_grid_ndim(j);
                assert_eq!(
                    grid.ndim(),
                    ndim,
                    "channel {j}'s grid is over {} coordinates, the integrand's channel over {ndim}",
                    grid.ndim()
                );
                UnweightChannel {
                    grid: (*grid).clone(),
                    w_max: m.w_max,
                    scan: ChannelScan {
                        w_max: m.w_max,
                        w_peak: m.w_peak,
                        nonzero: m.nonzero as usize,
                        tail_index: m.tail_index,
                    },
                }
            })
            .collect();
        let scale_draw: Vec<SubStream> = (0..built.len())
            .map(|j| SubStream::from_stream(seed, SCALE_DRAW_STREAM_BASE + j as u64))
            .collect();
        let widest = grids.iter().map(|g| g.ndim()).max().unwrap_or(0);
        let select_weights: Vec<f64> = built.iter().map(|c| c.w_max).collect();
        let total_w_max: f64 = select_weights.iter().sum();
        if !(total_w_max > 0.0 && total_w_max.is_finite()) {
            return Err(NoUsableWeight {
                channels: built.len(),
                draws: 0,
                nonzero: built.iter().map(|c| c.scan.nonzero).sum(),
            });
        }
        Ok(Unweighter {
            channels: built,
            select_weights,
            total_w_max,
            stats: UnweightStats::default(),
            u: vec![0.0; widest + scale_ndim],
            scale_ndim,
            scale_draw,
        })
    }

    /// Every channel's scan result, in channel order, as an artifact stores it.
    pub(crate) fn stored_channels(&self) -> Vec<StoredChannelMaximum> {
        self.channels
            .iter()
            .map(|c| StoredChannelMaximum {
                w_max: c.scan.w_max,
                w_peak: c.scan.w_peak,
                nonzero: c.scan.nonzero as u64,
                tail_index: c.scan.tail_index,
            })
            .collect()
    }

    /// This pass restricted to the channels in `channels`: every other channel
    /// keeps its grid and maximum but is never selected, so a trial's channel
    /// index is still the integrand's own, and [`total_w_max`](Self::total_w_max)
    /// and the cross section of the events are the restricted channels' alone.
    /// The statistics start empty.
    pub fn restricted_to(&self, channels: std::ops::Range<usize>) -> Unweighter<G> {
        let select_weights: Vec<f64> = self
            .select_weights
            .iter()
            .enumerate()
            .map(|(j, &w)| if channels.contains(&j) { w } else { 0.0 })
            .collect();
        Unweighter {
            channels: self.channels.clone(),
            total_w_max: select_weights.iter().sum(),
            select_weights,
            stats: UnweightStats::default(),
            u: self.u.clone(),
            scale_ndim: self.scale_ndim,
            scale_draw: self.scale_draw.clone(),
        }
    }

    /// `Σⱼ w_maxⱼ` — the unit every accumulated weight ratio is measured in, and
    /// the denominator of the predicted efficiency `σ / Σⱼ w_maxⱼ`.
    pub fn total_w_max(&self) -> f64 {
        self.total_w_max
    }

    /// `Σⱼ` of the largest weight each channel's scan saw — what
    /// [`total_w_max`](Self::total_w_max) would have been under
    /// [`MaxRule::Extremum`], and so the acceptance the truncation traded away
    /// overweights for.
    pub fn total_w_peak(&self) -> f64 {
        self.channels.iter().map(|c| c.scan.w_peak).sum()
    }

    /// Per-channel maxima, in channel order.
    #[cfg(test)]
    pub(crate) fn w_max(&self) -> Vec<f64> {
        self.channels.iter().map(|c| c.w_max).collect()
    }

    /// Multiply every channel's maximum by `factor`, a safety factor `≥ 1`
    /// over the scanned or stored estimate.
    ///
    /// The channels stay drawn `∝ w_maxⱼ`, so the sample stays unbiased; what
    /// moves is the trade between acceptance, which falls as `1/factor`, and the
    /// share of the cross section left above the maxima, which falls with the
    /// tail of each channel's weight distribution beyond `factor·w_maxⱼ`.
    pub fn scale_maxima(&mut self, factor: f64) {
        assert!(factor >= 1.0, "a safety factor below one: {factor}");
        for c in &mut self.channels {
            c.w_max *= factor;
        }
        for w in &mut self.select_weights {
            *w *= factor;
        }
        self.total_w_max *= factor;
    }

    /// The largest channel's share of `Σⱼ w_maxⱼ` — the predictor of how much a
    /// per-channel split buys over one global maximum. At `1` the mixture is
    /// effectively a single channel and there is nothing to gain.
    pub fn largest_channel_share(&self) -> f64 {
        let hi = self.channels.iter().map(|c| c.w_max).fold(0.0, f64::max);
        ratio(hi, self.total_w_max)
    }

    /// Channels whose scan found no point at all, and which are therefore never
    /// drawn from.
    pub fn empty_channels(&self) -> Vec<usize> {
        self.channels
            .iter()
            .enumerate()
            .filter(|(_, c)| c.scan.nonzero == 0)
            .map(|(j, _)| j)
            .collect()
    }

    /// The length of the widest point a trial fills: the widest channel's grid
    /// coordinates followed by the integrand's trailing uniforms.
    pub(crate) fn point_len(&self) -> usize {
        self.u.len()
    }

    /// The most grid coordinates any channel's trial draws.
    pub(crate) fn widest_grid(&self) -> usize {
        self.u.len() - self.scale_ndim
    }

    /// How many trailing uniforms every trial appends after its grid coordinates.
    pub(crate) fn scale_ndim(&self) -> usize {
        self.scale_ndim
    }

    /// The statistics accumulated so far.
    pub fn stats(&self) -> &UnweightStats {
        &self.stats
    }

    /// The cross section estimated from every trial, accepted or not — the plain
    /// weighted estimator over the same draws, in the integrand's own units.
    #[cfg(test)]
    pub(crate) fn sigma_from_trials(&self) -> f64 {
        let s = &self.stats;
        self.total_w_max * ratio(s.ratio_sum - 2.0 * s.negative_ratio_sum, s.trials as f64)
    }

    /// The cross section carried by the *kept* events alone: `Σⱼ w_maxⱼ` times the
    /// mean event weight per trial, signs included.
    ///
    /// This is what an unweighted sample is worth, and comparing it against the
    /// integration's own `σ` is the check that accept/reject preserved the
    /// normalisation. It has the same expectation as the plain weighted estimator
    /// over every trial, `Σⱼ w_maxⱼ` times the mean of `w/w_maxⱼ`, but a
    /// larger variance — the rejected trials are exactly the information
    /// unweighting throws away.
    pub fn sigma_from_events(&self) -> f64 {
        self.sigma_of_events(&self.stats)
    }

    /// [`sigma_from_events`](Self::sigma_from_events) over `stats`, the counts of
    /// any pass drawn against these maxima: `Σⱼ w_maxⱼ · Σw / T`, and `0` before
    /// the first trial.
    pub fn sigma_of_events(&self, stats: &UnweightStats) -> f64 {
        self.per_trial(stats.event_weight_sum, stats)
    }

    /// The absolute cross section `∫|f|` the kept events carry:
    /// [`sigma_from_events`](Self::sigma_from_events) with every weight taken by
    /// its modulus, and equal to it where no event is negative.
    pub fn sigma_abs_from_events(&self) -> f64 {
        self.sigma_abs_of_events(&self.stats)
    }

    /// [`sigma_abs_from_events`](Self::sigma_abs_from_events) over `stats`, the
    /// counts of any pass drawn against these maxima.
    pub fn sigma_abs_of_events(&self, stats: &UnweightStats) -> f64 {
        self.per_trial(stats.event_abs_weight_sum(), stats)
    }

    /// `Σⱼ w_maxⱼ · sum / T` over the trials of `stats`, and `0` before the first.
    fn per_trial(&self, sum: f64, stats: &UnweightStats) -> f64 {
        let trials = stats.trials as f64;
        if trials > 0.0 {
            self.total_w_max * sum / trials
        } else {
            0.0
        }
    }

    /// Draw one trial: pick a channel `∝ w_maxⱼ`, draw a point on its grid, and
    /// accept it with probability `|w|/w_maxⱼ`, its sign kept on its weight. Returns the accepted point, or
    /// `None` when the trial was rejected.
    ///
    /// [`trial_with`](Self::trial_with) on this pass's own scratch and statistics:
    /// the caller's stream supplies the channel, the grid coordinates and the
    /// acceptance uniform, in that order, so a run is reproducible from the RNG
    /// alone. The integrand's trailing uniforms are *not* among them: they come
    /// off this pass's own per-channel streams, which is what leaves the caller's
    /// sequence identical to a run with no such coordinate.
    pub fn trial<I: ChannelIntegrand>(
        &mut self,
        integrand: &I,
        rng: &mut impl Rng,
    ) -> Option<AcceptedPoint> {
        let mut u = std::mem::take(&mut self.u);
        let mut stats = std::mem::take(&mut self.stats);
        let mut scale_draw = std::mem::take(&mut self.scale_draw);
        let point = self.trial_with(
            integrand,
            rng,
            |j, out| scale_draw[j].fill_uniforms(out),
            &mut u,
            &mut stats,
        );
        self.u = u;
        self.stats = stats;
        self.scale_draw = scale_draw;
        point
    }

    /// One trial against the frozen maxima, with the trailing uniforms supplied by
    /// `trailing(channel, out)` and the counts going into `stats`.
    ///
    /// `rng` supplies, in order, the channel, the `channel_grid_ndim` grid
    /// coordinates and the acceptance uniform, so a trial in channel `j` consumes
    /// exactly `2 + channel_grid_ndim(j)` of its draws. `u` is scratch at least as
    /// long as the widest channel's point.
    pub(crate) fn trial_with<I: ChannelIntegrand>(
        &self,
        integrand: &I,
        rng: &mut impl Rng,
        trailing: impl FnOnce(usize, &mut [f64]),
        u: &mut [f64],
        stats: &mut UnweightStats,
    ) -> Option<AcceptedPoint> {
        let j = select_index(&self.select_weights, rng.random::<f64>())
            .expect("the summed maximum is positive, so some channel carries weight");
        let channel = &self.channels[j];
        let grid_ndim = channel.grid.ndim();
        let point = &mut u[..grid_ndim + self.scale_ndim];
        let jac = draw_from_rng(&channel.grid, rng, &mut point[..grid_ndim]);
        trailing(j, &mut point[grid_ndim..]);
        let value = integrand.value_in_channel(j, point);
        let modulus = event_modulus(integrand, jac * value);
        let negative = value < 0.0;
        let r = modulus / channel.w_max;
        let accept: f64 = rng.random();

        stats.trials += 1;
        if !(modulus > 0.0) {
            stats.vanishing += 1;
            return None;
        }
        stats.ratio_sum += r;
        if negative {
            stats.negative_ratio_sum += r;
        }
        stats.ratio_max = stats.ratio_max.max(r);
        if r > 1.0 {
            stats.overweight += 1;
            stats.overweight_ratio_sum += r;
            stats.excess_sum += r - 1.0;
            stats.keep_if_heavy(
                || HeavyTrial {
                    ratio: r,
                    channel: j,
                    u: point.to_vec(),
                    jacobian: jac,
                    value,
                },
                r,
            );
        }
        if accept >= r {
            return None;
        }
        let modulus = r.max(1.0);
        let weight = if negative { -modulus } else { modulus };
        stats.accepted += 1;
        stats.event_weight_sum += weight;
        if negative {
            stats.accepted_negative += 1;
            stats.negative_event_weight_sum += modulus;
        }
        Some(AcceptedPoint {
            channel: j,
            u: point.to_vec(),
            weight,
        })
    }

    /// Trial until one point is accepted, giving up after `max_trials`.
    ///
    /// The budget is a guard against a pass that cannot accept anything (an
    /// integrand that has changed under the scan, say); a caller generating a
    /// fixed number of events should size it well above `1/efficiency`.
    pub fn next_event<I: ChannelIntegrand>(
        &mut self,
        integrand: &I,
        rng: &mut impl Rng,
        max_trials: usize,
    ) -> Option<AcceptedPoint> {
        (0..max_trials).find_map(|_| self.trial(integrand, rng))
    }
}

/// Check that `integrand`'s lane evaluation of `channel` gives every point its
/// own value: each of `points` (one per lane, every one over the channel's
/// coordinates and scale draws) evaluated in every rotation of the lane order,
/// through [`ChannelIntegrand::value_in_channel_lanes`] and
/// [`ChannelIntegrand::value_in_channel_shared_lanes`], must give the same bits
/// in every lane it lands in. A lane evaluation that let a neighbour's value,
/// mask or gathered state into a lane moves some point's bits between
/// rotations, which a comparison against the scalar path within a tolerance
/// would not see.
///
/// Returns each point's value and shares, in `points` order, for a caller to
/// hold against the scalar path at whatever tolerance that path warrants.
#[cfg(test)]
pub(crate) fn lane_values_by_point<I, const N: usize>(
    integrand: &I,
    channel: usize,
    points: &[Vec<f64>; N],
) -> Vec<(f64, Vec<f64>)>
where
    I: ChannelIntegrand,
    Lanes<N>: SupportedLanes<N>,
{
    let dim = points[0].len();
    let n_shares = integrand.share_count();
    let mut seen: Vec<Option<(u64, Vec<u64>)>> = vec![None; N];
    let mut by_point = vec![(0.0, Vec::new()); N];
    for shift in 0..N {
        // Lane k holds point (k + shift) mod N.
        let point_of = |k: usize| (k + shift) % N;
        let u: Vec<[f64; N]> = (0..dim)
            .map(|i| std::array::from_fn(|k| points[point_of(k)][i]))
            .collect();
        let mut plain = [[0.0; N]];
        integrand.value_in_channel_lanes(channel, &u, N, &mut plain);
        let [plain] = plain;
        let mut shared = [[0.0; N]];
        let mut shares = vec![[0.0; N]; n_shares];
        integrand.value_in_channel_shared_lanes(channel, &u, N, &mut shares, &mut shared);
        let [shared] = shared;
        for k in 0..N {
            let p = point_of(k);
            assert_eq!(
                plain[k].to_bits(),
                shared[k].to_bits(),
                "point {p}: the plain and shared lane values differ"
            );
            let bits = (
                plain[k].to_bits(),
                shares.iter().map(|s| s[k].to_bits()).collect::<Vec<_>>(),
            );
            match &seen[p] {
                None => {
                    seen[p] = Some(bits);
                    by_point[p] = (plain[k], shares.iter().map(|s| s[k]).collect());
                }
                Some(first) => assert_eq!(
                    first, &bits,
                    "point {p} changed its value or shares when moved to lane {k}"
                ),
            }
        }
    }
    by_point
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand_chacha::ChaCha8Rng;

    /// A closed-form channel decomposition: channel `j` is the density
    /// `(pⱼ+1)·x^pⱼ` on the unit interval scaled by `sⱼ`, so its term integrates to
    /// exactly `sⱼ` and its supremum over a flat grid is `sⱼ·(pⱼ+1)`.
    struct PowerChannels {
        sigma: Vec<f64>,
        power: Vec<f64>,
    }

    impl ChannelIntegrand for PowerChannels {
        fn channel_count(&self) -> usize {
            self.sigma.len()
        }
        fn channel_grid_ndim(&self, _channel: usize) -> usize {
            1
        }
        fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
            let p = self.power[channel];
            self.sigma[channel] * (p + 1.0) * u[0].powf(p)
        }
    }

    /// Two channels over one coordinate and one scale draw, each value split
    /// into two shares.
    struct SharedPower;

    impl ChannelIntegrand for SharedPower {
        fn channel_count(&self) -> usize {
            2
        }
        fn channel_grid_ndim(&self, _channel: usize) -> usize {
            1
        }
        fn scale_draw_ndim(&self) -> usize {
            1
        }
        fn share_count(&self) -> usize {
            2
        }
        fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
            self.value_in_channel_shared(channel, u, &mut [0.0; 2])
        }
        fn value_in_channel_shared(&self, channel: usize, u: &[f64], shares: &mut [f64]) -> f64 {
            if u[0] < 0.1 {
                return 0.0;
            }
            let w = u[0].powf(1.0 + channel as f64) * (0.5 + u[1]);
            shares[0] += w * u[1];
            shares[1] += w * (1.0 - u[1]);
            w
        }
    }

    /// The provided lane bodies give every point, in every lane it lands in,
    /// the scalar methods' value and shares bit for bit, cut points included.
    #[test]
    fn provided_lane_bodies_are_the_scalar_evaluation_lane_by_lane() {
        fn check<const N: usize>()
        where
            Lanes<N>: SupportedLanes<N>,
        {
            let points: [Vec<f64>; N] = std::array::from_fn(|k| {
                vec![(0.05 + 0.13 * k as f64) % 1.0, 0.9 - 0.11 * k as f64]
            });
            for channel in 0..2 {
                let lanes = lane_values_by_point(&SharedPower, channel, &points);
                for (p, (value, shares)) in points.iter().zip(&lanes) {
                    let mut scalar_shares = [0.0; 2];
                    let scalar =
                        SharedPower.value_in_channel_shared(channel, p, &mut scalar_shares);
                    assert_eq!(value.to_bits(), scalar.to_bits(), "{p:?}");
                    assert_eq!(
                        shares.iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
                        scalar_shares.map(f64::to_bits),
                        "{p:?}"
                    );
                }
                assert!(lanes.iter().any(|(v, _)| *v == 0.0), "no point was cut");
            }
        }
        check::<2>();
        check::<4>();
        check::<8>();
    }

    fn flat_grids(n: usize) -> Vec<VegasGrid> {
        (0..n).map(|_| VegasGrid::new(1, 50, 0.0)).collect()
    }

    /// The tests below that reason about suprema are statements about the extremum
    /// rule, so that is the rule they scan under; the truncating rule reads a
    /// quantile of the same scan and has its own tests.
    fn scan_of(integ: &PowerChannels, draws: usize, seed: u64) -> (Vec<VegasGrid>, Unweighter) {
        scan_of_with(integ, draws, seed, MaxRule::Extremum)
    }

    fn scan_of_with(
        integ: &PowerChannels,
        draws: usize,
        seed: u64,
        rule: MaxRule,
    ) -> (Vec<VegasGrid>, Unweighter) {
        let grids = flat_grids(integ.channel_count());
        let uw = Unweighter::scan_with(integ, grids.iter().map(|g| (g, draws)), seed, rule);
        (grids, uw)
    }

    /// A scan whose stop is raised before it starts draws nothing and returns no
    /// maxima; one whose stop is never raised finds the unstoppable scan's
    /// maxima bit for bit, under either rule.
    #[test]
    fn a_raised_stop_abandons_the_scan_and_an_unraised_one_changes_nothing() {
        let integ = PowerChannels {
            sigma: vec![1.0, 0.5, 2.0],
            power: vec![2.0, 4.0, 0.5],
        };
        let grids = flat_grids(integ.channel_count());
        // More draws than one stride, so the read inside a channel runs too.
        let draws = 3 * SCAN_STOP_STRIDE + 7;
        let raised = StopSignal::new();
        raised.request();
        let stopped = Unweighter::try_scan_stoppable(
            &integ,
            grids.iter().map(|g| (g, draws)),
            5,
            MaxRule::default(),
            Some(&raised),
        )
        .unwrap();
        assert!(stopped.is_none());

        for rule in [MaxRule::Extremum, MaxRule::default()] {
            let plain = Unweighter::scan_with(&integ, grids.iter().map(|g| (g, draws)), 5, rule);
            let watched = Unweighter::try_scan_stoppable(
                &integ,
                grids.iter().map(|g| (g, draws)),
                5,
                rule,
                Some(&StopSignal::new()),
            )
            .unwrap()
            .expect("an unraised stop scans to the end");
            assert_eq!(
                plain
                    .w_max()
                    .iter()
                    .map(|w| w.to_bits())
                    .collect::<Vec<_>>(),
                watched
                    .w_max()
                    .iter()
                    .map(|w| w.to_bits())
                    .collect::<Vec<_>>(),
                "{rule:?}"
            );
        }
    }

    /// Run `n` trials and return the standard error of
    /// [`sigma_from_events`](Unweighter::sigma_from_events) over them, measured
    /// from the kept events' own weights.
    ///
    /// It also bounds the error of
    /// [`sigma_from_trials`](Unweighter::sigma_from_trials) on the same trials:
    /// a trial's `r = w/w_maxⱼ` is the expectation of its event weight given its
    /// point (accepted with probability `min(r, 1)` at weight `max(r, 1)`), so
    /// its variance cannot exceed the event weight's.
    fn trials_with_error<I: ChannelIntegrand>(
        uw: &mut Unweighter,
        integ: &I,
        rng: &mut impl Rng,
        n: usize,
    ) -> f64 {
        let (mut sum, mut sum2) = (0.0, 0.0);
        for _ in 0..n {
            if let Some(ev) = uw.trial(integ, rng) {
                sum += ev.weight;
                sum2 += ev.weight * ev.weight;
            }
        }
        let n = n as f64;
        let mean = sum / n;
        uw.total_w_max() * ((sum2 / n - mean * mean) / (n - 1.0)).sqrt()
    }

    /// A safety factor `s` on the maxima: every `w_maxⱼ` and their sum move by
    /// exactly `s`, the acceptance falls by about `s`, fewer trials land above the
    /// maxima, and the sample's cross section stays the integral. A factor
    /// applied to the sum alone would leave the acceptance where it was; one
    /// applied to the maxima but not the selection weights would bias σ.
    #[test]
    fn a_safety_factor_scales_the_maxima_and_divides_the_acceptance() {
        let integ = PowerChannels {
            sigma: vec![1.0, 1.0],
            power: vec![1.0, 3.0],
        };
        let rule = MaxRule::truncated(0.05).expect("a share below one");
        let (_, mut plain) = scan_of_with(&integ, 200, 0x5AFE, rule);
        let (_, mut safe) = scan_of_with(&integ, 200, 0x5AFE, rule);
        safe.scale_maxima(2.0);
        for (a, b) in plain.w_max().iter().zip(safe.w_max()) {
            assert_eq!(b, 2.0 * a);
        }
        assert_eq!(safe.total_w_max(), 2.0 * plain.total_w_max());

        let n = 400_000;
        let err_plain = trials_with_error(&mut plain, &integ, &mut ChaCha8Rng::seed_from_u64(1), n);
        let err_safe = trials_with_error(&mut safe, &integ, &mut ChaCha8Rng::seed_from_u64(1), n);
        // Acceptance is `E[min(r, 1)]`: halving every `r` halves it except where
        // `r > 1`, which the unscaled pass accepts at one rather than `r`, so
        // the ratio is a half raised by the unscaled pass's overweight mass.
        let ratio = safe.stats().efficiency() / plain.stats().efficiency();
        assert!(ratio > 0.5 && ratio < 0.6, "acceptance ratio {ratio}");
        assert!(
            safe.stats().overweight_weight_share() < plain.stats().overweight_weight_share(),
            "the factor left as much above the maxima: {} against {}",
            safe.stats().overweight_weight_share(),
            plain.stats().overweight_weight_share()
        );
        assert_within_error(plain.sigma_from_events(), 2.0, err_plain, "unscaled σ");
        assert_within_error(safe.sigma_from_events(), 2.0, err_safe, "scaled σ");
    }

    /// Asserts an estimate is within five of the run's own standard errors of the
    /// exact cross section.
    fn assert_within_error(got: f64, sigma: f64, err: f64, what: &str) {
        let pull = (got - sigma) / err;
        assert!(
            pull.abs() < 5.0,
            "{what}: {got:.6} vs {sigma:.6}, error {err:.2e} ({pull:.2}σ)"
        );
    }

    /// MadGraph's ladder, on weights small enough to walk by hand
    /// (`Template/LO/SubProcesses/unwgt.f`, the `trunc_max` loop).
    ///
    /// Ten weights of `1`, one of `5` and one of `20`, summing to `35`.
    ///
    /// * At a 1% share (MadGraph's own `trunc_max`) the threshold is `0.35`. The
    ///   first rung down from the top already leaves `20 − 5 = 15` above it, so the
    ///   ladder stops immediately and the maximum is the extremum, `20`.
    /// * At a 50% share the threshold is `17.5`. Stepping to `5` leaves `15`, which
    ///   still fits; stepping to `1` would leave `(20−1) + (5−1) = 23`, which does
    ///   not. The maximum is `5`.
    ///
    /// Both directions matter: the first says a tail too heavy to truncate is left
    /// alone rather than clipped, the second that the rule stops at the last rung
    /// that fits rather than the first that does not.
    #[test]
    fn the_truncation_ladder_is_madgraphs() {
        let mut w = vec![1.0; 10];
        w.push(5.0);
        w.push(20.0);
        assert_eq!(MaxRule::Truncated { excess_share: 0.01 }.apply(&w), 20.0);
        assert_eq!(MaxRule::Truncated { excess_share: 0.5 }.apply(&w), 5.0);

        // A hundred weights of `1` and one of `2`: every rung below the top leaves
        // exactly `1` above it — 0.98% of the summed `102` — so the ladder runs to
        // its floor and the maximum is `1`, not `2`.
        let mut flat = vec![1.0; 100];
        flat.push(2.0);
        assert_eq!(MaxRule::Truncated { excess_share: 0.01 }.apply(&flat), 1.0);
    }

    /// A share of zero is the extremum: the ladder never takes its first step, so
    /// nothing is allowed above the maximum. Two weights or fewer are the same case
    /// by MadGraph's own floor — the rule never proposes a maximum with fewer than
    /// two weights above it.
    #[test]
    fn a_zero_share_and_a_tiny_scan_both_give_the_extremum() {
        assert_eq!(MaxRule::truncated(0.0), Some(MaxRule::Extremum));
        assert_eq!(MaxRule::truncated(1.0), None);
        assert_eq!(MaxRule::truncated(-0.1), None);

        let w = vec![1.0, 2.0, 3.0, 400.0];
        assert_eq!(MaxRule::Extremum.apply(&w), 400.0);
        assert_eq!(MaxRule::Truncated { excess_share: 0.0 }.apply(&w), 400.0);
        let wide = MaxRule::Truncated { excess_share: 0.9 };
        assert_eq!(wide.apply(&[]), 0.0);
        assert_eq!(wide.apply(&[7.0]), 7.0);
        assert_eq!(wide.apply(&[7.0, 9.0]), 9.0);
    }

    /// What the truncation is for: it lowers the summed maximum, which is the
    /// denominator of the acceptance, and pays for it with events above the
    /// maximum. The integral is untouched by the trade, since those events are kept
    /// at weight `> 1` rather than clipped.
    #[test]
    fn truncation_buys_acceptance_with_overweights_and_not_with_bias() {
        let integ = PowerChannels {
            sigma: vec![2.0, 0.5, 3.0],
            power: vec![0.0, 2.0, 6.0],
        };
        let sigma: f64 = integ.sigma.iter().sum();
        let run = |rule: MaxRule| {
            let (_g, mut uw) = scan_of_with(&integ, 50_000, 3, rule);
            let mut rng = ChaCha8Rng::seed_from_u64(9);
            let err = trials_with_error(&mut uw, &integ, &mut rng, 1_000_000);
            (uw, err)
        };
        let (extremum, extremum_err) = run(MaxRule::Extremum);
        let (truncated, truncated_err) = run(MaxRule::Truncated { excess_share: 0.01 });

        assert!(
            truncated.total_w_max() < extremum.total_w_max(),
            "truncation must lower the summed maximum: {:.6e} vs {:.6e}",
            truncated.total_w_max(),
            extremum.total_w_max()
        );
        assert!(
            (truncated.total_w_peak() - extremum.total_w_max()).abs() < 1e-9,
            "the truncating scan saw the same peaks: {:.6e} vs {:.6e}",
            truncated.total_w_peak(),
            extremum.total_w_max()
        );
        assert!(
            truncated.stats().efficiency() > extremum.stats().efficiency(),
            "acceptance must rise: {:.4e} vs {:.4e}",
            truncated.stats().efficiency(),
            extremum.stats().efficiency()
        );
        assert!(
            truncated.stats().excess_share() > extremum.stats().excess_share(),
            "and the cross section above the maxima with it: {:.3e} vs {:.3e}",
            truncated.stats().excess_share(),
            extremum.stats().excess_share()
        );
        for (label, uw, err) in [
            ("extremum", &extremum, extremum_err),
            ("truncated", &truncated, truncated_err),
        ] {
            assert_within_error(uw.sigma_from_events(), sigma, err, label);
        }
    }

    /// The channel composition under truncation: what stays `∝ σⱼ` is the cross
    /// section the kept events carry, not how many of them there are. An event
    /// above its channel's maximum stands for more than one event's worth, so the
    /// counts drift by exactly the share the truncation put above the maxima —
    /// which is the sample-lumpiness price the rule is paying.
    #[test]
    fn truncation_keeps_the_channel_cross_sections_and_not_the_channel_counts() {
        let integ = PowerChannels {
            sigma: vec![1.0, 1.0],
            power: vec![0.0, 9.0],
        };
        let (_g, mut uw) =
            scan_of_with(&integ, 50_000, 11, MaxRule::Truncated { excess_share: 0.1 });
        let mut rng = ChaCha8Rng::seed_from_u64(4242);
        let mut counts = [0usize; 2];
        let mut carried = [0.0f64; 2];
        let n = 40_000;
        for _ in 0..n {
            let ev = uw
                .next_event(&integ, &mut rng, 100_000)
                .expect("an event within the trial budget");
            counts[ev.channel] += 1;
            carried[ev.channel] += ev.weight;
        }
        let total: f64 = carried.iter().sum();
        let by_weight = carried[0] / total;
        // Both channels carry half the cross section.
        let sigma = (0.5 * 0.5 / n as f64).sqrt();
        assert!(
            (by_weight - 0.5).abs() < 4.0 * sigma,
            "channel-0 weight share {by_weight:.4} vs 0.5 (4σ = {:.4})",
            4.0 * sigma
        );
        // The steep channel is where the truncated maximum leaves cross section
        // above it, so it is the one whose events are worth more than one apiece.
        let by_count = counts[0] as f64 / n as f64;
        assert!(
            by_count > by_weight,
            "count share {by_count:.4} and weight share {by_weight:.4} \
             must part company once events carry weight"
        );
    }

    /// [`ScanBudget::IntegrationShare`] must hand back exactly the count it was
    /// given: it is the spelling of the coupling, not a policy on top of it, and a
    /// caller that selects it gets the draws the integration allocated.
    #[test]
    fn the_integration_share_budget_is_the_integrations_own_count() {
        for n in [0usize, 1, 37, 12_345, 600_000] {
            assert_eq!(ScanBudget::IntegrationShare.draws_for(n), n);
            assert_eq!(ScanBudget::PerChannel(500).draws_for(n), 500);
        }
        let nevals = [10usize, 200, 3_000];
        assert_eq!(ScanBudget::IntegrationShare.total_draws(nevals), 3_210);
        assert_eq!(ScanBudget::PerChannel(500).total_draws(nevals), 1_500);
        assert_eq!(ScanBudget::ScaledShare(4).total_draws(nevals), 4 * 3_210);
    }

    /// The mechanism that makes the scan's budget a question of its own: how many
    /// draws an extremum needs is set by the channel's weight distribution, not by
    /// its share of the cross section.
    ///
    /// Two channels with the same analytic supremum, `20`, reached from opposite
    /// ends — a wide one carrying essentially all of `σ` with a mild peak, and a
    /// narrow one carrying a thousandth of it with a very steep one. Under an
    /// allocation `∝ σⱼ` the narrow channel gets a thousandth of the points and
    /// its maximum stays far below the supremum; under a flat allocation of the
    /// *same total* it reaches it, and the wide channel, whose draws were halved
    /// to pay for it, barely notices — an extremum estimate improves
    /// logarithmically in the draw count.
    ///
    /// This is a statement about the allocation's reach, not about which
    /// allocation wins on a real decomposition: whether starved narrow channels
    /// matter there depends on how their maxima compare with the wide channels',
    /// and on `p p → ℓ⁺ℓ⁻ j` grids the two allocations measure the same.
    #[test]
    fn a_flat_budget_finds_a_narrow_channels_maximum_the_share_budget_misses() {
        let integ = PowerChannels {
            sigma: vec![10.0, 0.01],
            power: vec![1.0, 1999.0],
        };
        let supremum = [20.0, 20.0];
        let grids = flat_grids(2);
        // The share allocation over a 40 000-point budget, `αⱼ ∝ σⱼ`.
        let total = 40_000usize;
        let share = [
            (total as f64 * 10.0 / 10.01) as usize,
            (total as f64 * 0.01 / 10.01) as usize,
        ];
        let flat = [total / 2, total / 2];
        assert_eq!(
            ScanBudget::IntegrationShare.total_draws(share),
            share.iter().sum::<usize>()
        );

        let scan = |draws: [usize; 2]| {
            Unweighter::scan(&integ, grids.iter().zip(draws), 0x5CA7_B0D9).w_max()
        };
        let by_share = scan(share);
        let by_flat = scan(flat);

        // The narrow channel: starved to 39 draws by the share allocation, so its
        // steep peak is never approached; 20 000 flat draws reach it.
        assert!(
            by_share[1] / supremum[1] < 0.05,
            "the share allocation should leave the narrow channel far below its \
             supremum, got {:.4} of {}",
            by_share[1],
            supremum[1]
        );
        assert!(
            by_flat[1] / supremum[1] > 0.9,
            "a flat allocation should reach the narrow channel's peak, got {:.4} of {}",
            by_flat[1],
            supremum[1]
        );

        // The wide channel paid for it with half its draws and lost almost nothing.
        assert!(
            by_flat[0] / by_share[0] > 0.999,
            "halving the wide channel's scan cost it {:.4} of its maximum",
            by_flat[0] / by_share[0]
        );
    }

    #[test]
    fn scan_approaches_the_analytic_supremum() {
        let integ = PowerChannels {
            sigma: vec![1.0, 4.0],
            power: vec![0.0, 3.0],
        };
        let (_g, uw) = scan_of(&integ, 200_000, 7);
        let w = uw.w_max();
        // Channel 0 is flat: its supremum is reached at every point.
        assert!((w[0] - 1.0).abs() < 1e-12, "flat channel maximum {}", w[0]);
        // Channel 1 peaks at u = 1 with 4*4 = 16; a finite scan lands just below.
        assert!(w[1] < 16.0, "a finite scan cannot exceed the supremum");
        assert!(w[1] > 15.9, "200k draws should come close: {}", w[1]);
    }

    /// The accepted events must be distributed over channels in proportion to the
    /// channels' cross sections. This is the property that fixes the
    /// channel-selection rule to `∝ w_maxⱼ`: drawing `∝ σⱼ` instead leaves the
    /// integral right and this distribution wrong.
    #[test]
    fn kept_events_follow_the_channel_cross_sections() {
        let integ = PowerChannels {
            // Equal integrals, very different maxima — the case a σ-proportional
            // channel draw gets wrong by a factor of the maximum ratio.
            sigma: vec![1.0, 1.0],
            power: vec![0.0, 9.0],
        };
        let (_g, mut uw) = scan_of(&integ, 100_000, 11);
        let mut rng = ChaCha8Rng::seed_from_u64(4242);
        let mut counts = [0usize; 2];
        let n = 40_000;
        for _ in 0..n {
            let ev = uw
                .next_event(&integ, &mut rng, 100_000)
                .expect("an event within the trial budget");
            counts[ev.channel] += 1;
        }
        let f0 = counts[0] as f64 / n as f64;
        // Both channels carry half the cross section, so half the events each.
        let sigma = (0.5 * 0.5 / n as f64).sqrt();
        assert!(
            (f0 - 0.5).abs() < 4.0 * sigma,
            "channel-0 share {f0:.4} vs 0.5 (4σ = {:.4})",
            4.0 * sigma
        );
    }

    #[test]
    fn the_unweighted_sample_reproduces_the_integral() {
        let integ = PowerChannels {
            sigma: vec![2.0, 0.5, 3.0],
            power: vec![0.0, 2.0, 6.0],
        };
        let sigma: f64 = integ.sigma.iter().sum();
        let (_g, mut uw) = scan_of(&integ, 100_000, 3);
        let mut rng = ChaCha8Rng::seed_from_u64(9);
        let n = 2_000_000;
        let err = trials_with_error(&mut uw, &integ, &mut rng, n);
        assert_within_error(uw.sigma_from_events(), sigma, err, "sigma from events");
        assert_within_error(uw.sigma_from_trials(), sigma, err, "sigma from trials");
        // The predicted acceptance is the integral over the summed maxima, less
        // the share above them: a trial is kept with probability `min(r, 1)`.
        let s = uw.stats();
        let predicted = sigma / uw.total_w_max() * (1.0 - s.excess_share());
        let observed = s.efficiency();
        let binomial = (observed * (1.0 - observed) / n as f64).sqrt();
        assert!(
            (observed - predicted).abs() < 5.0 * binomial,
            "efficiency {observed:.5e} vs predicted {predicted:.5e} (5σ = {:.1e})",
            5.0 * binomial
        );
    }

    /// A maximum deliberately estimated too low puts a measurable part of the
    /// integral above it. Both counters must see it, the estimator must survive it,
    /// and the weight share must be far larger than the rate — which is exactly the
    /// asymmetry that makes the rate alone an unsafe diagnostic.
    #[test]
    fn overweights_are_counted_and_leave_the_integral_unbiased() {
        let integ = PowerChannels {
            sigma: vec![1.0],
            power: vec![9.0],
        };
        // A short scan on a steeply peaked channel stops short of its supremum of 10,
        // leaving a tail of the integrand above the estimated maximum.
        let (_g, mut uw) = scan_of(&integ, 200, 5);
        assert!(
            uw.w_max()[0] < 10.0,
            "a finite scan cannot reach the supremum"
        );
        let mut rng = ChaCha8Rng::seed_from_u64(17);
        let err = trials_with_error(&mut uw, &integ, &mut rng, 2_000_000);
        let s = uw.stats();
        assert!(s.overweight > 0, "the undershoot must produce overweights");
        assert!(
            s.overweight_weight_share() > 4.0 * s.overweight_fraction(),
            "share {:.3e} vs rate {:.3e}",
            s.overweight_weight_share(),
            s.overweight_fraction()
        );
        assert!(s.excess_share() > 0.0 && s.excess_share() < s.overweight_weight_share());
        assert!(s.ratio_max > 1.0);
        assert!(s.mean_event_weight() > 1.0);
        assert_within_error(
            uw.sigma_from_events(),
            1.0,
            err,
            "overweight events keep the integral unbiased",
        );
    }

    /// The kept heavy trials are the heaviest overweights of the pass, heaviest
    /// first, and each one rebuilds its own ratio: its channel's integrand at its
    /// coordinates, times its Jacobian, over that channel's maximum.
    #[test]
    fn the_heaviest_overweight_trials_are_kept_whole() {
        let integ = PowerChannels {
            sigma: vec![1.0, 0.5],
            power: vec![9.0, 5.0],
        };
        let (_g, mut uw) = scan_of(&integ, 200, 5);
        let mut rng = ChaCha8Rng::seed_from_u64(17);
        for _ in 0..200_000 {
            uw.trial(&integ, &mut rng);
        }
        let s = uw.stats();
        assert!(
            s.overweight as usize > HEAVIEST_KEPT,
            "too few overweights to rank"
        );
        assert_eq!(s.heaviest.len(), HEAVIEST_KEPT);
        assert_eq!(s.heaviest[0].ratio, s.ratio_max);
        assert!(s.heaviest.windows(2).all(|w| w[0].ratio >= w[1].ratio));
        for h in &s.heaviest {
            let rebuilt =
                h.jacobian * integ.value_in_channel(h.channel, &h.u) / uw.w_max()[h.channel];
            assert_eq!(rebuilt.to_bits(), h.ratio.to_bits(), "{h:?}");
            assert_eq!(h.value, integ.value_in_channel(h.channel, &h.u));
            assert!(h.ratio > 1.0);
        }
    }

    /// Truncating overweights instead of keeping them would bias the integral low by
    /// exactly the excess share, which is the reason the excess is tracked at all.
    #[test]
    fn the_excess_share_is_what_truncation_would_cost() {
        let integ = PowerChannels {
            sigma: vec![1.0],
            power: vec![9.0],
        };
        let (_g, mut uw) = scan_of(&integ, 200, 5);
        let mut rng = ChaCha8Rng::seed_from_u64(17);
        for _ in 0..400_000 {
            uw.trial(&integ, &mut rng);
        }
        let s = uw.stats();
        let truncated = uw.total_w_max() * (s.ratio_sum - s.excess_sum) / s.trials as f64;
        let deficit = 1.0 - truncated / uw.sigma_from_trials();
        assert!(
            (deficit - s.excess_share()).abs() < 1e-12,
            "truncation deficit {deficit:.6e} vs excess share {:.6e}",
            s.excess_share()
        );
    }

    #[test]
    fn a_channel_the_scan_never_reached_is_reported() {
        struct OneLive;
        impl ChannelIntegrand for OneLive {
            fn channel_count(&self) -> usize {
                2
            }
            fn channel_grid_ndim(&self, _channel: usize) -> usize {
                1
            }
            fn value_in_channel(&self, channel: usize, _u: &[f64]) -> f64 {
                if channel == 0 {
                    1.0
                } else {
                    0.0
                }
            }
        }
        let grids = flat_grids(2);
        let uw = Unweighter::scan(&OneLive, grids.iter().map(|g| (g, 1000)), 1);
        assert_eq!(uw.empty_channels(), vec![1]);
        assert_eq!(uw.w_max()[1], 0.0);
        assert!((uw.largest_channel_share() - 1.0).abs() < 1e-12);
    }

    /// Hill's estimator on an exact Pareto sample. At the quantiles
    /// `w = (1 − q)^(−1/a)`, `q = (i + ½)/n`, the `j`-th largest weight over the
    /// `(k+1)`-th is `((k + ½)/(j − ½))^(1/a)`, so the estimate is exactly
    /// `a · k / Σⱼ₌₁..ₖ ln((k + ½)/(j − ½))` whatever `n` — about `0.993 a` at
    /// `k = 20`, inside the estimator's `a/√k` spread. Pinning the closed form
    /// rather than the spread fixes the count, the threshold and the scaling
    /// with `a`.
    #[test]
    fn hill_tail_index_recovers_a_pareto_index() {
        let k = HILL_TAIL_POINTS;
        let kf = k as f64;
        let factor = kf
            / (1..=k)
                .map(|j| ((kf + 0.5) / (j as f64 - 0.5)).ln())
                .sum::<f64>();
        assert!((factor - 1.0).abs() < 1.0 / kf.sqrt());
        for a in [1.0_f64, 2.0, 5.0] {
            let n = 25_000;
            let weights: Vec<f64> = (0..n)
                .map(|i| (1.0 - (i as f64 + 0.5) / n as f64).powf(-1.0 / a))
                .collect();
            let got = hill_tail_index(&weights, k).expect("enough weights");
            assert!(
                (got / (a * factor) - 1.0).abs() < 1e-9,
                "index {a}: estimated {got}, closed form {}",
                a * factor
            );
        }
        assert_eq!(hill_tail_index(&[1.0; 20], k), None);
        assert_eq!(hill_tail_index(&[2.0; 30], k), None);
        // A threshold of zero leaves no ratio to take a logarithm of.
        let mut zero_threshold = vec![0.0; 10];
        zero_threshold.extend((1..=20).map(f64::from));
        assert_eq!(hill_tail_index(&zero_threshold, k), None);
    }
}
