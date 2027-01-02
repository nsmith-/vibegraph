---
type: Session Report
title: "M3 report: an integrand no point passes is refused early, and one iteration cannot set the χ²/dof"
description: "A run gives up once ln(1000)/20 of its possible kept points have carried no weight (20.8M points where a default card took 119.8M). The iteration χ²/dof divides by the residual's own variance; a channel's is pooled. No σ, error or stop moves on a card with passing points."
status: draft
tags: [sprint-p, vegas, chi2, budget, refusal, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
measured:
  host: "cloud container, 4 vCPU, linux-64, 2027-01-01 and 2027-01-02"
  command: "see each section"
sources:
  - {id: brief, resource: "M3.md", title: "M3 brief"}
---
Starting commit `f543d963`. Gate commit: `f91eba8e`, which merges the
integration branch with sessions C1, G2, H1, M0, R1, R2, S2, U1 and X1 in it; later
commits change only this report. Runs compared with the starting commit used
`dac390a9`; what M3 changed after it is the wording of one warning and two tests.

## What changed

- **`budget.rs`, giving up.** A run ends at the first kept iteration where no
  channel has had a point of weight and the points drawn reach
  `N = K·ln(1000)/20`. `K` is the most points the reported estimate could
  average. The existing "none passed the cuts" refusal follows unchanged, from
  `check_support`. No stop reason was added: the run reports the limit it was
  heading for.
- **`vegas.rs`, χ²/dof of a run or a multiplicity.** Each iteration's residual is
  divided by that residual's variance: the iteration's own plus the mean's, the
  latter at the median iteration. It runs over the iterations that quote a
  variance: `(1/k) Σ (Iₖ − σ̂)² / [σₖ²(1 − 2/k) + m/k]`.
- **`budget.rs`, χ²/dof of a channel.** The iterations' scatter over their mean
  quoted variance, over all of them: `[Σ(Iₖ − Ī)²/(k − 1)] / [Σσₖ²/k]`.
- Nothing is clamped. Both equal the textbook χ²/dof where the quoted errors are
  equal.

Signatures, all inside `vibegraph-lib`: `Budget::no_support_points(warmup,
iteration_points) -> u64`, `chi2_per_dof_about(&[(f64, f64)], center) ->
Option<f64>` (raw variances; it drops what quotes none) and
`pooled_chi2_per_dof(&[(f64, f64)], center) -> Option<f64>`. `combine_kept` is gone.
No command-line option, file format or `VegasResult` field changed.

## Item 1: no passing point

### The rule, and why not the item's

The item asks for the refusal at the first kept iteration without a passing
point. A cut that passes one point in 10⁶ leaves three iterations of 120 000
points empty with probability 70%, so that rule refuses cards a longer run
integrates. Measured: on `e+ e- > mu+ mu-` with `ptl` just under the beam energy
(about 3 points in 10⁶ pass, defaults), seeds 4, 5 and 6 of six had nothing by
the first kept iteration, and seeds 4 and 6 then integrate to 4.68 ± 0.35 and
4.91 ± 0.36 fb. The orchestrator chose the rule above ("option B").

- **The bound.** A cross section is accepted on 20 effective points
  (`MIN_EFFECTIVE_POINTS`). A run expecting just 20 points of weight is given up
  on with probability 10⁻³, one expecting `20m` with `10⁻³ᵐ`.
- **`K` for `--fixed-budget`** is `(niter − warm-up)` iterations.
- **`K` for a target run** is `--max-iters` iterations or half of `--max-points`,
  whichever is less. **Why half (200M of the default 400M):** the run has two
  stages. The pilot may take up to half of the points to adapt the grids and
  choose the iteration count. Its points are not in the reported estimate, and the
  reported stage draws from what is left. No estimate can average more.
- **A wall limit or a stop request.** `integrate` has no wall limit. A stop
  request does not change `K`. It is read after the give-up test, and an empty
  run that is stopped gets the same refusal.

### Measured

`e+ e- > mu+ mu-` at 91.2 GeV with `ptl = 50`, which nothing passes:

| run | before: iterations / points | after |
|---|---|---|
| defaults | 998 / 119.76M | 173 / 20.76M |
| `--neval` 2.21M, the iteration size of GJ-4Jets HT-40to100 | 178 / 393.38M | 32 / 70.72M |

Both runs of each row end in the same refusal. The second row confirms by a run
the point count expected for the card of the item, which is not available here:
70.7M, where that card took 400M.

On the card that passes 3 points in 10⁶, six seeds: the same σ, error and refusals before
and after. Seed 5 is refused in both (Found 1). Seeds 1 to 3 integrate and
then fail the weight scan for lack of weight, in both.

## Item 2: the χ²/dof

### The defect, on the starting commit

- **The printed run value was already sane.** Sprint M (#323) had made it a
  χ² over the run's iteration totals. `ee_to_mumua` with `pta` 39.4–77 and `mmll`
  86–96 (`--fixed-budget --neval 20000 --niter 12`, seeds 1 to 5) reads
  1.697, 0.889, 0.932, 0.552, 0.943. The formula from before #323, rebuilt from the same
  iterations, reads 2.45e272.
- **The channel's value was not.** `e+ e- > mu+ mu- e+ e-` at 500 GeV, `mmll` 86–96,
  `ptl` 40, seed 3, `--neval 20000 --niter 8`: channel 16 reads 55090.
- **What entered the large values.** The old run value was the mean of the
  channels' own values. A channel at the allocation's floor lands a point or two
  an iteration, and most of its iterations quote next to no error. So it was formed
  from per-channel iteration values, not the printed ones, which agree. With
  the variances floored at `f64::MIN_POSITIVE` it gives 1e180 and above; with
  merely tiny ones it gives the 1e6 to 1e10 form. The second is shown on the card above, not
  on card 894, whose inputs I did not have.
- **σ, its error and the stop never read it.** The stop uses its own pooled
  factor. On the card above σ is 91.73 ± 0.60 ab before and after.

After: channel 16 of that run reads 1.00, and the run 1.75 (1.85 before).

### Old against new on 24 seeds a row

Fixed budgets, `--niter 8`. "Old" divides by the iteration's own variance with
zero-variance ones dropped. "Pooled" is the channel form applied to the run, which
I tried first. Cells are the maximum, and the number of runs above 3.

| card | `--neval` | old | pooled | new | σ scatter / quoted error | worst channel, old → new |
|---|---|---|---|---|---|---|
| `e+ e- > u u~ g`, well-behaved | 20000 | 3.91 (1) | 3.69 (1) | 3.86 (1) | 0.85 | 3.53 → 3.04 |
| `e+ e- > u u~ g g`, well-behaved | 20000 | 3.23 (1) | 2.48 (0) | 2.99 (0) | 1.10 | 13.7 → 4.2 |
| the same, low budget | 1000 | 3.43 (1) | 2.22 (0) | 3.34 (1) | 0.82 | 33.9 → 3.2 |
| `p p > l+ l- j`, well-behaved | 50000 | 1.81 (0) | 1.81 (0) | 1.81 (0) | 1.15 | 5.79 → 2.82 |
| the same, low budget | 5000 | 3.97 (2) | 3.34 (1) | 3.91 (1) | 0.67 | 21.4 → 2.65 |
| `e+ e- > mu+ mu- e+ e-`, cut, spiking | 20000 | 31.4 (7) | 1.89 (0) | 24.7 (6) | 1.74 | 5.5e4 → 5.5 |
| the same, low budget | 1000 | 189 (6) | 2.24 (0) | 179 (5) | 2.22 | 5.0e4 → 5.4 |
| `e+ e- > u u~ u u~ QCD^2==2`, signed, low budget (bias +3.1 ± 1.2%) | 2000 | 2.33 (0) | 2.09 (0) | 2.31 (0) | 0.86 | 57 → 4.2 |

No form sees the bias of the signed card, which is half its quoted error. The
pooled form hides the spiking card's warning, so the run does not use it.

### The spiking card, every run

σ converged: 94.364 ± 0.071 ab, from three seeds at `--neval` 800 000. Pull is the
distance from it in the run's quoted errors.

| seed | `--neval 20000`: old | pooled | new | pull | `--neval 1000`: old | pooled | new | pull |
|---|---|---|---|---|---|---|---|---|
| 1 | 0.64 | 0.56 | 0.62 | -3.5 | 0.77 | 0.65 | 0.72 | -1.5 |
| 2 | 2.31 | 1.04 | 1.80 | +0.5 | 27.58 | 0.87 | 23.36 | +1.2 |
| 3 | 1.85 | 1.55 | 1.75 | -4.3 | 1.07 | 1.07 | 1.05 | -4.2 |
| 4 | 0.48 | 0.49 | 0.48 | -6.8 | 1.08 | 0.91 | 1.04 | -7.2 |
| 5 | 0.98 | 0.89 | 0.97 | -5.7 | 5.28 | 1.37 | 2.76 | -0.1 |
| 6 | 0.15 | 0.09 | 0.14 | +0.9 | 1.01 | 0.95 | 1.00 | -1.4 |
| 7 | 31.44 | 0.88 | 24.67 | +0.7 | 4.13 | 1.01 | 3.93 | +0.2 |
| 8 | 1.75 | 1.89 | 1.78 | -2.9 | 1.74 | 1.83 | 1.74 | -3.0 |
| 9 | 2.38 | 0.79 | 1.99 | +0.2 | 7.62 | 1.02 | 7.45 | +0.6 |
| 10 | 3.71 | 1.07 | 3.39 | +0.7 | 0.46 | 0.54 | 0.47 | -2.3 |
| 11 | 1.67 | 1.79 | 1.71 | -3.6 | 0.76 | 0.63 | 0.74 | -1.7 |
| 12 | 0.16 | 0.17 | 0.16 | -2.0 | 0.71 | 0.69 | 0.70 | -3.3 |
| 13 | 3.02 | 0.70 | 1.36 | +0.3 | 1.57 | 1.56 | 1.57 | -5.1 |
| 14 | 0.30 | 0.37 | 0.31 | -5.2 | 1.08 | 0.93 | 1.04 | -3.2 |
| 15 | 6.98 | 1.10 | 6.74 | +0.0 | 1.79 | 1.19 | 1.56 | +1.1 |
| 16 | 3.60 | 1.40 | 3.38 | -1.0 | 0.55 | 0.26 | 0.50 | +1.2 |
| 17 | 7.77 | 0.90 | 6.75 | +0.4 | 11.26 | 1.22 | 8.96 | +0.8 |
| 18 | 1.41 | 1.36 | 1.37 | -4.2 | 0.43 | 0.40 | 0.42 | -3.2 |
| 19 | 1.85 | 1.73 | 1.81 | -1.0 | 2.29 | 2.24 | 2.33 | -2.2 |
| 20 | 0.59 | 0.56 | 0.59 | -5.0 | 0.88 | 0.81 | 0.87 | -4.0 |
| 21 | 1.20 | 1.30 | 1.22 | -4.1 | 0.53 | 0.45 | 0.53 | -3.0 |
| 22 | 1.18 | 0.90 | 1.12 | -4.2 | 0.80 | 0.61 | 0.81 | -1.6 |
| 23 | 10.31 | 0.61 | 6.15 | +1.4 | 188.78 | 0.97 | 178.87 | +0.9 |
| 24 | 2.88 | 0.66 | 1.44 | +0.4 | 1.43 | 1.06 | 1.43 | -1.1 |

The new form reads above 3 on 11 runs, the old one on 13. The two that drop
below are seed 13 (3.02 → 1.36, pull +0.3) and low-budget seed 5 (5.28 → 2.76,
pull −0.1). Neither is off the converged value.

### What can still fool it

- **A run where most iterations quote a tiny but positive error.** The median is then
  tiny too, and the value can be large without a real disagreement. A rare cut is the
  card that comes closest: most of its iterations accept nothing. Those quote
  no variance at all and are left out. The card with 3 passing
  points in 10⁶ shows it (table below). I know no card that produces a majority of tiny positive
  ones in the run's total, where every channel would have to be at its floor at once.
- **A run where only one or two iterations quote a variance.** `k` counts those, while
  the centre is the mean over every kept iteration.
  - One: the value is null, although σ averages more iterations.
  - Two: it is mildly misleading. The form assumes the centre is the mean of the `k` it counts.
    Two iterations of one accepted point each (`x ± x`) among `K` read 0 at `K = 2`, 0.50 at
    4, 1.28 at 10 and 1.98 at 500, where about 1 would be right. Five read 1.23 at 500.
  - Two *precise* iterations among empty ones read high (`1 ± 0.1` twice among 4: 50).
    That is a real disagreement with the empty ones, and not an artefact.
- **A run whose iterations agree on a value that misses the tail** (Found 2).
- **`IterationCombination::InverseVariance`.** The formula gives the variance of a residual about
  an *unweighted* mean, so it is only approximate there. Only tests use that
  combination: it is `dead_code` outside them, and every production caller takes the
  default. The one golden value that uses it moved from 0.8129 to 0.8467.
  Its σ and error are unchanged.

The rare-cut card, run value by version (seed 5 is refused in all three):

| seed | starting commit | `2718ddbf` (the formula of `278aed07`), counting iterations without variance | `dac390a9` |
|---|---|---|---|
| 1 | 0.448 | 74.3 | 0.449 |
| 2 | 0.669 | 35.0 | 0.671 |
| 3 | 0.658 | 46.3 | 0.659 |
| 4 | 0.624 | 43.5 | 0.625 |
| 6 | 0.566 | 47.3 | 0.567 |

### Who reads the value

No gate or threshold in the repository compares an iteration χ²/dof with a
number, except one unit test. The run log, `progress` records, the result and the artifact print
it. `cli_fixed_energy`, `cli_output_ldjson` and `cli_ranking` check that it is
present or echoed. Every `validate_*` target, `spine_sigma`, `decay_widths`,
`diagram_channel`, `cli_decay*`, `cli_onshell_veto` and `cli_config_share` gate on
the *seed* χ² of `seeds::combine`, which this does not touch. The unit test
`a_wide_split_with_empty_iterations_still_converges` was tightened, from below
1000 and 100 to below 10 for both.

## Unchanged cards

Starting commit against `dac390a9`, `e+ e- > u u~ g g`, the `mumua` cut cell, the
spiking card and `p p > l+ l- j`, seeds 1 to 5, `--fixed-budget` and `--target-rel 0.02`: 40 pairs. Every
result field is equal outside χ²/dof, version and timings.

## Tests

Each mutation was applied to `vegas.rs` or `budget.rs` at `dac390a9`, and the `budget`
and `vegas` library tests were run: 120 pass without one.

| test | compares against | cannot see |
|---|---|---|
| `a_near_zero_variance_iteration_cannot_set_the_chi2` | a bound on a run fed one such iteration | a majority of them |
| `a_zero_variance_iteration_enters_the_channel_chi2_by_its_residual` | the value by hand | whether the channel is the right level to pool |
| `equal_errors_give_the_textbook_chi2` | `Σ(x−x̄)²/σ²/(k−1)` | unequal errors |
| `a_missed_region_and_a_spike_still_raise_the_run_chi2` | a threshold on two built runs | the miss all iterations share |
| `a_run_of_mostly_empty_iterations_reads_as_consistent` | the value with the empty ones removed | tiny positive variances |
| `an_empty_fixed_budget_ends_at_the_first_iteration_that_decides_it` | the iteration on either side of the threshold | a wrong `MIN_EFFECTIVE_POINTS` |
| `an_empty_target_run_gives_up_in_its_pilot` | iteration count, no reported stage | the caps the command line passes |
| `a_rare_cut_the_budget_can_integrate_is_not_given_up_on` | 40 seeds on a window integrand | a split that moves once a channel is hit |
| `empty_channels_beside_a_populated_one_do_not_end_the_run` | the run completes | parts of a multiplicity sum, which share the same list |
| `the_points_drawn_bound_the_chance_of_a_wrong_refusal` | `e^(−pN)` in closed form | correlated draws |
| `a_target_run_no_point_of_which_passes_is_refused_before_its_caps` (CLI) | the refusal text and iteration 35 on a real card | the census of a matrix-element zero |
| `a_point_that_would_pass_after_the_run_gives_up_is_not_waited_for` (CLI) | the refusal text and 12192 points | how often it happens: the seed scan above |

| mutation | result | tests of this session that fail |
|---|---|---|
| divide by the iteration's own variance alone | 4 fail | `a_near_zero_variance_iteration…` |
| own variance without the factor `1 − 2/k` | 5 fail | `equal_errors…`, `a_near_zero_variance_iteration…` |
| mean variance for the median | 3 fail | `a_missed_region_and_a_spike…` |
| count iterations that quote no variance | 2 fail | `a_run_of_mostly_empty_iterations…` |
| the run's form for a channel | 4 fail | `a_zero_variance_iteration_enters_the_channel…`, `a_missed_region…`, `a_near_zero…` |
| give up at the first kept iteration | 4 fail | `a_rare_cut…`, `an_empty_fixed_budget…`, `an_empty_target_run…` |
| never give up | 3 fail, and both CLI tests | `an_empty_fixed_budget…`, `an_empty_target_run…` |
| give up when any channel is empty | 1 fails | `empty_channels_beside…` |
| draw the reported stage after an empty pilot | 1 fails | `an_empty_target_run…` |
| a miss probability of 0.1 for 10⁻³ | 4 fail | `the_points_drawn_bound…`, `an_empty_fixed_budget…`, `an_empty_target_run…` |

The two CLI tests ran under their mutation at `f91eba8e`.

## Gates

All at `f91eba8e`, after `VIBEGRAPH_FETCH_CONSENT=1 pixi run fetch-refdata`.

| command | result |
|---|---|
| `cargo fmt --all --check` | rc 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | rc 0 |
| the same with `--features vibegraph/extended-validation,vibegraph-lib/extended-validation` | rc 0 |
| `cargo test --workspace --no-fail-fast` | 90 binaries: 2702 passed, 0 failed, 32 ignored |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | 90 binaries: 2702 passed, 0 failed, 32 ignored |
| `pixi run --skip-deps validate-sigma` | 8 passed, 0 failed, 33 ignored |
| `pixi run --skip-deps validate-hadronic` | 22 passed, 0 failed, 26 ignored |
| `python3 scripts/kb.py lint` | 0 errors |

The ignored tests are the long tier and the probes.

## closes_when

- **`zero-weight-integrand-runs-to-point-cap`: not met as worded.**
  - "refuses with the existing refusal": met, `cli_no_passing_point`.
  - "at the first kept iteration in which no point has passed": **not met**, by the
    orchestrator's decision, for the reason above. A default target run refuses after
    17% of the points it took before.
  - "with a test": met. "Cards with passing points are bit for bit": met on the 40
    pairs, except for the χ²/dof, which item 2 changes.
  - The item stays open until its wording changes.
- **`vegas-printed-chi2-overflows`: met.**
  - "a near-zero-variance iteration or channel cannot blow it up": by the forms above,
    with the exposure stated.
  - "with a test that feeds one": one of each, rows 1 and 2 of the test table.
  - "reads sanely on a cut cell": 1.694, 0.875, 0.924, 0.546 and 0.945 on the item's
    `mumua` cell, seeds 1 to 5, and the spiking card's channels 5.5 at most.
  - The note on card 894 is explained by mechanism, not read on that card.

## Errors in the brief, and corrections to my own work

- The brief expects the 1e180 values on the starting commit. #323 had fixed the run's
  value there; the channel's was the one left.
- The brief's rule for item 1 refuses cards that integrate (above).
- My first χ² used the pooled ratio for the run. It hid the
  heavy-tail warning, and I replaced it.
- My second counted iterations without variance, which broke rare cuts, as above.
  The orchestrator had accepted that version, and was told of the change.
- I missed a test that the give-up rule breaks until the full gate (next section).

## Decisions

- Option B for item 1, chosen by the orchestrator.
- The form of both χ² values, decision P5. P5 was taken with the version that
  counted zero-variance iterations in the run's value; they are now left out.
- `a_declared_integrand_that_vanishes_is_withdrawn` expects 3 iterations, not 6: the run
  now gives up there.
- **A test outside my files changed**, by one seed (accepted by the orchestrator).
  `cli_support_refusals`, `a_cross_section_carried_by_one_point_is_refused`, runs 2 + 2
  iterations on a cut that passes about 2 points in 10⁴. On its seed 20261104 the one
  passing point comes in the last iteration, after the run has now given up, so the refusal reads
  "none passed the cuts" instead of "an effective 1 point". Seed 20261111 has
  its point earlier; the assertions are unchanged.
  - **3 of 47 seeds scanned change which refusal they get**, for this reason: they held 1, 1
    and 2 passing points, all after that iteration. The other 44 keep their text, and
    all 47 are refused before and after.
  - The old seed is pinned on its new refusal, with the number of points tried, in
    `cli_no_passing_point`. The give-up warning states that count and no more.

## Concepts corrected

[Convergence stop rule](../../../phase-space/convergence-stop-rule.md): the two
forms and why they differ, "Giving up on an integrand with no weight", and the
calibration note.

## Found

1. **A rare cut can be refused because its reported stage was sized from empty
   iterations.** The pilot's last five iterations fix the iteration count. If they accepted
   nothing, the reported stage gets 2 iterations, and the run is refused below 20
   effective points after 60M points. Seed 5 of the card with 3 passing points in 10⁶
   does this at default settings; so does one seed of the window integrand in the new tests.
2. **18 of 48 runs of the spiking card are 3 or more quoted errors low, and no χ²
   says so.** `e+ e- > mu+ mu- e+ e-`, √s = 500 GeV, `mmll` 86–96, `ptl` 40, 34 channels.
   The pulls run from −3.0 to −7.2 with the value between 0.3 and 1.8. The quoted
   error is too small in exactly the runs that miss the tail.
   `convergence-stop-biased-low-on-heavy-tails` has the same mechanism but is
   about the early stop, and these are fixed budgets;
   `chi2-per-own-sigma-misreads-heavy-tails` asks for a companion statistic.
   Neither covers the quoted error itself. This card is a cheap reproduction for both.
3. **`chi2-per-own-sigma-misreads-heavy-tails` needs an edit.** It says
   `combine_channels` averages each channel's `combine_kept` value. That function is
   gone, and the run's value has not been an average since #323.
4. **The bound on a wrong refusal holds for the split drawn while the run is
   empty.** A Neyman split could move points to a small channel once it had one of weight,
   so such a run could have accepted more than the bound assumes.
