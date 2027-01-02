//! How a multichannel integration's sample budget is split across its channels
//! and across its iterations, and when it is allowed to stop.
//!
//! The integral is a sum of per-channel terms, each sampled over its own grid
//! with the channel frozen — a **hard split**, deterministic point counts per
//! channel rather than a per-point channel draw. Two things then have to be
//! decided every iteration: how many points each channel gets, and whether to
//! run another iteration at all.
//!
//! # Allocation
//!
//! For a total-σ target the variance-minimising split of `N` points across terms
//! with per-point standard deviations `sⱼ` is Neyman's, `Nⱼ ∝ sⱼ` — where `sⱼ` is
//! the standard deviation of *this* estimator's term, which already carries the
//! channel's selection weight `αⱼ` (the mixture density puts it inside
//! [`ChannelIntegrand::value_in_channel`]). Written on the unweighted channel
//! integrand `hⱼ = f/g` the same rule reads `Nⱼ ∝ αⱼ · sd(hⱼ)`.
//!
//! [`BlockAllocation::ByAlpha`] instead spends `Nⱼ ∝ αⱼ`. That is not the naive
//! choice it looks like: the Kleiss–Pittau α-adaptation the combiner runs before
//! the grids are trained already sets `αⱼ` from a variance survey, so `αⱼ` is
//! itself most of a variance estimate. Measured on `p p > l+ l- j`, `αⱼ` spans a
//! factor ~100 across the 24 channels while the realised ratio `sⱼ/αⱼ` spans
//! only 2–4.5: the α split is already close to Neyman's, and re-deriving it from
//! the trained grids buys a factor 1.00–1.22 in variance at equal points.
//!
//! That number is not why [`BlockAllocation::Neyman`] is worth having, and the
//! difference between the two is the whole point of the stopping rule below —
//! see [`BlockAllocation::Neyman`].
//!
//! Both are floored at [`MIN_CHANNEL_NEVAL`]: allocation splits the spend, never
//! the coverage. A channel whose map is the only one with density on some
//! structure has to keep sampling it even when its variance estimate says it is
//! cheap, because a channel that stops covering its own region is how a
//! multichannel integral becomes confidently wrong.
//!
//! The floor counts *accepted* points. A point the cuts reject contributes
//! exactly zero to a channel's term and exactly zero to its variance, so a
//! floor denominated in drawn points promises coverage it does not deliver:
//! `p p > l+ l- j` accepts under a quarter of an untrained channel's draws, so
//! 512 of them are ~120 points of coverage. Each channel's allocation is
//! therefore floored at `MIN_CHANNEL_NEVAL / acceptanceⱼ`, with `acceptanceⱼ`
//! measured from that channel's own completed iterations and capped at
//! [`MAX_FLOOR_ACCEPTANCE_SCALE`] — see [`floor_for_acceptance`] for the cap's
//! rationale and the cold start. The correction is read from iterations already
//! finished, never from the draws it sizes, so an iteration's count is fixed
//! before its points exist and its estimate is unbiased whatever count it got.
//! The counts are still set from earlier outcomes, which is why they never
//! weight the combination (see [`ChannelHistory::combine`]).
//!
//! # Stopping
//!
//! [`Budget::Fixed`] is the reproducible mode: `neval × niter`, the same points
//! in the same order every run. [`Budget::Target`] iterates until the combined
//! estimate's relative uncertainty meets a target, subject to three
//! preconditions, each of which exists because a stop is a claim about an error
//! bar and error bars here are known to be optimistic:
//!
//! * **The combination must be unweighted.** Lepage's `1/σ²` weighting is biased
//!   by the correlation between an iteration's estimate and its own variance, and
//!   the bias comes with a *small* error bar — precisely the shape that makes a
//!   convergence test stop early on a wrong number. A `Target` budget refuses an
//!   [`IterationCombination::InverseVariance`] grid rather than reading its error.
//! * **A minimum iteration count**, so the consistency factor below has degrees
//!   of freedom and the grid has been refined more than a couple of times.
//! * **An iteration-consistency scale factor.** The stopping test reads not the
//!   quoted error but each channel's quoted variance times
//!   `max(1, emp/quoted)` — the PDG scale-factor treatment, applied where the
//!   inconsistency lives. `quoted` is the variance the unweighted mean claims,
//!   `Σσᵢ²/k²`, and `emp` is the variance its iterations actually scatter
//!   with, `Σ(Iᵢ − Ī)²/k² · k/(k − 1)` over `k` kept iterations (`Ī` their
//!   plain mean, the estimate the run reports). The widened variance is
//!   therefore `max(quoted, emp)`: a channel whose iterations disagree by more
//!   than they claimed is charged its measured scatter, and never more. See
//!   [`ChannelHistory::stop_scale`].
//!
//! That is the consistency check of the estimator a target run reports, an
//! unweighted mean. The per-point weights of the σ-carrying channels have a
//! Pareto tail index near 2, where the variance barely exists, so an iteration
//! that happens to draw a point far out in the tail quotes both a shifted
//! integral and a large σᵢ of its own. A χ² formed against each iteration's own
//! σᵢ reads that one iteration as consistent and every quiet iteration as tens
//! of their own small σ away from the mean it shifted. On a matched
//! `p p > e+ e- + 0, 1, 2 jets` target run a single point in a two-jet channel
//! carrying 0.004 % of σ put that channel's χ²/dof at 5675, and the χ²-scaled
//! error never fell below 2.4e-3 in 17 iterations while the five-seed fixed
//! sweep of the same process scattered *less* than its quoted errors (χ²/dof
//! 0.42). The pooled factor compares the spike with the scatter it really adds
//! to the mean, so it stays below 2 on every channel of that run after the fifth
//! iteration and the run stops on the error bar the seed spread supports.
//!
//! Zero-variance iterations — an allocation every point of which the cuts
//! rejected, common on a split wide enough to put most channels on
//! [`MIN_CHANNEL_NEVAL`] — need no special handling here. They enter `quoted`
//! with nothing and `emp` with their residual, so a channel populated in a
//! minority of its iterations is charged the scatter that leaves in its mean,
//! which is of the size of its own term and enters the stopping sum in
//! quadrature, weighted by how small the channel is.
//!
//! # Giving up
//!
//! An integrand none of whose points has weight (the cuts reject every one, or
//! `|M|²` vanishes) has no error to converge, and without a rule of its own
//! would spend its whole budget before [`crate::support::check_support`] refuses
//! it. Either mode therefore ends at the first kept iteration by which no point
//! of any channel has had weight and [`Budget::no_support_points`] have been
//! drawn. That count is a share of the budget and not a fixed number, because
//! what an empty start means depends on what is left to spend: a cut passing one
//! point in 10⁶ leaves three iterations of 120 000 points empty 70% of the time,
//! and a run of 10⁸ points integrates it.

pub(crate) mod adapt;
#[cfg(test)]
mod cancellation_tests;
#[cfg(test)]
mod no_support_tests;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use tracing::{debug, info, info_span, warn};

use crate::hadronic::{
    combine_channels, iteration_totals, ChannelIntegration, ShareResult, VEGAS_NBINS,
};
use crate::helas::eval::{Lanes, SupportedLanes};
use crate::phasespace::rng::{SubStream, SCALE_DRAW_STREAM_BASE};
use crate::progress;
use crate::sampler::AdaptiveSampler;
#[cfg(test)]
use crate::sampler::Refine;
use crate::support::MIN_EFFECTIVE_POINTS;
use crate::unweight::ChannelIntegrand;
use crate::vegas::{
    adapt_blocks_iteration, chi2_per_dof_about, combine_iterations, pooled_chi2_per_dof,
    BlockIteration, BlockPlan, Chi2PerDof, IterationCombination, PointEval, ShareWindows,
    VegasConfig, VegasGrid, VegasResult, LANE_WINDOW, SHARE_TILE,
};
use adapt::DEFAULT_WARMUP_ITERS;
#[cfg(test)]
use adapt::{Adapt, Adaptation};

/// Floor on the points a channel gets through the cuts in one iteration.
///
/// A channel whose selection weight rounds to nothing still gets a grid it can
/// refine and a term it can estimate. Coverage is not a thing an allocation rule
/// is allowed to trade away.
///
/// The floor is denominated in *accepted* points: a point the cuts reject
/// contributes exactly zero to the channel's term and exactly zero to its
/// variance, so it is not coverage of anything. What a channel is allocated is
/// therefore this many points divided by its own measured acceptance, capped —
/// see [`floor_for_acceptance`].
pub const MIN_CHANNEL_NEVAL: usize = 512;

/// The most the acceptance correction may multiply a channel's allocation by.
///
/// The correction is `1/acceptance`, which is unbounded, and the split it acts on
/// can be hundreds of channels wide — a `2 → 6` row already spends
/// `n_channels × MIN_CHANNEL_NEVAL` an iteration before any correction, so an
/// uncapped one at the few-percent acceptance those rows sample at would multiply
/// the cost of a run by ten or more. The cap bounds an iteration at
/// `MAX_FLOOR_ACCEPTANCE_SCALE × n_channels × MIN_CHANNEL_NEVAL` however bad the
/// acceptance gets, which is a number a caller can compute before spending
/// anything.
///
/// Where it binds, the coverage promise is not kept, and the run says so rather
/// than silently buying less coverage than the floor names.
pub const MAX_FLOOR_ACCEPTANCE_SCALE: usize = 4;

/// The largest relative error an integrand declared constant
/// ([`ChannelIntegrand::is_constant`]) may quote after its one iteration before
/// the declaration is withdrawn and the run proceeds as any other.
///
/// The variance of a constant integrand is the cancellation residue of
/// `Σf²/n − (Σf/n)²`, a relative `~ε·n` of `f²` and so a relative error on the
/// mean of `~√ε ≈ 1.5e-8` at any `n`, since the `√n` of the point count cancels
/// against the `1/√n` of the mean's error. The bound sits several times above that
/// floor (the quoted error of the two-body decays is `2e-9` to `6e-9` at `1.2e5`
/// to `1e7` points) and far below the error any real variation over a phase space
/// leaves after an iteration, so a wrong declaration shows up as an error bar too
/// wide to call exact.
pub(crate) const CONSTANT_REL_ERROR: f64 = 1e-7;

/// The points a channel of measured `acceptance` must draw for
/// [`MIN_CHANNEL_NEVAL`] of them to survive the cuts, capped at
/// [`MAX_FLOOR_ACCEPTANCE_SCALE`] times the floor.
///
/// `None` is the cold start — a channel that has drawn nothing has measured no
/// acceptance, and the floor is the uncorrected one, which is what the whole
/// allocation was before any acceptance existed. A channel that has accepted
/// *nothing* is not the same case: it has a measurement, and the measurement says
/// no finite allocation buys the floor's coverage, so it gets the cap.
pub(crate) fn floor_for_acceptance(acceptance: Option<f64>) -> usize {
    let cap = MIN_CHANNEL_NEVAL.saturating_mul(MAX_FLOOR_ACCEPTANCE_SCALE);
    match acceptance {
        None => MIN_CHANNEL_NEVAL,
        Some(a) if a >= 1.0 => MIN_CHANNEL_NEVAL,
        Some(a) if a > 0.0 && a.is_finite() => {
            let need = (MIN_CHANNEL_NEVAL as f64 / a).ceil();
            if need >= cap as f64 {
                cap
            } else {
                need as usize
            }
        }
        _ => cap,
    }
}

/// Whether [`floor_for_acceptance`] had to cap this acceptance — the channel's
/// allocation is bounded by the cap rather than by the coverage it was asked to
/// buy.
fn floor_is_capped(acceptance: Option<f64>) -> bool {
    match acceptance {
        None => false,
        Some(a) => !(a * MAX_FLOOR_ACCEPTANCE_SCALE as f64 >= 1.0),
    }
}

/// How the per-iteration budget is split across channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlockAllocation {
    /// `Nⱼ = round(αⱼ · neval)`, floored — the split the channel weights already
    /// imply, fixed for the whole run.
    #[default]
    ByAlpha,
    /// Neyman: `Nⱼ ∝ sⱼ`, the running per-point standard deviation of channel
    /// `j`'s own term, floored, recomputed from every completed iteration.
    ///
    /// Re-splitting a *fixed* budget this way is worth almost nothing — a factor
    /// 1.00–1.22 in variance on `p p > l+ l- j` and 1.000 on `p p > e+ e-`,
    /// measured when those integrated 24 and 4 channels — because the α-survey
    /// has already done that work. Against a *target* it is worth a little more:
    /// on `p p > l+ l- j` (6 channels) at a 0.179% target over 20 paired seeds
    /// it stops after 1.49M evaluations (1.20M–1.80M) against the α split's 1.58M
    /// (1.32M–2.04M), fewer on 15 of the 20 seeds (paired t +2.3). The two agree
    /// on σ (paired difference 0.02 pb, sd 0.41 pb; both +1.1σ from MadEvent's
    /// seed record), and both scatter as they quote (seed sd over RMS quoted
    /// error 0.99 and 1.10). On `p p > e+ e-`, one channel, they are the same run.
    ///
    /// A target is where the split can pay beyond a channel's variance share:
    /// a starved channel's [`ChannelHistory::stop_scale`] widens the error the
    /// stopping rule reads, so feeding it can relax the test by more than its
    /// own variance would.
    Neyman,
}

/// What an integration is asked to spend.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Budget {
    /// `neval` points per iteration split across the channels, `niter`
    /// iterations, and stop. Reproducible point-for-point from the seed.
    Fixed { neval: usize, niter: usize },
    /// Iterate until the scale-factor-corrected relative uncertainty of the
    /// combined estimate is at or below `target_rel`.
    Target {
        /// Relative uncertainty to reach, e.g. `3.6e-3` for 0.36%.
        target_rel: f64,
        /// Points per iteration, split across the channels as in `Fixed`.
        neval: usize,
        /// Iterations that must run before a stop is considered.
        min_iters: usize,
        /// Iterations after which the pilot stops whether or not it converged,
        /// and the most the reported stage draws (see
        /// [`integrate_channels_guarded`]).
        max_iters: usize,
        /// Points the run will not exceed over both its stages, converged or
        /// not: the pilot gets half, and the reported stage what the pilot left.
        /// A bound rather than a threshold: an iteration that would breach it is
        /// not drawn, since what an iteration costs is set by the channel count
        /// and the [`MIN_CHANNEL_NEVAL`] floor as much as by `neval`, and a cap
        /// tested only afterwards is overshot by a whole one.
        max_points: u64,
    },
}

impl Budget {
    /// Points per iteration, before the per-channel floor.
    pub(crate) fn neval(&self) -> usize {
        match *self {
            Budget::Fixed { neval, .. } | Budget::Target { neval, .. } => neval,
        }
    }

    /// Iterations this budget can run at most.
    fn max_iters(&self) -> usize {
        match *self {
            Budget::Fixed { niter, .. } => niter,
            Budget::Target { max_iters, .. } => max_iters,
        }
    }
}

/// Why an integration stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    /// A [`Budget::Fixed`] run finished its iterations.
    Budget,
    /// The scale-factor-corrected relative uncertainty met the target: in a
    /// two-stage run, the pilot's met it and so did the reported stage's.
    TargetMet,
    /// A two-stage run whose pilot met the target, and whose reported stage,
    /// sized from the pilot to meet it in expectation, quotes an error above it.
    /// The count was fixed before the reported draws, so it is not topped up:
    /// the target holds over runs, not in each one.
    TargetForecast,
    /// `max_iters` was reached with the target unmet.
    MaxIters,
    /// The target was unmet and another iteration would have breached
    /// `max_points`.
    MaxPoints,
    /// A [`StopSignal`] was raised: the run stopped at the first iteration
    /// boundary after the request, whatever its budget still allowed.
    Aborted,
    /// The integrand is constant by construction
    /// ([`ChannelIntegrand::is_constant`]) and its one iteration confirmed it: the
    /// run drew once, refined nothing, and the quoted error is that iteration's
    /// own.
    Constant,
}

impl StopReason {
    /// Why the run stopped, as a phrase for a log line.
    pub fn describe(self) -> &'static str {
        match self {
            StopReason::Budget => "fixed budget spent",
            StopReason::TargetMet => "target met",
            StopReason::TargetForecast => "target met by the pilot, not by the reported stage",
            StopReason::MaxIters => "iteration cap",
            StopReason::MaxPoints => "evaluation cap",
            StopReason::Aborted => "stopped on request",
            StopReason::Constant => "constant integrand",
        }
    }

    /// Whether the run reached the accuracy it was asked for. `true` for a fixed
    /// budget, which was asked for points rather than accuracy.
    #[cfg(test)]
    pub(crate) fn converged(self) -> bool {
        matches!(
            self,
            StopReason::Budget | StopReason::TargetMet | StopReason::Constant
        )
    }
}

/// A request, raisable from another thread, that a running integration stop early
/// and keep what it has.
///
/// An integration reads the request once per iteration and nowhere else, and a
/// weight scan ([`crate::generate::scan_maxima`]) every few draws of a channel,
/// so a signal that is never raised changes neither the points an integration
/// draws nor the order it draws them in: the arithmetic of a run that is not stopped is the arithmetic of
/// a run that could not be. What a raised signal buys is that the grids and the
/// terms returned are those of the last *completed* iteration — an iteration
/// abandoned part-way would have sampled only some of its channels, and a term
/// combined over that is not an estimate of anything.
#[derive(Debug, Clone, Default)]
pub struct StopSignal(Arc<AtomicBool>);

impl StopSignal {
    /// A signal nobody has raised.
    pub fn new() -> Self {
        Self::default()
    }

    /// Ask every integration reading this signal to stop after its current
    /// iteration.
    pub fn request(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Whether the request has been made.
    pub fn requested(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// The probability with which a run that expects just the
/// [`MIN_EFFECTIVE_POINTS`] points of weight a cross section is accepted on is
/// given up on for having drawn none (see [`Budget::no_support_points`]).
const NO_SUPPORT_MISS: f64 = 1e-3;

/// What a completed integration spent and why it stopped.
#[derive(Debug, Clone)]
pub struct ConvergenceReport {
    /// Why the run stopped. One given up on because no point had weight (the
    /// module's "Giving up") reports the limit it was heading for, having
    /// drawn less than it: it holds no estimate, and
    /// [`crate::support::check_support`] refuses it.
    pub stop: StopReason,
    /// Iterations run, warm-up included.
    pub iterations: usize,
    /// Iterations that entered the combination — those past the warm-up.
    ///
    /// `0` means the run holds no estimate at all: the terms it returns are
    /// combined over nothing and are not numbers. Only a run stopped early can
    /// end that way, since a budget always outlasts its own warm-up.
    pub kept_iterations: usize,
    /// Per share of the integrand's split
    /// ([`ChannelIntegrand::share_count`](crate::unweight::ChannelIntegrand::share_count)),
    /// its part of the run's term summed over every channel, in natural units:
    /// the integral and the error, the channels' in quadrature. Empty for an
    /// integrand with no shares and for a run that kept no iteration.
    pub shares: Vec<ShareResult>,
    /// Integrand evaluations over all channels and iterations.
    pub points: u64,
    /// Evaluations the last iteration spent over all channels.
    ///
    /// The price of one more iteration, and the number an iteration count has to
    /// be multiplied by to become a spend. It is not `neval`: the
    /// [`MIN_CHANNEL_NEVAL`] floor raises it above what the budget asked for
    /// whenever the channel count alone outweighs the request, and above roughly
    /// `neval / MIN_CHANNEL_NEVAL` channels it is the channel count, not the
    /// request, that decides what a run costs.
    pub points_per_iteration: usize,
    /// The target that was asked for, if any.
    pub target_rel: Option<f64>,
    /// `Δσ/σ` of the combined estimate as quoted.
    pub achieved_rel: f64,
    /// `Δσ/Σ|w|` after each channel's variance is widened by its consistency
    /// factor `max(1, emp/quoted)` — the number the stopping test compares
    /// against `target_rel`. The denominator is
    /// [`sigma_abs`](Self::sigma_abs), so a signed integrand whose σ sits near
    /// zero still converges; with no negative weight it is `Δσ/σ`.
    pub scaled_rel: f64,
    /// `Σ|w|`: the integral of the weight's modulus, the kept iterations
    /// combined channel by channel as σ is. Equal to σ, to the bit, where no
    /// weight was negative.
    pub sigma_abs: f64,
    /// Points each channel drew over the whole run, in channel order.
    pub channel_points: Vec<u64>,
    /// Points each channel got through the cuts over the whole run, in channel
    /// order — the numerator of the acceptance that channel's floor was
    /// denominated in.
    pub channel_accepted: Vec<u64>,
    /// The smallest per-iteration allocation any channel received in any
    /// iteration — the floor guardrail as realised rather than as intended. A
    /// cumulative point count cannot see a channel starved after the first
    /// iteration, since the first iteration's α split dominates the sum.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) min_channel_neval: usize,
    /// The smallest number of *accepted* points any channel gathered in any
    /// iteration after the first — the coverage the floor exists to buy, as
    /// realised.
    ///
    /// The first iteration is excluded because no acceptance has been measured
    /// yet when it is allocated, so it draws the uncorrected floor by
    /// construction; every iteration after it is one the correction had a
    /// measurement for. A run of a single iteration reports the first one rather
    /// than nothing.
    pub min_channel_accepted: usize,
    /// Channels whose last iteration was sized by the floor rather than by their
    /// α share of the budget — the channels the floor's denomination can move at
    /// all.
    pub floor_bound_channels: usize,
    /// Channels whose floor was held at [`floor_for_acceptance`]'s cap in the
    /// last iteration: their acceptance is too low for the floor to buy
    /// [`MIN_CHANNEL_NEVAL`] accepted points at the capped spend, so on those
    /// channels the coverage promise is bounded by the cap.
    pub floor_capped_channels: usize,
    /// Kept iterations, summed over channels, that measured a variance of exactly
    /// zero — an allocation every point of which the cuts rejected.
    ///
    /// A reported statistic, not an input to any decision. It is the quantity the
    /// per-channel floor's denomination moves: an iteration with accepted points
    /// in it measures a variance.
    pub zero_variance_iterations: usize,
    /// Points the kept iterations drew, over all channels: the points the
    /// reported cross section is an average over.
    pub kept_points: u64,
    /// Points of [`kept_points`](Self::kept_points) whose weight was not exactly
    /// zero — the points that carry the cross section at all.
    pub nonzero_points: u64,
    /// The kept points' effective sample size `(Σcᵢ)²/Σcᵢ²`, `cᵢ = wᵢ/Nⱼ` the
    /// share of the total point `i` of channel `j` contributes, `Nⱼ` that
    /// channel's kept points: on one channel the familiar `(Σw)²/Σw²`. It is
    /// [`nonzero_points`](Self::nonzero_points) where every nonzero weight is
    /// equal and falls towards one as a single weight comes to dominate; zero
    /// with no nonzero point.
    ///
    /// Up to the spread of the channels' means it is `(σ/Δσ)²`, so with weights
    /// of both signs it falls as they cancel, whatever their number:
    /// [`support_points`](Self::support_points) is the size that does not.
    pub effective_points: f64,
    /// The kept points' effective sample size for `Σ|w|`, `(Σ|cᵢ|)²/Σcᵢ²` with
    /// the `cᵢ` of [`effective_points`](Self::effective_points): how many
    /// points carry the weight, whatever its sign. Equal to `effective_points`,
    /// to the bit, where no weight was negative.
    pub support_points: f64,
    /// The reported estimate and its quoted error, in the integrand's units.
    pub integral: f64,
    pub std_dev: f64,
    /// Every iteration the run drew, warm-up included, in order.
    pub per_iteration: Vec<IterationRecord>,
    /// For a convergence target, the least wall time (s) the run could have
    /// finished in as its first iteration measured it ([`report_minimum_wall`]):
    /// the earliest stop the stop rule allows, priced at the first iteration's
    /// rate, and a lower bound. `None` for a fixed budget, and for a run that
    /// stopped before its first iteration ended.
    pub min_wall_s_lower_bound: Option<f64>,
    /// For a convergence target, the wall time (s) still to run that the first
    /// projection ([`Budget::projection`]) estimated, at the first iteration
    /// with two kept iterations behind it. `None` for a fixed budget and for a
    /// run that stopped before that iteration.
    pub projected_wall_s: Option<f64>,
    /// The iterations still to run that the same projection estimated.
    pub projected_iterations: Option<usize>,
    /// For a convergence target, whether any projection put the target beyond
    /// `--max-iters` or `--max-points`. `None` for a fixed budget and for a run
    /// that stopped before its first projection.
    pub projected_cap_hit: Option<bool>,
    /// For a convergence target, the first iteration whose widened error met the
    /// target; earlier than the iteration the run stopped at where the stop
    /// rule's minimum iteration count held it.
    pub first_iteration_below_target: Option<usize>,
    /// For a convergence target, the pilot stage that chose the iteration count
    /// (see [`integrate_channels_guarded`]); `None` for a fixed budget and for a
    /// run whose pilot is the result.
    pub pilot: Option<PilotSummary>,
}

/// What a two-stage run's pilot measured: the iterations it ran and kept, the
/// points it spent and its own estimate, which is not the reported one. Its
/// stop read its own iterations, so on a heavy-tailed integrand the estimate is
/// biased low; its distance from the reported estimate is the run's own reading
/// of that bias.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PilotSummary {
    /// Why the pilot stopped: the reason the run as a whole reports.
    pub stop: StopReason,
    /// Iterations the pilot ran, warm-up included.
    pub iterations: usize,
    /// Iterations the pilot kept: the ones its own estimate combines.
    pub kept_iterations: usize,
    /// Integrand evaluations the pilot spent.
    pub points: u64,
    /// The pilot's own combined estimate and its quoted error.
    pub integral: f64,
    pub std_dev: f64,
    /// The widened relative error the pilot's stop rule last read.
    pub scaled_rel: f64,
}

impl ConvergenceReport {
    /// The largest share any one kept iteration has of the kept iterations'
    /// summed variance: `1/k` where `k` iterations quote one error, and near one
    /// where a single iteration's draws set the error of the whole run. At least
    /// a half for one or two iterations, and NaN where none quotes an error.
    pub(crate) fn largest_variance_share(&self) -> f64 {
        let variances = || {
            self.per_iteration
                .iter()
                .filter(|i| i.kept)
                .map(|i| i.std_dev * i.std_dev)
        };
        variances().fold(0.0, f64::max) / variances().sum::<f64>()
    }

    /// The report of a two-stage run: this one, the reported stage's, with the
    /// pilot's spend and iterations folded in ahead of its own. The run stops
    /// for the pilot's reason unless the signal cut the reported stage short.
    fn after_pilot(self, pilot: ConvergenceReport, summary: PilotSummary) -> ConvergenceReport {
        let mut per_iteration: Vec<IterationRecord> = pilot
            .per_iteration
            .into_iter()
            .map(|r| IterationRecord { kept: false, ..r })
            .collect();
        per_iteration.extend(self.per_iteration);
        let add = |a: &[u64], b: &[u64]| a.iter().zip(b).map(|(x, y)| x + y).collect();
        ConvergenceReport {
            // The reported stage's own reason wins only where something other
            // than its plan ended it: the signal, or the point cap. A target the
            // pilot met is reported met only where the reported stage's own
            // error meets it too.
            stop: match (self.stop, pilot.stop, pilot.target_rel) {
                (StopReason::Aborted | StopReason::MaxPoints, _, _) => self.stop,
                (_, StopReason::TargetMet, Some(target)) if self.scaled_rel > target => {
                    StopReason::TargetForecast
                }
                _ => pilot.stop,
            },
            iterations: pilot.iterations + self.iterations,
            points: pilot.points + self.points,
            target_rel: pilot.target_rel,
            channel_points: add(&pilot.channel_points, &self.channel_points),
            channel_accepted: add(&pilot.channel_accepted, &self.channel_accepted),
            min_channel_neval: pilot.min_channel_neval.min(self.min_channel_neval),
            min_wall_s_lower_bound: pilot.min_wall_s_lower_bound,
            projected_wall_s: pilot.projected_wall_s,
            projected_iterations: pilot.projected_iterations,
            projected_cap_hit: pilot.projected_cap_hit,
            first_iteration_below_target: pilot.first_iteration_below_target,
            per_iteration,
            pilot: Some(summary),
            ..self
        }
    }
}

/// One iteration of a multichannel run as it was drawn: its own total, and
/// where its points went.
#[derive(Debug, Clone, PartialEq)]
pub struct IterationRecord {
    /// Whether the iteration entered the reported estimate: it is past the
    /// warm-up, and of the reported stage of a two-stage run, not its pilot.
    pub kept: bool,
    /// The iteration's own total `Σⱼ Iⱼ` over the channels, in the integrand's
    /// units: one estimate from this iteration's points alone, not the running
    /// combination the `iteration N` log line reports.
    pub integral: f64,
    /// `(Σⱼ σ²ⱼ)^½`, the error of [`integral`](Self::integral) as the iteration
    /// quotes it.
    pub std_dev: f64,
    /// Points the iteration drew, over all channels.
    pub points: u64,
    /// Points of [`points`](Self::points) that passed the cuts.
    pub accepted: u64,
    /// Points each channel drew, in channel order.
    pub channel_points: Vec<usize>,
    /// Points each channel got through the cuts, in channel order.
    pub channel_accepted: Vec<usize>,
    /// Each channel's floor this iteration, in drawn points: the accepted-point
    /// floor its acceptance so far set ([`floor_for_acceptance`]). Empty for a
    /// single channel, which has no floor.
    pub channel_floors: Vec<usize>,
    /// Channels whose α share was at or under their floor.
    pub floor_bound_channels: usize,
    /// Channels whose floor was held at [`floor_for_acceptance`]'s cap.
    pub floor_capped_channels: usize,
    /// Wall time per drawn point, in nanoseconds.
    pub ns_per_eval: f64,
}

impl IterationRecord {
    fn of<A>(
        kept: bool,
        plans: &[BlockPlan],
        outcomes: &[BlockIteration<A>],
        floors: &[usize],
        floor_bound_channels: usize,
        floor_capped_channels: usize,
        ns_per_eval: f64,
    ) -> Self {
        let channel_points: Vec<usize> = plans.iter().map(|p| p.neval).collect();
        let channel_accepted: Vec<usize> = outcomes.iter().map(|o| o.accepted).collect();
        IterationRecord {
            kept,
            integral: outcomes.iter().map(|o| o.integral).sum(),
            std_dev: outcomes.iter().map(|o| o.variance).sum::<f64>().sqrt(),
            points: channel_points.iter().map(|&n| n as u64).sum(),
            accepted: channel_accepted.iter().map(|&n| n as u64).sum(),
            channel_points,
            channel_accepted,
            channel_floors: floors.to_vec(),
            floor_bound_channels,
            floor_capped_channels,
            ns_per_eval,
        }
    }
}

/// One α-survey iteration's estimate of the integral: the mean of the mixture
/// estimator `f/g` over its points and that mean's standard error.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurveyIteration {
    pub integral: f64,
    pub std_dev: f64,
    /// Points the iteration drew.
    pub points: usize,
}

/// A part's α-survey estimate of its integral, pooled over the survey's
/// iterations.
///
/// The selection weights change between survey iterations, so each iteration
/// samples a different mixture; each is unbiased under its own, and the pooled
/// value is their plain mean, `Σ Iᵢ / n ± (Σ σᵢ²)^½ / n`. The survey draws on
/// untrained grids, so its estimate is independent of what the grids later
/// learn: a trained σ that falls well below it is the signature of grids that
/// adapted away from a region the survey sampled. Its error is a sample spread
/// of a heavy-tailed estimator and is more often understated than not.
#[derive(Debug, Clone, PartialEq)]
pub struct SurveyEstimate {
    /// Every survey iteration, in order; the last is the one the budget split
    /// across parts reads.
    pub iterations: Vec<SurveyIteration>,
    pub integral: f64,
    pub std_dev: f64,
}

impl SurveyEstimate {
    /// The pooled estimate over `iterations`, or `None` for a survey that drew
    /// nothing.
    pub fn pooled(iterations: Vec<SurveyIteration>) -> Option<Self> {
        if iterations.is_empty() {
            return None;
        }
        let n = iterations.len() as f64;
        let integral = iterations.iter().map(|i| i.integral).sum::<f64>() / n;
        let variance: f64 = iterations.iter().map(|i| i.std_dev * i.std_dev).sum();
        Some(SurveyEstimate {
            iterations,
            integral,
            std_dev: variance.sqrt() / n,
        })
    }

