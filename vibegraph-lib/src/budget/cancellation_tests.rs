//! What a run reports, and whether it is accepted, when weights of the two signs
//! cancel.
//!
//! The integrand is a constant modulus whose sign flips at a known coordinate, so
//! `∫f` and `∫|f|` are closed forms and both effective sample sizes follow from
//! them up to the spread the grid adds: refinement smooths with zero past either
//! end, so the edge bins widen a little each iteration even where the integrand is
//! flat. What these
//! cannot see is a region no point reaches: the integrand has none.

use super::*;
use crate::support::{check_support, CancelledSigma, PointCensus, SupportError};
use crate::test_capture::capture;

/// `+1` on `u₀ < (1 + net)/2` and `−1` beyond, so `∫f = net` and `∫|f| = 1`; on
/// the fraction `width` of `u₁` alone, where the modulus is `1/width`.
struct Cancelling {
    net: f64,
    width: f64,
}

impl ChannelIntegrand for Cancelling {
    fn channel_count(&self) -> usize {
        1
    }
    fn channel_grid_ndim(&self, _channel: usize) -> usize {
        2
    }
    fn value_in_channel(&self, _channel: usize, u: &[f64]) -> f64 {
        if u[1] >= self.width {
            return 0.0;
        }
        let sign = if u[0] < 0.5 * (1.0 + self.net) {
            1.0
        } else {
            -1.0
        };
        sign / self.width
    }
}

fn run(net: f64, width: f64, budget: Budget, seed: u64) -> (VegasResult, ConvergenceReport) {
    let (_, total, report) = integrate_channels(
        &Cancelling { net, width },
        &[1.0],
        &VegasConfig::new(0.0),
        IterationCombination::Unweighted,
        budget,
        BlockAllocation::ByAlpha,
        seed,
        &StopSignal::default(),
    );
    (total, report)
}

const FIXED: Budget = Budget::Fixed {
    neval: 4_000,
    niter: 7,
};

fn census(report: &ConvergenceReport) -> PointCensus {
    PointCensus {
        evaluated: report.points,
        passed_cuts: report.nonzero_points,
        nonzero: report.nonzero_points,
        degenerate: 0,
    }
}

/// The verdict on a run, and the warnings `check_support` gave with it.
fn verdict(report: &ConvergenceReport) -> (Result<(), SupportError>, Vec<String>) {
    let (result, events) = capture(|| check_support(report, census(report)));
    let warnings = events
        .iter()
        .filter(|e| e.level == tracing::Level::WARN)
        .filter_map(|e| e.field("message").map(str::to_string))
        .collect();
    (result, warnings)
}

/// Every point carries the weight, and σ is zero: the support is near the point
/// count, the signed size is of order one, and the run is accepted with the interval.
#[test]
fn a_cross_section_that_cancels_is_accepted_and_warned_of() {
    for seed in 0..20 {
        let (total, report) = run(0.0, 1.0, FIXED, seed);
        let carried = report.support_points / report.kept_points as f64;
        assert!(
            carried > 0.8 && carried < 1.0 + 1e-9,
            "seed {seed}: {carried}"
        );
        assert!(report.effective_points < 20.0, "seed {seed}");
        assert_eq!(report.integral.to_bits(), total.integral.to_bits());
        assert_eq!(report.std_dev.to_bits(), total.std_dev.to_bits());

        let (result, warnings) = verdict(&report);
        assert_eq!(result, Ok(()), "seed {seed}");
        assert_eq!(warnings.len(), 1, "seed {seed}: {warnings:?}");
        let low = 100.0 * (total.integral - 2.0 * total.std_dev) / report.sigma_abs;
        let high = 100.0 * (total.integral + 2.0 * total.std_dev) / report.sigma_abs;
        for said in [
            "bounds the cross section and does not measure it",
            &format!("between {low:+.3}% and {high:+.3}% of Σ|w|"),
        ] {
            assert!(warnings[0].contains(said), "{said:?}: {}", warnings[0]);
        }
        assert_eq!(
            warnings[0].contains("not even its sign is known"),
            low <= 0.0 && high >= 0.0
        );
    }
}

/// Cancelling weights that too few points carry are refused, on the count of
/// `|w|`: cancellation does not excuse missing support.
#[test]
fn a_cancelling_cross_section_few_points_carry_is_refused() {
    let (_, report) = run(0.0, 2.0e-4, FIXED, 1);
    assert!(report.nonzero_points > 0 && report.nonzero_points < 20);
    let (result, warnings) = verdict(&report);
    let Err(SupportError::TooFewEffective { effective, .. }) = result else {
        panic!("{result:?}");
    };
    assert!((effective - report.nonzero_points as f64).abs() < 1e-9);
    assert!(warnings.is_empty(), "{warnings:?}");
}

/// A signed cross section the run does measure draws no warning, and neither does
/// a positive one, whose two sizes are one number to the bit, at either side of
/// the floor.
#[test]
fn a_measured_cross_section_is_not_warned_of() {
    let (_, report) = run(0.5, 1.0, FIXED, 1);
    assert!(report.support_points > 3.0 * report.effective_points);
    assert_eq!(verdict(&report), (Ok(()), vec![]));
    for (width, accepted) in [(1.0, true), (0.3, true), (2.0e-4, false)] {
        let (_, report) = run(1.0, width, FIXED, 1);
        assert_eq!(
            report.support_points.to_bits(),
            report.effective_points.to_bits()
        );
        assert_eq!(CancelledSigma::of(&report), None);
        let (result, warnings) = verdict(&report);
        assert_eq!(result.is_ok(), accepted, "width {width}");
        assert!(warnings.is_empty());
    }
}

