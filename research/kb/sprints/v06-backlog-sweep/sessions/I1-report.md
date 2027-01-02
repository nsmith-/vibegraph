---
type: Session Report
title: "I1 report: a σ lost in cancellation is reported as a bound, and the refused VBS cards were a τ map that misses high ŝ"
description: "The support floor counts |w|. A signed run it passes but cannot measure is accepted as an interval, or refused where one iteration sets the error. 709 and 764 are a missed region: the inverse-square τ map. Three final-state legs or more now draw log τ, and every pair-mass minimum bounds ŝ."
status: draft
tags: [sprint-p, vegas, interference, support, refusal, tau-map, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
measured:
  host: "cloud container, 4 vCPU, linux-64, 2027-01-01 and 2027-01-02"
  command: "see each section"
sources:
  - {id: brief, resource: "I1.md", title: "I1 brief"}
---
Starting commit `fd9b238f`. Gate commit of the first part (sections 1 to 6): `6cc8728f`. The second part, the bound on ŝ
(`cc14b7fb`) and the τ rule (`9520e5cc`), is section 7, gated at `e85e3075`.

## What changed

- **The floor of 20 effective points is on `Σ|w|`.** It was on `Σw`. The two are one
  number, to the bit, where no weight is negative.
- **A σ lost in the cancellation is a bound.** Where the points carry `Σ|w|` and the
  signed size is below 20 (an error above about 22% of σ), `integrate` writes the
  artifact and warns with the interval of two quoted errors, in pb or GeV and as a share
  of `Σ|w|`.
- **Not where one iteration sets the error.** With the heaviest of `k` kept iterations at
  `max(1/2, 3/(k + 2))` of the variance or more, the run stays refused (`OneIteration`).
- **The result record** has `effective_points` and `support_points`. Schema 4 stays.
- **A hint.** A signed proton-beam run on the inverse-square τ map that is refused or
  warned of is told that `--map-tau log` is worth a try.

Signatures, `vibegraph-lib`:
`check_support(&ConvergenceReport, PointCensus) -> Result<Option<CancelledSigma>, SupportError>`
(was `Result<(), _>`), `CancelledSigma::{of, bounds}`, `tau_map_suggestion`,
`ConvergenceReport::{support_points, integral, std_dev, largest_variance_share}`,
`SupportError::OneIteration`. One call site, in `integrate.rs`.

The first part leaves the stop rule, the sampler, the automatic τ map and `generate` unchanged.
The second part changes the automatic τ map and the ŝ range.

## 1. The defect

`e+ e- > w+ w- NP<=1 NP^2==1` with the CP-odd `cWtil` alone, √s 500 GeV, 20000 × 8,
seed 1, on the starting commit: refused at 0.7 effective points, with 119925 of 119994
kept points nonzero and 69457 effective points for `Σ|w|`.

With `S` the size on `|w|` and `C = σ/Σ|w|`, the signed size is `S·C²`. So the old
floor was a limit of 22% on `Δσ/σ`, whatever the number of points.

20 seeds a row, `--fixed-budget --niter 8`, medians. "Refused" is by the old rule:

| card | `--neval` | refused | signed size | `S` | `C` | error/σ | seed scatter / quoted |
|---|---|---|---|---|---|---|---|
| `w+ w-`, `cW` interference | 2000 | 0 | 6180 | 11300 | −0.74 | 0.7% | 0.85 |
| | 20000 | 0 | 59500 | 109000 | −0.74 | 0.2% | 0.73 |
| `mu+ vm u~ d`, `cW` interference | 2000 | 16 | 9.0 | 4650 | −0.045 | 33% | 0.94 |
| | 20000 | 0 | 113 | 48100 | −0.049 | 9% | 0.94 |
| the same, `ptl` 40 | 2000 | 19 | 2.9 | 4330 | −0.026 | 59% | 1.15 |
| | 20000 | 1 | 36.7 | 41000 | −0.030 | 17% | 1.02 |
| the same, `ptj` 116 | 2000 | 20 | 1.7 | 3080 | −0.020 | 79% | 0.76 |
| | 20000 | 17 | 7.8 | 22200 | −0.020 | 36% | 0.94 |
| `w+ w-`, `cWtil` (σ = 0) | 2000 | 20 | 0.4 | 7150 | 0 | | 0.85 |
| | 20000 | 20 | 0.7 | 69300 | 0 | | 0.97 |
| `u u~ u u~`, `QCD^2==2` | 2000 | 0 | 260 | 11900 | 0.15 | 6% | 0.88 |
| | 20000 | 0 | 269 | 12800 | 0.15 | 6% | 0.97 |
| signed four-lepton, spiking | 2000 | 2 | 104 | 2050 | 0.22 | 10% | 0.83 |
| | 20000 | 1 | 341 | 6340 | 0.22 | 5% | 1.04 |
| signed, and a rare cut | 2000 | 20 | 0.6 | 39 | −0.07 | 130% | 0.97 |
| | 20000 | 20 | 0.2 | 90 | −0.04 | 205% | 1.38 |
| positive, a rare cut | 2000 | 18 | 16.5 | 16.5 | 1 | 25% | 0.83 |
| | 20000 | 0 | 79 | 79 | 1 | 11% | 1.18 |

No row whose outcome changes has a scatter above 1.5 quoted errors (the orchestrator's
limit); the largest is 1.38.

## 2. Against MadGraph, five seeds a side

fb, unweighted means, `√s` 500 GeV. MadGraph 3.7.1 with its own refinement.

| card | MadGraph | vibegraph | χ²/dof (vibegraph) | pull |
|---|---|---|---|---|
| `w+ w-`, `cW` | −22.672 ± 0.071 | −22.681 ± 0.014 | 0.98 | −0.1 |
| `mu+ vm u~ d` | −0.786 ± 0.017 | −0.8151 ± 0.0035 | 0.69 | −1.7 |
| the same, `ptl` 40 | −0.3674 ± 0.0062 | −0.3771 ± 0.0030 | 0.63 | −1.4 |
| the same, `ptj` 116 | −0.00500 ± 0.00013 | −0.00478 ± 0.00008 | 0.81 | +1.5 |

These vibegraph budgets measure σ. At `--neval` 2000, where the run is now accepted as a
bound: `mu+ vm u~ d` −0.737 ± 0.067 and `ptl` 40 −0.382 ± 0.074 (χ²/dof 1.78).

## 3. The refused campaign cards

Private inputs, in summary numbers. Unfolding the cumulative iteration tables:

| card | kept | heaviest iteration's share of the variance | its \|value\|/error | the other iterations against MadGraph |
|---|---|---|---|---|
| 709 | 48 | 87% | 1.01 | 4.5 errors low in size |
| 764 | 213 | 85% | 1.00 | 12 errors low |
| 136 | 74 | 91% | 1.02 | 12 errors low |
| 726 | 76 | 93% | 1.00 | agree |

A value equal to its error is one point. "The other iterations" are those with an error
below five times the median: a cut on the data, which biases their mean low. So these
runs missed a region and were hit by it by chance. They are not honest cancellations, and
my first proposal (the floor on `|w|` alone) would have accepted 709 as one. The
one-iteration rule came from this. All four stay refused.

### The cause for 709: the τ map

One subprocess of 709, `u u > d d e+ mu+ ve vm` with the operator's interference, 124
channels, 1M × 10. Only `--map-tau` differs:

| map | seed | σ (ab) | effective points | outcome |
|---|---|---|---|---|
| automatic, `1/τ²` | 1 | −125 ± 37 | 12 | refused by the floor on `Σw`; accepted as a bound now |
| | 2 | −162 ± 44 | 13 | refused now: one iteration holds 89% |
| | 3 | about −6500 ± 6500 | 1.0 | refused |
| | 4 | −161 ± 23 | 50 | accepted |
| `log` | 1 | −189.64 ± 0.60 | 93105 | accepted |
| | 2 | −189.65 ± 0.43 | 184964 | accepted |
| | 3 | −189.99 ± 0.52 | 116163 | accepted |
| | 4 | −190.23 ± 0.52 | 127815 | accepted |
| | 5 | −189.18 ± 0.56 | 110630 | accepted |

The outcomes of the automatic runs under the present rule follow from their recorded iterations; those runs were
made before the one-iteration rule. `log`: −189.74 ± 0.24 ab, χ²/dof 0.55.

**Is `log` right, or only smoother?** Three references:

| | σ (ab) | `Σ\|w\|` (ab) |
|---|---|---|
| `log`, five seeds | −189.74 ± 0.24 | 299.6 |
| σ̂(ŝ) at 16 fixed energies folded with `u(x₁)u(x₂)`, no τ map | −188.0 ± 0.7 | 298.0 |
| MadGraph 3.5.7, five seeds, 2000 events asked for | −182.6 ± 0.5 | 288.3 ± 0.7 |
| MadGraph 3.7.1, the same | −183.6 ± 0.6 | 292.1 ± 0.7 |

**MadGraph is 4% low through its own estimator.** An earlier version of this report blamed its
`1/τ²` draw for missing the top of the range. Slices in `√ŝ` showed that to be a minor part. σ in ab, `log` and
MadGraph with five seeds a slice:

| `√ŝ` (GeV) | `log` | MadGraph as reported | the same runs, weighted by points | survey only, weighted by points |
|---|---|---|---|---|
| below 1400 | −7.61 ± 0.04 | −7.39 ± 0.03 | −7.49 ± 0.04 | −7.65 ± 0.05 |
| 1400 to 2800 | −50.77 ± 0.11 | −49.53 ± 0.24 | −50.00 ± 0.22 | −50.78 ± 0.18 |
| 2800 to 4400 | −73.48 ± 0.32 | −71.49 ± 0.25 | −72.44 ± 0.35 | −72.99 ± 0.05 |
| above 4400 | −57.85 ± 0.18 | −56.32 ± 0.26 | −56.75 ± 0.29 | −58.03 ± 0.28 |
| sum | −189.70 ± 0.39 | −184.7 ± 0.4 | −186.7 ± 0.5 | −189.45 ± 0.35 |
| sum of `Σ|w|` | 298.7 ± 0.4 | 292.4 ± 0.4 | 295.0 ± 0.5 | 299.2 ± 0.3 |

- `dsample.f:181` weights an iteration by `(mean/error)²`, and an iteration that misses the heavy points has
  the small error. Recombining `results.dat` that way gives MadGraph's reported numbers to 4 or 5 digits.
- Point weights recover about 40% of the gap. The rest goes when the refinement is left out. I take that to
  be selection, refinement keeping the channels whose survey read low, and did not isolate it.
- At 20000 events, one seed a slice, `Σ|w|` is 78.76 ± 0.17 (1400 to 2800) and 91.23 ± 0.20 (above 4400),
  still 0.8% low.
- The last column asks for a fixed number of points and no accuracy, so nothing in it depends on the
  weights seen. Five seeds a slice, 2000 points to start and 126000 a
  channel; errors from the spread. One more seed at three times the points gives −189.2 ± 0.3 and 299.2 ± 0.3.
- Every MadGraph number of this section is **3.5.7**, the version the pixi `madgraph` environment pins, except this
  one. **3.7.1**, full range, five seeds, 2000 events: −183.6 ± 0.6 reported, `Σ|w|` 292.1 ± 0.7, so 3% low as
  well; the same runs weighted by points −188.5 ± 2.9 and 297.5 ± 2.6. Its `dsample.f:303` has the same
  weights. 3.5.7 has no `dsqrt_shatmax`, so the upper edges were put in `dummy_cuts`.
- Excluded: the two density interpolations fold to within 0.03%; the jet `η` cut moves σ by 0.1%.
- At a fixed 4 TeV: `log` −716.8 ± 2.4, MadGraph −711.3 ± 1.1 ab (three seeds), `Σ|w|` 1136 and 1134.

- On the automatic map, 1032 of 1.04M points of iteration 1 pass the cuts; on `log`, 227931
  of 1.03M.
- 121 of 124 channels then never collect the 64 accepted points a grid is refined on, and
  keep drawing `1/τ²`. The heavy points dumped lie at `√ŝ` from 1.3 to 6.5 TeV, where such a draw
  seldom goes.
- In seeds 1, 2 and 4 the heaviest iteration is made by one point in a floor channel, a
  different one each time (67, 38, 107). In seed 3 it is one point in channel 34. No one channel
  carries the spike: the variable is `τ`.
- **764**, the same subprocess with its operator and param card, 100000 × 7, seeds 1 to 3: refused on the
  automatic map at 6.7, 5.7 and 2.8 effective points; on `log` 25.0 ± 0.9, 24.3 ± 0.9 and
  23.9 ± 0.7 ab.
- Half of 709's σ lies above `√ŝ` = 3.5 TeV, and 80% between 1.8 and 5.8 TeV (from the folding).
- **136 and 726 have another cause, not found.** They are WZ: an s-channel W spans the
  state and the automatic map is already `log` (seen on a subprocess of 136).
- No full campaign card was run, on either map.

## 4. The one-iteration limit

Runs of six kept iterations cut into groups of 2 to 6; share of groups refused. "Honest" is the
five cancelling cards above, "spiking" the three signed cards that spike.

| limit | | 2 | 3 | 4 | 5 | 6 |
|---|---|---|---|---|---|---|
| `max(1/2, 3/(k+2))`, used | honest | 2.7% | 3.5% | 4.5% | 4.5% | 3.0% |
| | spiking | 18% | 23% | 20% | 17% | 13% |
| `max(1/2, 5/(k+4))` | honest | 1.3% | 1.5% | 2.0% | 3.0% | 3.0% |
| | spiking | 8% | 9% | 8% | 11% | 13% |
| 1/2 | honest | 100% | 6.8% | 4.5% | 4.5% | 3.0% |

The limit was chosen on the groups it is quoted on. It misses most spiking groups: those hold no spike.

## 5. `generate`, and ending early

- **`generate` already refuses every signed selection before it samples**
  (`refuse_signed_matrix_elements`). Pinned by the library test in `generate.rs`, by
  `a_signed_interference_card_integrates_and_stores_no_maxima` and by
  `cli_cancelling_sigma`. Nothing was needed.
- **No early end.** A linear projection of the effective size stops 36 of 60 runs of a rare-cut card
  that go on to be accepted. A Poisson bound as M3's stops none of 264 accepted ones, and 5
  of 36 refused ones, at 57 to 75% of the budget. **The cost is accepted**: a run that will be refused
  for its support still spends its budget, 30 hours on such a card.

## 6. Cards without negative weights

`5a42a798` (before this change, and before later sessions' merges) against the gate commit: `e+ e- > u u~ g`, M3's spiking
four-lepton card, `p p > l+ l- j` and `u d > u d`, seeds 1 and 2 at a fixed budget and seed 3 with `--target-rel 0.03`. 12 pairs, 72
iterations: σ, error, `sigma_abs`, χ²/dof, points, stop reason and every iteration's own σ, error and counts are
equal to the bit. Only wall times and the fields schema 4 added or dropped differ.

## 7. The pair-mass bound and the τ rule

The choice, its options and the tables are in
[P24](../decisions/P24-log-tau-from-three-legs-on.md).

**The bound** (`Cuts::shat_min`): for legs joined by pair-mass minima, `M² = Σ m_ij² − (k − 2) Σ m_i²`, and `√ŝ` is at least the sum over
such sets of `√(M² + pT²)`. Before, only `mmll` of one pair counted. It reads `mmjj`, `mmbb`, `mmaa`, `mmll` and `mxx_min_pdg`, and no veto
window. Each multiplicity of a sum has its own bound
(`a_jet_pair_minimum_bounds_the_two_jet_part_alone`: 50, 70 and 250 GeV for `e+ e-` with 0, 1 and 2 jets). The old `mmll` bound did read an inverted window as a minimum, and no longer does.

**The rule** (`auto_tau`): last branch, `1/τ²` up to two core legs, `log` above.

Check set, default budget 20000 × 8, seeds 1 to 5, mean ± scatter/√5 (χ²/dof):

| card | default (`log`) | `--map-tau inverse-square` |
|---|---|---|
| 709-type, `u u > d d e+ mu+ ve vm`, `T1^2==1` | 5 of 5 accepted, −190.6 ± 1.7 ab (1.16); section 3 has −189.7 ± 0.2 | refused before the change |
| 764-type, its own operator and param card | 5 of 5 accepted, 23.48 ± 0.05 ab (0.02) | not run |
| `p p > t t~ + 0, 1 j`, MLM | 1092.2 ± 1.7 pb (0.65) | 1093.6 ± 1.6 pb (1.02) |
| `g g > t t~ g`, both tops decayed | 51.50 ± 0.14 (0.47) | 51.52 ± 0.21 (1.15) |

764's χ²/dof of 0.02 is low: the five values agree 7 times better than their errors of 0.73 ab. Not looked into.

Unchanged, σ and error to the last digit at seed 1 against the build of `6cc8728f`: `pp_to_jj`, `pp_to_bb`, `pp_to_bb_qcd2`, `pp_to_jj_ht`, `pp_to_ttx_dsc3`,
`pp_to_zj_dsc3`, `pp_to_aj_0j2j_mlm`, Drell–Yan with `mmll`, a `t t~` chain with two core legs and a `Z Z` chain.

Banked rows that draw other points. The rule: `pp_to_llj`, `_dyn`, `_fixed`, `_mlm`, `_mlm_alps2`, `_xqcut_only`, `pp_to_ttx_0j1j_mlm`. The bound: the same
without `pp_to_llj` and `pp_to_ttx_0j1j_mlm`, and `pp_to_ll_0j2j_mlm`. That last one read 1104 ± 29 pb at seed 1 beside 1067 ± 10 before, so it was run on
more seeds, 20000 × 8:

| seeds | | mean (pb) | scatter | mean quoted error | χ²/dof | largest quoted error |
|---|---|---|---|---|---|---|
| 1 to 40 | with the bound | 1066.2 ± 1.7 | 10.8 | 7.7 | 1.96 | 29 |
| | before | 1066.3 ± 1.2 | 7.4 | 7.4 | 1.09 | 15.5 |
| 41 to 120 | with the bound | 1066.2 ± 0.9 | 8.2 | 7.3 | 1.24 | 20 |
| | before | 1066.3 ± 0.9 | 7.6 | 7.2 | 1.03 | 17 |

σ agrees. The excess scatter of the first 40, which contain the seed that started this, is not confirmed by the 80 new ones: 1.24 is 1.5 standard deviations above
1. A quoted error about 10% too small at this budget is not excluded.

The rule also moves a chain row that my scan of the cards missed: `g g > z u u~, z > u u~` (`gg_zuu`, `gg_zuu_cut`; three core legs). In the gated, single-pairing mode it reads
7.205 ± 0.006 pb against MadGraph's 7.206 ± 0.013, and 5.278 ± 0.004 against 5.288 ± 0.009. The informational mode with all pairings prints a pull of +2.99: 7.249 ± 0.006, where J-W1 had
7.249 ± 0.009 before the change. That difference is MadGraph's single pairing, not the map.

`generate` refuses a grid whose ŝ range the bound moved (`l+ l- j`, `mmll = 50`, made by the older build) and says to integrate again; an older Drell–Yan grid
with `mmll = 60` still generates.

Mutations, all caught. Bound: `n − 1` for `n − 2`; a veto read as a minimum; a pair without a minimum counted at zero; sets added in quadrature; the map digest without
the bound; the range not capped at `s`. Rule: the line at three legs; the union without the maximum; a nested decay counted twice; a decayed particle counted by its products.

### Two lane tests, and ill-conditioned points at high ŝ

The first main test run failed `a_pairing_weighted_group_is_the_scalar_value_lane_by_lane` and `a_drawn_group_off_the_bucket_path_is_the_scalar_value`: a share
differed by 1.06e-9 of itself between lanes and scalar, over the limit of 1e-9. Their card has three core legs, so it now draws on `log`.

- Over 22804 nonzero shares, 40 are past 1e-9, the worst at 1.07e-8. Moving one coordinate by 1 to 4 × 2.2e-16 moves the scalar share as much: above
  1e-11 no lane difference is over 2.0 times that, median 0.55. No whole value is past 4.6e-10. The lanes are not at fault.
- On the orchestrator's decision the two tests name the inverse-square map, limit unchanged, and
  `a_pairing_weighted_share_at_high_shat_is_the_scalar_one_to_its_points_value` checks the same groups on `log`: each share's difference over its point's value, and the
  value, within 1e-8 (measured 4.6e-10).
- It can fail. With 1e-7 of the value added to one lane's share: `channel 0, point 1, share 0: 7.453911560303572e-11 against 7.453899292169647e-11 at scale
  1.2268134464944903e-9, over 1e-8 relative`. With 1e-9 it passes, as its comment says.

**What makes the points ill-conditioned?** Mostly the energy. Largest relative change of a whole value when one coordinate moves by 1 or 2 × 2.2e-16, 3000 nonzero points a
process, `ptj 20`, `drjj 0.4`, 13 TeV, `log`:

| process | median | largest | √ŝ of the largest (TeV) |
|---|---|---|---|
| `q q > z u u~, z > u u~`, `cut_decays = F` | 2e-13 | 2.8e-8 | 8.8 |
| the same, `cut_decays = T` | 2e-14 | 1.4e-11 | 5.0 |
| `u u > d d w+ w+`, electroweak | 8e-14 | 2.4e-8 | 11.1 |
| `u u~ > z u u~` | 3e-14 | 7.7e-9 | 13.0 |
| `u d > u d z`, electroweak | 2e-14 | 4.9e-9 | 10.8 |
| `u u~ > w+ w- g` | 4e-14 | 3.1e-9 | 12.0 |
| `g g > t t~ g` | 2e-14 | 1.8e-9 | 10.0 |
| `u u~ > e+ e- g` | 2e-14 | 2.2e-11 | 12.7 |
| `g g > g g g` | 1e-14 | 1.7e-11 | 8.5 |

Below 800 GeV no process with cut jets is past 2e-11. The large cases are processes with a massive particle, far above its mass; that it is the cancellation between diagrams is my reading, and was
not isolated. The pairing card has a second cause: its worst points hold a soft or collinear pair of decay products that `cut_decays = F` leaves uncut, and with the cut on the largest
falls by 2000. Weighted by the value, the mean is at most 3e-12. Nothing comes near 1e-6, so nothing is filed.

## Tests

| test | compares against | cannot see |
|---|---|---|
| `a_cross_section_that_cancels_is_accepted_and_warned_of` | closed forms, the interval from the run's own σ and error, 20 seeds | a region no point reaches |
| `a_cancelling_cross_section_few_points_carry_is_refused` | the count of nonzero points | the value of the floor |
| `a_measured_cross_section_is_not_warned_of` | equality to the bit for positive weights | |
| `a_target_met_on_the_modulus…`, `a_cancelling_run_that_misses_its_target…` | the stop reason | whether the target is a good one |
| `a_run_one_iteration_sets_is_refused…` | the share recomputed from the iterations, 40 seeds | a spike no point hit: those runs are accepted |
| `the_variance_share_reads_the_reported_iterations_alone` | the value by hand | |
| `the_variance_share_limit_follows_the_iteration_count` | the limit by hand | whether it is the right one |
| `cli_cancelling_sigma`, 4 tests | the log, the record and `generate`'s refusal on real cards | whether `--map-tau log` helps: the card of the hint is the built-in SM's |

Mutations, `cancellation support::` library tests (11 pass without one; the last eight were also run on the first commit):

| mutation | fail |
|---|---|
| no share condition | 1 |
| limit 1/2 at every count | 2 |
| limit without the 1/2 floor | 1 |
| ratio 6 for 3 | 2 |
| share over warm-up and pilot too | 2 |
| share of errors, not variances | 2 |
| refusal states a fixed share | 1 |
| the bound dropped after the check | 4 |
| floor on the signed size | 4 |
| `Σ\|w\|` fed the signed integral | 6 |
| warn of measured runs | 1 |
| no floor | 2 |
| one quoted error, not two | 1 |
| no word on the target | 1 |
| sign said known | 1 |
| `Σ\|w\|` scaled by 1.0000001 | 2 |

The hint was not mutated; its test checks the map, the sign and the positive card.

## Gates

All at `6cc8728f`; the commit after it is this report.

| command | result |
|---|---|
| `cargo fmt --all --check` | rc 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | rc 0 |
| the same with `--features vibegraph/extended-validation,vibegraph-lib/extended-validation` | rc 0 |
| `cargo test --workspace --no-fail-fast` | 92 binaries: 2747 passed, 0 failed, 32 ignored |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | 92 binaries: 2747 passed, 0 failed, 32 ignored |
| `pixi run --skip-deps validate-sigma` | 8 passed, 0 failed, 33 ignored |
| `pixi run --skip-deps validate-hadronic` | 22 passed, 0 failed, 26 ignored |
| `python3 scripts/kb.py lint` | 0 errors |

The first `cargo test` in the checkout died on a full disk while compiling and was run again.

Two tests of `cli_batch_stop` failed once: an unoptimised build, beside two other runs, overran their
60 s limit. Under the project's profile all 10 pass.

### The second part, at `e85e3075`

Running; not yet read.

## closes_when

`interference-only-vbs-card-refused-on-effective-sample`:

- "The refusals of 709 and 764 are diagnosed as either … or a missed region with its channel or map
  recorded": **met for both**, a missed region: high `ŝ`, which the inverse-square τ map seldom reaches. Shown on one
  subprocess of each, not on the full cards.
- "a run that will be refused stops before spending the full budget, or the cost is recorded as
  accepted": **met by the second half**, recorded in section 5. What is left: no run stops early. Cards of this type no longer get there by
  default, but a run that is refused for another reason (136, 726) still spends everything.

`auto-tau-map-misses-growing-eft-terms`:

- "auto takes a map that reaches the top on dimension-6 and dimension-8 interference and on a positive squared term": **met**. Dimension 8 on `T1` and `M7`,
  dimension 6 on `u u > d d w+ w+` with `cW` (S/N 0.13 against 0.015, before the bound), the squared term in the quartic-operator row of P24.
- "five seeds each against a reference that does not share the map": **met for `T1` only** (the folded σ̂ and MadGraph's survey, section 3). `M7`, `cW` and the
  positive term were compared with the other map alone.
- "no Standard Model card's error at equal cost gets worse": **not met as written**. `g g > t t~ g g` needs about 1.5 times the time, `g g > t t~ g` and
  `u u~ > w+ w- g` about 1.25, read before the bound. P24 accepts that.

`pair-mass-cuts-give-no-shat-floor`:

- the floor contains the bound: **met**.
- no passing point lies below it: **met**, a test over eight cut sets, and one that the bound is reached.
- `u u > u u g g` with `mmjj = 100` passes more points at equal σ: **met**. S/N 0.0138 against 0.0070 on `log`, and 0.0025 against 0.00004 on `1/τ²`; 44.5 ± 0.3
  and 45.0 ± 0.5 nb. Read in a scratch build of the same bound.

## Errors in the brief, and corrections to my own work

- The brief asks whether 709 and 764 are cancellation or missing support. My proposal took them as the
  first; the tables say the second.
- My first share limit, 1/2, refused every target run that reports two iterations. My second, ratio 5,
  let through about twice as many spiking groups as the one used.

## Decisions

P15 (the floor on `|w|`, the interval, the one-iteration limit); no early end; P24 (the τ rule and the bound).

## Concepts corrected

[Release scope](../../../pipeline/release-scope.md), the guard's row;
[MadEvent's iteration weighting](../../../validation/madevent-iteration-weighting-bias.md), extended with the
spiking case and how to read such a reference;
[convergence stop rule](../../../phase-space/convergence-stop-rule.md), which gave the target's
denominator as `Σⱼ Iⱼ` where the code uses `Σ|w|`, and a note on signed runs. Also the user page
`docs/src/cli/overview.md`.

With the second part: [map choices](../../../phase-space/map-choices.md), [τ and y sampling](../../../phase-space/hadronic-tau-y-sampling.md),
[mixed multiplicities](../../../phase-space/mixed-multiplicity-integrand.md), and a line each in
[multi-tier VEGAS](../../../phase-space/multi-tier-vegas-and-cut-edges.md) and [gate thresholds](../../../validation/gate-thresholds.md). User pages:
`docs/src/guide/07-phase-space.md`, `docs/src/cli/reference.md` (generated).

## Found

1. **The automatic τ map was wrong for a growing interference.** Changed since (section 7). The evidence that the operator is not what to read:
   the same subprocess in the plain Standard Model is refused on that map as well, so the operator is not
   the whole cause. `==` alone also catches Standard Model interference, which need not grow; a model's operators of
   dimension 6 or 8 are closer to the cause, and a positive `^2==2` term grows faster still, so it is at the
   same risk; `T1^2==2` is refused for its scale clustering and was not integrated.
2. **136 and 726 are undiagnosed.** They already draw `log`.
3. **The share rule does not serve `quoted-error-too-small-when-a-spike-is-missed`.** On seeds 1 to 20 of M3's card it
   flags 0 of the 7 runs more than 3 errors low at `--neval` 2000, 0 of 8 at 20000, and 11 of the 25
   good ones. It sees the runs that hit the spike. `S` is no help either: the low runs reach down to about 170.
4. **VEGAS's smoothing widens the edge bins of a flat integrand.** It averages with zero past either
   end at every refinement, also at the default damping: `S/N` is 0.74 after 12 iterations where 1 is ideal. Related:
   `refine-grid-damping-order`.
5. **`cli_batch_stop` leaves its child running when it fails.** Two endless `integrate` runs held two
   cores for 26 minutes. `Run` needs a `Drop` that kills the child.
6. **The `S` of an older signed run** is `(sigma_abs/sigma_err)²` near enough, from its result record.
7. **A low-statistics MadGraph reference reads low on a card with spiking weights**, by more than its quoted
   error: 4% at 2000 events, where it quotes 0.6% (section 3). The campaign's signed references are open to it,
   and so perhaps are the two rows of section 2 where MadGraph is the smaller.
8. **The bound for a subsystem is weaker than the one for the whole state.** `timelike_floor`, for the legs of one channel's propagator, takes the largest pair minimum and not
   the sum over pairs.
9. **Errata for two messages and P24's drafts:** σ of the plain `u u > d d e+ mu+ ve vm` is 3.01 **fb**. I wrote ab.