    /// `(trained − survey) / (δ²_trained + δ²_survey)^½`: the trained estimate's
    /// distance from the survey's in their combined errors. `None` where the
    /// combined error is zero or not finite.
    pub fn pull(&self, trained: &VegasResult) -> Option<f64> {
        let combined = (trained.std_dev.powi(2) + self.std_dev.powi(2)).sqrt();
        (combined > 0.0 && combined.is_finite())
            .then(|| (trained.integral - self.integral) / combined)
    }

    /// Whether the trained estimate differs from the survey's by more than
    /// their combined errors.
    pub fn disagrees_with(&self, trained: &VegasResult) -> bool {
        self.pull(trained).is_some_and(|p| p.abs() > 1.0)
    }
}

/// The run's configuration shares, summed over every channel as each kept
/// block closes: per share of the integrand's split, `(Σ Iᵢ,c,b, Σ σ²ᵢ,c,b)`
/// over every kept iteration `i` and every channel `c` whose block `b` wrote
/// it. One pair per share, however many channels: a channel's window of a
/// wide split is most of its part's shares, so a pair per channel and share
/// grows with the channel count times the window.
///
/// Folding across channels is exact only because every channel weights its
/// kept iterations alike. Under [`IterationCombination::Unweighted`], the only
/// rule a run uses, a share's term is its sum over the kept iterations divided
/// by their number, the same for every channel, so the channels' terms add
/// before the division as well as after it. A `1/σ²` rule weights each
/// channel's iterations by its own variances and cannot be folded:
/// [`ShareFold::new`] refuses it.
struct ShareFold {
    sums: Vec<(f64, f64)>,
}

impl ShareFold {
    /// Room for `n_shares` shares, combined under `combination`.
    ///
    /// # Panics
    ///
    /// Where shares are summed under any rule but
    /// [`IterationCombination::Unweighted`].
    fn new(n_shares: usize, combination: IterationCombination) -> Self {
        assert!(
            n_shares == 0 || combination == IterationCombination::Unweighted,
            "configuration shares are folded across channels, which only equal \
             iteration weights allow: {combination:?} cannot sum them"
        );
        ShareFold {
            sums: vec![(0.0, 0.0); n_shares],
        }
    }

    /// Fold a kept block's shares, of the window starting at share `offset`,
    /// in, taking them out of `out`.
    fn add<A>(&mut self, out: &mut BlockIteration<A>, offset: usize) {
        let shares = std::mem::take(&mut out.shares);
        for (acc, &(i, v)) in self.sums[offset..].iter_mut().zip(&shares) {
            acc.0 += i;
            acc.1 += v;
        }
    }

    /// Each share's term over `kept` kept iterations: its sum over the
    /// iterations and channels divided by `kept`, and the root of its summed
    /// variance over `kept` (the `√(Σσᵢ²)/k` a channel quotes, over the channels
    /// in quadrature). Empty where no iteration was kept, as no share has a term.
    fn finish(self, kept: usize) -> Vec<ShareResult> {
        if kept == 0 {
            return Vec::new();
        }
        let k = kept as f64;
        self.sums
            .into_iter()
            .map(|(integral, variance)| ShareResult {
                integral: integral / k,
                std_dev: variance.sqrt() / k,
            })
            .collect()
    }
}

/// One channel's running record over the iterations of a block-split adaptation.
/// What a channel's iterations have measured for the allocation: its draws,
/// the points of them the cuts kept, and the per-point variances. A stage after
/// the first starts from what the earlier ones measured, so it allocates as
/// their next iteration would have, while its own estimate is formed from its
/// own draws alone.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Measured {
    drawn: u64,
    accepted: u64,
    point_var_sum: f64,
    point_var_n: usize,
}

struct ChannelHistory {
    alpha: f64,
    /// What earlier stages measured: folded into the acceptance and the
    /// Neyman input, and nowhere else.
    prior: Measured,
    /// Points drawn so far in this stage.
    drawn: u64,
    /// Points the channel's earlier stages drew from its substream: this stage
    /// draws from `point_base + drawn` on, so its points are fresh ones.
    point_base: u64,
    /// `(integral, variance)` of every iteration past the warm-up, the variance
    /// exactly as measured. Zero is a value it really takes — an iteration all of
    /// whose points came back equal, which on a wide split is routinely an
    /// allocation every point of which failed the cuts — and the stopping test
    /// needs to see that rather than a floored stand-in.
    ///
    /// An iteration's point count is not recorded here: it never enters the
    /// combination (see [`ChannelHistory::combine`]).
    kept: Vec<(f64, f64)>,
    /// The `∫|f|` estimate of every iteration in [`kept`](Self::kept), in the
    /// same order.
    kept_abs: Vec<f64>,
    /// Running sum of the per-point variances measured by *every* iteration, and
    /// the count behind it: the Neyman input. Warm-up iterations are included
    /// because before the warm-up is over they are the only measurement there is.
    point_var_sum: f64,
    point_var_n: usize,
    /// Points of `drawn` that the cuts kept — the numerator of this channel's
    /// acceptance. Pooled over every iteration, warm-up included: the channels
    /// the floor binds on draw few points an iteration, and an acceptance formed
    /// on one such allocation is noise.
    accepted: u64,
    /// What the kept iterations' points come to, pooled over them: the points,
    /// those of nonzero weight, `Σw`, `Σ|w|` and `Σw²`. The record the run's support is
    /// read from ([`ConvergenceReport::nonzero_points`]).
    kept_points: u64,
    kept_nonzero: u64,
    kept_sum: f64,
    kept_sum_abs: f64,
    kept_sum_sq: f64,
    /// The rule the kept iterations are combined by.
    combination: IterationCombination,
}

impl ChannelHistory {
    /// A channel of selection weight `alpha` that has drawn nothing yet, its
    /// shares to be combined under `combination`.
    fn new(alpha: f64, combination: IterationCombination) -> Self {
        ChannelHistory {
            alpha,
            prior: Measured::default(),
            drawn: 0,
            point_base: 0,
            kept: Vec::new(),
            kept_abs: Vec::new(),
            point_var_sum: 0.0,
            point_var_n: 0,
            accepted: 0,
            kept_points: 0,
            kept_nonzero: 0,
            kept_sum: 0.0,
            kept_sum_abs: 0.0,
            kept_sum_sq: 0.0,
            combination,
        }
    }

    /// Fold in one iteration of `neval` points: always into the generator
    /// position, the acceptance and the Neyman input, and into the combined term
    /// when `keep` (the iteration is past the warm-up). A kept iteration's
    /// shares go to the run's [`ShareFold`].
    fn record<A>(&mut self, out: &BlockIteration<A>, neval: usize, keep: bool) {
        self.drawn += neval as u64;
        self.accepted += out.accepted as u64;
        self.point_var_sum += out.point_variance(neval);
        self.point_var_n += 1;
        if keep {
            self.kept.push((out.integral, out.variance));
            self.kept_abs.push(out.integral_abs);
            self.kept_points += neval as u64;
            self.kept_nonzero += out.accepted as u64;
            self.kept_sum += out.integral * neval as f64;
            self.kept_sum_abs += out.integral_abs * neval as f64;
            self.kept_sum_sq += out.sum_sq;
        }
    }

    /// The allocation input pooled over this stage and the earlier ones.
    fn measured(&self) -> Measured {
        Measured {
            drawn: self.prior.drawn + self.drawn,
            accepted: self.prior.accepted + self.accepted,
            point_var_sum: self.prior.point_var_sum + self.point_var_sum,
            point_var_n: self.prior.point_var_n + self.point_var_n,
        }
    }

    /// The fraction of this channel's drawn points the cuts kept, over every
    /// iteration it and earlier stages have run, or `None` before any has drawn
    /// anything.
    fn acceptance(&self) -> Option<f64> {
        let m = self.measured();
        (m.drawn > 0).then(|| m.accepted as f64 / m.drawn as f64)
    }

    /// The per-point standard deviation this channel's iterations and earlier
    /// stages' have measured, or `None` before any iteration has run.
    fn point_sd(&self) -> Option<f64> {
        let m = self.measured();
        (m.point_var_n > 0).then(|| (m.point_var_sum / m.point_var_n as f64).sqrt())
    }

    /// This channel's term: its kept iterations combined under its rule by
    /// [`combine_iterations`], the arithmetic and the order [`VegasGrid::adapt`]
    /// combines its own iterations in, whatever number of points each drew.
    ///
    /// The point counts are not weights. Every count is fixed before its
    /// iteration's points exist, so each iteration's estimate is unbiased
    /// whatever count it got, and so is their plain mean. A mean weighted by the
    /// counts is not, because the counts after an iteration are set from what it
    /// measured: a Neyman split feeds a channel whose per-point spread a tail
    /// point has just inflated, and a floor re-read from the measured acceptance
    /// moves with the points an iteration kept. The iterations after a tail point
    /// then outweigh it, and the weighted mean, its quoted error and its seed
    /// spread all come out small. Measured on `b b~ > c c~ e+ e- mu+ mu-`, 615
    /// channels, 20 paired seeds at 600k and 1.2M points an iteration: under
    /// Neyman the count-weighted mean sat 0.10% and 0.14% of σ below the α split
    /// (paired t −2.4, −2.8); the plain mean of the same iterations sits 0.02%
    /// below it (t −0.3, −0.2).
    ///
    /// Weights fixed before the run draws anything would be as unbiased as equal
    /// ones, but an iteration's budget is the same `neval` every iteration, so
    /// any such weight a channel could be given (its α share, say) is one
    /// number for all of its iterations and the weighted mean is the plain one.
    ///
    /// The χ²/dof is the channel's own, [`pooled_chi2_per_dof`].
    fn combine(&self) -> VegasResult {
        let term = combine_iterations(&self.kept, self.combination);
        VegasResult {
            chi2_per_dof: pooled_chi2_per_dof(&self.kept, term.integral),
            ..term
        }
    }

    /// This channel's `∫|f|`: its kept iterations' `∫|f|` estimates combined
    /// under the rule and with the weights [`combine`](Self::combine) gives
    /// their `∫f`, each iteration weighted by its own quoted variance. Where no
    /// weight was negative it is [`combine`](Self::combine)'s integral to the
    /// bit.
    fn combine_abs(&self) -> f64 {
        let pairs: Vec<(f64, f64)> = self
            .kept_abs
            .iter()
            .zip(&self.kept)
            .map(|(&a, &(_, v))| (a, v))
            .collect();
        combine_iterations(&pairs, self.combination).integral
    }

    /// The iteration-consistency scale factor the stopping test widens this
    /// channel's quoted variance by: `max(1, emp/quoted)` over its kept
    /// iterations (see the module documentation for the two variances).
    fn stop_scale(&self) -> f64 {
        pooled_scale(&self.kept)
    }
}

/// `max(1, emp/quoted)` for the plain mean of `kept`'s `(integral, variance)`
/// iterations, the estimate [`ChannelHistory::combine`] reports.
///
/// `quoted = Σσᵢ²/k²` is the variance the mean claims, with every σᵢ² floored
/// at [`f64::MIN_POSITIVE`] as [`combine_iterations`] floors it, and
/// `emp = Σ(Iᵢ − Ī)²/k² · k/(k − 1)` the variance its `k` iterations scatter
/// with. At `k = 2` the factor is `(I₁ − I₂)²/(σ₁² + σ₂²)`, the
/// one-degree-of-freedom χ². Fewer than two iterations have no scatter to
/// measure and get no factor.
///
/// The factor multiplies the quoted variance, so the widened variance is
/// `max(quoted, emp)`: it measures the estimator the run reports, not each
/// iteration against its own error bar.
fn pooled_scale(kept: &[(f64, f64)]) -> f64 {
    let k = kept.len();
    if k < 2 {
        return 1.0;
    }
    let kf = k as f64;
    let mean: f64 = kept.iter().map(|&(i, _)| i).sum::<f64>() / kf;
    let quoted: f64 = kept
        .iter()
        .map(|&(_, v)| v.max(f64::MIN_POSITIVE))
        .sum::<f64>()
        / (kf * kf);
    let emp: f64 = kept.iter().map(|&(i, _)| (i - mean).powi(2)).sum::<f64>() / (kf * kf) * kf
        / (k - 1) as f64;
    (emp / quoted).max(1.0)
}

/// Points one rayon task evaluates before its results are reduced.
///
/// `CHUNKS_PER_THREAD` several rather than one so a straggler costs a fraction of
/// an iteration rather than all of it, and at least one [`SHARE_TILE`] so
/// per-chunk setup (a generator seek, a substream, a few small allocations)
/// stays far below the cost of the points in it.
///
/// The result is a scheduling knob only — [`adapt_blocks_iteration`] is
/// bit-identical at any chunk size, which a run at `CHUNKS_PER_THREAD` 2, 8 and
/// 32 confirms artifact-byte for artifact-byte — so it is chosen for balance
/// alone. Sizing from the channel's own budget rather than the iteration's is a
/// second knob of the same kind: on a 24-channel `p p > l+ l- j` iteration at 16
/// threads the two differ by more than a factor ten in chunk count and by
/// nothing that a contended host could resolve, so the simpler one stays.
///
/// A chunk is a whole number of tiles, the unit an integrand's shares are
/// summed in, so the shares are as independent of the chunking as the rest.
fn chunk_size(channel_neval: usize, threads: usize) -> usize {
    const CHUNKS_PER_THREAD: usize = 8;
    channel_neval
        .div_ceil(threads.max(1) * CHUNKS_PER_THREAD)
        .max(1)
        .next_multiple_of(SHARE_TILE)
}

/// Split `total` points across channels with per-point standard deviations
/// `sd`, `Nⱼ ∝ sdⱼ`, subject to `Nⱼ ≥ floorⱼ`.
///
/// Channels the proportional rule would put below their floor are pinned there
/// and the rest re-split over what remains, repeatedly — so the floors are exact
/// rather than a post-hoc clamp that would overspend the budget. When every
/// channel is pinned the total simply rises to `Σⱼ floorⱼ`: coverage wins over
/// the budget, which is the point of having a floor at all.
///
/// The floors are per channel because they are denominated in accepted points and
/// channels do not share an acceptance — see [`floor_for_acceptance`].
pub(crate) fn neyman_allocation(sd: &[f64], total: usize, floors: &[usize]) -> Vec<usize> {
    assert_eq!(
        sd.len(),
        floors.len(),
        "one floor per channel: {} sd(s), {} floor(s)",
        sd.len(),
        floors.len()
    );
    // Two points is the least an iteration's variance estimator can be formed
    // from, so a floor below that is not a floor on anything.
    let floors: Vec<usize> = floors.iter().map(|&f| f.max(2)).collect();
    let n = sd.len();
    let mut out = floors.clone();
    let mut pinned = vec![false; n];
    loop {
        let free: Vec<usize> = (0..n).filter(|&j| !pinned[j]).collect();
        if free.is_empty() {
            break;
        }
        let pinned_total: usize = (0..n).filter(|&j| pinned[j]).map(|j| floors[j]).sum();
        let remaining = total.saturating_sub(pinned_total);
        let sd_total: f64 = free.iter().map(|&j| sd[j].max(0.0)).sum();
        let mut newly_pinned = false;
        for &j in &free {
            let share = if sd_total > 0.0 {
                remaining as f64 * sd[j].max(0.0) / sd_total
            } else {
                remaining as f64 / free.len() as f64
            };
            let share = if share.is_finite() && share > 0.0 {
                share.round() as usize
            } else {
                0
            };
            if share <= floors[j] {
                out[j] = floors[j];
                pinned[j] = true;
                newly_pinned = true;
            } else {
                out[j] = share;
            }
        }
        if !newly_pinned {
            break;
        }
    }
    out
}

/// Run a multichannel integration under `budget`, one grid per channel.
///
/// Every iteration is a single rayon region scheduled by `(channel, chunk)`:
/// a narrow channel does not get a parallel region to itself, and a wide one does
/// not serialise the iteration behind it. The scheduling is inert — see
/// [`adapt_blocks_iteration`] — so which channels a region happens to interleave
/// cannot move a number.
///
/// `vegas` builds every channel's grid, over the coordinates the integrand's
/// [`ChannelIntegrand::coordinate_roles`] reports for the channel.
///
/// `stop` is read at each iteration boundary; [`StopSignal::default`] is the
/// signal nobody can raise, and a run under it is decided by `budget` alone.
///
/// A run stopped before its warm-up is over has kept no iteration, and the terms
/// it returns are combined over nothing: they are not numbers, and
/// [`ConvergenceReport::kept_iterations`] is `0`. A caller that can be stopped
/// has to read that field before presenting a result — there is no cross section
/// to present, and the grids, while sampled, were never trained past the
/// iterations that were meant to be thrown away.
#[allow(clippy::too_many_arguments)]
pub(crate) fn integrate_channels<I>(
    integrand: &I,
    alphas: &[f64],
    vegas: &VegasConfig,
    combination: IterationCombination,
    budget: Budget,
    allocation: BlockAllocation,
    seed: u64,
    stop: &StopSignal,
) -> (Vec<ChannelIntegration>, VegasResult, ConvergenceReport)
where
    I: ChannelIntegrand + Sync,
{
    integrate_channels_guarded(
        integrand,
        alphas,
        vegas_grids(integrand, alphas.len(), vegas),
        combination,
        budget,
        allocation,
        seed,
        stop,
        integrand.min_refine_accepted(),
    )
}

/// A fresh VEGAS grid per channel of `integrand`, each over its channel's
/// coordinate roles.
pub(crate) fn vegas_grids<I: ChannelIntegrand>(
    integrand: &I,
    channels: usize,
    vegas: &VegasConfig,
) -> Vec<VegasGrid> {
    (0..channels)
        .map(|j| vegas.grid(&integrand.coordinate_roles(j)))
        .collect()
}

/// The fewest points a channel must accept in an iteration for its grid to be
/// refined on them: [`VEGAS_NBINS`], about one accepted point per bin of each
/// coordinate. A channel below it keeps the grid it sampled with.
///
/// Refining on a handful of points reshapes a grid around wherever they
/// happened to land, and the regions they missed are then sampled less and
/// less. On card 252 (γ + 0–3 jets, HT 40–70, 1068 channels) the first
/// refinement of every γ+4j grid rested on a median of 2 accepted points, and
/// over 5 seeds at `--fixed-budget --neval 120000 --niter 3` the run read
/// 0.905 of MadGraph (γ+4j 0.301). Over 20 seeds with the guard it reads 0.964
/// (γ+4j median 0.62); with `--map-tau log` as well, 1.006 ± 0.016 (γ+4j
/// 0.997 ± 0.055, with honest quoted errors). The guard is necessary there (log
/// τ alone read γ+4j at 0.21) and not sufficient alone. A threshold of 32 read
/// the same γ+4j on every seed compared. Grids refine once their own evidence
/// exists, the conservative-sampling principle of the multichannel estimator.
pub const MIN_REFINE_ACCEPTED: usize = VEGAS_NBINS;

