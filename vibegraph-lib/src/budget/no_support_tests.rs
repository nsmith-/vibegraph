//! When a run gives up on an integrand none of whose points has weight, and
//! when it must not.
//!
//! The integrands are windows of known width, so the chance of a point of weight
//! is exact and every expectation here is arithmetic. What these cannot see is a
//! real card's census: that the refusal names the cuts is the command line's to
//! pin.

use super::*;

/// Channel `j` is `αⱼ/widthⱼ` on `u₀ < widthⱼ` and zero elsewhere: a cut that
/// passes that fraction of the channel's points.
struct Windows {
    widths: Vec<f64>,
}

impl ChannelIntegrand for Windows {
    fn channel_count(&self) -> usize {
        self.widths.len()
    }
    fn channel_grid_ndim(&self, _channel: usize) -> usize {
        1
    }
    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        if u[0] < self.widths[channel] {
            1.0 / (self.widths.len() as f64 * self.widths[channel])
        } else {
            0.0
        }
    }
}

fn run(widths: &[f64], budget: Budget, seed: u64) -> (VegasResult, ConvergenceReport) {
    let alphas = vec![1.0 / widths.len() as f64; widths.len()];
    let (_, total, report) = integrate_channels(
        &Windows {
            widths: widths.to_vec(),
        },
        &alphas,
        &VegasConfig::new(1.5),
        IterationCombination::Unweighted,
        budget,
        BlockAllocation::Neyman,
        seed,
        &StopSignal::default(),
    );
    (total, report)
}

fn target(max_iters: usize, max_points: u64) -> Budget {
    Budget::Target {
        target_rel: 1.0e-2,
        neval: 1_000,
        min_iters: 6,
        max_iters,
        max_points,
    }
}

/// An empty fixed budget ends at its first kept iteration where the budget is
/// short enough for that to decide it, and later where more of it is left.
#[test]
fn an_empty_fixed_budget_ends_at_the_first_iteration_that_decides_it() {
    for (niter, ends) in [(3, 3), (8, 3), (10, 3), (22, 7), (102, 35)] {
        let (_, report) = run(
            &[0.0],
            Budget::Fixed {
                neval: 1_000,
                niter,
            },
            1,
        );
        assert_eq!(report.iterations, ends, "--niter {niter}");
        assert!(report.kept_iterations >= 1);
        assert_eq!(report.nonzero_points, 0);
        assert_eq!(report.effective_points, 0.0);
        assert_eq!(report.stop, StopReason::Budget);
    }
}

/// An empty target run gives up in its pilot, about a third of the way to the
/// limit it was heading for, and draws no reported stage.
#[test]
fn an_empty_target_run_gives_up_in_its_pilot() {
    for (max_iters, max_points, ends, stop) in [
        (100, 400_000_000, 35, StopReason::MaxIters),
        (500, 200_000, 35, StopReason::MaxPoints),
    ] {
        let (_, report) = run(&[0.0], target(max_iters, max_points), 1);
        assert_eq!(report.iterations, ends);
        assert_eq!(report.points, 1_000 * ends as u64);
        assert!(report.pilot.is_none(), "a reported stage was drawn");
        assert_eq!(report.stop, stop);
    }
}

/// A cut passing one point in 2000 under a budget that averages 200 000, which
/// expects five times the points of weight a cross section is accepted on. The
/// first three iterations hold no passing point on about a fifth of the seeds,
/// and no run is given up on: a fixed budget spends all its iterations and is
/// accepted, and a target's pilot goes on to its cap.
#[test]
fn a_rare_cut_the_budget_can_integrate_is_not_given_up_on() {
    let mut empty_starts = 0;
    for seed in 0..40 {
        let fixed = Budget::Fixed {
            neval: 1_000,
            niter: 202,
        };
        let (total, report) = run(&[5.0e-4], fixed, seed);
        let start: u64 = report.per_iteration[..3].iter().map(|i| i.accepted).sum();
        empty_starts += usize::from(start == 0);
        assert_eq!(report.iterations, 202, "seed {seed}");
        assert!(
            report.effective_points >= MIN_EFFECTIVE_POINTS,
            "seed {seed}: {} effective points",
            report.effective_points
        );
        assert!(total.integral > 0.0);

        let (_, report) = run(&[5.0e-4], target(200, 400_000_000), seed);
        let pilot = report.pilot.expect("a pilot given up on is the result");
        assert_eq!(pilot.iterations, 200, "seed {seed}");
    }
    assert!(
        empty_starts >= 3,
        "only {empty_starts} seeds started empty: nothing here tests the rule"
    );
}

/// Channels no point of which has weight, beside one that always has: the run
/// spends its whole budget, as a sum some of whose parts are empty must.
#[test]
fn empty_channels_beside_a_populated_one_do_not_end_the_run() {
    let (total, report) = run(
        &[1.0, 0.0, 0.0],
        Budget::Fixed {
            neval: 3_000,
            niter: 8,
        },
        1,
    );
    assert_eq!(report.iterations, 8);
    assert_eq!(report.channel_accepted[1..], [0, 0]);
    assert!((total.integral - 1.0 / 3.0).abs() < 5.0 * total.std_dev);
}

/// The judgement is made on the number of points at which a run expecting just
/// the accepted minimum is missed with the stated probability.
#[test]
fn the_points_drawn_bound_the_chance_of_a_wrong_refusal() {
    let budget = target(500, 400_000_000);
    let most_kept = 500.0 * 1_000.0;
    let n = budget.no_support_points(2, 1_000) as f64;
    let miss = (-MIN_EFFECTIVE_POINTS / most_kept * n).exp();
    assert!((miss / 1.0e-3 - 1.0).abs() < 1e-3, "{miss}");
}