/// A convergence target is on `Σ|w|`, so a run whose σ is lost in the
/// cancellation can meet it, and the warning says what it was on.
#[test]
fn a_target_met_on_the_modulus_is_not_read_as_one_on_sigma() {
    let target = Budget::Target {
        target_rel: 2.0e-2,
        neval: 4_000,
        min_iters: 6,
        max_iters: 50,
        max_points: 10_000_000,
    };
    let (total, report) = run(0.0, 1.0, target, 3);
    assert!(matches!(
        report.stop,
        StopReason::TargetMet | StopReason::TargetForecast
    ));
    assert!(total.std_dev / report.sigma_abs < 2.5e-2);
    assert!(report.achieved_rel > 0.2, "{}", report.achieved_rel);
    let (result, warnings) = verdict(&report);
    assert_eq!(result, Ok(()));
    assert!(
        warnings[0].contains("The target of 2.0000% is relative to Σ|w|, not to σ"),
        "{warnings:?}"
    );
}

/// The same run under a target its caps cannot reach stops at the cap, with that
/// for its reason, and is warned of all the same.
#[test]
fn a_cancelling_run_that_misses_its_target_ends_at_its_cap() {
    let target = Budget::Target {
        target_rel: 1.0e-4,
        neval: 4_000,
        min_iters: 6,
        max_iters: 8,
        max_points: 10_000_000,
    };
    let (_, report) = run(0.0, 1.0, target, 3);
    assert_eq!(report.stop, StopReason::MaxIters);
    assert!(report.scaled_rel > 1.0e-4);
    let (result, warnings) = verdict(&report);
    assert_eq!(result, Ok(()));
    assert_eq!(warnings.len(), 1);
}

/// `Cancelling { net: 0 }` with a window of `u₁` holding `spike` of integral in
/// the fraction `width`: a region a run reaches by chance.
struct Spiked {
    spike: f64,
    width: f64,
}

impl ChannelIntegrand for Spiked {
    fn channel_count(&self) -> usize {
        1
    }
    fn channel_grid_ndim(&self, _channel: usize) -> usize {
        2
    }
    fn value_in_channel(&self, _channel: usize, u: &[f64]) -> f64 {
        if u[1] < self.width {
            self.spike / self.width
        } else if u[0] < 0.5 {
            1.0
        } else {
            -1.0
        }
    }
}

/// A spike hit once or twice in a run makes the iteration it lands in, and the
/// run is refused for that, though its points carry `Σ|w|` and its weights cancel.
/// The same budget with no spike is accepted. Over the seeds both outcomes of the
/// spiked card are met: a run that never hits it is accepted, which no reading of
/// the points drawn can prevent.
#[test]
fn a_run_one_iteration_sets_is_refused_and_not_called_cancellation() {
    let (mut refused, mut missed) = (0, 0);
    for seed in 0..40 {
        let (_, _, report) = integrate_channels(
            &Spiked {
                spike: 0.05,
                width: 5.0e-5,
            },
            &[1.0],
            &VegasConfig::new(0.0),
            IterationCombination::Unweighted,
            Budget::Fixed {
                neval: 4_000,
                niter: 8,
            },
            BlockAllocation::ByAlpha,
            seed,
            &StopSignal::default(),
        );
        assert!(report.support_points > 20.0, "seed {seed}");
        if report.effective_points >= 20.0 {
            continue;
        }
        let own: Vec<f64> = report
            .per_iteration
            .iter()
            .filter(|i| i.kept)
            .map(|i| i.std_dev.powi(2))
            .collect();
        let share = own.iter().copied().fold(0.0, f64::max) / own.iter().sum::<f64>();
        let (result, warnings) = verdict(&report);
        if share < 0.5 {
            missed += 1;
            assert_eq!((result, warnings.len()), (Ok(()), 1), "seed {seed}");
            continue;
        }
        refused += 1;
        assert!(warnings.is_empty());
        let Err(e @ SupportError::OneIteration { .. }) = result else {
            panic!("seed {seed}: {result:?}");
        };
        let said = format!(
            "one of the 6 iterations it averages holds {:.0}%",
            100.0 * share
        );
        assert!(e.to_string().contains(&said), "{said:?}: {e}");
    }
    assert!(
        refused >= 5 && missed >= 5,
        "{refused} refused, {missed} missed"
    );
}

/// The pilot's iterations are not the reported estimate's: a share read over them
/// would dilute a reported stage one iteration sets.
#[test]
fn the_variance_share_reads_the_reported_iterations_alone() {
    let (_, mut report) = run(0.0, 1.0, FIXED, 1);
    for (i, kept, std_dev) in [(0, false, 9.0), (1, false, 9.0), (2, true, 3.0)] {
        report.per_iteration[i].kept = kept;
        report.per_iteration[i].std_dev = std_dev;
    }
    for i in &mut report.per_iteration[3..] {
        i.std_dev = 0.5;
    }
    // 9 of 9 + 4·¼.
    assert_eq!(report.largest_variance_share(), 0.9);
}