/// [`integrate_channels`] with its refinement guard given: after each
/// iteration a channel whose draws were accepted fewer than `min_refine`
/// times keeps the grid it sampled with, so a grid is reshaped only on
/// evidence of that size (the integrand's
/// [`ChannelIntegrand::min_refine_accepted`], [`MIN_REFINE_ACCEPTED`] unless
/// set). `0` refines every channel every iteration.
///
/// A convergence target ([`Budget::Target`]) runs in two stages. The first, the
/// pilot, iterates under the target's stop rule. The second draws fresh
/// iterations from the pilot's grids, as many as the pilot's last iterations
/// say the target needs ([`reported_iterations`]), and only those are
/// reported.
///
/// The stop rule reads the iterations it stops on, and on a heavy-tailed
/// channel an iteration that misses the tail also quotes a small error, so the
/// rule stops early on low iterations and their mean is biased low. The second
/// stage's iteration count, grids and first allocation are all fixed before it
/// draws, so its plain mean is unbiased whatever the pilot saw. The second stage
/// carries each channel's acceptance and Neyman input from the pilot, so it
/// allocates as the pilot's next iteration would have and keeps adapting on the
/// pooled measurements: the pilot's last iterations, which size it, ran under
/// that allocation, and an α split would draw with a larger variance than they
/// measured. Only its estimate is formed from its own draws alone. It costs
/// about the pilot's kept iterations again. `max_iters` bounds each stage's
/// iterations; `max_points` bounds the two together, the pilot taking half.
///
/// A pilot stopped by the [`StopSignal`] or by a constant integrand is the
/// result: neither stop read the iterations' values. So is a pilot none of whose
/// points had weight, which holds no estimate to report. A second stage stopped by
/// the signal reports the iterations it completed, which the signal, not their
/// values, cut short.
#[allow(clippy::too_many_arguments)]
fn integrate_channels_guarded<I, G>(
    integrand: &I,
    alphas: &[f64],
    samplers: Vec<G>,
    combination: IterationCombination,
    budget: Budget,
    allocation: BlockAllocation,
    seed: u64,
    stop: &StopSignal,
    min_refine: usize,
) -> (Vec<ChannelIntegration<G>>, VegasResult, ConvergenceReport)
where
    I: ChannelIntegrand + Sync,
    G: AdaptiveSampler<f64>,
{
    let fresh = StageStart {
        warmup: None,
        point_base: vec![0; alphas.len()],
        iteration_offset: 0,
        point_cap: None,
        measured: Vec::new(),
    };
    // `max_points` bounds the run, so the pilot is given half of it: the
    // reported stage spends about what the pilot kept.
    let pilot_budget = match budget {
        Budget::Target {
            target_rel,
            neval,
            min_iters,
            max_iters,
            max_points,
        } => Budget::Target {
            target_rel,
            neval,
            min_iters,
            max_iters,
            max_points: max_points / 2,
        },
        fixed => fixed,
    };
    let (pilot, pilot_total, pilot_report, pilot_measured) = run_stage(
        integrand,
        alphas,
        samplers,
        combination,
        pilot_budget,
        allocation,
        seed,
        stop,
        min_refine,
        fresh,
    );
    let Budget::Target {
        target_rel,
        neval,
        max_iters,
        max_points,
        ..
    } = budget
    else {
        return (pilot, pilot_total, pilot_report);
    };
    let k = pilot_report.kept_iterations;
    // A pilot no point of which has weight leaves nothing to size a reported
    // stage from, and drew what the budget needs to say so.
    let no_support = pilot_report.channel_accepted.iter().all(|&n| n == 0);
    if k == 0
        || no_support
        || matches!(
            pilot_report.stop,
            StopReason::Aborted | StopReason::Constant
        )
    {
        return (pilot, pilot_total, pilot_report);
    }
    let kept: Vec<&[(f64, f64)]> = pilot.iter().map(|c| c.kept.as_slice()).collect();
    let k_reported = reported_iterations(&kept, target_rel, pilot_report.sigma_abs)
        .map_or(k, |n| n.min(max_iters));
    info!(
        "pilot: {:.6e} ± {:.6e} over {k} kept iterations ({}); drawing {k_reported} fresh \
         iterations from its grids for the reported estimate, the count its last iterations' \
         spread needs to reach the target",
        pilot_total.integral,
        pilot_total.std_dev,
        pilot_report.stop.describe(),
    );
    let start = StageStart {
        warmup: Some(0),
        point_base: pilot_report.channel_points.clone(),
        iteration_offset: pilot_report.iterations,
        point_cap: Some(max_points.saturating_sub(pilot_report.points)),
        measured: pilot_measured,
    };
    let grids: Vec<G> = pilot.into_iter().map(|c| c.grid).collect();
    let (per_channel, total, report, _) = run_stage(
        integrand,
        alphas,
        grids,
        combination,
        Budget::Fixed {
            neval,
            niter: k_reported,
        },
        allocation,
        seed,
        stop,
        min_refine,
        start,
    );
    let pilot_summary = PilotSummary {
        stop: pilot_report.stop,
        iterations: pilot_report.iterations,
        kept_iterations: k,
        points: pilot_report.points,
        integral: pilot_total.integral,
        std_dev: pilot_total.std_dev,
        scaled_rel: pilot_report.scaled_rel,
    };
    let pull = (pilot_total.integral - total.integral)
        / (pilot_total.std_dev.powi(2) + total.std_dev.powi(2)).sqrt();
    info!(
        "reported: {:.6e} ± {:.6e} over {} fresh iterations; the pilot sits {pull:+.2}σ from it",
        total.integral, total.std_dev, report.kept_iterations
    );
    let report = report.after_pilot(pilot_report, pilot_summary);
    if report.stop == StopReason::TargetForecast {
        warn!(
            "the reported error, {:.3}%, is above the {:.3}% target: the pilot met the target and \
             sized the reported stage to meet it in expectation, and that stage's count is not \
             raised after its draws, which would bias the estimate",
            100.0 * report.scaled_rel,
            100.0 * target_rel,
        );
    }
    (per_channel, total, report)
}

/// The pilot's last kept iterations a two-stage run sizes its reported stage
/// from: the ones drawn with grids closest to the reported stage's own.
const LATE_ITERATIONS: usize = 5;

/// The iterations the reported stage of a two-stage run draws:
/// `⌈v / (target · Σ|w|)²⌉`, `v` the per-iteration variance of the pilot's last
/// [`LATE_ITERATIONS`] kept iterations, widened channel by channel to
/// `max(quoted, scatter)` and summed over the channels.
///
/// The reported stage draws with the pilot's final grids, whose iterations need
/// not spread as the pilot's earlier ones did: on `e+ e- > ta+ ta- H` the
/// per-iteration error grows from 1.6e-15 to 2.9e-15 over 18 refinements, and
/// the pilot's own iteration count, met partly on the early ones, leaves the
/// reported stage's error at 1.3–1.4× the target. The count is set from the
/// pilot alone, before the reported stage draws anything, so the reported
/// estimate stays a fixed-count mean. It is never fewer than
/// [`MIN_REPORTED_ITERATIONS`]. `None` where there is nothing to size from (no
/// kept iteration, or a `Σ|w|` of zero).
fn reported_iterations(kept: &[&[(f64, f64)]], target_rel: f64, sigma_abs: f64) -> Option<usize> {
    let scale = target_rel * sigma_abs;
    if scale <= 0.0 || !scale.is_finite() {
        return None;
    }
    let mut variance = 0.0;
    for iterations in kept {
        let late = &iterations[iterations.len().saturating_sub(LATE_ITERATIONS)..];
        if late.is_empty() {
            return None;
        }
        let m = late.len() as f64;
        let quoted = late.iter().map(|&(_, v)| v).sum::<f64>() / m;
        let scatter = if late.len() > 1 {
            let mean = late.iter().map(|&(i, _)| i).sum::<f64>() / m;
            late.iter().map(|&(i, _)| (i - mean).powi(2)).sum::<f64>() / (m - 1.0)
        } else {
            0.0
        };
        variance += quoted.max(scatter);
    }
    let n = (variance / (scale * scale)).ceil();
    n.is_finite()
        .then(|| (n as usize).max(MIN_REPORTED_ITERATIONS))
}

/// The fewest iterations a reported stage draws: two, so its iterations have a
/// scatter to check their quoted errors against (its χ²/dof, and the widened
/// error) however few the target needs.
const MIN_REPORTED_ITERATIONS: usize = 2;

/// Where a stage of an integration starts: how many warm-up iterations it
/// discards (`None` for the default) and, per channel, how many points earlier
/// stages drew from its substream.
struct StageStart {
    warmup: Option<usize>,
    point_base: Vec<u64>,
    /// Iterations earlier stages ran: the stage numbers its iterations, in its
    /// log lines and progress, after them.
    iteration_offset: usize,
    /// Points the stage may spend whatever its budget says, as a bound: it does
    /// not draw an iteration that would breach it, priced as the last one.
    point_cap: Option<u64>,
    /// Per channel, what earlier stages measured for the allocation; empty for
    /// the first stage.
    measured: Vec<Measured>,
}

/// One stage of [`integrate_channels_guarded`]: the iteration loop under
/// `budget`, from `samplers` and `start`.
#[allow(clippy::too_many_arguments)]
fn run_stage<I, G>(
    integrand: &I,
    alphas: &[f64],
    samplers: Vec<G>,
    combination: IterationCombination,
    budget: Budget,
    allocation: BlockAllocation,
    seed: u64,
    stop: &StopSignal,
    min_refine: usize,
    start: StageStart,
) -> (
    Vec<ChannelIntegration<G>>,
    VegasResult,
    ConvergenceReport,
    Vec<Measured>,
)
where
    I: ChannelIntegrand + Sync,
    G: AdaptiveSampler<f64>,
{
    let _span = info_span!("vegas").entered();
    let ndims: Vec<usize> = (0..alphas.len())
        .map(|j| integrand.channel_grid_ndim(j))
        .collect();
    let scale_ndim = integrand.scale_draw_ndim();
    let neval = budget.neval();
    let single = alphas.len() == 1;
    info!(
        "vegas: points evaluated {} at a time",
        integrand.lane_width().lanes()
    );

    let mut grids = samplers;
    assert_eq!(grids.len(), alphas.len(), "one sampler per channel");
    for (j, (g, &ndim)) in grids.iter().zip(&ndims).enumerate() {
        assert_eq!(
            g.ndim(),
            ndim,
            "channel {j}'s sampler is over {} coordinates, its grid over {ndim}",
            g.ndim()
        );
    }
    assert_eq!(
        start.point_base.len(),
        alphas.len(),
        "one point base per channel"
    );
    let mut channels: Vec<ChannelHistory> = alphas
        .iter()
        .zip(&start.point_base)
        .enumerate()
        .map(|(j, (&alpha, &base))| ChannelHistory {
            point_base: base,
            prior: start.measured.get(j).copied().unwrap_or_default(),
            ..ChannelHistory::new(alpha, combination)
        })
        .collect();
    // Each channel's window of the integrand's shares: the parts its points can
    // write, and so the only ones its iterations carry.
    let share_windows: Vec<std::ops::Range<usize>> = if integrand.share_count() > 0 {
        (0..channels.len())
            .map(|j| integrand.share_window(j))
            .collect()
    } else {
        Vec::new()
    };
    let mut share_fold = ShareFold::new(integrand.share_count(), combination);
    if integrand.share_count() > 0 {
        info!(
            "share sums: {} entries ({} MB) over the integrand's shares, held to the end of \
             the run",
            integrand.share_count(),
            integrand.share_count() * size_of::<(f64, f64)>() / 1_000_000
        );
    }

    if let Budget::Target { .. } = budget {
        assert_eq!(
            combination,
            IterationCombination::Unweighted,
            "a convergence target reads the combined error bar, and the inverse-variance \
             combination's is biased small by its own weights"
        );
    }

    // What the budget asks each channel to spend, before any floor: the quantity
    // the floor is a floor *on*, and the split a fixed budget spends every
    // iteration and a Neyman run spends before any variance has been measured
    // to reallocate on.
    let shares: Vec<usize> = alphas
        .iter()
        .map(|&a| {
            if single {
                neval
            } else {
                crate::hadronic::channel_share(a, neval)
            }
        })
        .collect();
    // The uncorrected split: the floor as it stands before any acceptance has
    // been measured, which is what the first iteration spends.
    let by_alpha: Vec<usize> = if single {
        shares.clone()
    } else {
        shares.iter().map(|&s| s.max(MIN_CHANNEL_NEVAL)).collect()
    };
    let alpha_total: usize = by_alpha.iter().sum();

    // A later stage continues the earlier ones' split, which the α split
    // reported here is not.
    if start.measured.is_empty() {
        report_split(&ndims, &by_alpha, neval, allocation);
    }

    // An integrand declared constant needs no warm-up: nothing is refined, so
    // there is no grid for a discarded iteration to have trained, and its one
    // iteration is the estimate. If the iteration contradicts the declaration the
    // run carries on as an unwarmed one.
    let mut constant = integrand.is_constant();
    let warmup = if constant {
        0
    } else {
        start
            .warmup
            .unwrap_or(DEFAULT_WARMUP_ITERS)
            .min(budget.max_iters().saturating_sub(1))
    };

    let threads = rayon::current_num_threads();
    let mut current = by_alpha.clone();
    let mut points = 0_u64;
    let mut iteration_points: usize;
    let mut min_channel_neval = usize::MAX;
    let mut min_channel_accepted = usize::MAX;
    let mut first_min_accepted = 0_usize;
    let mut floor_capped_channels = 0_usize;
    let mut floor_bound_channels = 0_usize;
    let mut capped_reported = false;
    let mut raised_reported = false;
    let mut iteration = 0_usize;
    let mut floors: Vec<usize> = Vec::new();
    let mut records: Vec<IterationRecord> = Vec::new();
    let mut min_wall_s_lower_bound: Option<f64> = None;
    let mut first_iteration_below_target: Option<usize> = None;
    let mut projected_wall_s: Option<f64> = None;
    let mut projected_iterations: Option<usize> = None;
    let mut projected_cap_hit: Option<bool> = None;

    let reason = loop {
        // The floors are denominated in accepted points, so each channel's own
        // acceptance sets its own floor and they are re-read every iteration.
        // Before the first iteration none has been measured and every floor is
        // the uncorrected one, so a run's first iteration is the split it always
        // was; a floor thereafter is decided by iterations already complete, and
        // never by the draws it is about to size.
        if !single {
            let split = allocate_iteration(&channels, &shares, allocation);
            floor_capped_channels = split.capped;
            floor_bound_channels = split.floor_bound;
            report_reallocation(&current, &split.points);
            current = split.points;
            floors = split.floors;
            report_floor_correction(
                iteration + 1,
                alphas.len(),
                alpha_total,
                current.iter().sum(),
                floor_capped_channels,
                &mut raised_reported,
                &mut capped_reported,
            );
        }

        let plans: Vec<BlockPlan> = channels
            .iter()
            .zip(&current)
            .enumerate()
            .map(|(j, (c, &n_j))| BlockPlan {
                neval: n_j,
                first_point: c.point_base + c.drawn,
                stream: crate::hadronic::CHANNEL_STREAM_BASE + j as u64,
                chunk_size: chunk_size(n_j, threads),
            })
            .collect();

        min_channel_neval = min_channel_neval.min(plans.iter().map(|p| p.neval).min().unwrap_or(0));
        iteration_points = plans.iter().map(|p| p.neval).sum();

        let iteration_bound = budget.iteration_bound(iteration_points);
        let started = Instant::now();

        // A warm-up iteration's shares are not accumulated. A kept one's are
        // folded into the run's share sums as each block finishes.
        let keep = iteration >= warmup;
        let share_split = if keep {
            ShareWindows {
                parts: integrand.share_count(),
                windows: &share_windows,
            }
        } else {
            ShareWindows::NONE
        };
        let outcomes = draw_iteration(
            integrand,
            &grids,
            &plans,
            seed,
            &ndims,
            scale_ndim,
            share_split,
            |j, out| {
                if keep {
                    share_fold.add(out, share_windows.get(j).map_or(0, |w| w.start));
                }
            },
        );

        // The coverage the iteration realised, which is what the floor is
        // denominated in. The first iteration is allocated before any acceptance
        // has been measured, so it is recorded apart from the rest.
        let iteration_min_accepted = outcomes.iter().map(|o| o.accepted).min().unwrap_or(0);
        if iteration == 0 {
            first_min_accepted = iteration_min_accepted;
        } else {
            min_channel_accepted = min_channel_accepted.min(iteration_min_accepted);
        }

        for ((c, out), plan) in channels.iter_mut().zip(&outcomes).zip(&plans) {
            points += plan.neval as u64;
            c.record(out, plan.neval, keep);
        }

        let ns_per_eval = started.elapsed().as_nanos() as f64 / iteration_points.max(1) as f64;
        iteration += 1;
        // The iteration's number in the run as a whole, which a later stage
        // continues.
        let shown = start.iteration_offset + iteration;
        let record = IterationRecord::of(
            keep,
            &plans,
            &outcomes,
            &floors,
            floor_bound_channels,
            floor_capped_channels,
            ns_per_eval,
        );
        report_iteration_total(shown, &record);
        records.push(record);

        // Before the warm-up is over no iteration has been kept, and a combined
        // estimate over nothing is not a number.
        let estimate = (iteration > warmup).then(|| running_estimate(&channels));
        // The number the stopping test reads, computed once per iteration and
        // shared with the progress projection so both see the same δ.
        let scaled = estimate.as_ref().map(|_| scaled_rel(&channels));
        match &estimate {
            Some(total) => info!(
                "iteration {shown}: {:.6e} ± {:.6e} (χ²/dof {:.3}), {iteration_points} points \
                 at {ns_per_eval:.0} ns/eval",
                total.integral,
                total.std_dev,
                Chi2PerDof(total.chi2_per_dof)
            ),
            None => info!(
                "iteration {shown} (warm-up): {iteration_points} points at \
                 {ns_per_eval:.0} ns/eval"
            ),
        }
        let total = estimate.unwrap_or(VegasResult {
            integral: 0.0,
            std_dev: 0.0,
            chi2_per_dof: None,
        });
        let progress_total = budget
            .progress_total(iteration, warmup, scaled, iteration_bound)
            .map(|t| t + start.iteration_offset as u64);
        progress::vegas_iteration(
            shown as u64,
            progress_total,
            total.integral,
            total.std_dev,
            total.chi2_per_dof,
        );
        progress::eval_rate(
            progress::stage::VEGAS,
            shown as u64,
            progress_total,
            ns_per_eval,
        );
        report_channels(&plans, &outcomes);

        // The declaration is checked against the one iteration it licenses
        // skipping the rest for: a constant integrand's error bar is its own
        // rounding, and a wider one means the structural claim was wrong.
        if constant {
            let rel_error = worst_relative_error(&outcomes);
            if rel_error <= CONSTANT_REL_ERROR {
                info!(
                    "constant integrand: one iteration, no grid refinement (relative error \
                     {rel_error:.1e}, the rounding of its own variance)"
                );
                break StopReason::Constant;
            }
            warn!(
                "integrand declared constant but one iteration leaves a relative error of \
                 {rel_error:.1e}; integrating as an ordinary run"
            );
            constant = false;
        }

        if first_iteration_below_target.is_none()
            && scaled
                .zip(budget.target_rel())
                .is_some_and(|(rel, target)| rel <= target)
        {
            first_iteration_below_target = Some(iteration);
        }
        // After the first iteration a convergence run knows what its next
        // iteration costs and how fast a point is evaluated: the least wall time
        // its stop rule can let it finish in.
        if iteration == 1 {
            if let Some(earliest) = budget.earliest_stop(warmup).filter(|&e| e > 1) {
                let next: usize = if single {
                    current.iter().sum()
                } else {
                    allocate_iteration(&channels, &shares, allocation)
                        .points
                        .iter()
                        .sum()
                };
                let remaining = earliest - 1;
                let seconds = next as f64 * remaining as f64 * ns_per_eval * 1e-9;
                report_minimum_wall(MinimumWall {
                    channels: alphas.len(),
                    neval,
                    next_points: next,
                    remaining,
                    earliest,
                    ns_per_eval,
                    seconds,
                });
                min_wall_s_lower_bound = Some(seconds);
            }
        }

        if let Some(p) = scaled.and_then(|rel| {
            budget.projection(
                iteration,
                warmup,
                rel,
                points,
                iteration_points,
                ns_per_eval,
            )
        }) {
            report_projection(&p, iteration, projected_cap_hit == Some(true));
            projected_wall_s.get_or_insert(p.seconds);
            projected_iterations.get_or_insert(p.remaining);
            projected_cap_hit = Some(projected_cap_hit == Some(true) || p.cap_hit);
        }

        // A budget that has run out on this very iteration keeps its own reason:
        // the run reached the end it was given, and was not cut short of it.
        if let Some(end) = budget.stop(iteration, warmup, scaled, points, iteration_points) {
            if let (StopReason::TargetMet, Some(first)) = (end, first_iteration_below_target) {
                if first < iteration {
                    info!(
                        "the run met its target at iteration {first} and ran to iteration \
                         {iteration}, the first the stop rule allows (--min-iters, and two \
                         iterations past the warm-up)"
                    );
                }
            }
            break end;
        }
        if start
            .point_cap
            .is_some_and(|cap| points + iteration_points as u64 > cap)
        {
            info!("the stage stops before an iteration that would breach --max-points");
            break StopReason::MaxPoints;
        }
        if keep
            && channels.iter().all(|c| c.measured().accepted == 0)
            && points >= budget.no_support_points(warmup, iteration_points)
        {
            warn!(
                "giving up after iteration {shown}: none of the {points} points drawn has \
                 weight, so the rest of the budget is not drawn"
            );
            break budget.spent_reason(iteration_points);
        }
        if stop.requested() {
            report_abort(shown, warmup, points);
            break StopReason::Aborted;
        }
        // Only a run that will draw again refines: the banked grid is the one the
        // last iteration sampled against.
        let mut kept_grids = 0_usize;
        for ((g, out), plan) in grids.iter_mut().zip(&outcomes).zip(&plans) {
            if out.accepted < min_refine {
                kept_grids += 1;
                continue;
            }
            g.refine(&out.acc, plan.neval);
        }
        if kept_grids > 0 {
            info!(
                "iteration {shown}: {kept_grids} of {} channels keep their grid, having \
                 accepted fewer than {min_refine} points",
                grids.len()
            );
        }
    };

    let per_channel: Vec<ChannelIntegration<G>> = channels
        .iter_mut()
        .zip(grids)
        .zip(&current)
        .map(|((c, grid), &n_j)| ChannelIntegration {
            alpha: c.alpha,
            neval: n_j,
            grid,
            result: c.combine(),
            kept: c.kept.clone(),
        })
        .collect();
    let total = combine_channels(&per_channel);
    if floor_capped_channels > 0 {
        info!(
            "{floor_capped_channels} of {} channels were held at the {}-point floor cap in the \
             last iteration",
            alphas.len(),
            MIN_CHANNEL_NEVAL * MAX_FLOOR_ACCEPTANCE_SCALE,
        );
    }
    let achieved_rel = rel_of(&total);
    let kept_iterations = channels.first().map(|c| c.kept.len()).unwrap_or(0);
    let report = ConvergenceReport {
        stop: reason,
        iterations: iteration,
        kept_iterations,
        shares: share_fold.finish(kept_iterations),
        points,
        points_per_iteration: iteration_points,
        target_rel: match budget {
            Budget::Target { target_rel, .. } => Some(target_rel),
            Budget::Fixed { .. } => None,
        },
        achieved_rel,
        scaled_rel: scaled_rel(&channels),
        sigma_abs: channels.iter().map(ChannelHistory::combine_abs).sum(),
        channel_points: channels.iter().map(|c| c.drawn).collect(),
        channel_accepted: channels.iter().map(|c| c.accepted).collect(),
        min_channel_neval,
        min_channel_accepted: if min_channel_accepted == usize::MAX {
            first_min_accepted
        } else {
            min_channel_accepted
        },
        floor_bound_channels,
        floor_capped_channels,
        zero_variance_iterations: channels
            .iter()
            .map(|c| c.kept.iter().filter(|&&(_, v)| v == 0.0).count())
            .sum(),
        kept_points: channels.iter().map(|c| c.kept_points).sum(),
        nonzero_points: channels.iter().map(|c| c.kept_nonzero).sum(),
        effective_points: effective_points(&channels, |c| c.kept_sum),
        support_points: effective_points(&channels, |c| c.kept_sum_abs),
        integral: total.integral,
        std_dev: total.std_dev,
        per_iteration: records,
        min_wall_s_lower_bound,
        first_iteration_below_target,
        projected_wall_s,
        projected_iterations,
        projected_cap_hit,
        pilot: None,
    };
    let measured = channels.iter().map(ChannelHistory::measured).collect();
    (per_channel, total, report, measured)
}

/// The effective sample size `sum²/Σw²` over the channels' kept points, each
/// channel's sums scaled to its part of the total:
/// [`ConvergenceReport::effective_points`] for the channels' `Σw` and
/// [`ConvergenceReport::support_points`] for their `Σ|w|`.
fn effective_points(channels: &[ChannelHistory], sum_of: fn(&ChannelHistory) -> f64) -> f64 {
    let (sum, sum_sq) =
        channels
            .iter()
            .filter(|c| c.kept_points > 0)
            .fold((0.0_f64, 0.0_f64), |(s, s2), c| {
                let n = c.kept_points as f64;
                (s + sum_of(c) / n, s2 + c.kept_sum_sq / (n * n))
            });
    if sum_sq > 0.0 {
        sum * sum / sum_sq
    } else {
        0.0
    }
}

/// The split a run starts from, said once: the channel count, their coordinate
/// range, the points an iteration spends before any acceptance is measured, and
/// how they are allocated — with a warning when the floor alone outspends the
/// request.
fn report_split(ndims: &[usize], by_alpha: &[usize], neval: usize, allocation: BlockAllocation) {
    let alpha_total: usize = by_alpha.iter().sum();
    let lowest = ndims.iter().copied().min().unwrap_or(0);
    let widest = ndims.iter().copied().max().unwrap_or(0);
    let coordinates = if lowest == widest {
        format!("{widest}")
    } else {
        format!("{lowest} to {widest}")
    };
    info!(
        "{} channels over {coordinates} coordinates, {alpha_total} points per iteration, \
         allocated {}",
        ndims.len(),
        match allocation {
            BlockAllocation::ByAlpha => "by α",
            BlockAllocation::Neyman => "by αⱼsⱼ (Neyman)",
        }
    );
    // Coverage outranks the budget, so a request under the floor is raised, not
    // honoured. Say so: the spend is then set by the channel count and is not a
    // knob `neval` can turn until it clears the floor. The acceptance correction
    // raises it further once the first iteration has measured one, and warns
    // again there with the number it reaches.
    if alpha_total > neval {
        let floored = by_alpha.iter().filter(|&&n| n == MIN_CHANNEL_NEVAL).count();
        warn!(
            "neval {neval} is below what {} channels can cover: {floored} of them sit at the \
             {MIN_CHANNEL_NEVAL}-point floor, so an iteration spends {alpha_total} before the \
             acceptance correction, and at most {} after it",
            ndims.len(),
            alpha_total.saturating_mul(MAX_FLOOR_ACCEPTANCE_SCALE),
        );
    }
}

/// One iteration's per-channel allocation, with the floor counts the report
/// carries.
struct IterationSplit {
    /// Points each channel draws this iteration.
    points: Vec<usize>,
    /// Each channel's accepted-point floor this iteration, in drawn points.
    floors: Vec<usize>,
    /// Channels whose floor is held at [`floor_for_acceptance`]'s cap.
    capped: usize,
    /// Channels whose α share is at or under their floor.
    floor_bound: usize,
}

/// Allocate one iteration of a multichannel run: every channel's α share,
/// floored at the accepted-point floor its own measured acceptance sets, and
/// under [`BlockAllocation::Neyman`], once every channel has been measured,
/// re-split by the channels' measured per-point standard deviations.
///
/// The floors and the re-split are re-read every iteration from iterations
/// already complete, this stage's and earlier stages', never from the draws
/// they are about to size. Before a run's first iteration none has been
/// measured: every floor is the uncorrected one and the split is by α.
fn allocate_iteration(
    channels: &[ChannelHistory],
    shares: &[usize],
    allocation: BlockAllocation,
) -> IterationSplit {
    let floors: Vec<usize> = channels
        .iter()
        .map(|c| floor_for_acceptance(c.acceptance()))
        .collect();
    let capped = channels
        .iter()
        .filter(|c| floor_is_capped(c.acceptance()))
        .count();
    let floor_bound = shares.iter().zip(&floors).filter(|(&s, &f)| s <= f).count();
    let floored: Vec<usize> = shares
        .iter()
        .zip(&floors)
        .map(|(&s, &f)| s.max(f))
        .collect();
    // The acceptance correction is a coverage cost both rules pay alike: a
    // Neyman re-split is handed what the α split spends this iteration, floors
    // included, and moves only the points above the floors. Handed the
    // uncorrected total instead, the raised floors of a wide, low-acceptance
    // channel set would absorb the budget and leave every other channel at its
    // own floor.
    let measured = channels.iter().all(|c| c.point_sd().is_some());
    let points = if allocation == BlockAllocation::Neyman && measured {
        let sd: Vec<f64> = channels
            .iter()
            .map(|c| c.point_sd().unwrap_or(0.0))
            .collect();
        neyman_allocation(&sd, floored.iter().sum(), &floors)
    } else {
        floored
    };
    IterationSplit {
        points,
        floors,
        capped,
        floor_bound,
    }
}

