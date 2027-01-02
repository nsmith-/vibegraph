---
type: Algorithm
title: "Convergence-targeted integration: --target-rel and the stop rule"
description: "integrate stops when the sum of channel variances, each widened by a pooled consistency factor max(1, emp/quoted), meets --target-rel (0.1% default) after min_iters, capped at 500 iterations."
status: draft
tags: [phase-space, vegas, stop-rule, target-rel, budget]
generated: {by: claude-code/claude-opus-5-5, at: 2026-10-09}
verified: [{by: claude-code/claude-opus-5-5, at: 2026-10-09}]
sources:
  - {id: n31-i4, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/31-perf-sprint-3-plan.md#L243-L328", title: "Note 31 I4 (convergence-targeted integration)"}
  - {id: n32-s51, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/32-perf-addendum-plan.md#L478-L597", title: "Note 32 §5.1 (S3: --target-rel becomes the default)"}
  - {id: n32-s54, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/32-perf-addendum-plan.md#L749-L793", title: "Note 32 §5.4 (χ²/dof overflow on wide splits)"}
  - {id: n32-s7, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/32-perf-addendum-plan.md#L865-L955", title: "Note 32 §7 (time to target; the stop consumed the overflow)"}
  - {id: n34-w1, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/34-draw-followup-plan.md#L145-L250", title: "Note 34 S1 Part C and S2 (stop-scale calibration; the llj ladder misread)"}
  - {id: n34-s3, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/34-draw-followup-plan.md#L251-L325", title: "Note 34 S3 (few-accepted-point iterations drive the inflation)"}
  - {id: n34-ttt, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/34-draw-followup-plan.md#L338-L415", title: "Note 34 §3 (llj converges; cap raised to 500)"}
  - {id: n41-fa, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/41-mlm-feature-sprint-plan.md#L1823-L2005", title: "Note 41 F-A (a single spike holds the χ² stop)"}
  - {id: n41-p12, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/41-mlm-feature-sprint-plan.md#L2299-L2557", title: "Note 41 P12 (the pooled consistency factor)"}
  - {id: n41-m6, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/41-mlm-feature-sprint-plan.md#L2702-L2915", title: "Note 41 M6 (a target run that never stopped)"}
measured:
  - {commit: 098c9e2, host: "M3 Max", command: "vibegraph integrate <proc card> --run-card <run card> --target-rel 0.001 -j 1, seeds 20260719-21"}
  - {commit: d2b4b7b, command: "vibegraph integrate pp_to_ll_0j2j_mlm --target-rel 2e-3 --neval 200000 --max-iters 24, seeds 20260928-30; d2b4b7b is the old-χ² base arm, the pooled arm is P12's build (tree d4b8ae3)"}
---

# Convergence-targeted integration

## The mode

`vibegraph integrate` runs in **convergence mode by default**: it iterates
until σ's relative uncertainty reaches `--target-rel` (default `1e-3`,
`vibegraph-cli/src/integrate.rs:126`). `--fixed-budget` instead spends exactly
`--neval × --niter` and stops; it is the mode a banked run is reproducible
under, since a target run's length depends on the variance it measures. Every
caller that wants a fixed budget (CLI tests, `generate_samples.sh`,
`scripts/acceptance.sh`, the validation gates) says so explicitly.[^n32-s51]

| Flag | Default | Role |
|---|---|---|
| `--target-rel` | `1e-3` | the relative error to reach |
| `--neval` | 120 000 | points per iteration (subject to the floors) |
| `--min-iters` | 6 | iterations before a stop is considered |
| `--max-iters` | 500 | safety cap; reaching it reports the run gave up, with the achieved δ |
| `--max-points` | 4e8 | evaluation cap over all channels and iterations |
| `--allocate` | `neyman` (target) / `by-alpha` (fixed) | [phase-space/channel-budget-allocation](channel-budget-allocation.md) |

`Budget::Target` and `StopReason` (`TargetMet`, `TargetForecast`, `MaxIters`,
`MaxPoints`, `Aborted`, `Budget`, `Constant`) live in
`vibegraph-lib/src/budget.rs`. A target runs in two stages: the pilot stops
under this rule and fixes the iteration count of a fresh reported stage, whose
estimate alone is reported. `TargetForecast` marks a run whose pilot met the
target and whose reported stage quotes an error above it: that stage meets the
target in expectation, not in every run. The run is a hard
split, one grid per channel, so the rule is written per channel.

## Giving up on an integrand with no weight

An integrand none of whose points has weight (the cuts reject every one, or
`|M|²` vanishes) has no error to converge. Either mode ends at the first kept
iteration by which no point of any channel has had weight and

```
N ≥ K · ln(1000) / 20
```

points have been drawn, 20 being `MIN_EFFECTIVE_POINTS`, the effective points a
cross section is accepted on, and `K` the most points the reported estimate could
average (`Budget::no_support_points`). The refusal is then the one a completed
run gets, which tells the cuts from the matrix element by the census.

- **`K`** is `(niter − warm-up)` iterations for a fixed budget. For a target it
  is the smaller of `--max-iters` iterations and **half** of `--max-points`: the
  pilot takes up to half, its points are not in the reported estimate, and the
  reported stage draws what is left.
- **The bound.** A run expecting just 20 points of weight is given up on with
  probability 1e-3, one expecting `20m` with `1e-3ᵐ`. It holds for the split the
  run draws while empty. A Neyman split would move points onto a channel once it
  had a point of weight, so a run whose only live channel holds a small part of
  the split could have accepted more than the bound assumes.
- **Why not at the first kept iteration.** A cut passing one point in 10⁶ leaves
  three iterations of 120 000 points empty 70% of the time.
- **What it saves.** `e+ e- > mu+ mu-` at 91.2 GeV with `ptl = 50`, defaults: 173
  iterations and 20.8M points, where the full run took 998 and 119.8M. At
  2.21M points an iteration, the size of GJ-4Jets HT-40to100: 32 and 70.7M
  against 178 and 393.4M.
- **A sum with some empty parts** is not given up on: the rule reads every
  channel of every part together.

## Preconditions

Each exists because a stop is a claim about an error bar, and error bars here
are known to be optimistic:

1. **The combination must be unweighted.** Lepage's `1/σ²` weighting is biased
   by the correlation between an iteration's estimate and its own variance,
   and the bias comes with a small error bar: exactly what makes a convergence
   test stop early on a wrong number. A `Target` budget panics on
   `IterationCombination::InverseVariance` rather than read its error. The
   warm-up iterations are discarded before combining
   ([phase-space/vegas-iteration-combination](vegas-iteration-combination.md)).
2. **A minimum iteration count**, `max(min_iters, warmup + 2)` (`budget.rs:948`),
   so the consistency factor has at least two kept iterations to measure.
3. **A consistency factor** on each channel's variance, below.

## The stop test: a pooled consistency factor per channel

The run stops when

```
scaled_rel = √( Σ_j  quoted_j · max(1, emp_j / quoted_j) ) / Σ|w|  ≤  target_rel
```

(`scaled_rel`, `budget.rs:1209`; the factor is `pooled_scale`, `budget.rs:493`).
`Σ|w|` is the integral of the weight's modulus, which is σ unless weights are
negative. A signed run whose σ is lost in the cancellation can therefore meet its
target: it stops as `target_met` and, unless one iteration sets its error, is accepted
with a warning that the target was not on σ ([P15](../sprints/v06-backlog-sweep/decisions/P15-accept-cancelling-cross-sections-with-a-warning.md)).
For channel `j`'s `k` kept iterations, about their plain mean `Ī`:

```
quoted = Σ σ_i² / k²                          (the variance the mean claims)
emp    = Σ (I_i − Ī)² / k² · k/(k − 1)        (the scatter it actually shows)
```

The mean is plain whatever counts the iterations drew: under Neyman a count is
chosen from earlier iterations' variances, which a tail point inflates, and
weighting by counts read `bbx_to_ccx_emmm_qcd0` 0.10–0.14% of σ low
([floor-bound-neyman C1](../sprints/floor-bound-neyman/sessions/C1-report.md)).

So the widened variance is `max(quoted, emp)`: a channel whose iterations
disagree by more than they claimed is charged its measured scatter, and never
more. It is the PDG scale-factor treatment applied per channel, where the
inconsistency lives, so one inconsistent channel widens its own term and not
the terms of channels that agree with themselves. One iteration gets factor 1;
two get `(I₁ − I₂)²/(σ₁² + σ₂²)`; on equal iterations with equal errors the
factor equals χ²/dof (pinned by `the_stop_scale_is_the_scatter_of_the_mean_over_its_quoted_variance`).
Zero-variance iterations need no filter: the pooled factor never divides by one
iteration's variance.

### Why not χ²/dof of each iteration against its own error

The obvious alternative, `max(1, χ²/dof)` with χ² formed against each
iteration's own `σ_i`, fails on heavy tails. Per-point weights of the σ-carrying channels have a Pareto tail index
near 2 ([phase-space/vegas-grid-weight-tail](vegas-grid-weight-tail.md)), so an
iteration that draws one point far out in the tail quotes both a shifted
integral *and* a large `σ_i`. A χ² against each iteration's own error then reads
that iteration as consistent and every quiet iteration as many of their own
small σ from the mean it shifted, and the factor decays only as `1/(n − 1)`.
On a matched `p p > e+ e- + 0,1,2 jets` target run, one point in a two-jet
channel carrying 0.004% of σ put that channel's χ²/dof at 5675; the χ²-scaled
error never fell below 2.4e-3 in 17 iterations (a 2e-3 run was still going at
32), while the five-seed fixed sweep scattered *less* than its quoted errors
(χ²/dof 0.42).[^n41-fa][^n41-m6] The pooled factor compares the spike with the
scatter it really adds to the mean: no channel exceeds 1.8 after iteration 5,
and the run stops at iteration 8 on the error bar the seed spread supports.
`a_single_spike_holds_the_chi2_stop_and_not_the_pooled_one` keeps the old rule
inside the test as the comparison.[^n41-p12]

Measured after the change, at `--target-rel 2e-3`: `pp_to_ll_0j2j_mlm` stops at
8–10 iterations (the χ² rule, after channel merging, at 11–15) with 1.4× fewer
points, and on seed 20260928 the stopped artifact is byte-equal to the
fixed-budget one; `pp_to_llj_mlm` stops at 6–9, within one iteration of the old
rule, identical σ where they stop together. A fixed budget is unaffected byte
for byte; only the stop decision, `ConvergenceReport::scaled_rel`, the progress
projection and the log line ("consistency-scaled") changed.

## Wide splits: what the stop reads, and what it still cannot do

- **The minimum wall time is said after the first iteration.** The stop rule
  cannot fire before iteration `max(--min-iters, warm-up + 2)`, which is 6 by
  default. Every iteration spends at least each channel's accepted-point floor.
  After iteration 1, a `--target-rel` run says how long that minimum takes:
  - the bound is the next iteration's allocation (floors included), times the
    iterations still required, times iteration 1's ns/eval;
  - it is logged as a warning where the floor, not `--neval`, sets the
    iteration's size, and as information otherwise;
  - it is recorded as the result's `min_wall_s_lower_bound`.

  It bounds the earliest stop, not the run, and says so: once the grids move
  points into the region the cuts pass, a point costs more. On the post-S2
  baseline the six-iteration actuals were 1.5–8× the bound (card 32: 115 s
  bound, 937.8 s actual; see
  [the floor-schedule measurement](../performance/target-run-floor-schedule.md)).
  The result also records `first_iteration_below_target`. Where that is
  earlier than the stop, the run logs that the stop rule's minimum, not the
  target, set its length.
- **The stop rule's minimum is kept, not shortened.** Stopping at warm-up + 2
  when the target is first met was screened and rejected: card 196 met its
  target at iteration 5, lost it, and stopped at 11
  ([floor schedule](../performance/target-run-floor-schedule.md)). It is one
  instance of the design principle recorded in
  [the multichannel estimator](multichannel.md): start conservative and let
  kept iterations earn confidence; the lever for speed is better maps.
- **The run is projected from its error once two iterations are kept.** From
  iteration warm-up + 2, and at every kept iteration after it, a `--target-rel`
  run says where it is heading:
  - the error of a mean over `k` kept iterations falls as `1/√k`, so the target
    needs `k·(scaled/target)²` of them, and never fewer than the stop rule's
    minimum allows;
  - each remaining iteration is priced at the latest iteration's points and
    ns/eval, which by then include the grids' move into the accepted region;
  - the caps leave `--max-iters` iterations, and as many of this size as
    `--max-points` has room for. Where they end the run first, a warning says so
    once, with the error the run will stop at, `scaled·√(k/(k + n))` after its
    `n` reachable iterations;
  - the result records the first projection as `projected_wall_s`, and whether
    any projection hit the caps as `projected_cap_hit`.

  The first projection reads the widened error of two kept iterations, whose
  consistency factor is a one-degree-of-freedom χ², so it scatters: on a toy
  whose iterations do not improve, 200 seeds ran 0.44–1.35× the first
  projection's iterations (10th–90th percentile, median 1.00, range
  0.11–1.94). It overstates more often than it understates; later projections
  close in. On card 32 (1068 channels), the projection's arithmetic at
  iteration 4 (quoted error 7.97% standing in for the widened one, which is no
  smaller) is 2·7.97² ≈ 127 kept iterations, 125 more at iteration 4's
  201.7 s: about 25 000 s, against the 37 346 s its iterations took to the cap
  and the 115 s of the earliest-stop bound. The run itself predates the
  projection; this is the arithmetic on its record, not a projection it
  logged.
- **No single iteration's variance can set the reported χ²/dof.** The stop never
  reads it.[^n32-s7][^n32-s54] Two forms, one for each level
  ([sprint P M3](../sprints/v06-backlog-sweep/sessions/M3-report.md)):
  - **A run, and each multiplicity** (log line, progress records, result,
    artifact): over each kept iteration's own total `Iₖ ± σₖ` summed over the
    channels, `(1/k) Σ (Iₖ − σ̂)² / [σₖ²(1 − 2/k) + m/k]`, `m` the median
    `σₖ²`. The denominator is the variance of the residual, the iteration's own
    error and the mean's, the latter at the median iteration. Iterations that
    quote no variance are left out, of `k` too. Counted by their residual, they
    set the value on a rare cut: `e+ e- > mu+ mu-` with a `ptl` that passes 3
    points in 10⁶ read 35–74 over five seeds so, and 0.4–0.7 without them.
  - **A channel**: the pooled ratio of the stop rule without its floor at 1,
    `[Σ(Iₖ − Ī)²/(k − 1)] / [Σσₖ²/k]`.
    An iteration without variance counts by its residual.
  - Both are the textbook χ²/dof where the quoted errors are equal.
  - **Why the run does not use the pooled ratio.** One spike quotes an error as
    large as its shift and hides the disagreement. On `e+ e- > mu+ mu- e+ e-` with
    `mmll` in [86, 96] and `ptl > 40` (34 channels, 24 seeds each at `--neval`
    20000 and 1000, `--niter 8`), whose seeds scatter by 1.7 and 2.2 times the
    quoted error, residuals over `σₖ²` alone read above 3 on 13 of 48 runs, this
    form on 11, the pooled ratio on none.
  - **Why a channel does.** A floor-bound channel lands a point or two an
    iteration, and most of its iterations quote next to no error. Over `σₖ²`
    alone one channel of the same card read 55090; pooled it reads 1.0.
  - **What neither sees.** The runs of that card more than 3 quoted errors from
    the converged σ, 18 of 48, all read below 3 under every form: their
    iterations agree on a value that misses the tail.
  - Until sprint M the run's value was the mean of the channels' values over
    variances floored at `f64::MIN_POSITIVE`, which read 1e250 and more.
  - The `integrate` result carries the per-iteration totals in its `iterations`
    array, with each iteration's per-channel points, accepted points and floors.
- **The run-level statistic is calibrated on light-tailed cards.** Calibration
  sweeps (sprint M S1, 2026-11-30, release build at 2ded31f) ran
  `--fixed-budget --neval 20000`, and read the form then in force, residuals over
  `σₖ²` alone, from which the present one differs by a few percent on such cards:
  - e+e- → uūg (4 channels), 100 seeds at K = 4 and 100 at K = 10, read mean
    0.974 and 1.007, medians 0.716 and 0.921 against χ²_{K−1}/(K−1)'s 0.786
    and 0.928;
  - e+e- → μ+μ-e+e- (34 channels), 40 seeds, read mean 1.109.

  Per iteration index, the quoted variance matches the across-seed scatter of
  the iteration's own total (ratio 0.87–1.10). Iterations of one seed are
  uncorrelated (mean pairwise correlation −0.02 to 0.00). An iteration's
  deviation and its own quoted variance correlate at +0.3 to +0.8, the own-σ
  heavy-tail effect
  ([chi2-per-own-sigma-misreads-heavy-tails](../backlog/validation/chi2-per-own-sigma-misreads-heavy-tails.md)).
  On e+e- → uūggg with jet cuts (96 channels, 20 seeds), the quoted variance
  is understated by 1.10–1.44 and the statistic reads high (mean 1.47).
  At the default warm-up of 2, `--niter 6` keeps K = 4 iterations, so a single
  run's value follows χ²₃/3: median 0.79, p10 0.19. Readings of 0.1–0.4 are
  unremarkable one at a time.
- **Few-accepted-point iterations still inflate the factor.** On the `2 → 6`
  rows a channel iteration with one to three accepted points has a tiny but
  positive variance; there are no all-points-cut iterations. Under the χ²
  factor, `scaled_rel/achieved_rel` spanned ×3.4–×758 after the accepted-point
  floor, so a 1% target fires on some seeds and 0.2% cannot, while the plain
  quoted error tracked the seed spread.[^n34-w1][^n34-s3] Re-measured under the
  pooled factor (2026-10-17), it does not persist: no kept channel-iteration on
  either 2→6 row holds fewer than 49 accepted points, and the stop factor is
  ×1.01–1.12 at 600k and ×1.00–1.35 at 1.2M
  ([two-to-six-gate P1](../sprints/two-to-six-gate/sessions/P1-report.md),
  [B1](../sprints/two-to-six-gate/sessions/B1-report.md)), so `budget.rs` needs
  no minimum-accepted qualification.

## `pp_to_llj` converges, at 140–156 iterations

`pp_to_llj` at the default 0.1% target needed 140/156/145 iterations
(16.8–18.7M evaluations, three seeds, measured 2026-08-07 under the χ²-scaled
stop then in force, and before channel merging; not re-measured under the
pooled factor), which is why `--max-iters` is 500: the
cap is a safety bound a converging run never touches, and a stock run stopped at
the same iteration with a SHA-256-identical artifact after the cap was raised.
At its achieved accuracy the row is at CPU parity with MadGraph; the remaining
cost is its map quality (9× MadGraph's points) times its χ²/dof ≈ 1.38 through
the χ²-scaled stop of the time.[^n34-ttt] The per-row time-to-target tables are
[performance/integration-vs-madgraph](../performance/integration-vs-madgraph.md).

The row's σ ladder once appeared to climb with budget and was read as a
convergence defect. A 40-seed-per-rung ensemble put the estimator's
expectation flat from 150k up (the drift hypothesis dies at 7.3σ); the recorded
ladder was one five-seed draw 2.3σ low at its bottom rung, and five-seed scatter
understated the row's per-seed spread by 2–5×. That is the case behind the
rung-to-rung rule in `AGENTS.md`'s physics-validation section; the budgets
the gates use are [validation/budget-alignment-rule](../validation/budget-alignment-rule.md)
and [validation/seed-sweeps-and-budget-ladders](../validation/seed-sweeps-and-budget-ladders.md).

## Calibration

When the mode was introduced, 2 processes × 2 targets × 2 allocations × 8 seeds
met their target 64/64, seed χ²/dof 0.44–1.14, sd/quoted ≤ 1.07 (llj
over-covers by ~25%).[^n31-i4] That calibration predates the pooled factor; the
mixed-row target runs above agree with their ten-seed fixed sweep (+0.5σ).

[^n32-s51]: Note 32 §5.1 S3: `--target-rel` became the default mode.
[^n32-s7]: Note 32 §7: the stop consumed the χ²/dof overflow on wide splits (fixed in `61e578f`).
[^n34-w1]: Note 34 S1 Part C: the factor is not calibratable as a constant on wide splits; S2: the llj ladder misread.
[^n34-s3]: Note 34 S3: few-accepted-point iterations, not empty ones, drive the inflation.
[^n41-fa]: Note 41 F-A: one spike holds the χ² stop.
[^n41-m6]: Note 41 M6: a 2e-3 target run that never stopped.
[^n41-p12]: Note 41 P12: the pooled factor and its measurements.
[^n34-ttt]: Note 34 §3: llj converges at 140–156 iterations; the cap raised to 500.
[^n31-i4]: Note 31 I4: hard split, Neyman under a target, the 64/64 calibration.
[^n32-s54]: Note 32 §5.4: the overflow is expected on hundreds of channels.