impl Budget {
    /// The most iterations a run can be, in points it will really spend.
    ///
    /// What an iteration costs is set by the channel count and the
    /// accepted-point floor as much as by `neval`, so the point cap buys fewer
    /// iterations than dividing by the requested budget would suggest, and it is
    /// priced against `iteration_points`, the iteration about to be drawn,
    /// rather than against the request. For a fixed budget this is the plan
    /// itself; for a convergence target it is where the run gives up, and only
    /// caps the projected total a display divides by. One iteration is the
    /// floor, since a bound of zero describes no run.
    fn iteration_bound(&self, iteration_points: usize) -> u64 {
        match *self {
            Budget::Fixed { niter, .. } => niter as u64,
            Budget::Target {
                max_iters,
                max_points,
                ..
            } => (max_iters as u64)
                .min(max_points / iteration_points.max(1) as u64)
                .max(1),
        }
    }

    /// The iteration count a display divides by after `iteration` iterations:
    /// the run's *destination*, not where it gives up.
    ///
    /// A fixed budget's destination is its plan. A convergence run is chasing
    /// `δ ≤ target`, and the error of a fixed-size iteration contracts as `1/√n`,
    /// so `iteration × (δ/target)²` is where the stop fires if the estimate keeps
    /// behaving — re-projected each iteration as `δ` (`scaled`) moves. It is
    /// floored at the earliest iteration the stopping test may fire at, so a bar
    /// cannot read full while the run is still obliged to continue, and capped at
    /// `iteration_bound`; at the stop itself `δ ≤ target` puts the projection at
    /// `iteration` exactly, so a converged run ends on a full bar. Until the
    /// warm-up ends there is no `δ` and the extent is honestly unknown.
    fn progress_total(
        &self,
        iteration: usize,
        warmup: usize,
        scaled: Option<f64>,
        iteration_bound: u64,
    ) -> Option<u64> {
        match *self {
            Budget::Fixed { .. } => Some(iteration_bound),
            Budget::Target {
                target_rel,
                min_iters,
                ..
            } => scaled.map(|rel| {
                let projected = (iteration as f64 * (rel / target_rel).powi(2)).ceil() as u64;
                projected
                    .max(min_iters.max(warmup + 2) as u64)
                    .clamp(iteration as u64, iteration_bound.max(iteration as u64))
            }),
        }
    }

    /// The first iteration a convergence target may stop a run at: `--min-iters`,
    /// and never before two iterations past the warm-up, so the consistency
    /// factor has a scatter to measure. `None` for a fixed budget.
    fn earliest_stop(&self, warmup: usize) -> Option<usize> {
        match *self {
            Budget::Fixed { .. } => None,
            Budget::Target { min_iters, .. } => Some(min_iters.max(warmup + 2)),
        }
    }

    /// Where a convergence run is heading after `iteration` iterations, from how
    /// fast its widened error `scaled` is shrinking; `None` for a fixed budget,
    /// before two iterations have been kept, once the stop rule fires on this
    /// iteration, or on an error that is not finite.
    ///
    /// The error of a mean over `k` kept iterations falls as `1/√k`, so the
    /// target needs `k·(scaled/target)²` of them; the stop rule's own minimum
    /// can ask for more. Each remaining iteration is priced at this one's
    /// points and rate, by now measured on grids that have moved their points
    /// into the region the cuts pass. The caps allow `--max-iters` iterations,
    /// and as many more of this iteration's size as `--max-points` has room for
    /// (the stop test is prospective, so an iteration is drawn only if it
    /// fits). A run the caps end first stops at about `scaled·√(k/(k + n))`
    /// after its `n` reachable iterations.
    fn projection(
        &self,
        iteration: usize,
        warmup: usize,
        scaled: f64,
        points: u64,
        iteration_points: usize,
        ns_per_eval: f64,
    ) -> Option<Projection> {
        let Budget::Target {
            target_rel,
            max_iters,
            max_points,
            ..
        } = *self
        else {
            return None;
        };
        let kept = iteration.checked_sub(warmup).filter(|&k| k >= 2)?;
        if !scaled.is_finite() {
            return None;
        }
        let earliest = self.earliest_stop(warmup)?;
        let met = scaled <= target_rel;
        if met && iteration >= earliest {
            return None;
        }
        let to_target = if met {
            0
        } else {
            let needed = (kept as f64 * (scaled / target_rel).powi(2)).ceil();
            (needed as usize).saturating_sub(kept).max(1)
        };
        let remaining = to_target.max(earliest.saturating_sub(iteration));
        let by_points = max_points.saturating_sub(points) / iteration_points.max(1) as u64;
        let reachable = max_iters
            .saturating_sub(iteration)
            .min(usize::try_from(by_points).unwrap_or(usize::MAX));
        let cap_hit = remaining > reachable;
        Some(Projection {
            remaining,
            seconds: remaining as f64 * iteration_points as f64 * ns_per_eval * 1e-9,
            cap_hit,
            reachable,
            rel_at_cap: scaled * (kept as f64 / (kept + reachable) as f64).sqrt(),
            scaled,
            target_rel,
        })
    }

    /// The convergence target, `None` for a fixed budget.
    fn target_rel(&self) -> Option<f64> {
        match *self {
            Budget::Fixed { .. } => None,
            Budget::Target { target_rel, .. } => Some(target_rel),
        }
    }

    /// The points a run draws before it may give up on an integrand none of
    /// whose points has had weight, its iterations costing `iteration_points`.
    ///
    /// A run is accepted on [`MIN_EFFECTIVE_POINTS`] effective points, which
    /// take at least as many points of weight among those the estimate averages.
    /// Of `K` such points at most, a run expecting that minimum has weight on a
    /// fraction `p = MIN_EFFECTIVE_POINTS/K` of its draws, and draws `N` points
    /// without one with probability `e^(−pN)`. `N = K · ln(1/p₀) /
    /// MIN_EFFECTIVE_POINTS` holds that at `p₀ =` [`NO_SUPPORT_MISS`], and a run
    /// expecting `m` times the minimum is given up on with probability `p₀ᵐ`.
    ///
    /// The fraction is the one the split drawn so far sees. No grid refines
    /// while nothing is accepted, so it holds from iteration to iteration, but a
    /// Neyman split would move points onto a channel once it had one of weight:
    /// where such a channel holds a small part of the split, the run could have
    /// accepted more than `p` says.
    fn no_support_points(&self, warmup: usize, iteration_points: usize) -> u64 {
        let iteration = iteration_points as u64;
        let most_kept = match *self {
            Budget::Fixed { niter, .. } => iteration * niter.saturating_sub(warmup) as u64,
            Budget::Target {
                max_iters,
                max_points,
                ..
            } => max_points.min(iteration.saturating_mul(max_iters as u64)),
        };
        (most_kept as f64 * (1.0 / NO_SUPPORT_MISS).ln() / MIN_EFFECTIVE_POINTS).ceil() as u64
    }

    /// The reason the run would have ended for had it gone on without ever
    /// meeting a target, its iterations costing `iteration_points`: what a run
    /// given up on for want of a point of weight reports.
    fn spent_reason(&self, iteration_points: usize) -> StopReason {
        match *self {
            Budget::Fixed { .. } => StopReason::Budget,
            Budget::Target {
                max_iters,
                max_points,
                ..
            } => {
                if (iteration_points as u64).saturating_mul(max_iters as u64) > max_points {
                    StopReason::MaxPoints
                } else {
                    StopReason::MaxIters
                }
            }
        }
    }

    /// Why the run ends after `iteration` iterations, or `None` if it draws
    /// another: `scaled` is the widened relative error the stopping test reads,
    /// `points` the evaluations spent so far and `iteration_points` the size of
    /// the iteration just drawn.
    fn stop(
        &self,
        iteration: usize,
        warmup: usize,
        scaled: Option<f64>,
        points: u64,
        iteration_points: usize,
    ) -> Option<StopReason> {
        match *self {
            Budget::Fixed { niter, .. } => (iteration >= niter).then_some(StopReason::Budget),
            Budget::Target {
                target_rel,
                max_iters,
                max_points,
                ..
            } => {
                let met = self.earliest_stop(warmup).is_some_and(|e| iteration >= e)
                    && scaled.is_some_and(|rel| rel <= target_rel);
                if met {
                    Some(StopReason::TargetMet)
                } else if iteration >= max_iters {
                    Some(StopReason::MaxIters)
                } else if points + iteration_points as u64 > max_points {
                    // Prospective, and against what an iteration really costs:
                    // the per-channel floor can put that several times above
                    // `neval`, so a cap tested only after the fact is overshot
                    // by an iteration whose size the caller never asked for.
                    // The forecast is the iteration just drawn, which is the
                    // size the next one is allocated to as well.
                    Some(StopReason::MaxPoints)
                } else {
                    None
                }
            }
        }
    }
}

/// The combined estimate over every channel's kept iterations, as it stands.
///
/// The same sum the run's own result is formed from ([`combine_channels`]):
/// terms add, their variances add, and the χ²/dof is the run-level statistic of
/// the kept iterations' own totals about that sum.
fn running_estimate(channels: &[ChannelHistory]) -> VegasResult {
    let terms: Vec<VegasResult> = channels.iter().map(|c| c.combine()).collect();
    let integral: f64 = terms.iter().map(|t| t.integral).sum();
    let variance: f64 = terms.iter().map(|t| t.std_dev * t.std_dev).sum();
    let totals = iteration_totals(channels.iter().map(|c| c.kept.as_slice()));
    VegasResult {
        integral,
        std_dev: variance.sqrt(),
        chi2_per_dof: chi2_per_dof_about(&totals, integral),
    }
}

/// Draw one iteration of every channel under `plans`, each point's trailing
/// scale-draw uniforms appended to its grid coordinates, and the integrand's
/// shares accumulated beside the values over `shares`' windows, each channel's
/// handed to `on_close` as its block finishes.
///
/// The grid draws its own coordinates from `CHANNEL_STREAM_BASE + j`; the scale
/// draw's trailing uniforms come off a stream of its own, so the grid's sequence
/// is what it would be with no draw installed. Both are addressed by the point's
/// index in the channel's own run, so a chunk reproduces the points it would have
/// drawn in sequence.
#[allow(clippy::too_many_arguments)]
fn draw_iteration<I, G>(
    integrand: &I,
    grids: &[G],
    plans: &[BlockPlan],
    seed: u64,
    ndims: &[usize],
    scale_ndim: usize,
    shares: ShareWindows,
    on_close: impl FnMut(usize, &mut BlockIteration<G::Accumulator>),
) -> Vec<BlockIteration<G::Accumulator>>
where
    I: ChannelIntegrand + Sync,
    G: AdaptiveSampler<f64>,
{
    let width = integrand.lane_width();
    adapt_blocks_iteration(
        grids,
        plans,
        seed,
        shares,
        width,
        |j, first| ChannelPointState {
            scale_draw: SubStream::new(
                seed,
                SCALE_DRAW_STREAM_BASE + j as u64,
                first * scale_ndim as u64,
            ),
            point: vec![0.0; ndims[j] + scale_ndim],
            lanes: if width.lanes() == 1 {
                Vec::new()
            } else {
                vec![0.0; (ndims[j] + scale_ndim) * LANE_WINDOW]
            },
        },
        &ChannelPoints {
            integrand,
            ndims,
            scale_ndim,
        },
        on_close,
    )
}

/// A chunk's state in [`draw_iteration`]: the scale draw's stream, and the
/// buffers a point, or a group of points, is assembled in.
struct ChannelPointState {
    scale_draw: SubStream,
    point: Vec<f64>,
    /// A group's points, coordinate-major: `N` values per coordinate.
    lanes: Vec<f64>,
}

/// [`draw_iteration`]'s evaluation: each point's grid coordinates with its
/// scale-draw uniforms appended, through the integrand.
struct ChannelPoints<'a, I> {
    integrand: &'a I,
    ndims: &'a [usize],
    scale_ndim: usize,
}

impl<I: ChannelIntegrand + Sync> PointEval<ChannelPointState> for ChannelPoints<'_, I> {
    fn point(&self, j: usize, state: &mut ChannelPointState, u: &[f64], shares: &mut [f64]) -> f64 {
        let n = self.ndims[j];
        let point = &mut state.point;
        point[..n].copy_from_slice(u);
        state.scale_draw.fill_uniforms(&mut point[n..]);
        if shares.is_empty() {
            self.integrand.value_in_channel(j, point)
        } else {
            self.integrand.value_in_channel_shared(j, point, shares)
        }
    }

    /// The live points' scale-draw uniforms come off the stream in point
    /// order, as they would one at a time; a padding lane copies its pack's
    /// lane 0 and draws none.
    fn lanes<const N: usize>(
        &self,
        j: usize,
        state: &mut ChannelPointState,
        x: &[[f64; N]],
        live: usize,
        shares: &mut [[f64; N]],
        out: &mut [[f64; N]],
    ) where
        Lanes<N>: SupportedLanes<N>,
    {
        let (n, sn) = (self.ndims[j], self.scale_ndim);
        let d = n + sn;
        let packs = out.len();
        let u = &mut state.lanes.as_chunks_mut::<N>().0[..packs * d];
        let trailing = &mut state.point[n..];
        for p in 0..packs {
            u[p * d..p * d + n].copy_from_slice(&x[p * n..(p + 1) * n]);
            let pack_live = live.saturating_sub(p * N).min(N);
            for k in 0..pack_live {
                state.scale_draw.fill_uniforms(trailing);
                for (coord, &s) in u[p * d + n..(p + 1) * d].iter_mut().zip(trailing.iter()) {
                    coord[k] = s;
                }
            }
            for coord in &mut u[p * d + n..(p + 1) * d] {
                let first = coord[0];
                coord[pack_live..].fill(first);
            }
        }
        if shares.is_empty() {
            self.integrand.value_in_channel_lanes(j, u, live, out);
        } else {
            self.integrand
                .value_in_channel_shared_lanes(j, u, live, shares, out);
        }
    }
}

/// How far above `--neval` the per-channel floor has to raise an iteration
/// before [`report_minimum_wall`] says the floor sets its size.
const FLOOR_SET_MARGIN: f64 = 0.1;

/// Where a convergence run is heading, from [`Budget::projection`].
#[derive(Debug, Clone, Copy, PartialEq)]
struct Projection {
    /// Iterations still to run before the stop rule fires on the target.
    remaining: usize,
    /// Their wall time (s) at the latest iteration's points and rate.
    seconds: f64,
    /// Whether `--max-iters` or `--max-points` ends the run first.
    cap_hit: bool,
    /// Iterations the caps leave room for.
    reachable: usize,
    /// The widened error the run would stop at if the caps end it.
    rel_at_cap: f64,
    scaled: f64,
    target_rel: f64,
}

/// Say where a convergence run is heading after `iteration`: information every
/// kept iteration, and a warning the first time the caps would end it short
/// of the target, which is the line a campaign can act on.
fn report_projection(p: &Projection, iteration: usize, cap_hit_reported: bool) {
    let Projection {
        remaining,
        seconds,
        cap_hit,
        reachable,
        rel_at_cap,
        scaled,
        target_rel,
    } = *p;
    if cap_hit && !cap_hit_reported {
        warn!(
            "at iteration {iteration} the widened error is {:.3}% against the {:.3}% target; \
             at the rate it is shrinking the target needs about {remaining} more iterations \
             (about {seconds:.0} s), but --max-iters and --max-points leave room for \
             {reachable}, so this run will end at its cap at about {:.3}%, not at the target",
            scaled * 100.0,
            target_rel * 100.0,
            rel_at_cap * 100.0,
        );
    } else {
        info!(
            "at iteration {iteration} the widened error is {:.3}% against the {:.3}% target: \
             about {remaining} more iterations, about {seconds:.0} s at this iteration's \
             points and rate{}",
            scaled * 100.0,
            target_rel * 100.0,
            if cap_hit { ", beyond the caps" } else { "" },
        );
    }
}

/// What the first iteration of a convergence run measured about the cost of
/// reaching its earliest stop.
struct MinimumWall {
    channels: usize,
    neval: usize,
    /// Points the next iteration is allocated, floors included.
    next_points: usize,
    /// Iterations still to run before the stop rule may fire.
    remaining: usize,
    earliest: usize,
    ns_per_eval: f64,
    seconds: f64,
}

/// Say the least wall time the stop rule lets a convergence run finish in: the
/// next iteration's points, times the iterations still required, times what a
/// point cost in the first iteration.
///
/// A lower bound, and said as one: a later point costs more than a first
/// iteration's, since the grids move points into the region the cuts pass and
/// a point that passes pays for the matrix element. A warning where the
/// per-channel floor, not `--neval`, sets the iteration's size (raises it more
/// than [`FLOOR_SET_MARGIN`] above `--neval`, so the rounding of the channels'
/// shares does not count), since there neither `--neval` nor `--target-rel`
/// can shorten the run.
fn report_minimum_wall(w: MinimumWall) {
    let MinimumWall {
        channels,
        neval,
        next_points,
        remaining,
        earliest,
        ns_per_eval,
        seconds,
    } = w;
    let rate = format!("{:.0} ns per point", ns_per_eval);
    if next_points as f64 > neval as f64 * (1.0 + FLOOR_SET_MARGIN) {
        warn!(
            "the earliest stop the stop rule allows is iteration {earliest}: {remaining} more \
             iterations of {next_points} points, set by the per-channel floor over {channels} \
             channels rather than by --neval {neval}, at the first iteration's {rate}, take at \
             least {seconds:.0} s. A lower bound on the earliest stop, not a projection of the \
             run: points cost more once the grids move them into the region the cuts pass, \
             and the run is projected from its error once two iterations are kept"
        );
    } else {
        info!(
            "the earliest stop the stop rule allows is iteration {earliest}: {remaining} more \
             iterations of {next_points} points at the first iteration's {rate} take at least \
             {seconds:.0} s (a lower bound on the earliest stop, not a projection of the run: \
             points cost more once the grids move them into the region the cuts pass)"
        );
    }
}

/// Say one iteration's own total and where its points went, beside the running
/// combination the `iteration N` line reports.
fn report_iteration_total(iteration: usize, record: &IterationRecord) {
    info!(
        "iteration {iteration} own total: {:.6e} ± {:.6e}{}, {} of {} points accepted, \
         {} channels floor-bound, {} at the floor cap",
        record.integral,
        record.std_dev,
        if record.kept { "" } else { " (warm-up)" },
        record.accepted,
        record.points,
        record.floor_bound_channels,
        record.floor_capped_channels,
    );
}

/// A run stopped at the operator's request, said with what it had spent and
/// whether its warm-up was over.
fn report_abort(iteration: usize, warmup: usize, points: u64) {
    if iteration > warmup {
        warn!(
            "stopping at the operator's request after {iteration} iterations \
             and {points} evaluations"
        );
    } else {
        warn!(
            "stopping at the operator's request after {iteration} iterations \
             and {points} evaluations, with the warm-up unfinished: no iteration \
             was kept, so this run measured nothing"
        );
    }
}

/// What each channel's own iteration just measured, one line per channel.
fn report_channels<A>(plans: &[BlockPlan], outcomes: &[BlockIteration<A>]) {
    if !tracing::enabled!(tracing::Level::DEBUG) {
        return;
    }
    for (j, (plan, out)) in plans.iter().zip(outcomes).enumerate() {
        debug!(
            "channel {j}: {:.6e} ± {:.6e} over {} points",
            out.integral,
            out.variance.max(0.0).sqrt(),
            plan.neval
        );
    }
}

/// The channels whose per-iteration budget the variance reallocation moved, and by
/// how much. Channels it left alone are omitted — on a wide process they are most
/// of the list and none of the information.
fn report_reallocation(before: &[usize], after: &[usize]) {
    if !tracing::enabled!(tracing::Level::DEBUG) {
        return;
    }
    let moved: Vec<String> = before
        .iter()
        .zip(after)
        .enumerate()
        .filter(|(_, (b, a))| b != a)
        .map(|(j, (b, a))| format!("{j}: {b}→{a}"))
        .collect();
    if !moved.is_empty() {
        debug!("reallocated {}", moved.join(", "));
    }
}

/// What the accepted-point denomination of the floor did to this run's spend, said
/// once.
///
/// Two separate facts, each reported the first time it is true. That the
/// correction raised the spend is accounting a caller pricing a run needs, since
/// the number an iteration costs is no longer the one `neval` and the channel
/// count imply. That it had to be *capped* is a coverage statement: on those
/// channels the run is knowingly buying fewer than [`MIN_CHANNEL_NEVAL`] accepted
/// points, which is the promise the floor exists to make.
fn report_floor_correction(
    iteration: usize,
    channels: usize,
    uncorrected: usize,
    corrected: usize,
    capped: usize,
    raised_reported: &mut bool,
    capped_reported: &mut bool,
) {
    if corrected > uncorrected && !*raised_reported {
        *raised_reported = true;
        info!(
            "the {MIN_CHANNEL_NEVAL}-accepted-point floor raises an iteration over \
             {channels} channels from {uncorrected} to {corrected} points at the measured \
             acceptances"
        );
    }
    if capped > 0 && !*capped_reported {
        *capped_reported = true;
        warn!(
            "at iteration {iteration}, {capped} of {channels} channels accept less than one \
             point in {MAX_FLOOR_ACCEPTANCE_SCALE}, so their allocation is held at the \
             {}-point cap and they cover their own region with fewer than \
             {MIN_CHANNEL_NEVAL} accepted points an iteration (said once; the count at \
             every iteration is in the run's per-iteration record)",
            MIN_CHANNEL_NEVAL * MAX_FLOOR_ACCEPTANCE_SCALE,
        );
    }
}

/// One channel of a block-split adaptation, integrated serially: one generator
/// consumed point by point, the schedule re-derived from the points this driver
/// itself watched the cuts keep.
///
/// The hand-written definition the parallel path is checked against — `share` is
/// the channel's α share of the budget before any floor, `min_refine` the
/// refinement guard (the grid is refined only after an iteration that accepted
/// at least that many points), and the return is the combined estimate and the
/// last iteration's point count. It duplicates the
/// production loop's arithmetic deliberately: a reference that called into the
/// implementation could only drift with it.
#[cfg(test)]
pub(crate) fn sequential_channel_reference(
    grid: &mut VegasGrid,
    mut f: impl FnMut(&[f64]) -> f64,
    share: usize,
    niter: usize,
    min_refine: usize,
    rng: &mut impl rand::Rng,
) -> (f64, usize) {
    let warmup = Adaptation::default().effective_warmup(niter);
    let mut n_j = share.max(MIN_CHANNEL_NEVAL);
    let mut drawn = 0_u64;
    let mut accepted = 0_u64;
    let mut kept: Vec<f64> = Vec::new();
    let mut last = n_j;
    for iteration in 0..niter {
        let mut iteration_accepted = 0_usize;
        let (integral, _, hist) = grid.adapt_iteration(
            |u| {
                let v = f(u);
                if v != 0.0 {
                    accepted += 1;
                    iteration_accepted += 1;
                }
                v
            },
            n_j,
            rng,
        );
        drawn += n_j as u64;
        if iteration >= warmup {
            kept.push(integral);
        }
        if iteration + 1 < niter && iteration_accepted >= min_refine {
            grid.refine(&hist, n_j);
        }
        last = n_j;
        n_j = share.max(floor_for_acceptance(Some(accepted as f64 / drawn as f64)));
    }
    let integral = kept.iter().sum::<f64>() / kept.len() as f64;
    (integral, last)
}

/// `Δσ/|σ|` of a result, `∞` for a vanishing integral. The modulus, because a
/// squared-order selection that keeps an interference term alone can integrate
/// to a negative cross section.
fn rel_of(r: &VegasResult) -> f64 {
    if r.integral.abs() > 0.0 {
        r.std_dev / r.integral.abs()
    } else {
        f64::INFINITY
    }
}

/// The largest relative error any channel's own iteration quotes, `∞` for a
/// channel whose integral and variance both vanish (a `0/0` has no error to speak
/// of, and a declaration of constancy is not confirmed by it).
fn worst_relative_error<A>(outcomes: &[BlockIteration<A>]) -> f64 {
    outcomes
        .iter()
        .map(|o| o.variance.sqrt() / o.integral.abs())
        .fold(0.0, |worst: f64, x| {
            if x.is_nan() {
                f64::INFINITY
            } else {
                worst.max(x)
            }
        })
}

/// The relative uncertainty the stopping test reads: every channel's quoted
/// variance widened by its [`ChannelHistory::stop_scale`] before the channels are
/// summed, against the channels' summed `∫|f|` ([`ChannelHistory::combine_abs`]).
///
/// The denominator is `Σ|w|` rather than `|σ|` because an integrand that keeps
/// an interference term alone is signed, and its σ can sit near zero or change
/// sign between iterations: an error relative to it does not fall with more
/// points, and a run would never meet its target. Relative to `Σ|w|` it falls
/// as `1/√N` whatever the cancellation. Where no weight is negative the two
/// denominators are the same sums in the same order, so a positive integrand
/// stops where it would against `|σ|`.
///
/// The scale factor goes on per channel rather than on the total because that is
/// where the inconsistency is: one channel whose iterations disagree should widen
/// its own term, not the terms of channels that agree with themselves.
///
/// The factor is the consistency check of an unweighted mean, which is the only
/// combination a [`Budget::Target`] run accepts. Under
/// [`IterationCombination::InverseVariance`] the number is still formed, for a
/// report, and decides nothing.
fn scaled_rel(channels: &[ChannelHistory]) -> f64 {
    let mut integral_abs = 0.0_f64;
    let mut variance = 0.0_f64;
    for c in channels {
        let r = c.combine();
        integral_abs += c.combine_abs();
        variance += r.std_dev * r.std_dev * c.stop_scale();
    }
    if integral_abs > 0.0 {
        variance.sqrt() / integral_abs
    } else {
        f64::INFINITY
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sampler::UniformSampler;
    use crate::vegas::LaneWidth;

    /// A multichannel integrand with a known integral: channel `j` contributes
    /// `αⱼ · f(u)` with `Σ αⱼ = 1`, so the terms sum to `∫f`. `spread[j]` scales
    /// a peak that only channel `j` sees, which is how a test hands one channel
    /// all the variance without moving the answer.
    struct Toy {
        alphas: Vec<f64>,
        spread: Vec<f64>,
    }

    impl Toy {
        /// Every channel integrates to `αⱼ · 1.5`, so the terms always sum to
        /// `1.5` whatever the spreads are — what `spread[j]` changes is only how
        /// much variance channel `j` carries while getting there.
        ///
        /// `spread[j] == 0` is the degenerate end of that: a channel whose value
        /// is the constant `1.5`, with exactly zero variance, which is the
        /// profile a variance-driven allocation would spend nothing on.
        /// Otherwise `∫₀¹∫₀¹ (3u₀² + u₁) du = 1.5` plus a bump antisymmetric
        /// about `u₁ = ½`, which integrates to zero exactly and is therefore
        /// pure variance.
        fn value(&self, j: usize, u: &[f64]) -> f64 {
            let spread = self.spread[j];
            if spread == 0.0 {
                return self.alphas[j] * 1.5;
            }
            let base = 3.0 * u[0] * u[0] + u[1];
            let bump = spread * (u[1] - 0.5).signum() * (u[0] * 40.0).exp() / 4.0e16;
            self.alphas[j] * (base + bump)
        }
    }

    impl ChannelIntegrand for Toy {
        fn channel_count(&self) -> usize {
            self.alphas.len()
        }
        fn channel_grid_ndim(&self, _channel: usize) -> usize {
            2
        }
        fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
            self.value(channel, u)
        }
    }

    fn toy(spread: Vec<f64>) -> Toy {
        let n = spread.len();
        Toy {
            alphas: vec![1.0 / n as f64; n],
            spread,
        }
    }

    /// A multichannel integrand whose minor channels have support narrower than
    /// their allocation can reliably find: channel `j > 0` is a spike on
    /// `u₀ < width` and zero elsewhere, so an iteration of it either lands a
    /// point in the spike or comes back a constant zero — with a measured
    /// variance of exactly zero.
    ///
    /// That is the profile a split wide enough to put most channels on the
    /// [`MIN_CHANNEL_NEVAL`] floor produces by the hundred, and the one the
    /// stopping test has to stay well-defined on. Every channel still integrates
    /// to `αⱼ · 1.5`, so the terms sum to `1.5` as the other toy's do.
    struct SparseTail {
        alphas: Vec<f64>,
        width: f64,
    }

    impl ChannelIntegrand for SparseTail {
        fn channel_count(&self) -> usize {
            self.alphas.len()
        }
        fn channel_grid_ndim(&self, _channel: usize) -> usize {
            2
        }
        fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
            if channel == 0 {
                return self.alphas[0] * (3.0 * u[0] * u[0] + u[1]);
            }
            if u[0] < self.width {
                self.alphas[channel] * 1.5 / self.width
            } else {
                0.0
            }
        }
    }

    /// A single channel that is `1` on a fraction `width` of each of many teeth
    /// along `u₀` and zero elsewhere: structure far finer than a grid bin, so
    /// every bin sees the same mean, the grid has nothing to adapt to, and each
    /// iteration's error is the same as the last's.
    struct Comb {
        width: f64,
    }

    impl ChannelIntegrand for Comb {
        fn channel_count(&self) -> usize {
            1
        }
        fn channel_grid_ndim(&self, _channel: usize) -> usize {
            1
        }
        fn value_in_channel(&self, _channel: usize, u: &[f64]) -> f64 {
            if (u[0] * 9_973.0).fract() < self.width {
                1.0
            } else {
                0.0
            }
        }
    }

    /// A single channel that is `1` plus a spike of `height` on a strip of
    /// `width` in `u₀`: integral `1 + height · width`. With few points an
    /// iteration on the strip, most iterations miss part of the spike, read low
    /// and quote a small error, and the few that find it read high and quote a
    /// large one: the profile on which a stop rule reading its own iterations is
    /// biased low.
    struct Spike {
        height: f64,
        width: f64,
    }

    impl ChannelIntegrand for Spike {
        fn channel_count(&self) -> usize {
            1
        }
        fn channel_grid_ndim(&self, _channel: usize) -> usize {
            1
        }
        fn value_in_channel(&self, _channel: usize, u: &[f64]) -> f64 {
            let on = (0.503..0.503 + self.width).contains(&u[0]);
            1.0 + if on { self.height } else { 0.0 }
        }
    }

    /// A single channel that is `1` on `u₀ < width` and zero elsewhere.
    struct Window {
        width: f64,
    }

    impl ChannelIntegrand for Window {
        fn channel_count(&self) -> usize {
            1
        }
        fn channel_grid_ndim(&self, _channel: usize) -> usize {
            2
        }
        fn value_in_channel(&self, _channel: usize, u: &[f64]) -> f64 {
            if u[0] < self.width {
                1.0
            } else {
                0.0
            }
        }
    }

    /// The support counts read the kept iterations alone, and the nonzero count
    /// is a binomial draw of the kept points at the window's width, which no
    /// grid adaptation moves on a window the grid cannot resolve better than
    /// its bins. The effective sample size of unequal weights falls below it.
    #[test]
    fn the_support_counts_are_the_kept_iterations_nonzero_points() {
        let width = 0.3;
        let (neval, niter) = (4_000, 5);
        let (_, _, report) = integrate_channels(
            &Window { width },
            &[1.0],
            &VegasConfig::new(0.0),
            IterationCombination::Unweighted,
            Budget::Fixed { neval, niter },
            BlockAllocation::ByAlpha,
            0x5_0FF,
            &StopSignal::default(),
        );
        assert_eq!(report.kept_points, (report.kept_iterations * neval) as u64);
        assert!(report.kept_iterations < niter, "the warm-up was kept");
        let n = report.kept_points as f64;
        let sd = (n * width * (1.0 - width)).sqrt();
        assert!(
            (report.nonzero_points as f64 - n * width).abs() < 5.0 * sd,
            "{} nonzero of {} kept points at acceptance {width}",
            report.nonzero_points,
            report.kept_points
        );
        assert!(
            report.effective_points <= report.nonzero_points as f64
                && report.effective_points > 0.5 * report.nonzero_points as f64,
            "effective {} against {} nonzero",
            report.effective_points,
            report.nonzero_points
        );
    }

    /// `(Σcᵢ)²/Σcᵢ²` with `cᵢ = wᵢ/Nⱼ`, worked by hand: channel A keeps
    /// `[1, 1, 0, 0]` and channel B `[4, 0]`, so `Σc = 2/4 + 4/2 = 2.5` and
    /// `Σc² = 2/16 + 16/4 = 4.125`. Warm-up iterations are not counted.
    #[test]
    fn the_effective_sample_size_weighs_each_point_by_its_channel() {
        let block = |weights: &[f64]| BlockIteration {
            integral: weights.iter().sum::<f64>() / weights.len() as f64,
            variance: 0.0,
            integral_abs: weights.iter().map(|w| w.abs()).sum::<f64>() / weights.len() as f64,
            accepted: weights.iter().filter(|&&w| w != 0.0).count(),
            sum_sq: weights.iter().map(|w| w * w).sum(),
            acc: (),
            shares: Vec::new(),
        };
        let mut a = ChannelHistory::new(0.5, IterationCombination::Unweighted);
        let mut b = ChannelHistory::new(0.5, IterationCombination::Unweighted);
        a.record(&block(&[9.0, 9.0, 9.0, 9.0]), 4, false);
        a.record(&block(&[1.0, 1.0, 0.0, 0.0]), 4, true);
        b.record(&block(&[4.0, 0.0]), 2, true);
        let channels = [a, b];
        let ess = effective_points(&channels, |c| c.kept_sum);
        let want = 2.5 * 2.5 / 4.125;
        assert!((ess - want).abs() < 1e-12, "{ess} against {want}");
        let support = effective_points(&channels, |c| c.kept_sum_abs);
        assert_eq!(
            support.to_bits(),
            ess.to_bits(),
            "no weight here is negative"
        );
    }

    /// The run's share fold, fed kept blocks of several channels over windows
    /// at different offsets and several iterations, is per share the one-pass
    /// sum over iterations and channels divided by the kept count, to the bit,
    /// with the variances summed the same way; and it holds one sum pair per
    /// share however many blocks it folds. A fold that dropped, doubled or
    /// misplaced a block (a wrong offset) would move a bit; one that kept a
    /// pair per channel would grow. It cannot see memory held outside the fold.
    #[test]
    fn the_share_fold_sums_every_kept_block_per_share() {
        let n_shares = 7;
        let windows = [0..3, 0..3, 3..7, 3..7, 3..7];
        let block = |j: usize, k: usize| BlockIteration {
            integral: 1.0,
            variance: 0.01,
            integral_abs: 1.0,
            accepted: 1,
            sum_sq: 1.0,
            acc: (),
            shares: windows[j]
                .clone()
                .map(|c| {
                    (
                        0.3 * (c + j + 1) as f64 / (k + 1) as f64,
                        1e-3 * (c + k + j + 1) as f64 / 3.0,
                    )
                })
                .collect(),
        };
        let kept = 6;
        let mut fold = ShareFold::new(n_shares, IterationCombination::Unweighted);
        let at = fold.sums.as_ptr() as usize;
        let mut blocks = Vec::new();
        for k in 0..kept {
            for (j, w) in windows.iter().enumerate() {
                let mut b = block(j, k);
                blocks.push((w.start, b.shares.clone()));
                fold.add(&mut b, w.start);
                assert!(b.shares.is_empty(), "a block kept its shares after folding");
            }
        }
        assert_eq!(fold.sums.len(), n_shares);
        assert_eq!(fold.sums.as_ptr() as usize, at, "the fold reallocated");
        let got = fold.finish(kept);
        for (c, r) in got.iter().enumerate() {
            let (mut integral, mut variance) = (0.0, 0.0);
            for (start, shares) in &blocks {
                if let Some(&(i, v)) = c.checked_sub(*start).and_then(|o| shares.get(o)) {
                    integral += i;
                    variance += v;
                }
            }
            assert_eq!(
                r.integral.to_bits(),
                (integral / kept as f64).to_bits(),
                "{c}"
            );
            assert_eq!(
                r.std_dev.to_bits(),
                (variance.sqrt() / kept as f64).to_bits(),
                "{c}"
            );
        }
        assert!(ShareFold::new(n_shares, IterationCombination::Unweighted)
            .finish(0)
            .is_empty());
    }

    /// Folding across channels needs every channel to weight its iterations
    /// alike: a `1/σ²` rule over shares is refused, not mis-weighted. A rule
    /// with no shares to fold is accepted.
    #[test]
    #[should_panic(expected = "cannot sum them")]
    fn the_share_fold_refuses_a_weighted_combination() {
        let _ = ShareFold::new(0, IterationCombination::InverseVariance);
        let _ = ShareFold::new(3, IterationCombination::InverseVariance);
    }

    /// A run with no point of weight has no support at all, and says so as a
    /// zero rather than a `0/0`.
    #[test]
    fn a_run_without_weight_has_no_support() {
        let (_, _, report) = integrate_channels(
            &Window { width: 0.0 },
            &[1.0],
            &VegasConfig::new(0.0),
            IterationCombination::Unweighted,
            Budget::Fixed {
                neval: 1_000,
                niter: 4,
            },
            BlockAllocation::ByAlpha,
            0x5_0FF,
            &StopSignal::default(),
        );
        assert!(report.kept_points > 0);
        assert_eq!(report.nonzero_points, 0);
        assert_eq!(report.effective_points, 0.0);
    }

    /// One channel's kept history, built by hand. Handing the stopping test an
    /// iteration of exactly zero measured variance on demand is the only way to
    /// pin what it does with one.
    fn history(kept: &[(f64, f64)]) -> ChannelHistory {
        ChannelHistory {
            kept: kept.to_vec(),
            ..ChannelHistory::new(1.0, IterationCombination::Unweighted)
        }
    }

    /// The quoted variance of a channel's combined term, as the stopping sum
    /// reads it before the consistency factor.
    fn quoted_variance(h: &ChannelHistory) -> f64 {
        h.combine().std_dev.powi(2)
    }

    /// On iterations of equal size and equal quoted error the pooled factor and
    /// the per-iteration χ²/dof are one number, `Σ(Iᵢ − Ī)²/((k − 1)σ²)`, here
    /// `7/3`; iterations that scatter less than they quote get no factor.
    #[test]
    fn the_stop_scale_is_the_scatter_of_the_mean_over_its_quoted_variance() {
        let h = history(&[(1.0, 0.01), (1.2, 0.01), (0.9, 0.01)]);
        let scale = h.stop_scale();
        assert!((scale - 7.0 / 3.0).abs() < 1e-12, "{scale}");
        let chi2 = h.combine().chi2_per_dof.expect("three kept iterations");
        assert!(
            (scale / chi2 - 1.0).abs() < 1e-12,
            "{scale} vs χ²/dof {chi2}"
        );

        let quiet = history(&[(1.0, 0.01), (1.01, 0.01), (0.99, 0.01)]);
        assert_eq!(quiet.stop_scale(), 1.0);
    }

    /// One iteration has no scatter to measure; two give the one-degree χ²
    /// `(I₁ − I₂)²/(σ₁² + σ₂²)` whatever their individual errors.
    #[test]
    fn one_and_two_iteration_histories() {
        assert_eq!(history(&[(5.0, 1.0e-6)]).stop_scale(), 1.0);
        assert_eq!(history(&[]).stop_scale(), 1.0);
        let two = history(&[(1.0, 0.01), (1.5, 0.04)]);
        let want = 0.25 / 0.05;
        assert!(
            (two.stop_scale() - want).abs() < 1e-12,
            "{}",
            two.stop_scale()
        );
    }

    /// An iteration of `integral` and `variance` over `neval` points, as
    /// [`adapt_blocks_iteration`] reports one.
    fn iteration(integral: f64, variance: f64, neval: usize) -> BlockIteration<()> {
        BlockIteration {
            integral,
            variance,
            integral_abs: integral.abs(),
            accepted: neval,
            sum_sq: neval as f64 * (variance * (neval as f64 - 1.0) + integral * integral),
            acc: (),
            shares: Vec::new(),
        }
    }

    /// Iterations of different sizes combine as their plain mean, in the
    /// estimate, in its quoted variance and in the scatter the stop scale
    /// compares it with: the point counts enter none of them.
    #[test]
    fn unequal_iterations_combine_as_their_plain_mean() {
        let mut h = history(&[]);
        h.record(&iteration(1.0, 0.01, 100), 100, true);
        h.record(&iteration(2.0, 0.02, 300), 300, true);
        let r = h.combine();
        assert_eq!(r.integral, 1.5);
        let quoted = (0.01 + 0.02) / 4.0;
        assert!((quoted_variance(&h) / quoted - 1.0).abs() < 1e-12);
        let emp = (0.25 + 0.25) / 4.0 * 2.0;
        assert!((h.stop_scale() / (emp / quoted) - 1.0).abs() < 1e-12);
        assert!((quoted_variance(&h) * h.stop_scale() / emp - 1.0).abs() < 1e-12);
    }

    /// Point counts set from the channel's own earlier iterations do not bias
    /// its term.
    ///
    /// A heavy-tailed channel — Pareto points of mean 1 and tail index 2.2,
    /// near the 2 the σ-carrying channels' weights show — draws each
    /// iteration's count in proportion to the per-point spread its iterations
    /// have measured so far, as a Neyman split does. A tail point inflates that
    /// spread, the iterations after it draw more points, and a mean weighted by
    /// the counts lets them outweigh it: over 4000 seeds that mean reads many of
    /// its standard errors below 1. The term the history reports must not.
    #[test]
    fn counts_set_from_earlier_variances_do_not_bias_the_term() {
        use rand::{Rng, SeedableRng};
        const TAIL_INDEX: f64 = 2.2;
        const SEEDS: usize = 4000;
        const ITERATIONS: usize = 8;
        const WARMUP: usize = 2;
        let scale = (TAIL_INDEX - 1.0) / TAIL_INDEX;
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(0x5EED_C1);
        let mut terms = Vec::with_capacity(SEEDS);
        let mut count_weighted = Vec::with_capacity(SEEDS);
        for _ in 0..SEEDS {
            let mut h = history(&[]);
            let mut counts = Vec::new();
            for it in 0..ITERATIONS {
                let n = match h.point_sd() {
                    None => 64,
                    Some(sd) => ((128.0 * sd).round() as usize).clamp(16, 1024),
                };
                let xs: Vec<f64> = (0..n)
                    .map(|_| scale / (1.0 - rng.random::<f64>()).powf(1.0 / TAIL_INDEX))
                    .collect();
                let mean = xs.iter().sum::<f64>() / n as f64;
                let point_var = xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1) as f64;
                let keep = it >= WARMUP;
                h.record(&iteration(mean, point_var / n as f64, n), n, keep);
                if keep {
                    counts.push(n as f64);
                }
            }
            terms.push(h.combine().integral);
            count_weighted.push(
                h.kept
                    .iter()
                    .zip(&counts)
                    .map(|(k, &n)| k.0 * n)
                    .sum::<f64>()
                    / counts.iter().sum::<f64>(),
            );
        }
        let pull = |x: &[f64]| {
            let n = x.len() as f64;
            let mean = x.iter().sum::<f64>() / n;
            let var = x.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0);
            (mean - 1.0) / (var / n).sqrt()
        };
        let weighted_pull = pull(&count_weighted);
        assert!(
            weighted_pull < -5.0,
            "the toy does not reproduce the bias it guards against: the count-weighted \
             mean is {weighted_pull:+.1} standard errors from the truth"
        );
        let term_pull = pull(&terms);
        assert!(
            term_pull.abs() < 4.0,
            "the channel term is {term_pull:+.1} standard errors from the truth (the \
             count-weighted mean: {weighted_pull:+.1})"
        );
    }

    /// Each residual over its own iteration's variance, summed over `k − 1`:
    /// the statistic the reported one is not, kept as the comparison that shows
    /// a construction really holds the pathology.
    fn own_variance_chi2(kept: &[(f64, f64)]) -> f64 {
        let k = kept.len() as f64;
        let mean = kept.iter().map(|&(i, _)| i).sum::<f64>() / k;
        kept.iter()
            .map(|&(i, v)| (i - mean).powi(2) / v)
            .sum::<f64>()
            / (k - 1.0)
    }

    /// An iteration whose points all came back equal measured no error bar, and
    /// a residual divided by it is arbitrarily large, whatever small number
    /// stands in for it. The pooled factor never divides by a single
    /// iteration's variance: the widened variance is the scatter the empty
    /// iterations leave in the channel's mean, which is of the size of the term.
    /// The reported χ²/dof is the same ratio, so the two are equal here.
    #[test]
    fn a_zero_variance_iteration_cannot_blow_up_the_stop_scale() {
        let empty = [(0.0, 0.0); 6];
        let fired = [(1.0e-9, 1.0e-21), (1.3e-9, 1.0e-21)];
        let mixed: Vec<(f64, f64)> = empty.iter().chain(&fired).copied().collect();
        let h = history(&mixed);

        let floored: Vec<(f64, f64)> = mixed
            .iter()
            .map(|&(i, v)| (i, v.max(f64::MIN_POSITIVE)))
            .collect();
        let pathological = own_variance_chi2(&floored);
        assert!(
            pathological > 1.0e200,
            "the pathology this guards against did not reproduce: χ²/dof {pathological}"
        );
        let reported = h
            .combine()
            .chi2_per_dof
            .expect("two iterations quote a variance");
        assert!(
            (reported / h.stop_scale() - 1.0).abs() < 1e-12,
            "χ²/dof {reported} vs the stop's {}",
            h.stop_scale()
        );

        let mean = 2.3e-9 / 8.0;
        let emp = mixed.iter().map(|&(i, _)| (i - mean).powi(2)).sum::<f64>() / 64.0 * 8.0 / 7.0;
        let widened = quoted_variance(&h) * h.stop_scale();
        assert!((widened / emp - 1.0).abs() < 1e-9, "{widened} vs {emp}");
        assert!(
            widened.sqrt() < mean,
            "the widened error {} exceeds the term {mean}",
            widened.sqrt()
        );
    }

    /// A zero-variance iteration counts in the channel's χ²/dof with its
    /// residual and adds nothing to the error the iterations quote between them;
    /// a channel none of whose iterations quotes an error has no χ²/dof.
    #[test]
    fn a_zero_variance_iteration_enters_the_channel_chi2_by_its_residual() {
        let h = history(&[(1.0, 0.01), (1.2, 0.01), (0.0, 0.0), (0.9, 0.01)]);
        let term = h.combine();
        assert!((term.integral - 0.775).abs() < 1e-15);
        let residuals = [0.225_f64, 0.425, -0.775, 0.125];
        let expected = (residuals.iter().map(|r| r * r).sum::<f64>() / 3.0) / (0.03 / 4.0);
        let chi2 = term
            .chi2_per_dof
            .expect("three iterations quote a variance");
        assert!(
            (chi2 / expected - 1.0).abs() < 1e-12,
            "{chi2} vs {expected}"
        );

        let silent = history(&[(0.0, 0.0), (0.0, 0.0), (0.0, 0.0)]);
        assert_eq!(silent.combine().chi2_per_dof, None);
    }

    /// A near-zero variance, positive and so not an empty iteration, in a
    /// channel and in a whole iteration.
    ///
    /// The channel's numbers are one channel's kept iterations of
    /// `e+ e- > mu+ mu- e+ e-` at `√s = 500 GeV` with `mmll` in `[86, 96]` and
    /// `ptl > 40`: a channel that lands one or two points in 2048, whose last
    /// iteration drew a point a thousand times heavier than the others'. Every
    /// iteration is one or two points and quotes an error as large as itself,
    /// so they do not disagree; over its own variance each light one sits
    /// hundreds of its own errors from the mean the heavy one set.
    ///
    /// The run beside it has one iteration that quotes an error `10⁻⁸` of the
    /// others' and lies where they do; then one that quotes none at all, which
    /// is left out.
    #[test]
    fn a_near_zero_variance_iteration_cannot_set_the_chi2() {
        let channel: Vec<(f64, f64)> = [
            (0.0, 0.0),
            (4.704496e-20, 3.328483e-20),
            (5.458937e-20, 3.969359e-20),
            (3.522553e-20, 3.522553e-20),
            (2.322426e-20, 2.322426e-20),
            (4.352685e-17, 4.346673e-17_f64),
        ]
        .map(|(i, sd)| (i, sd * sd))
        .to_vec();
        let quoting: Vec<(f64, f64)> = channel.iter().copied().filter(|p| p.1 > 0.0).collect();
        assert!(own_variance_chi2(&quoting) > 1.0e4);
        let chi2 = history(&channel).combine().chi2_per_dof.expect("errors");
        assert!((0.5..2.0).contains(&chi2), "channel χ²/dof {chi2}");

        let run = |tiny: f64| vec![(1.00, 1e-4), (1.01, 1e-4), (0.99, tiny), (1.01, 1e-4)];
        assert!(own_variance_chi2(&run(1e-20)) > 1.0e14);
        for tiny in [1e-20, 1e-300, 0.0] {
            let chi2 = running_estimate(&[history(&run(tiny))])
                .chi2_per_dof
                .expect("errors");
            assert!((0.5..3.0).contains(&chi2), "run χ²/dof {chi2} at {tiny}");
        }
    }

    /// A cut passing one point every third iteration of 300: an iteration that
    /// accepted one quotes an error as large as itself, the others nothing.
    /// Their iterations agree as well as such iterations can, and neither
    /// statistic says otherwise.
    #[test]
    fn a_run_of_mostly_empty_iterations_reads_as_consistent() {
        let kept: Vec<(f64, f64)> = (0..300)
            .map(|k| match (k % 3, k % 2) {
                (0, 0) => (1.0, 1.0),
                (0, _) => (1.5, 2.25),
                _ => (0.0, 0.0),
            })
            .collect();
        let h = history(&kept);
        let channel = h.combine().chi2_per_dof.expect("errors");
        let run = running_estimate(&[h]).chi2_per_dof.expect("errors");
        for got in [channel, run] {
            assert!((0.1..2.0).contains(&got), "{got}");
        }
    }

    /// Equal quoted errors: the run's statistic and a channel's are the textbook
    /// `Σ(Iᵢ − Ī)²/σ²/(k − 1)`, at every `k`.
    #[test]
    fn equal_errors_give_the_textbook_chi2() {
        let integrals = [1.0, 1.3, 0.8, 1.15, 0.95, 1.4];
        for k in 2..=integrals.len() {
            let kept: Vec<(f64, f64)> = integrals[..k].iter().map(|&i| (i, 0.01)).collect();
            let textbook = own_variance_chi2(&kept);
            let h = history(&kept);
            let channel = h.combine().chi2_per_dof.expect("errors");
            let run = running_estimate(&[h]).chi2_per_dof.expect("errors");
            for got in [channel, run] {
                assert!(
                    (got / textbook - 1.0).abs() < 1e-12,
                    "{got} vs {textbook} at k = {k}"
                );
            }
        }
    }

    /// What the run's statistic has to keep saying: an iteration that missed a
    /// tenth of the integral and quotes a tenth of the others' error, and one
    /// that drew a far-out point and quotes an error as large as its shift. The
    /// pooled ratio reads the second as consistent, which is why the run's value
    /// is not that one.
    #[test]
    fn a_missed_region_and_a_spike_still_raise_the_run_chi2() {
        let run_chi2 = |kept: &[(f64, f64)]| {
            running_estimate(&[history(kept)])
                .chi2_per_dof
                .expect("errors")
        };
        let missed = [(1.0, 1e-4), (1.005, 1e-4), (0.9, 1e-6), (0.995, 1e-4)];
        assert!(run_chi2(&missed) > 20.0, "{}", run_chi2(&missed));
        let spike = [
            (1.0, 1e-4),
            (1.005, 1e-4),
            (1.5, 0.25),
            (0.995, 1e-4),
            (1.002, 1e-4),
        ];
        assert!(run_chi2(&spike) > 20.0, "{}", run_chi2(&spike));
        let pooled = history(&spike).combine().chi2_per_dof.expect("errors");
        assert!(pooled < 2.0, "{pooled}");
    }

    /// Two channels' kept iterations: the run-level χ²/dof is formed over each
    /// iteration's own total (integrals and variances summed over the channels)
    /// about the summed estimate, each residual over its own variance and the
    /// mean's at the median one; an iteration whose total quotes none is left
    /// out.
    #[test]
    fn the_run_chi2_tests_each_iterations_own_total() {
        let a = history(&[(1.0, 0.04), (1.1, 0.04), (0.9, 0.04), (1.0, 0.0)]);
        let b = history(&[(0.5, 0.0), (0.6, 0.01), (0.4, 0.02), (0.1, 0.0)]);
        let run = running_estimate(&[a, b]);
        assert!((run.integral - 1.4).abs() < 1e-15, "{}", run.integral);
        // Totals 1.5, 1.7 and 1.3 quoting 0.04, 0.05 and 0.06, and one of 1.1
        // that quotes none: the median is 0.05, a third of it the mean's.
        let expected = (0.01 / (0.04 / 3.0 + 0.05 / 3.0)
            + 0.09 / (0.05 / 3.0 + 0.05 / 3.0)
            + 0.01 / (0.06 / 3.0 + 0.05 / 3.0))
            / 3.0;
        let chi2 = run.chi2_per_dof.expect("three totals quote a variance");
        assert!(
            (chi2 / expected - 1.0).abs() < 1e-12,
            "{chi2} vs {expected}"
        );
    }

    /// Under the inverse-variance combination the reported estimate is not the
    /// mean of the iteration totals, and the statistic is about the reported
    /// estimate.
    #[test]
    fn the_run_chi2_is_about_the_reported_estimate_under_inverse_variance() {
        let weighted = |kept: &[(f64, f64)]| ChannelHistory {
            kept: kept.to_vec(),
            ..ChannelHistory::new(1.0, IterationCombination::InverseVariance)
        };
        let channels = [
            weighted(&[(1.0, 0.01), (2.0, 0.04), (1.5, 0.02)]),
            weighted(&[(0.3, 0.001), (0.6, 0.004), (0.5, 0.002)]),
        ];
        let run = running_estimate(&channels);
        let reported: f64 = channels.iter().map(|c| c.combine().integral).sum();
        assert_eq!(run.integral, reported);
        let totals = [(1.3, 0.011), (2.6, 0.044), (2.0, 0.022)];
        let mean_of_totals = totals.iter().map(|t| t.0).sum::<f64>() / 3.0;
        assert!(
            (reported - mean_of_totals).abs() > 0.1,
            "the construction does not separate the two centres"
        );
        let expected = totals
            .iter()
            .map(|&(i, v)| (i - reported).powi(2) / (v / 3.0 + 0.022 / 3.0))
            .sum::<f64>()
            / 3.0;
        let chi2 = run.chi2_per_dof.expect("three totals");
        assert!(
            (chi2 / expected - 1.0).abs() < 1e-12,
            "{chi2} vs {expected}"
        );
    }

    /// The per-iteration record accounts for the run: its kept totals average
    /// to the reported estimate, and its per-channel points and accepted points
    /// sum to the report's per-channel counts.
    #[test]
    fn the_iteration_record_accounts_for_the_run() {
        let integrand = toy(vec![0.0, 1.0, 3.0]);
        let (per_channel, total, report) = integrate_channels(
            &integrand,
            &integrand.alphas,
            &VegasConfig::new(0.5),
            IterationCombination::Unweighted,
            Budget::Fixed {
                neval: 6_000,
                niter: 5,
            },
            BlockAllocation::Neyman,
            11,
            &StopSignal::default(),
        );
        let records = &report.per_iteration;
        assert_eq!(records.len(), report.iterations);
        let kept: Vec<&IterationRecord> = records.iter().filter(|r| r.kept).collect();
        assert_eq!(kept.len(), report.kept_iterations);
        assert!(
            records.iter().take_while(|r| !r.kept).count() > 0,
            "no warm-up"
        );
        let mean = kept.iter().map(|r| r.integral).sum::<f64>() / kept.len() as f64;
        assert!(
            (mean / total.integral - 1.0).abs() < 1e-12,
            "{mean} vs {}",
            total.integral
        );
        let expected = chi2_per_dof_about(
            &kept
                .iter()
                .map(|r| (r.integral, r.std_dev * r.std_dev))
                .collect::<Vec<_>>(),
            total.integral,
        );
        let (got, want) = (total.chi2_per_dof.unwrap(), expected.unwrap());
        assert!((got / want - 1.0).abs() < 1e-12, "{got} vs {want}");
        assert_eq!(records.iter().map(|r| r.points).sum::<u64>(), report.points);
        for j in 0..3 {
            let drawn: u64 = records.iter().map(|r| r.channel_points[j] as u64).sum();
            let accepted: u64 = records.iter().map(|r| r.channel_accepted[j] as u64).sum();
            assert_eq!(drawn, report.channel_points[j], "channel {j}");
            assert_eq!(accepted, report.channel_accepted[j], "channel {j}");
            assert_eq!(
                records.last().unwrap().channel_points[j],
                per_channel[j].neval
            );
            assert_eq!(records[0].channel_floors[j], MIN_CHANNEL_NEVAL);
        }
        assert_eq!(
            records.last().unwrap().floor_bound_channels,
            report.floor_bound_channels
        );
    }

    /// A peak VEGAS adapts to, plus (when `spike`) a box of the same integral
    /// on `[0.9, 0.9 + 2·10⁻⁵)` that a trained grid concentrated on the peak
    /// all but never reaches. Each part integrates to one.
    struct MissedRegion {
        spike: bool,
    }

    const SPIKE_WIDTH: f64 = 2.0e-5;

    impl MissedRegion {
        fn value(&self, u: f64) -> f64 {
            let sigma = 0.01;
            let peak = (-(u - 0.2).powi(2) / (2.0 * sigma * sigma)).exp()
                / (sigma * (2.0 * std::f64::consts::PI).sqrt());
            let box_ = if self.spike && (0.9..0.9 + SPIKE_WIDTH).contains(&u) {
                1.0 / SPIKE_WIDTH
            } else {
                0.0
            };
            peak + box_
        }
    }

    impl ChannelIntegrand for MissedRegion {
        fn channel_count(&self) -> usize {
            1
        }
        fn channel_grid_ndim(&self, _channel: usize) -> usize {
            1
        }
        fn value_in_channel(&self, _channel: usize, u: &[f64]) -> f64 {
            self.value(u[0])
        }
    }

    /// A survey that samples `f` uniformly, as an α-survey on untrained grids
    /// samples its mixture: four iterations of `points` each.
    fn uniform_survey(f: &MissedRegion, points: usize) -> SurveyEstimate {
        let iterations = (0..4)
            .map(|it| {
                let mut stream = SubStream::new(5, 900 + it, 0);
                let (mut sum, mut sum_sq) = (0.0, 0.0);
                for _ in 0..points {
                    let w = f.value(stream.uniforms::<f64>(1)[0]);
                    sum += w;
                    sum_sq += w * w;
                }
                let n = points as f64;
                let mean = sum / n;
                SurveyIteration {
                    integral: mean,
                    std_dev: ((sum_sq / n - mean * mean).max(0.0) / n).sqrt(),
                    points,
                }
            })
            .collect();
        SurveyEstimate::pooled(iterations).expect("four iterations")
    }

    /// Trained grids that adapted to the peak and away from the spike report
    /// about half the integral with a small error; the survey, which drew
    /// uniformly, reached the spike and reads about all of it. The comparison
    /// flags the drop, and with the spike removed the two agree and it is
    /// silent.
    #[test]
    fn a_survey_flags_trained_grids_that_miss_a_region_it_sampled() {
        let trained = |f: &MissedRegion| {
            integrate_channels(
                f,
                &[1.0],
                &VegasConfig::new(1.5),
                IterationCombination::Unweighted,
                Budget::Fixed {
                    neval: 5_000,
                    niter: 6,
                },
                BlockAllocation::ByAlpha,
                3,
                &StopSignal::default(),
            )
            .1
        };

        let missed = MissedRegion { spike: true };
        let survey = uniform_survey(&missed, 250_000);
        let result = trained(&missed);
        assert!(
            (survey.integral - 2.0).abs() < 3.0 * survey.std_dev,
            "the survey did not reach the spike: {} ± {}",
            survey.integral,
            survey.std_dev
        );
        assert!(
            (result.integral - 1.0).abs() < 0.05,
            "the trained grids found the spike: {} ± {}",
            result.integral,
            result.std_dev
        );
        let pull = survey.pull(&result).expect("finite errors");
        assert!(survey.disagrees_with(&result), "pull {pull}");
        assert!(pull < -2.0, "pull {pull}");

        let clean = MissedRegion { spike: false };
        let survey = uniform_survey(&clean, 250_000);
        let result = trained(&clean);
        let pull = survey.pull(&result).expect("finite errors");
        assert!(!survey.disagrees_with(&result), "pull {pull}");
    }

    /// A per-iteration χ² factor, the comparison the spike test below is read
    /// against: χ²/dof over the iterations that measured a variance, each
    /// residual over that iteration's own σᵢ².
    fn chi2_scale(h: &ChannelHistory) -> f64 {
        let informative: Vec<(f64, f64)> =
            h.kept.iter().copied().filter(|&(_, v)| v > 0.0).collect();
        if informative.len() < 2 {
            return 1.0;
        }
        own_variance_chi2(&informative).max(1.0)
    }

    /// The relative error the stop reads, with `scale` as the per-channel factor.
    fn widened_rel(channels: &[ChannelHistory], scale: impl Fn(&ChannelHistory) -> f64) -> f64 {
        let (integral, variance) = channels.iter().fold((0.0, 0.0), |(i, v), c| {
            let r = c.combine();
            (i + r.integral, v + r.std_dev * r.std_dev * scale(c))
        });
        variance.sqrt() / integral
    }

    /// A single huge point in a small channel. Channel 0 carries the cross
    /// section and agrees with itself; channel 1 carries a thousandth of it, and
    /// in its third iteration one point lands far out in the tail: the iteration
    /// reads ten times the channel's integral and quotes an error of the same
    /// size, as one point of weight `w` among `n` does (`I ≈ σ ≈ w/n`).
    ///
    /// Against its own σᵢ that iteration is consistent, and every quiet
    /// iteration is ~1000/k of its own error bars from the mean the spike moved,
    /// so the χ² factor grows the channel's variance as k⁻⁴·10⁶ while its quoted
    /// variance falls as k⁻²: the χ²-scaled error never reaches the target in
    /// forty iterations. The pooled factor charges the channel the scatter the
    /// spike really adds to its mean, about its quoted error, and the run stops
    /// within a few iterations of the earliest stop its minimum allows.
    #[test]
    fn a_single_spike_holds_the_chi2_stop_and_not_the_pooled_one() {
        // A fixed list of standard-normal draws, so the quiet scatter is
        // consistent with the quoted errors and the test has no RNG to drift.
        const Z: [f64; 8] = [0.31, -1.12, 0.57, 1.46, -0.38, -0.84, 0.09, 0.73];
        let target_rel = 2.0e-3;
        let min_kept = 4;
        let max_kept = 40;
        let mut channels: Vec<ChannelHistory> = (0..2).map(|_| history(&[])).collect();
        let (mut chi2_stop, mut pooled_stop) = (None, None);
        for k in 0..max_kept {
            let z = Z[k % Z.len()];
            channels[0].kept.push((1.0 + 3.0e-3 * z, 9.0e-6));
            let spike = if k == 2 {
                (1.0e-3 + 1.0e-2, 1.0e-4)
            } else {
                (1.0e-3 * (1.0 + 1.0e-2 * Z[(k + 3) % Z.len()]), 1.0e-10)
            };
            channels[1].kept.push(spike);
            if k + 1 < min_kept {
                continue;
            }
            let chi2 = widened_rel(&channels, chi2_scale);
            let pooled = widened_rel(&channels, ChannelHistory::stop_scale);
            if chi2 <= target_rel && chi2_stop.is_none() {
                chi2_stop = Some(k + 1);
            }
            if pooled <= target_rel && pooled_stop.is_none() {
                pooled_stop = Some(k + 1);
            }
        }
        let chi2_final = widened_rel(&channels, chi2_scale);
        assert!(
            chi2_stop.is_none(),
            "the χ² rule stopped at {chi2_stop:?}: the spike did not hold it"
        );
        assert!(chi2_final > target_rel, "{chi2_final}");
        let stop = pooled_stop.expect("the pooled rule never stopped");
        assert!(stop <= 10, "the pooled rule stopped only at {stop}");
        // The spike channel's factor stays of order one: its scatter is what it
        // quotes, not the thousands the per-iteration χ² reads.
        assert!(
            channels[1].stop_scale() < 2.0 && chi2_scale(&channels[1]) > 100.0,
            "pooled {} vs χ² {}",
            channels[1].stop_scale(),
            chi2_scale(&channels[1])
        );
    }

    fn target(target_rel: f64, max_iters: usize, max_points: u64) -> Budget {
        Budget::Target {
            target_rel,
            neval: 1_000,
            min_iters: 6,
            max_iters,
            max_points,
        }
    }

    /// The target needs `k·(scaled/target)²` kept iterations, each priced at
    /// this iteration's points and rate; the caps leave `--max-iters` and as
    /// many iterations of this size as `--max-points` has room for, and a run
    /// they end stops at `scaled·√(k/(k + n))`.
    #[test]
    fn a_projection_scales_the_kept_iterations_by_the_squared_error_ratio() {
        let w = DEFAULT_WARMUP_ITERS;
        let (it, ip, ns) = (w + 2, 1_000_000, 50_000.0);
        let p = target(0.01, 1_000, u64::MAX)
            .projection(it, w, 0.08, 6_000_000, ip, ns)
            .expect("two kept iterations");
        assert_eq!(p.remaining, 2 * 64 - 2);
        assert!((p.seconds - 126.0 * 1.0e6 * 5.0e4 * 1e-9).abs() < 1e-9);
        assert!(!p.cap_hit);

        let p = target(0.01, it + 30, u64::MAX)
            .projection(it, w, 0.08, 6_000_000, ip, ns)
            .unwrap();
        assert!(p.cap_hit);
        assert_eq!(p.reachable, 30);
        assert!((p.rel_at_cap - 0.08 * (2.0_f64 / 32.0).sqrt()).abs() < 1e-15);

        // --max-points leaves room for ten more iterations of this size, not
        // eleven: the stop test is prospective.
        let points = 6_000_000;
        let p = target(0.01, 1_000, points + 10 * ip as u64 + ip as u64 / 2)
            .projection(it, w, 0.08, points, ip, ns)
            .unwrap();
        assert_eq!(p.reachable, 10);
        assert!(p.cap_hit);
    }

    /// A run already at its target before the stop rule's minimum is projected
    /// to that minimum; one the stop fires on, a fixed budget, a run with fewer
    /// than two kept iterations and an error that is not finite get none.
    #[test]
    fn a_projection_runs_to_the_earliest_stop_and_no_further() {
        let w = DEFAULT_WARMUP_ITERS;
        let b = target(0.01, 1_000, u64::MAX);
        let p = b.projection(w + 2, w, 0.005, 0, 1_000, 1.0).unwrap();
        assert_eq!(p.remaining, 6 - (w + 2));
        assert!(!p.cap_hit);
        assert_eq!(b.projection(6, w, 0.005, 0, 1_000, 1.0), None);
        assert_eq!(b.projection(w + 1, w, 0.5, 0, 1_000, 1.0), None);
        assert_eq!(b.projection(w + 2, w, f64::INFINITY, 0, 1_000, 1.0), None);
        let fixed = Budget::Fixed {
            neval: 1_000,
            niter: 10,
        };
        assert_eq!(fixed.projection(w + 2, w, 0.5, 0, 1_000, 1.0), None);
        // Just above the target still needs an iteration.
        let p = b.projection(8, w, 0.010_000_1, 0, 1_000, 1.0).unwrap();
        assert_eq!(p.remaining, 1);
    }

    /// End to end on an integrand whose iterations do not improve (each
    /// iteration's error is the same, so the mean's falls as `1/√k`): the first
    /// projection lands within a factor of two of where the run stops, its wall
    /// time is that many iterations at the projecting iteration's points and
    /// rate, and a run capped short of the target says so before it ends.
    ///
    /// The factor of two is the first projection's own scatter, not slack: it
    /// reads the widened error of two kept iterations, whose consistency factor
    /// is a one-degree-of-freedom χ². Over seeds 0–199 of this run the
    /// iterations actually run over those projected had median 1.00, 10th and
    /// 90th percentiles 0.44 and 1.35, and range 0.11–1.94: an early
    /// projection overstates more often than it understates, and later ones,
    /// refreshed every kept iteration, close in.
    #[test]
    fn a_target_run_projects_where_its_error_will_meet_the_target() {
        let run = |max_iters: usize, seed: u64| {
            integrate_channels(
                &Comb { width: 0.3 },
                &[1.0],
                &VegasConfig::new(1.5),
                IterationCombination::Unweighted,
                Budget::Target {
                    target_rel: 0.008,
                    neval: 2_000,
                    min_iters: 6,
                    max_iters,
                    max_points: u64::MAX,
                },
                BlockAllocation::ByAlpha,
                seed,
                &StopSignal::default(),
            )
            .2
        };
        let report = run(200, 0x5EED);
        let pilot = report.pilot.as_ref().expect("a two-stage run");
        assert_eq!(pilot.stop, StopReason::TargetMet);
        let at = DEFAULT_WARMUP_ITERS + 2;
        let projected = report.projected_iterations.expect("two kept iterations");
        // The projection is the pilot's: it is the pilot the stop rule ends.
        let actual = report.pilot.expect("a two-stage run").iterations - at;
        let ratio = actual as f64 / projected as f64;
        assert!(
            (0.5..=2.0).contains(&ratio),
            "projected {projected} more iterations, ran {actual}"
        );
        let r = &report.per_iteration[at - 1];
        let want = projected as f64 * r.points as f64 * r.ns_per_eval * 1e-9;
        let got = report.projected_wall_s.unwrap();
        assert!((got / want - 1.0).abs() < 1e-12, "{got} against {want}");
        assert_eq!(report.projected_cap_hit, Some(false));

        let capped = run(at + 2, 0x5EED);
        assert_eq!(capped.stop, StopReason::MaxIters);
        assert_eq!(capped.projected_cap_hit, Some(true));

        // A first projection that overstates (this seed's is 78 more iterations
        // against the 18 it runs) can warn of a cap the run then finishes
        // inside: the field records that a projection hit the cap, not only
        // the last one.
        let warned = run(at + 40, 18);
        assert_eq!(warned.stop, StopReason::TargetMet);
        assert!(warned.projected_iterations.unwrap() > 40);
        assert_eq!(warned.projected_cap_hit, Some(true));

        let fixed = integrate_channels(
            &Comb { width: 0.3 },
            &[1.0],
            &VegasConfig::new(1.5),
            IterationCombination::Unweighted,
            Budget::Fixed {
                neval: 2_000,
                niter: 6,
            },
            BlockAllocation::ByAlpha,
            1,
            &StopSignal::default(),
        )
        .2;
        assert_eq!(fixed.projected_wall_s, None);
        assert_eq!(fixed.projected_cap_hit, None);
    }

    /// The budget driver runs over any adaptive sampler, not only a VEGAS grid.
    /// Over the uniform sampler each channel's term is the plain Monte Carlo
    /// mean of its integrand, and the terms sum to the integral within the
    /// quoted error. Every sampler comes back as it went in, since there is
    /// nothing to learn.
    #[test]
    fn the_budget_driver_integrates_over_the_uniform_sampler() {
        struct Poly {
            alphas: Vec<f64>,
        }
        impl ChannelIntegrand for Poly {
            fn channel_count(&self) -> usize {
                self.alphas.len()
            }
            fn channel_grid_ndim(&self, _channel: usize) -> usize {
                2
            }
            fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
                self.alphas[channel] * (3.0 * u[0] * u[0] + u[1])
            }
        }
        let alphas = vec![0.5, 0.3, 0.2];
        let integ = Poly {
            alphas: alphas.clone(),
        };
        let (channels, total, _) = integrate_channels_guarded(
            &integ,
            &alphas,
            vec![UniformSampler::new(2); 3],
            IterationCombination::Unweighted,
            Budget::Fixed {
                neval: 20_000,
                niter: 4,
            },
            BlockAllocation::ByAlpha,
            0x0F1A7,
            &StopSignal::default(),
            MIN_REFINE_ACCEPTED,
        );
        assert!(total.std_dev > 0.0);
        let pull = (total.integral - 1.5) / total.std_dev;
        assert!(pull.abs() < 5.0, "{total:?}: pull {pull}");
        for c in &channels {
            assert_eq!(c.grid, UniformSampler::new(2));
        }
    }

    /// The refinement guard: [`integrate_channels`] is the guarded run at
    /// [`MIN_REFINE_ACCEPTED`], bit for bit; at 0 every channel refines; at a
    /// threshold no channel reaches, every grid ends as it began; and
    /// at one between, the channel that accepts nearly every point is reshaped
    /// while the spike channels, which accept a point or two an iteration, keep
    /// the grid they started with.
    #[test]
    fn a_channel_below_the_refinement_guard_keeps_its_grid() {
        let channels = 6;
        let epsilon = 1.0e-3;
        let mut alphas = vec![epsilon; channels];
        alphas[0] = 1.0 - epsilon * (channels - 1) as f64;
        let integ = SparseTail {
            alphas: alphas.clone(),
            width: 6.0e-4,
        };
        let budget = Budget::Fixed {
            neval: 8_000,
            niter: 4,
        };
        let run = |min_refine: usize| {
            integrate_channels_guarded(
                &integ,
                &alphas,
                vegas_grids(&integ, alphas.len(), &VegasConfig::new(1.5)),
                IterationCombination::Unweighted,
                budget,
                BlockAllocation::ByAlpha,
                0x6A1D,
                &StopSignal::default(),
                min_refine,
            )
        };
        let bytes = |g: &VegasGrid| bincode::serialize(g).expect("a grid serializes");
        let fresh = bytes(
            &VegasGrid::new(2, VEGAS_NBINS, 1.5).with_rule(crate::vegas::GridRule::default()),
        );

        let (guarded, total, _) = run(MIN_REFINE_ACCEPTED);
        let (plain, plain_total, _) = integrate_channels(
            &integ,
            &alphas,
            &VegasConfig::new(1.5),
            IterationCombination::Unweighted,
            budget,
            BlockAllocation::ByAlpha,
            0x6A1D,
            &StopSignal::default(),
        );
        assert_eq!(total.integral.to_bits(), plain_total.integral.to_bits());
        for (a, b) in guarded.iter().zip(&plain) {
            assert_eq!(bytes(&a.grid), bytes(&b.grid));
        }

        let (unguarded, _, _) = run(0);
        assert!(unguarded.iter().all(|c| bytes(&c.grid) != fresh));

        let (frozen, _, _) = run(usize::MAX);
        assert!(frozen.iter().all(|c| bytes(&c.grid) == fresh));

        let (split, _, report) = run(50);
        assert!(report.per_iteration.iter().all(|r| {
            r.channel_accepted[0] >= 50 && r.channel_accepted[1..].iter().all(|&a| a < 50)
        }));
        assert_ne!(bytes(&split[0].grid), fresh, "channel 0 refines");
        for c in &split[1..] {
            assert_eq!(bytes(&c.grid), fresh, "a spike channel keeps its grid");
        }
    }

    /// A convergence run's minimum wall time is its second iteration's points,
    /// as the run then drew them, times the iterations its stop rule still
    /// required after the first, times the first iteration's cost per point;
    /// and the run reports the first iteration that met its target. A fixed
    /// budget reports neither.
    #[test]
    fn a_target_run_reports_the_minimum_wall_its_stop_rule_implies() {
        let channels = 40;
        let epsilon = 1.0e-5;
        let mut alphas = vec![epsilon; channels];
        alphas[0] = 1.0 - epsilon * (channels - 1) as f64;
        let integ = SparseTail {
            alphas: alphas.clone(),
            width: 6.0e-4,
        };
        let min_iters = 6;
        let run = |budget: Budget| {
            integrate_channels(
                &integ,
                &alphas,
                &VegasConfig::new(1.5),
                IterationCombination::Unweighted,
                budget,
                BlockAllocation::ByAlpha,
                0xC0FFEE,
                &StopSignal::default(),
            )
            .2
        };
        let report = run(Budget::Target {
            target_rel: 0.5,
            neval: 4_000,
            min_iters,
            max_iters: 40,
            max_points: 200_000_000,
        });
        assert_eq!(report.stop, StopReason::TargetMet);
        // A target this loose is met as soon as any iteration is kept, so the
        // stop rule's minimum is what ended the pilot; the reported stage then
        // ran the pilot's kept iterations again.
        let pilot = report.pilot.expect("a two-stage run");
        assert_eq!(pilot.iterations, min_iters);
        assert_eq!(report.iterations, min_iters + report.kept_iterations);
        let first = report.first_iteration_below_target.expect("met");
        assert!(first < min_iters, "first below target at {first}");
        let records = &report.per_iteration;
        let next_points = records[1].points as f64;
        let earliest = min_iters.max(DEFAULT_WARMUP_ITERS + 2);
        let want = next_points * (earliest - 1) as f64 * records[0].ns_per_eval * 1e-9;
        let got = report.min_wall_s_lower_bound.expect("a convergence run");
        assert!((got / want - 1.0).abs() < 1e-12, "{got} against {want}");
        // The floor, not the request, set the iteration's size here.
        assert!(records[1].points > 4_000);

        let fixed = run(Budget::Fixed {
            neval: 4_000,
            niter: 4,
        });
        assert_eq!(fixed.min_wall_s_lower_bound, None);
        assert_eq!(fixed.first_iteration_below_target, None);
    }

    /// End to end on a split wide enough to produce the degenerate iterations by
    /// itself: zero-variance kept iterations occur, every reported χ²/dof — each
    /// channel's and the run's — is finite rather than the overflow a floored
    /// variance gave, and the stopping test reads a finite number and the run
    /// reaches the accuracy it was asked for instead of burning its cap.
    #[test]
    fn a_wide_split_with_empty_iterations_still_converges() {
        let channels = 40;
        let epsilon = 1.0e-5;
        let mut alphas = vec![epsilon; channels];
        alphas[0] = 1.0 - epsilon * (channels - 1) as f64;
        let integ = SparseTail {
            alphas: alphas.clone(),
            width: 6.0e-4,
        };
        let target_rel = 5.0e-3;
        let (per_channel, total, report) = integrate_channels(
            &integ,
            &alphas,
            &VegasConfig::new(1.5),
            IterationCombination::Unweighted,
            Budget::Target {
                target_rel,
                neval: 4_000,
                min_iters: 6,
                max_iters: 40,
                max_points: 200_000_000,
            },
            BlockAllocation::ByAlpha,
            0xC0FFEE,
            &StopSignal::default(),
        );
        assert!(
            report.zero_variance_iterations > 0,
            "no channel produced the degenerate iterations this test exists for"
        );
        let worst = per_channel
            .iter()
            .filter_map(|c| c.result.chi2_per_dof)
            .fold(0.0_f64, f64::max);
        assert!(worst < 10.0, "a channel's χ²/dof is {worst}");
        let run = total.chi2_per_dof.expect("kept iterations quote variances");
        assert!(run.is_finite() && run < 10.0, "run χ²/dof {run}");
        assert_eq!(report.stop, StopReason::TargetMet);
        assert!(
            report.scaled_rel.is_finite() && report.scaled_rel <= target_rel,
            "stopped at scaled rel {}",
            report.scaled_rel
        );
        assert!(report.achieved_rel <= report.scaled_rel);
        let pull = (total.integral - 1.5).abs() / total.std_dev;
        assert!(pull < 5.0, "σ = {} ± {}", total.integral, total.std_dev);
    }

    /// The stop reads the error widened by the iterations' own scatter, not the
    /// one the mean quotes: on a channel whose iterations disagree far beyond
    /// their quoted errors, a run whose quoted error met the target from the
    /// start never stops on it.
    ///
    /// The integrand is constant within an iteration and alternates between
    /// `1.5·(1 ± 0.05)` from one iteration to the next, so every iteration
    /// quotes only the small variance the grid's own Jacobian gives a constant,
    /// while the iterations scatter by 5% about their mean. The quoted error is
    /// therefore far under the target and the widened one far over it for every
    /// iteration the budget allows.
    #[test]
    fn the_stop_reads_the_widened_error_and_not_the_quoted_one() {
        use std::sync::atomic::AtomicUsize;

        struct Alternating {
            calls: AtomicUsize,
            per_iteration: usize,
        }
        impl ChannelIntegrand for Alternating {
            fn channel_count(&self) -> usize {
                1
            }
            fn channel_grid_ndim(&self, _channel: usize) -> usize {
                1
            }
            fn value_in_channel(&self, _channel: usize, _u: &[f64]) -> f64 {
                // Every point of iteration `k` is drawn before any of `k + 1`, so
                // the call count names the iteration whatever the scheduling.
                let k = self.calls.fetch_add(1, Ordering::Relaxed) / self.per_iteration;
                if k.is_multiple_of(2) {
                    1.5 * 1.05
                } else {
                    1.5 * 0.95
                }
            }
        }

        let neval = 4_000;
        let integ = Alternating {
            calls: AtomicUsize::new(0),
            per_iteration: neval,
        };
        let target_rel = 2.0e-3;
        let max_iters = 12;
        let (_, total, report) = integrate_channels(
            &integ,
            &[1.0],
            &VegasConfig::new(1.5),
            IterationCombination::Unweighted,
            Budget::Target {
                target_rel,
                neval,
                min_iters: 4,
                max_iters,
                max_points: u64::MAX,
            },
            BlockAllocation::ByAlpha,
            0x5CA1E,
            &StopSignal::default(),
        );
        assert_eq!(report.pilot.expect("a two-stage run").iterations, max_iters);
        assert_eq!(
            report.stop,
            StopReason::MaxIters,
            "stopped on {:.3e} quoted, {:.3e} widened",
            report.achieved_rel,
            report.scaled_rel
        );
        // The premise: the quoted error alone would have stopped the run.
        assert!(
            report.achieved_rel <= target_rel,
            "quoted rel {:.3e} is not under the target",
            report.achieved_rel
        );
        assert!(
            report.scaled_rel > target_rel,
            "widened rel {:.3e} is under the target",
            report.scaled_rel
        );
        assert!((total.integral / 1.5 - 1.0).abs() < 0.05, "{total:?}");
    }

    /// The VEGAS totals a display divides by, on a run under a convergence
    /// target: the bar has to track the distance to the *target*, not to the
    /// iteration cap the run would give up at — against the cap a converging
    /// run finishes with the bar a few percent full. Warm-up iterations carry
    /// no estimate to project from, so their extent is absent; every projected
    /// total stays within [done, max_iters] and above the earliest iteration
    /// the stop may fire at; and δ ≤ target pins the projection at the current
    /// iteration, so meeting the target is exactly a full bar.
    #[test]
    fn the_progress_total_projects_the_convergence_target() {
        use std::sync::{Arc, Mutex};

        use tracing::field::{Field, Visit};
        use tracing::span::{Attributes, Id, Record};
        use tracing::{Event, Metadata, Subscriber};

        #[derive(Default)]
        struct Fields {
            stage: Option<String>,
            done: Option<u64>,
            total: Option<u64>,
            sigma: Option<f64>,
        }

        impl Visit for Fields {
            fn record_str(&mut self, field: &Field, value: &str) {
                if field.name() == "stage" {
                    self.stage = Some(value.to_string());
                }
            }
            fn record_u64(&mut self, field: &Field, value: u64) {
                match field.name() {
                    "done" => self.done = Some(value),
                    "total" => self.total = Some(value),
                    _ => {}
                }
            }
            fn record_f64(&mut self, field: &Field, value: f64) {
                if field.name() == "sigma" {
                    self.sigma = Some(value);
                }
            }
            fn record_debug(&mut self, _field: &Field, _value: &dyn std::fmt::Debug) {}
        }

        /// `(done, total, sigma)` from one `vegas_iteration` event.
        type VegasEvent = (u64, Option<u64>, f64);

        /// Keeps every `vegas_iteration` event — the ones that carry an
        /// estimate field — and nothing else.
        #[derive(Clone, Default)]
        struct Capture(Arc<Mutex<Vec<VegasEvent>>>);

        impl Subscriber for Capture {
            fn enabled(&self, meta: &Metadata<'_>) -> bool {
                meta.target() == crate::progress::TARGET
            }
            fn new_span(&self, _: &Attributes<'_>) -> Id {
                Id::from_u64(1)
            }
            fn record(&self, _: &Id, _: &Record<'_>) {}
            fn record_follows_from(&self, _: &Id, _: &Id) {}
            fn event(&self, event: &Event<'_>) {
                let mut fields = Fields::default();
                event.record(&mut fields);
                if fields.stage.as_deref() != Some(crate::progress::stage::VEGAS) {
                    return;
                }
                if let (Some(done), Some(sigma)) = (fields.done, fields.sigma) {
                    self.0
                        .lock()
                        .expect("capture")
                        .push((done, fields.total, sigma));
                }
            }
            fn enter(&self, _: &Id) {}
            fn exit(&self, _: &Id) {}
        }

        let integ = toy(vec![1.0, 0.3, 0.0, 0.0]);
        let target_rel = 2.0e-3;
        let min_iters = 6;
        let max_iters = 200;
        let capture = Capture::default();
        let (_per_channel, _total, report) =
            tracing::subscriber::with_default(capture.clone(), || {
                // `tracing` caches each callsite's interest process-wide from
                // whichever thread hits it first — under a parallel test run
                // that is usually a test with no subscriber at all, which
                // stamps the progress callsites `never` and this capture is
                // skipped before `enabled` is consulted. Hit the callsite from
                // this thread (registering it against this subscriber if it is
                // new), then rebuild the cache (healing it if it was already
                // stamped). The primer carries `done = 0`, which no real
                // iteration does, and is filtered out below.
                crate::progress::vegas_iteration(0, None, 0.0, 0.0, None);
                tracing::callsite::rebuild_interest_cache();
                integrate_channels(
                    &integ,
                    &integ.alphas.clone(),
                    &VegasConfig::new(1.5),
                    IterationCombination::Unweighted,
                    Budget::Target {
                        target_rel,
                        neval: 20_000,
                        min_iters,
                        max_iters,
                        max_points: 200_000_000,
                    },
                    BlockAllocation::Neyman,
                    0x5EED_7,
                    &StopSignal::default(),
                )
            });
        assert_eq!(report.stop, StopReason::TargetMet);

        let events: Vec<VegasEvent> = capture
            .0
            .lock()
            .expect("capture")
            .iter()
            .copied()
            .filter(|&(done, ..)| done > 0)
            .collect();
        assert_eq!(events.len(), report.iterations, "one event per iteration");
        let stop_floor = min_iters.max(DEFAULT_WARMUP_ITERS + 2) as u64;
        for &(done, total, sigma) in &events {
            if sigma == 0.0 {
                // A warm-up iteration: nothing to project from.
                assert_eq!(
                    total, None,
                    "iteration {done} projected without an estimate"
                );
            } else {
                let total = total.expect("a projected total once an estimate exists");
                assert!(
                    (done..=max_iters as u64).contains(&total),
                    "iteration {done} projected {total}"
                );
                assert!(
                    total >= stop_floor.min(max_iters as u64),
                    "iteration {done} projected {total}, below the earliest possible stop \
                     {stop_floor}"
                );
            }
        }
        let &(done, total, _) = events.last().expect("a converged run has iterations");
        assert_eq!(
            total,
            Some(done),
            "meeting the target must read as a full bar"
        );
    }

    #[test]
    fn neyman_allocation_is_proportional_when_nothing_binds() {
        let n = neyman_allocation(&[1.0, 2.0, 5.0], 8_000, &[100; 3]);
        assert_eq!(n, vec![1_000, 2_000, 5_000]);
    }

    /// The guardrail, on the profile that attacks it: one channel carrying every
    /// bit of the variance and the rest measuring exactly zero, which is what the
    /// proportional rule would hand nothing at all.
    #[test]
    fn neyman_allocation_floors_a_zero_variance_channel() {
        let floor = MIN_CHANNEL_NEVAL;
        let sd = vec![1.0e9, 0.0, 0.0, 0.0, 0.0, 0.0];
        let n = neyman_allocation(&sd, 100_000, &vec![floor; sd.len()]);
        for (j, &n_j) in n.iter().enumerate() {
            assert!(n_j >= floor, "channel {j} got {n_j} < floor {floor}");
        }
        assert_eq!(n[0], 100_000 - 5 * floor);
        assert_eq!(&n[1..], &[floor; 5]);
        // Nothing was conjured: the split spends the budget it was given.
        assert_eq!(n.iter().sum::<usize>(), 100_000);
    }

    /// A budget too small to floor every channel raises the total rather than
    /// starving one: coverage outranks the budget.
    #[test]
    fn neyman_allocation_never_starves_below_the_floor() {
        let n = neyman_allocation(&[1.0, 0.0, 0.0], 100, &[MIN_CHANNEL_NEVAL; 3]);
        assert_eq!(n, vec![MIN_CHANNEL_NEVAL; 3]);
    }

    /// A NaN standard deviation (a channel that saw no non-zero point at all)
    /// is not allowed to swallow or to starve the split.
    #[test]
    fn neyman_allocation_survives_a_degenerate_estimate() {
        let n = neyman_allocation(&[f64::NAN, 3.0, 1.0], 10_000, &[MIN_CHANNEL_NEVAL; 3]);
        for (j, &n_j) in n.iter().enumerate() {
            assert!(n_j >= MIN_CHANNEL_NEVAL, "channel {j} got {n_j}");
        }
        assert!(
            n[1] > n[2],
            "the measurable channels still split by their sd"
        );
    }

    /// The floor's own arithmetic: what a channel must draw for
    /// [`MIN_CHANNEL_NEVAL`] of its points to survive the cuts.
    #[test]
    fn the_floor_is_denominated_in_accepted_points() {
        let cap = MIN_CHANNEL_NEVAL * MAX_FLOOR_ACCEPTANCE_SCALE;
        // Cold start: nothing measured, so the floor is the uncorrected one.
        assert_eq!(floor_for_acceptance(None), MIN_CHANNEL_NEVAL);
        // A channel the cuts never reject needs no correction.
        assert_eq!(floor_for_acceptance(Some(1.0)), MIN_CHANNEL_NEVAL);
        // Half the draws through the cuts costs twice the draws.
        assert_eq!(floor_for_acceptance(Some(0.5)), 2 * MIN_CHANNEL_NEVAL);
        // Below the cap's acceptance the ask is held, and said to be held.
        let starved = 0.5 / MAX_FLOOR_ACCEPTANCE_SCALE as f64;
        assert_eq!(floor_for_acceptance(Some(starved)), cap);
        assert!(floor_is_capped(Some(starved)));
        assert!(!floor_is_capped(Some(1.0)));
        assert!(!floor_is_capped(None));
        // A channel that has accepted nothing has a measurement, not a missing
        // one: no finite allocation buys it coverage, so it gets the cap.
        assert_eq!(floor_for_acceptance(Some(0.0)), cap);
        assert!(floor_is_capped(Some(0.0)));
        // A degenerate estimate cannot conjure an unbounded allocation.
        assert_eq!(floor_for_acceptance(Some(f64::NAN)), cap);
    }

    /// Floors are per channel because acceptances are, and the Neyman split
    /// honours each channel's own.
    #[test]
    fn neyman_allocation_honours_a_per_channel_floor() {
        let floors = [512, 2_048, 1_024];
        let n = neyman_allocation(&[1.0e9, 0.0, 0.0], 100_000, &floors);
        assert_eq!(&n[1..], &floors[1..]);
        assert_eq!(n[0], 100_000 - floors[1] - floors[2]);
        assert_eq!(n.iter().sum::<usize>(), 100_000);
    }

    /// The promise, end to end: on an integrand whose minor channels accept a
    /// known fraction of their draws, a floored channel comes back with
    /// [`MIN_CHANNEL_NEVAL`] points that survived the cuts — not 512 draws of
    /// which most were rejected.
    ///
    /// The grids are frozen (`vegas_alpha = 0`) so the acceptance is the
    /// integrand's `width` and nothing else: a refining grid moves its own
    /// acceptance around, and what is under test here is the floor rule rather
    /// than VEGAS's dynamics on a step function.
    ///
    /// The count is binomial about the floor, so the bound is set several
    /// standard deviations below it: what it has to separate is 512 accepted
    /// points from the `512 × width` the uncorrected floor delivers, and those
    /// two are far apart.
    #[test]
    fn a_floored_channel_gathers_its_accepted_points() {
        let width = 0.5;
        let channels = 8;
        let epsilon = 1.0e-4;
        let mut alphas = vec![epsilon; channels];
        alphas[0] = 1.0 - epsilon * (channels - 1) as f64;
        let integ = SparseTail {
            alphas: alphas.clone(),
            width,
        };
        let (_, _, report) = integrate_channels(
            &integ,
            &alphas,
            &VegasConfig::new(0.0),
            IterationCombination::Unweighted,
            Budget::Fixed {
                neval: 4_000,
                niter: 6,
            },
            BlockAllocation::ByAlpha,
            0xF100,
            &StopSignal::default(),
        );
        assert_eq!(
            report.floor_capped_channels, 0,
            "this integrand accepts exactly the cap's acceptance, so nothing is capped"
        );
        assert_eq!(
            report.min_channel_neval, MIN_CHANNEL_NEVAL,
            "the first iteration is the cold start and draws the uncorrected floor"
        );
        let uncorrected = (MIN_CHANNEL_NEVAL as f64 * width) as usize;
        assert!(
            report.min_channel_accepted > 3 * uncorrected / 2,
            "the worst channel gathered {} accepted points an iteration; the uncorrected \
             floor would have delivered about {uncorrected}",
            report.min_channel_accepted,
        );
        assert!(
            report.min_channel_accepted as f64 > 0.8 * MIN_CHANNEL_NEVAL as f64,
            "the floor promises {MIN_CHANNEL_NEVAL} accepted points and delivered {}",
            report.min_channel_accepted,
        );
    }

    /// Where acceptance is below what the cap can pay for, the spend stops rising
    /// and the run records that the promise is not being kept — the alternative
    /// being an allocation that grows without bound as acceptance falls.
    #[test]
    fn the_cap_bounds_what_a_starved_channel_costs() {
        let channels = 8;
        let epsilon = 1.0e-4;
        let mut alphas = vec![epsilon; channels];
        alphas[0] = 1.0 - epsilon * (channels - 1) as f64;
        // Frozen grids again, so the acceptance under test is the integrand's.
        let integ = SparseTail {
            alphas: alphas.clone(),
            width: 1.0e-2,
        };
        let (_, _, report) = integrate_channels(
            &integ,
            &alphas,
            &VegasConfig::new(0.0),
            IterationCombination::Unweighted,
            Budget::Fixed {
                neval: 4_000,
                niter: 6,
            },
            BlockAllocation::ByAlpha,
            0xF101,
            &StopSignal::default(),
        );
        let cap = MIN_CHANNEL_NEVAL * MAX_FLOOR_ACCEPTANCE_SCALE;
        assert_eq!(
            report.floor_capped_channels,
            channels - 1,
            "every spike channel accepts 1% of its draws and should be capped"
        );
        assert!(
            report.points_per_iteration <= alphas.len() * cap + 4_000,
            "an iteration spent {} against the cap's bound",
            report.points_per_iteration
        );
        assert!(
            report.min_channel_accepted < MIN_CHANNEL_NEVAL,
            "at 1% acceptance the cap cannot buy the floor's coverage, and the run \
             should not pretend it did: {} accepted",
            report.min_channel_accepted
        );
    }

    /// Many low-acceptance channels whose raised floors outweigh the uncorrected
    /// budget, beside one channel carrying most of `α`: the profile of a
    /// mixed-multiplicity card, whose hundreds of two-jet channels sit at the
    /// floor beside four zero-jet ones. The acceptance correction raises every
    /// minor floor to ~1700 points, which together exceed the whole uncorrected
    /// iteration, so a Neyman re-split handed that total would leave the major
    /// channel at its own floor. Handed what the α split spends, it spends the
    /// same points and keeps the major channel's share.
    #[test]
    fn a_neyman_split_spends_what_the_alpha_split_spends_past_raised_floors() {
        let minors = 40;
        let mut alphas = vec![0.1 / minors as f64; minors + 1];
        alphas[0] = 0.9;
        let integ = SparseTail {
            alphas: alphas.clone(),
            width: 0.3,
        };
        let run = |a| {
            integrate_channels(
                &integ,
                &alphas,
                &VegasConfig::new(0.0),
                IterationCombination::Unweighted,
                Budget::Fixed {
                    neval: 40_000,
                    niter: 4,
                },
                a,
                0x0E1A,
                &StopSignal::default(),
            )
            .2
        };
        let by_alpha = run(BlockAllocation::ByAlpha);
        let neyman = run(BlockAllocation::Neyman);
        assert_eq!(
            by_alpha.floor_bound_channels, minors,
            "every minor channel is floor-bound"
        );
        assert!(
            neyman.points.abs_diff(by_alpha.points) <= alphas.len() as u64,
            "the two rules spent different budgets: {} vs {}",
            neyman.points,
            by_alpha.points
        );
        assert!(
            neyman.channel_points[0] + alphas.len() as u64 >= by_alpha.channel_points[0],
            "the major channel drew {} points under Neyman against {} by α",
            neyman.channel_points[0],
            by_alpha.channel_points[0]
        );
    }

    /// End to end: with the variance concentrated in one channel, the Neyman rule
    /// pours the budget into it — and every other channel still draws its floor,
    /// every iteration, for the whole run.
    #[test]
    fn convergence_run_keeps_every_channel_above_the_floor() {
        let integ = toy(vec![1.0, 0.0, 0.0, 0.0]);
        let budget = Budget::Target {
            target_rel: 1.0e-3,
            neval: 40_000,
            min_iters: 4,
            max_iters: 40,
            max_points: 20_000_000,
        };
        let (per_channel, _total, report) = integrate_channels(
            &integ,
            &integ.alphas.clone(),
            &VegasConfig::new(1.5),
            IterationCombination::Unweighted,
            budget,
            BlockAllocation::Neyman,
            0x1234,
            &StopSignal::default(),
        );
        assert!(
            report.min_channel_neval >= MIN_CHANNEL_NEVAL,
            "some channel was allocated {} points in some iteration, below the floor {}",
            report.min_channel_neval,
            MIN_CHANNEL_NEVAL
        );
        // And cumulatively too, which is the weaker statement but the one a
        // caller reading the report will look at first.
        for (j, points) in report.channel_points.iter().enumerate() {
            assert!(
                *points >= MIN_CHANNEL_NEVAL as u64 * report.iterations as u64,
                "channel {j} drew {points} over {} iterations",
                report.iterations
            );
        }
        assert!(
            per_channel[0].neval > per_channel[1].neval,
            "the variance-carrying channel should have been fed: {} vs {}",
            per_channel[0].neval,
            per_channel[1].neval
        );
    }

    /// A target budget stops on the accuracy it was asked for, no earlier than
    /// `min_iters`, and the estimate it stops on covers the known integral.
    #[test]
    fn convergence_run_stops_at_its_target() {
        let integ = toy(vec![1.0, 0.3, 0.0, 0.0]);
        let target_rel = 2.0e-3;
        let (_per_channel, total, report) = integrate_channels(
            &integ,
            &integ.alphas.clone(),
            &VegasConfig::new(1.5),
            IterationCombination::Unweighted,
            Budget::Target {
                target_rel,
                neval: 20_000,
                min_iters: 6,
                max_iters: 200,
                max_points: 200_000_000,
            },
            BlockAllocation::Neyman,
            0xBEEF,
            &StopSignal::default(),
        );
        assert_eq!(report.stop, StopReason::TargetMet);
        assert!(
            report.iterations >= 6,
            "stopped after {}",
            report.iterations
        );
        assert!(
            report.scaled_rel <= target_rel,
            "stopped at scaled rel {} above the target {target_rel}",
            report.scaled_rel
        );
        // The scale factor only ever widens the bar it is applied to.
        assert!(report.achieved_rel <= report.scaled_rel);
        let pull = (total.integral - 1.5).abs() / total.std_dev;
        assert!(pull < 5.0, "σ = {} ± {}", total.integral, total.std_dev);
    }

    /// A single channel `cos 2πu₀ + ε`: σ = ε, near zero against
    /// `∫|f| ≈ 2/π`.
    struct NearlyCancelling {
        epsilon: f64,
    }

    impl ChannelIntegrand for NearlyCancelling {
        fn channel_count(&self) -> usize {
            1
        }
        fn channel_grid_ndim(&self, _channel: usize) -> usize {
            1
        }
        fn value_in_channel(&self, _channel: usize, u: &[f64]) -> f64 {
            (std::f64::consts::TAU * u[0]).cos() + self.epsilon
        }
    }

    /// A signed integrand whose σ is a thousandth of its modulus meets a 1%
    /// target, which it reaches relative to `Σ|w|`: relative to `|σ|` its error
    /// is a thousand times larger and falls short of the target at every
    /// budget the caps allow, which is how a run on an interference-only card
    /// used to iterate to its wall limit.
    #[test]
    fn a_signed_integrand_near_zero_meets_a_target_relative_to_its_modulus() {
        let target_rel = 0.01;
        let epsilon = 1e-3;
        let (_c, total, report) = integrate_channels(
            &NearlyCancelling { epsilon },
            &[1.0],
            &VegasConfig::new(1.5),
            IterationCombination::Unweighted,
            Budget::Target {
                target_rel,
                neval: 4_000,
                min_iters: 6,
                max_iters: 200,
                max_points: u64::MAX,
            },
            BlockAllocation::ByAlpha,
            0x5167_ED,
            &StopSignal::default(),
        );
        assert_eq!(report.stop, StopReason::TargetMet, "{report:?}");
        assert!(report.scaled_rel <= target_rel);
        let modulus = 2.0 / std::f64::consts::PI;
        assert!(
            (report.sigma_abs / modulus - 1.0).abs() < 0.05,
            "Σ|w| = {} against {modulus}",
            report.sigma_abs
        );
        // What the stop would have read against |σ|: the same widened error,
        // relative to σ itself.
        let against_sigma = report.scaled_rel * report.sigma_abs / total.integral.abs();
        assert!(
            against_sigma > 10.0 * target_rel,
            "relative to |σ| the error is {against_sigma}"
        );
        assert!(report.achieved_rel > 10.0 * target_rel);
        let pull = (total.integral - epsilon).abs() / total.std_dev;
        assert!(pull < 5.0, "σ = {} ± {}", total.integral, total.std_dev);
    }

    /// The stop number against `|σ|`, as the stop rule formed it before it was
    /// measured against `Σ|w|`.
    fn scaled_rel_against_sigma(channels: &[ChannelHistory]) -> f64 {
        let mut integral = 0.0_f64;
        let mut variance = 0.0_f64;
        for c in channels {
            let r = c.combine();
            integral += r.integral;
            variance += r.std_dev * r.std_dev * c.stop_scale();
        }
        variance.sqrt() / integral.abs()
    }

    /// Where no weight is negative the stop reads the number it read against
    /// `|σ|`, to the bit, after every iteration and under either combination
    /// rule; so a positive integrand stops at the same iteration with the same
    /// σ. Fed by real block iterations, whose two integrals the one fold forms.
    #[test]
    fn a_positive_integrand_stops_where_it_did_against_sigma() {
        // Spreads small enough that the antisymmetric bump never outweighs the
        // base: every weight is non-negative.
        let integ = toy(vec![0.3, 0.1, 0.0, 0.0]);
        let grid = VegasGrid::new(2, 16, 1.5);
        for rule in [
            IterationCombination::Unweighted,
            IterationCombination::InverseVariance,
        ] {
            let mut channels: Vec<ChannelHistory> = integ
                .alphas
                .iter()
                .map(|&a| ChannelHistory::new(a, rule))
                .collect();
            for iteration in 0..8_u64 {
                for (j, c) in channels.iter_mut().enumerate() {
                    let plan = BlockPlan {
                        neval: 700 + 50 * j,
                        first_point: iteration * 1_000,
                        stream: crate::hadronic::CHANNEL_STREAM_BASE + j as u64,
                        chunk_size: 256,
                    };
                    let out = crate::vegas::adapt_blocks_iteration_points(
                        std::slice::from_ref(&grid),
                        &[plan],
                        0xB175,
                        0,
                        |_, _| (),
                        |_, _, u, _| integ.value(j, u),
                    )
                    .pop()
                    .unwrap();
                    c.record(&out, plan.neval, iteration >= 1);
                }
                if iteration >= 2 {
                    assert_eq!(
                        scaled_rel(&channels).to_bits(),
                        scaled_rel_against_sigma(&channels).to_bits(),
                        "{rule:?}, iteration {iteration}"
                    );
                }
            }
            let sigma: f64 = channels.iter().map(|c| c.combine().integral).sum();
            let sigma_abs: f64 = channels.iter().map(ChannelHistory::combine_abs).sum();
            assert_eq!(sigma_abs.to_bits(), sigma.to_bits(), "{rule:?}");
        }
    }

    /// The two-stage stop removes the stop rule's selection bias. On a spike
    /// that iterations find only sometimes, an iteration that misses it reads
    /// low and quotes a small error, so the stop rule ends on low iterations:
    /// over 200 seeds the pilot's own estimate reads 0.9777 ± 0.0040 of the
    /// truth (−5.6σ). The reported estimate, fresh iterations whose count was
    /// fixed before they were drawn, reads 0.9981 ± 0.0034 (−0.6σ).
    #[test]
    fn the_reported_stage_is_unbiased_where_the_pilot_reads_low() {
        let (height, width) = (400.0, 5.0e-4);
        let truth = 1.0 + height * width;
        let seeds = 200;
        let (mut pilot, mut reported) = (Vec::new(), Vec::new());
        for seed in 0..seeds {
            let (_, total, report) = integrate_channels(
                &Spike { height, width },
                &[1.0],
                &VegasConfig::new(1.5),
                IterationCombination::Unweighted,
                Budget::Target {
                    target_rel: 0.01,
                    neval: 1_000,
                    min_iters: 4,
                    max_iters: 400,
                    max_points: u64::MAX,
                },
                BlockAllocation::ByAlpha,
                seed,
                &StopSignal::default(),
            );
            pilot.push(report.pilot.expect("a two-stage run").integral / truth);
            reported.push(total.integral / truth);
        }
        let mean_and_sem = |x: &[f64]| {
            let n = x.len() as f64;
            let m = x.iter().sum::<f64>() / n;
            let v = x.iter().map(|a| (a - m).powi(2)).sum::<f64>() / (n - 1.0);
            (m, (v / n).sqrt())
        };
        let (p, p_sem) = mean_and_sem(&pilot);
        let (r, r_sem) = mean_and_sem(&reported);
        assert!(
            (1.0 - p) / p_sem > 4.0,
            "the pilot is not biased here, so the test cannot see the fix: {p} ± {p_sem}"
        );
        assert!(
            (r - 1.0).abs() / r_sem < 3.0,
            "the reported estimate is biased: {r} ± {r_sem}"
        );
    }

    /// A two-stage run is labelled by its reported error, not its pilot's: on
    /// the rare-spike toy, where the reported stage misses the target on some
    /// seeds and meets it on others, every run whose reported widened error is
    /// above the target stops as [`StopReason::TargetForecast`] and every other
    /// as [`StopReason::TargetMet`], and both occur.
    #[test]
    fn a_reported_error_above_the_target_is_not_labelled_met() {
        let target_rel = 0.01;
        let (mut met, mut forecast) = (0, 0);
        for seed in 0..40 {
            let (_, _, report) = integrate_channels(
                &Spike {
                    height: 400.0,
                    width: 5.0e-4,
                },
                &[1.0],
                &VegasConfig::new(1.5),
                IterationCombination::Unweighted,
                Budget::Target {
                    target_rel,
                    neval: 1_000,
                    min_iters: 4,
                    max_iters: 400,
                    max_points: u64::MAX,
                },
                BlockAllocation::ByAlpha,
                seed,
                &StopSignal::default(),
            );
            let pilot = report.pilot.as_ref().expect("a two-stage run");
            assert_eq!(pilot.stop, StopReason::TargetMet, "seed {seed}");
            if report.scaled_rel > target_rel {
                assert_eq!(report.stop, StopReason::TargetForecast, "seed {seed}");
                forecast += 1;
            } else {
                assert_eq!(report.stop, StopReason::TargetMet, "seed {seed}");
                met += 1;
            }
        }
        assert!(
            met > 0 && forecast > 0,
            "the toy must land on both sides of the target: {met} met, {forecast} forecast"
        );
    }

    /// The reported stage's iteration count is the pilot's: computed from the
    /// pilot's last kept iterations before the reported stage draws, as
    /// [`reported_iterations`] states, and recomputed here from the pilot's own
    /// iteration records. A count read off the reported stage's draws (a stage
    /// that stopped on its own spread, say) would not match it seed after seed.
    #[test]
    fn the_reported_stage_count_is_fixed_by_the_pilot() {
        let target_rel = 0.01;
        let max_iters = 400;
        for seed in 0..6 {
            let (_, _, report) = integrate_channels(
                &Spike {
                    height: 400.0,
                    width: 5.0e-4,
                },
                &[1.0],
                &VegasConfig::new(1.5),
                IterationCombination::Unweighted,
                Budget::Target {
                    target_rel,
                    neval: 1_000,
                    min_iters: 4,
                    max_iters,
                    max_points: u64::MAX,
                },
                BlockAllocation::ByAlpha,
                seed,
                &StopSignal::default(),
            );
            let pilot = report.pilot.expect("a two-stage run");
            // One channel, so each pilot record is that channel's iteration; the
            // pilot's kept ones follow its warm-up.
            let kept = &report.per_iteration[DEFAULT_WARMUP_ITERS..pilot.iterations];
            assert_eq!(kept.len(), pilot.kept_iterations);
            let late = &kept[kept.len().saturating_sub(LATE_ITERATIONS)..];
            let m = late.len() as f64;
            let quoted = late.iter().map(|r| r.std_dev * r.std_dev).sum::<f64>() / m;
            let mean = late.iter().map(|r| r.integral).sum::<f64>() / m;
            let scatter = late
                .iter()
                .map(|r| (r.integral - mean).powi(2))
                .sum::<f64>()
                / (m - 1.0);
            // A positive integrand: Σ|w| is σ.
            let scale = target_rel * pilot.integral;
            let want = quoted.max(scatter) / (scale * scale);
            if (want - want.round()).abs() < 1e-6 {
                continue;
            }
            let want = (want.ceil() as usize).clamp(MIN_REPORTED_ITERATIONS, max_iters);
            assert_eq!(
                report.kept_iterations, want,
                "seed {seed}: the reported stage drew {} iterations, the pilot's last \
                 iterations ask for {want}",
                report.kept_iterations
            );
        }
    }

    /// The reported stage draws fresh points: each channel continues its
    /// substream where the pilot left it. With refinement switched off the grid
    /// never changes, so a stage that restarted the substream would draw the
    /// pilot's points again and its first iteration would repeat the pilot's to
    /// the bit.
    #[test]
    fn the_reported_stage_continues_each_channels_substream() {
        let integ = toy(vec![1.0, 0.3]);
        let alphas = integ.alphas.clone();
        let (_, _, report) = integrate_channels_guarded(
            &integ,
            &alphas,
            vegas_grids(&integ, alphas.len(), &VegasConfig::new(1.5)),
            IterationCombination::Unweighted,
            Budget::Target {
                target_rel: 0.5,
                neval: 4_000,
                min_iters: 4,
                max_iters: 40,
                max_points: u64::MAX,
            },
            BlockAllocation::ByAlpha,
            11,
            &StopSignal::default(),
            usize::MAX,
        );
        let pilot = report.pilot.expect("a two-stage run");
        let records = &report.per_iteration;
        assert_eq!(records.len(), pilot.iterations + report.kept_iterations);
        assert!(records[..pilot.iterations].iter().all(|r| !r.kept));
        assert!(records[pilot.iterations..].iter().all(|r| r.kept));
        let (first_pilot, first_reported) = (&records[0], &records[pilot.iterations]);
        assert_eq!(first_pilot.points, first_reported.points);
        assert_ne!(
            first_pilot.integral.to_bits(),
            first_reported.integral.to_bits(),
            "the reported stage redrew the pilot's points"
        );
        let drawn: u64 = report.channel_points.iter().sum();
        assert_eq!(drawn, report.points);
    }

    /// The reported stage allocates as the pilot's next iteration would have:
    /// its first iteration draws, channel by channel, the points a run of the
    /// pilot's iterations and one more draws in that last iteration. The
    /// pilot's last iterations size the stage, so it must sample under the
    /// allocation they measured, not restart from the α split.
    #[test]
    fn the_reported_stage_continues_the_pilots_allocation() {
        let integ = toy(vec![1.0, 0.1, 3.0]);
        let alphas = integ.alphas.clone();
        let run = |budget| {
            integrate_channels_guarded(
                &integ,
                &alphas,
                vegas_grids(&integ, alphas.len(), &VegasConfig::new(1.5)),
                IterationCombination::Unweighted,
                budget,
                BlockAllocation::Neyman,
                5,
                &StopSignal::default(),
                MIN_REFINE_ACCEPTED,
            )
            .2
        };
        let report = run(Budget::Target {
            target_rel: 0.01,
            neval: 4_000,
            min_iters: 4,
            max_iters: 40,
            max_points: u64::MAX,
        });
        let pilot = report.pilot.expect("a two-stage run");
        let continued = run(Budget::Fixed {
            neval: 4_000,
            niter: pilot.iterations + 1,
        });
        let first_reported = &report.per_iteration[pilot.iterations];
        let next = &continued.per_iteration[pilot.iterations];
        assert_eq!(first_reported.channel_points, next.channel_points);
        assert_ne!(
            first_reported.channel_points, report.per_iteration[0].channel_points,
            "the toy's Neyman split must differ from its α split for this to test anything"
        );
    }

    /// The cap is a cap: an unreachable target stops on iterations and says so.
    #[test]
    fn convergence_run_respects_its_iteration_cap() {
        let integ = toy(vec![1.0, 1.0]);
        let (_c, _t, report) = integrate_channels(
            &integ,
            &integ.alphas.clone(),
            &VegasConfig::new(1.5),
            IterationCombination::Unweighted,
            Budget::Target {
                target_rel: 1.0e-12,
                neval: 4_000,
                min_iters: 2,
                max_iters: 5,
                max_points: 200_000_000,
            },
            BlockAllocation::ByAlpha,
            7,
            &StopSignal::default(),
        );
        assert_eq!(report.stop, StopReason::MaxIters);
        let pilot = report.pilot.expect("a two-stage run");
        assert_eq!(pilot.iterations, 5);
        assert_eq!(report.iterations, 5 + report.kept_iterations);
        assert!(report.kept_iterations <= 5);
        assert!(!report.stop.converged());
    }

    /// The point cap likewise, and before the iteration cap when it is the
    /// tighter of the two. It is a bound rather than a threshold: the run stops
    /// before an iteration it cannot afford, having spent the cap or less over
    /// both stages.
    #[test]
    fn convergence_run_respects_its_point_cap() {
        let integ = toy(vec![1.0, 1.0]);
        let cap = 44_000_u64;
        let (_c, _t, report) = integrate_channels(
            &integ,
            &integ.alphas.clone(),
            &VegasConfig::new(1.5),
            IterationCombination::Unweighted,
            Budget::Target {
                target_rel: 1.0e-12,
                neval: 4_000,
                min_iters: 2,
                max_iters: 1_000,
                max_points: cap,
            },
            BlockAllocation::ByAlpha,
            7,
            &StopSignal::default(),
        );
        assert_eq!(report.stop, StopReason::MaxPoints);
        assert!(
            report.points <= cap,
            "spent {} against a cap of {cap}",
            report.points
        );
        // And the pilot, given half the cap, stopped because it could not
        // afford another iteration within it, not early.
        let pilot = report.pilot.expect("a two-stage run");
        assert!(
            pilot.points + report.points_per_iteration as u64 > cap / 2,
            "the pilot stopped at {} with room for another {} points",
            pilot.points,
            report.points_per_iteration
        );
    }

    /// A split too wide for the requested budget spends what the per-channel
    /// floor costs, and the report says so in points rather than repeating the
    /// request back. That number is what an iteration count has to be priced at:
    /// the caps a caller sets bind at `points_per_iteration × iterations`.
    #[test]
    fn a_floored_split_reports_what_an_iteration_really_spends() {
        let channels = 40;
        let neval = 4_000;
        let integ = toy(vec![1.0; channels]);
        let (_c, _t, report) = integrate_channels(
            &integ,
            &integ.alphas.clone(),
            &VegasConfig::new(1.5),
            IterationCombination::Unweighted,
            Budget::Target {
                target_rel: 1.0e-12,
                neval,
                min_iters: 2,
                max_iters: 4,
                max_points: 200_000_000,
            },
            BlockAllocation::ByAlpha,
            7,
            &StopSignal::default(),
        );
        assert_eq!(report.points_per_iteration, channels * MIN_CHANNEL_NEVAL);
        assert!(
            report.points_per_iteration > neval,
            "{channels} channels at the {MIN_CHANNEL_NEVAL}-point floor should outspend {neval}"
        );
        assert_eq!(
            report.points,
            report.points_per_iteration as u64 * report.iterations as u64
        );
    }

    /// A toy that raises a stop signal once it has been evaluated `after` times.
    ///
    /// A key press arrives part-way through an iteration, and that is the only
    /// interesting moment to arrive at: a signal raised before the run starts
    /// cannot tell an iteration boundary from a loop that never began.
    struct StopAfter<'a> {
        inner: &'a Toy,
        stop: StopSignal,
        seen: std::sync::atomic::AtomicUsize,
        after: usize,
    }

    impl ChannelIntegrand for StopAfter<'_> {
        fn channel_count(&self) -> usize {
            self.inner.channel_count()
        }
        fn channel_grid_ndim(&self, channel: usize) -> usize {
            self.inner.channel_grid_ndim(channel)
        }
        fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
            if self.seen.fetch_add(1, Ordering::Relaxed) + 1 >= self.after {
                self.stop.request();
            }
            self.inner.value_in_channel(channel, u)
        }
    }

    /// Two phase spaces of different dimension in one integration, as a sum over
    /// final-state multiplicities presents them: channel 0 is `2u₀` over one
    /// coordinate and channel 1 `8u₀u₁u₂/3` over three, so the terms integrate to
    /// `1` and `1/3`.
    struct TwoDimensions;

    impl ChannelIntegrand for TwoDimensions {
        fn channel_count(&self) -> usize {
            2
        }
        fn channel_grid_ndim(&self, channel: usize) -> usize {
            [1, 3][channel]
        }
        fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
            assert_eq!(
                u.len(),
                [1, 3][channel],
                "a point is its own channel's length"
            );
            match channel {
                0 => 2.0 * u[0],
                _ => 8.0 * u[0] * u[1] * u[2] / 3.0,
            }
        }
    }

    /// Each channel's grid is built over its own dimension, is handed points of
    /// that length, and the terms sum to the whole integral.
    #[test]
    fn channels_of_different_dimensions_integrate_to_their_sum() {
        let (per_channel, total, _) = integrate_channels(
            &TwoDimensions,
            &[0.5, 0.5],
            &VegasConfig::new(1.5),
            IterationCombination::default(),
            Budget::Fixed {
                neval: 20_000,
                niter: 6,
            },
            BlockAllocation::ByAlpha,
            3,
            &StopSignal::default(),
        );
        assert_eq!(per_channel[0].grid.ndim(), 1);
        assert_eq!(per_channel[1].grid.ndim(), 3);
        for (term, exact) in per_channel.iter().zip([1.0, 1.0 / 3.0]) {
            let pull = (term.result.integral - exact) / term.result.std_dev;
            assert!(
                pull.abs() < 5.0,
                "{} ± {} against {exact}",
                term.result.integral,
                term.result.std_dev
            );
        }
        let pull = (total.integral - 4.0 / 3.0) / total.std_dev;
        assert!(pull.abs() < 5.0, "{} ± {}", total.integral, total.std_dev);
    }

    /// A stop raised mid-run ends it at the next iteration boundary, with whole
    /// iterations' worth of grids and terms to show for it — the property a
    /// caller banking the artifact depends on.
    #[test]
    fn a_raised_stop_signal_ends_the_run_at_an_iteration_boundary() {
        let inner = toy(vec![1.0, 1.0]);
        let neval = 4_000;
        let integ = StopAfter {
            inner: &inner,
            stop: StopSignal::new(),
            seen: std::sync::atomic::AtomicUsize::new(0),
            // Part-way into the iteration after the warm-up, so there is exactly
            // one kept iteration and the run is nowhere near its budget.
            after: neval * (DEFAULT_WARMUP_ITERS + 1) + neval / 2,
        };
        let (per_channel, total, report) = integrate_channels(
            &integ,
            &inner.alphas.clone(),
            &VegasConfig::new(1.5),
            IterationCombination::Unweighted,
            Budget::Fixed { neval, niter: 40 },
            BlockAllocation::ByAlpha,
            7,
            &integ.stop,
        );
        assert_eq!(report.stop, StopReason::Aborted);
        assert!(!report.stop.converged());
        assert!(
            report.iterations > DEFAULT_WARMUP_ITERS && report.iterations < 40,
            "stopped after {} iterations",
            report.iterations
        );
        assert_eq!(
            report.kept_iterations,
            report.iterations - DEFAULT_WARMUP_ITERS
        );
        assert_eq!(per_channel.len(), 2);
        assert!(
            total.integral.is_finite() && total.integral > 0.0,
            "{total:?}"
        );
    }

    /// A stop taken *inside* the warm-up keeps nothing at all, and the report
    /// says so rather than leaving a caller to discover it from a NaN. Only the
    /// `kept_iterations` field distinguishes this from a run that measured
    /// something, which is why a stoppable caller has to read it.
    #[test]
    fn a_stop_inside_the_warm_up_keeps_nothing_and_reports_it() {
        let integ = toy(vec![1.0, 1.0]);
        let stop = StopSignal::new();
        stop.request();
        let (_per_channel, total, report) = integrate_channels(
            &integ,
            &integ.alphas.clone(),
            &VegasConfig::new(1.5),
            IterationCombination::Unweighted,
            Budget::Fixed {
                neval: 4_000,
                niter: 20,
            },
            BlockAllocation::ByAlpha,
            7,
            &stop,
        );
        assert_eq!(report.stop, StopReason::Aborted);
        assert_eq!(report.iterations, 1);
        assert_eq!(report.kept_iterations, 0);
        assert!(!total.integral.is_finite(), "{total:?}");
    }

    /// A run that finishes its budget has kept every iteration past the warm-up,
    /// which is the baseline the stopped runs above are read against.
    #[test]
    fn a_completed_run_keeps_every_iteration_past_the_warm_up() {
        let integ = toy(vec![1.0, 1.0]);
        let (_c, _t, report) = integrate_channels(
            &integ,
            &integ.alphas.clone(),
            &VegasConfig::new(1.5),
            IterationCombination::Unweighted,
            Budget::Fixed {
                neval: 4_000,
                niter: 6,
            },
            BlockAllocation::ByAlpha,
            7,
            &StopSignal::default(),
        );
        assert_eq!(report.iterations, 6);
        assert_eq!(report.kept_iterations, 6 - DEFAULT_WARMUP_ITERS);
    }

    /// The signal is read at the boundary and nowhere else, so a run that is not
    /// stopped draws exactly what a run with no signal at all draws — the
    /// property that keeps the abort out of the arithmetic.
    #[test]
    fn an_unraised_stop_signal_changes_nothing() {
        let integ = toy(vec![1.0, 0.3]);
        let run = |stop: &StopSignal| {
            integrate_channels(
                &integ,
                &integ.alphas.clone(),
                &VegasConfig::new(1.5),
                IterationCombination::Unweighted,
                Budget::Fixed {
                    neval: 6_000,
                    niter: 5,
                },
                BlockAllocation::Neyman,
                0x9E,
                stop,
            )
        };
        let (_, quiet, quiet_report) = run(&StopSignal::default());
        let (_, armed, armed_report) = run(&StopSignal::new());
        assert_eq!(quiet.integral.to_bits(), armed.integral.to_bits());
        assert_eq!(quiet.std_dev.to_bits(), armed.std_dev.to_bits());
        assert_eq!(quiet_report.points, armed_report.points);
        assert_eq!(quiet_report.stop, StopReason::Budget);
        assert_eq!(armed_report.stop, StopReason::Budget);
    }

    /// A budget that runs out on the same iteration the signal is read keeps its
    /// own reason: the run reached its end rather than being cut short of it.
    #[test]
    fn a_completed_budget_is_not_reported_as_an_abort() {
        let integ = toy(vec![1.0, 1.0]);
        let stop = StopSignal::new();
        stop.request();
        let (_c, _t, report) = integrate_channels(
            &integ,
            &integ.alphas.clone(),
            &VegasConfig::new(1.5),
            IterationCombination::Unweighted,
            Budget::Fixed {
                neval: 4_000,
                niter: 1,
            },
            BlockAllocation::ByAlpha,
            7,
            &stop,
        );
        assert_eq!(report.stop, StopReason::Budget);
        assert_eq!(report.iterations, 1);
    }

    /// The prerequisite, pinned rather than asserted in prose: a convergence stop
    /// reads an error bar, and Lepage's is the one biased small by its own
    /// weights, so a target budget refuses it outright.
    #[test]
    #[should_panic(expected = "inverse-variance")]
    fn a_target_budget_refuses_the_inverse_variance_combination() {
        let integ = toy(vec![1.0, 1.0]);
        integrate_channels(
            &integ,
            &integ.alphas.clone(),
            &VegasConfig::new(1.5),
            IterationCombination::InverseVariance,
            Budget::Target {
                target_rel: 1.0e-2,
                neval: 2_000,
                min_iters: 2,
                max_iters: 10,
                max_points: 1_000_000,
            },
            BlockAllocation::ByAlpha,
            1,
            &StopSignal::default(),
        );
    }

    /// With every channel statistically identical the two allocation rules have
    /// nothing to choose between, so they must agree point for point — the
    /// control that says the `Neyman` arm differs from `ByAlpha` because of the
    /// variances it read and not because of a bookkeeping difference.
    #[test]
    fn the_allocation_rules_agree_when_there_is_nothing_to_reallocate() {
        let integ = toy(vec![0.5, 0.5, 0.5, 0.5]);
        let budget = Budget::Fixed {
            neval: 8_000,
            niter: 6,
        };
        let run = |a| {
            integrate_channels(
                &integ,
                &integ.alphas.clone(),
                &VegasConfig::new(1.5),
                IterationCombination::Unweighted,
                budget,
                a,
                0x51,
                &StopSignal::default(),
            )
        };
        let (_, by_alpha, ra) = run(BlockAllocation::ByAlpha);
        let (_, neyman, rn) = run(BlockAllocation::Neyman);
        // Rounding a proportional share can move a total by up to half a point
        // per channel; anything beyond that is a rule that spent differently.
        assert!(
            ra.points.abs_diff(rn.points) <= integ.alphas.len() as u64,
            "the two rules spent different budgets: {} vs {}",
            ra.points,
            rn.points
        );
        let d = (by_alpha.integral - neyman.integral).abs();
        assert!(
            d < 3.0 * by_alpha.std_dev,
            "{} vs {}",
            by_alpha.integral,
            neyman.integral
        );
    }

    /// One channel over two coordinates whose value is `level · (1 + tilt·(u₀ −
    /// ½))`, integrating to `level` at any tilt, and which says whether it
    /// declares itself constant independently of what it actually is.
    struct Declared {
        level: f64,
        tilt: f64,
        declared: bool,
    }

    impl ChannelIntegrand for Declared {
        fn channel_count(&self) -> usize {
            1
        }
        fn channel_grid_ndim(&self, _channel: usize) -> usize {
            2
        }
        fn is_constant(&self) -> bool {
            self.declared
        }
        fn value_in_channel(&self, _channel: usize, u: &[f64]) -> f64 {
            self.level * (1.0 + self.tilt * (u[0] - 0.5))
        }
    }

    fn run_declared(
        integ: &Declared,
        budget: Budget,
    ) -> (Vec<ChannelIntegration>, VegasResult, ConvergenceReport) {
        integrate_channels(
            integ,
            &[1.0],
            &VegasConfig::new(1.5),
            IterationCombination::Unweighted,
            budget,
            BlockAllocation::ByAlpha,
            0x5EED,
            &StopSignal::default(),
        )
    }

    const DECLARED_LEVEL: f64 = 2.0 / 3.0;

    /// A constant integrand that declares itself so is integrated by one
    /// iteration, whatever the budget would have spent, and reports the level to
    /// rounding with an error bar at the rounding of its own variance.
    #[test]
    fn a_declared_constant_integrand_draws_once_and_reports_its_level() {
        let integ = Declared {
            level: DECLARED_LEVEL,
            tilt: 0.0,
            declared: true,
        };
        for budget in [
            Budget::Fixed {
                neval: 4_000,
                niter: 6,
            },
            Budget::Target {
                target_rel: 1.0e-3,
                neval: 4_000,
                min_iters: 4,
                max_iters: 12,
                max_points: 1_000_000,
            },
        ] {
            let (per_channel, total, report) = run_declared(&integ, budget);
            assert_eq!(report.stop, StopReason::Constant, "{budget:?}");
            assert_eq!(report.iterations, 1);
            assert_eq!(report.kept_iterations, 1);
            assert_eq!(report.points, 4_000);
            assert!(
                (total.integral / DECLARED_LEVEL - 1.0).abs() < 1e-12,
                "{} against {DECLARED_LEVEL}",
                total.integral
            );
            assert!(total.std_dev / total.integral < CONSTANT_REL_ERROR);
            assert!(report.stop.converged());
            let uniform = VegasGrid::new(2, VEGAS_NBINS, 1.5);
            assert_eq!(
                per_channel[0].grid.xi(),
                uniform.xi(),
                "a constant integrand's grid is never refined"
            );
        }
    }

    /// The shortcut is licensed by the declaration and by nothing sampled: the
    /// same constant values, undeclared, run every iteration of the budget and
    /// refine.
    #[test]
    fn an_undeclared_constant_integrand_is_integrated_as_any_other() {
        let integ = Declared {
            level: DECLARED_LEVEL,
            tilt: 0.0,
            declared: false,
        };
        let (per_channel, _, report) = run_declared(
            &integ,
            Budget::Fixed {
                neval: 4_000,
                niter: 6,
            },
        );
        assert_eq!(report.stop, StopReason::Budget);
        assert_eq!(report.iterations, 6);
        assert_ne!(
            per_channel[0].grid.xi(),
            VegasGrid::new(2, VEGAS_NBINS, 1.5).xi(),
            "the undeclared run refines"
        );
    }

    /// A wrong declaration is caught by the iteration it licensed skipping the
    /// rest for: the run withdraws it and spends the whole budget. The tilts run
    /// from a gross one to one whose error bar after the iteration (`~ tilt /
    /// (2√3 · √4000) = 5e-6`) is only a few hundred times the rounding floor.
    #[test]
    fn a_declaration_the_iteration_contradicts_is_withdrawn() {
        for tilt in [0.5, 1.0e-3] {
            let integ = Declared {
                level: DECLARED_LEVEL,
                tilt,
                declared: true,
            };
            let (_, total, report) = run_declared(
                &integ,
                Budget::Fixed {
                    neval: 4_000,
                    niter: 6,
                },
            );
            assert_eq!(report.stop, StopReason::Budget, "tilt {tilt}");
            assert_eq!(report.iterations, 6, "tilt {tilt}");
            assert!(
                (total.integral / DECLARED_LEVEL - 1.0).abs()
                    < 5.0 * total.std_dev / total.integral,
                "tilt {tilt}: {} ± {} against {DECLARED_LEVEL}",
                total.integral,
                total.std_dev
            );
        }
    }

    /// An integrand that vanishes everywhere has no relative error to confirm a
    /// declaration with: its `0/0` withdraws it, as a vanishing channel withdraws
    /// the stopping test's reading elsewhere. The run then draws as an ordinary
    /// one, until it gives up for want of a point of weight.
    #[test]
    fn a_declared_integrand_that_vanishes_is_withdrawn() {
        let integ = Declared {
            level: 0.0,
            tilt: 0.0,
            declared: true,
        };
        let (_, total, report) = run_declared(
            &integ,
            Budget::Fixed {
                neval: 4_000,
                niter: 6,
            },
        );
        assert_eq!(report.stop, StopReason::Budget);
        assert_eq!(report.iterations, 3);
        assert_eq!(total.integral, 0.0);
    }

    /// Two channels over two grid coordinates and one scale-draw uniform, with
    /// a cut, each value split into two shares and scaled by its scale draw,
    /// integrated `width` points at a time.
    struct LaneProbe {
        width: LaneWidth,
    }

    impl ChannelIntegrand for LaneProbe {
        fn channel_count(&self) -> usize {
            2
        }

        fn channel_grid_ndim(&self, _: usize) -> usize {
            2
        }

        fn scale_draw_ndim(&self) -> usize {
            1
        }

        fn share_count(&self) -> usize {
            2
        }

        fn value_in_channel(&self, j: usize, u: &[f64]) -> f64 {
            self.value_in_channel_shared(j, u, &mut [0.0; 2])
        }

        fn value_in_channel_shared(&self, j: usize, u: &[f64], shares: &mut [f64]) -> f64 {
            if u[1] < 0.2 {
                return 0.0;
            }
            let w = (2.0 * u[0]).exp() * (0.3 + u[1]) * (1 + j) as f64 * (0.5 + u[2]);
            shares[0] += w * u[0];
            shares[1] += w * (1.0 - u[0]);
            w
        }

        fn lane_width(&self) -> LaneWidth {
            self.width
        }
    }

    /// An integration at any lane width trains the grids, and reports the
    /// channel terms, shares and total, of one point at a time, bit for bit, on
    /// one thread and on four. Each iteration's channel budgets leave padded
    /// groups at the ends of their chunks, and every point's scale draw has to
    /// come off its channel's stream in point order. The integrand evaluates
    /// lanes through the provided per-lane body, so this pins the driver and
    /// its seam, not a lane evaluation.
    #[test]
    fn integration_at_every_lane_width_is_the_scalar_integration() {
        let run = |width: LaneWidth, nthreads: usize| {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(nthreads)
                .build()
                .unwrap();
            pool.install(|| {
                let (per_channel, total, report) = integrate_channels(
                    &LaneProbe { width },
                    &[0.35, 0.65],
                    &VegasConfig::new(0.5),
                    IterationCombination::Unweighted,
                    Budget::Fixed {
                        neval: 2_011,
                        niter: 4,
                    },
                    BlockAllocation::Neyman,
                    23,
                    &StopSignal::default(),
                );
                assert!(!report.shares.is_empty(), "no share was reported");
                format!("{per_channel:?} {total:?} {:?}", report.shares)
            })
        };
        let scalar = run(LaneWidth::One, 1);
        assert_eq!(run(LaneWidth::One, 4), scalar);
        for width in [LaneWidth::Two, LaneWidth::Four, LaneWidth::Eight] {
            for nthreads in [1, 4] {
                assert_eq!(
                    run(width, nthreads),
                    scalar,
                    "{width:?}, {nthreads} thread(s)"
                );
            }
        }
    }
}
