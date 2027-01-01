---
type: Session Report
title: "E2 report: a Born-level start for S events, H summed over its sectors, and what is left"
description: "`born = s_event_start` makes folding neutral at a fixed Born but moves the scale of S events from aMC@NLO's; summing H over its sectors leaves 42% of one-jet H negative and is not built."
status: draft
tags: [nlo, matching, fxfx, negative-weights, folding, starting-scale, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-01}
sources:
  - {id: reach, resource: "https://github.com/nsmith-/vibegraph/commit/0201f88e7531431acd02b28b3aec72db3dbf377a", title: "Every sector that reaches a real configuration"}
  - {id: option, resource: "https://github.com/nsmith-/vibegraph/commit/ced7f05b63d36f1b9cbf7e1dfb6be1d4238ae99a", title: "The Born-level start as an option"}
  - {id: legs, resource: "https://github.com/nsmith-/vibegraph/commit/b3e839f14c20582a129f6678515dbccd2e879a6a", title: "The average over legs in the run card, and the tables"}
  - {id: docs, resource: "https://github.com/nsmith-/vibegraph/commit/e0205fc92789a6b9b2081e76df29af61272ae638", title: "What the option departs from and what it follows"}
  - {id: ft, resource: "https://arxiv.org/abs/2611.06769", title: "Frederix, Torrielli: consistent shower starting scales in MC@NLO and FxFx"}
  - {id: e1, resource: "E1-report.md", title: "E1: folding"}
  - {id: s4, resource: "S4-report.md", title: "S4: what ARCANE needs"}
---
Brief: [E2](E2.md). Design:
[fewer negative weights](../../../pipeline/nlo-negative-weights-design.md), steps 2.2, 2.4 and 2.5.

**In short.**

- **Born-level start** (`born = s_event_start` in the run card, off by default): done. At a fixed Born, folded and
  unfolded S events have the same distribution of the starting scale. Cross sections do not move. **But the scale itself moves
  far from aMC@NLO's**: 29.5 to 23.5 GeV on average. The brief expects the option to pass against
  aMC@NLO's unfolded bank; I expect it to fail, folded or not (section 1). Not run here.
- **H summed over its sectors**: measured, not implemented. With one jet the negative fraction goes from 45.1% to 42.4%.
- **S over every leg**: `2, 2, 1` over all legs leaves merged 0+1 at 17.7% negative, `4, 4, 1` over one leg at 18.8% and takes 1.7 times as long. It is
  in the run card as `folding_over_legs`.
- **What is left is H with one jet and a soft second parton**: 64% of the negative weight after the best option here. Nothing done to S can bring this merged sample below about 14%.

**Which densities.** No PDF set may be fetched here. All numbers are with **made-up densities**, which give higher
fractions than real ones. Ratios between rows are the result.

# 1. The Born-level start

**What it does.** With `BornLevel<FromKinematics>`, the scale written to an S event is
`max(min(draw from range, s_event), 3 GeV)` at every radiation point. `range` (from half the Born's summed transverse masses) and `s_event`
(√ŝ of the Born without jets, its softest resolution with jets, its lowest clustering scale when merged) are functions of
the Born already in aMC@NLO.

**What it changes relative to the pin.** In aMC@NLO the radiation point enters the scale of an S event in two ways:

1. A point without a counterterm gets the upper end of the range, or `s_event`, in place of a draw. Gone with the option.
2. The point's sector, and the fold, are picked by modulus. The scale is now the same for all of them, so the pick does not matter.

The counterterm already has the damping `D(q)` and the dead zone `q ≤ s_event` of exactly this scale. So at every Born the
fraction of S events starting above `q` is now what the counterterm has taken out of H. In aMC@NLO more of them start
high. One thing had to go for that: the counterterm is no longer dropped where the radiation is harder than the Born's softest jet
(`is_pt_hard`), since the shower does not know about that veto. The scales of H events are unchanged.

**What it follows instead.** The condition of Frederix and Torrielli ([arXiv:2611.06769](https://arxiv.org/abs/2611.06769), Eq. (11), read in the source): nothing the shower is given with an S event may
depend on the radiation. Their Section 3 describes aMC@NLO "up to version 3.8" as rules (a) to (f). Rule (d), the upper end of the range where the counterterm vanishes, and
rule (e), the veto with `SCALUP = Q_B`, break the condition. The option drops exactly those two.

So **dropping the veto is the paper's conclusion and not my choice**, without merging and with it: it is rule (e) in both. What *is* my choice is to keep the rest of the former construction:

| | option | paper's new construction |
|---|---|---|
| range | from half the summed transverse masses, floors of 10, 20 and 30 GeV | from the lowest clustering scale, 3 GeV only |
| S with FxFx | the draw, at most the lowest clustering scale | the lowest clustering scale, no draw, and a sharp damping |
| H scales | unchanged | new |

One key is therefore enough: with and without merging it is the same physics. The paper's FxFx rule is different physics; it would be another value of the key, and is not here.
The paper says the new construction is in "the public version of the code" and gives no version number. No agreement with any release has been measured.

**At what order.**

| | no jet | one jet, unmerged | merged |
|---|---|---|---|
| σ_S, σ_H | identical to the bit | weight moves from H to S, relative `α_s` | the same |
| σ_S + σ_H | identical | identical in the integrand | relative `α_s²` (the two have different Sudakov factors) |
| hardest emission, inside the range | relative `α_s` | relative `α_s` | relative `α_s` |

The last row is a real difference from aMC@NLO, not noise, and is the paper's Eq. (15): "strictly speaking, double counting occurs at O(α_s)" in the former implementation. Its first emission off the Born, between the two ends of the range,
has a rate above what the counterterm subtracts.

**Sizes.**

- Written events, matched, no jet, 4000 events of the same points: mean signed `SCALUP` of S 29.52 → 23.46 GeV; fraction above 30 GeV 38.3% → 15.1%; no H
  event moves. Folding shifts aMC@NLO's own mean by 0.6 GeV.
- σ over five seeds, one jet with a toy Born set: S 38.578 ± 0.721 → 38.631 ± 0.720, H 5.518 ± 0.779 → 5.507 ± 0.779, sum
  44.096 ± 1.061 → 44.138 ± 1.061. No jet: S 212.797 ± 0.542, H 78.235 ± 0.345, both equal to the bit.
- The dropped veto concerns few points: fewer than one in a thousand one-jet points.
- Merged, two values of `α_s` and a third, on 12 points picked from that region (`u ū → e⁺e⁻ g`): from `α_s/4` to `α_s/16`, S changes by a factor
  4.22 (4 expected) and the sum by 19.9 (16, plus the running of the coupling); from `α_s` to `α_s/4`, 5.1 and 26.8. So the sum moves at second order.

**What folding does to the scale at a fixed Born** (E1's `compare_scales`, 60 Borns × 500; the share of the cross section at another scale):

| Borns | folding | aMC@NLO's choice | Born-level |
|---|---|---|---|
| no jet | 2,2,1 | 1.73% | 2e-18 |
| no jet | 4,4,1 | 1.96% | 3e-18 |
| one jet | 2,2,1 | 4.02% | 4e-18 |
| one jet | 4,4,1 | 5.03% | 6e-18 |

**Consequence for the manager's test.** "Folded with the option no longer fails against `dy4f_0j`" mixes two
effects. Folding is now neutral, but the option's sample is not aMC@NLO's. The claim that follows from the construction is *folded with the
option = unfolded with the option*. The comparison with `dy4f_0j` measures the relative `α_s` difference above.

# 2. H summed over the sectors of one real configuration

**Method** (`integrand/reach.rs`, test code only). For a drawn H event, every (Born, sector, flavour copy, order of equal legs)
with the same real flavours and momenta is found with the inverse of its map. Each is evaluated with its own Born, counterterm and densities, as a density per
`dx₁ dx₂ dΦ`. "Summed" is `∫|Σh|`, the least any rule for sharing the sum among the sectors can reach.

Merged 0+1 card, unfolded, unweighted means of five seeds (24k × 5):

| H | negative now (range over seeds) | summed | modulus | negative modulus |
|---|---|---|---|---|
| no jet | 6.64% (6.33 to 6.89) | 4.74% (4.50 to 4.91) | × 0.96 | × 0.68 |
| one jet | 45.1% (43.1 to 46.6) | 42.4% (40.3 to 43.9) | × 0.70 | × 0.66 |

One jet by splitting (backwards in time for incoming legs) and by the softest parton's pT. "Modulus" is a share of the one-jet H modulus as it is:

| H, one jet | modulus | negative | summed: modulus | negative | negative modulus |
|---|---|---|---|---|---|
| incoming q, emits g | 21.2% | 60.9% | 12.8% | 60.7% | × 0.60 |
| incoming g, emits g | 36.0% | 55.1% | 27.9% | 41.9% | × 0.59 |
| incoming g, emits q | 18.1% | 19.8% | 11.3% | 24.4% | × 0.77 |
| incoming q, emits q | 5.4% | 16.0% | 5.2% | 14.9% | × 0.91 |
| outgoing q to q g | 12.2% | 14.8% | 7.5% | 29.5% | × 1.22 |
| outgoing g to g g | 6.3% | 90.9% | 4.6% | 92.1% | × 0.74 |
| outgoing g to q q | 0.7% | 35.7% | 0.7% | 35.0% | × 0.96 |
| all | 100.0% | 45.1% | 70.0% | 42.4% | × 0.66 |
| softest parton 0 to 3 GeV | 6.8% | 33.9% | 5.5% | 27.3% | × 0.65 |
| softest  3 to 5 | 10.8% | 55.0% | 6.8% | 56.8% | × 0.65 |
| softest  5 to 10 | 36.3% | 61.8% | 22.9% | 69.0% | × 0.70 |
| softest 10 to 20 | 27.4% | 44.8% | 18.3% | 40.8% | × 0.61 |
| softest 20 to 40 | 12.2% | 15.9% | 10.3% | 9.9% | × 0.52 |
| softest above 40 | 6.5% | 2.2% | 6.3% | 1.1% | × 0.47 |

With no jet the gain is all in `q q̄`: the two legs' shares of a gluon at 5 to 10 GeV go from 25% to 10% negative.

With one jet and the softest parton at 5 to 10 GeV the fraction goes **up** when summed. There the counterterms of all the
legs together exceed the real emission, so the negative weight is a property of the matching and not of how it is divided.

**Would it pay?** Inferred, by putting these ratios on E1's merged table: 22.2 → 20.6% unfolded, 15.6 → 13.0% at `2, 2, 1`, 14.0 → 11.2% at
`4, 4, 1`; the cost factor falls by 11 to 14%. Measured cost of a one-jet H point: 136 µs as it is, 4549 µs with all ways of all its 7.2 events, so about
750 µs if only one event per point is summed (inferred). No jet: 25, 175 and about 67 µs.

**Why I stopped.** The brief's condition is that the negative fraction falls materially; with one jet it does not. There is also
no clean rule for the event: the colour flow and the range of the starting scale belong to one Born, and choosing a Born by modulus
changes what the shower sees, which is the fault the Born-level start has just removed from S.

# 3. S over every leg that emits

`True = folding_over_legs` in the run card (new; `Folding::every_mother`, until now library-only). Merged 0+1, three seeds:

| S events | negative, no jet | negative, one jet | all events | cost factor | µs a point |
|---|---|---|---|---|---|
| `2, 2, 1` | 4.39% | 20.25% | 20.04% | 2.79 | 236 |
| `4, 4, 1` | 3.82% | 16.57% | 18.75% | 2.56 | 698 |
| `2, 2, 1`, every leg | 3.87% | 13.45% | 17.65% | 2.39 | 414 |

At less cost than `4, 4, 1` it leaves fewer negative events: **it pays against more folds**, so it is in the card. The one-jet
difference of 3.1 points has an error of about 0.7. Like all folding it does not pay for the generator alone (the product rises). With no jet it does little.
aMC@NLO has nothing like it, so there is no reference for its fraction. The default starting scale depends on the leg, so without
`born = s_event_start` this average moves the scale of S events as folding does; how much was not measured.

# 4. The table for step 2.5

aMC@NLO's own FxFx 0+1 with **real** densities, for comparison (R7, from the manager): 20.0% unfolded, 14.6% at `2, 2, 1`, 13.5% at `4, 4, 1`; with one jet S 23.3, 13.0 and 9.5% and H 47%
throughout; 2630, 5950 and 19990 s of CPU.

Ignored tests in `integrand/signs_tests.rs`, sprint cards, no one-loop amplitude (`Left`), and the library test's densities with four light flavours.
Five seeds of 60k × 5 (matched; merged rows marked ★), three of 20k × 5 (merged), one seed for two jets. "Cost" is the time spent evaluating points, per point; "product" is cost × cost factor; both relative to
the first row of the same run.

| sample | option | S, 0 jets | H, 0 | S, 1 | H, 1 | all | cost factor | cost | product |
|---|---|---|---|---|---|---|---|---|---|
| matched | none | 9.18% of 1194 | 6.45% of 498 | | | 8.37% | 1.443 | 1 (19 µs) | 1 |
| | `2,2,1` | 1.39% of 1001 | 6.35% of 499 | | | 3.04% | 1.134 | 1.79 | 1.40 |
| | every leg | 7.52% of 1146 | 6.44% of 499 | | | 7.19% | 1.364 | 1.19 | 1.13 |
| | `2,2,1`, every leg | 0.87% of 991 | 6.36% of 499 | | | 2.70% | 1.118 | 2.27 | 1.76 |
| | Born-level | 9.18% of 1194 | 6.45% of 498 | | | 8.37% | 1.443 | 0.96 | 0.96 |
| | `2,2,1`, Born-level | 1.39% of 1001 | 6.35% of 499 | | | 3.04% | 1.134 | 1.92 | 1.51 |
| merged 0+1 | none ★ | 11.75% of 1223 | 6.87% of 478 | 29.23% of 2144 | 43.19% of 966 | 25.37% | 4.121 | | |
| | `2,2,1` ★ | 4.35% of 1032 | 6.89% of 480 | 19.54% of 1456 | 43.53% of 982 | 19.99% | 2.777 | | |
| | none | 11.59% of 1224 | 7.00% of 474 | 28.70% of 2154 | 42.41% of 994 | 25.07% | 4.022 | 1 (122 µs) | 1 |
| | `2,2,1` | 4.39% of 1057 | 6.95% of 478 | 20.25% of 1452 | 42.45% of 1003 | 20.04% | 2.785 | 1.93 | 1.34 |
| | `4,4,1` | 3.82% of 1019 | 6.94% of 479 | 16.57% of 1290 | 42.32% of 1004 | 18.75% | 2.559 | 5.71 | 3.63 |
| | every leg | 9.99% of 1170 | 7.07% of 475 | 25.69% of 1838 | 42.47% of 995 | 23.34% | 3.519 | 1.25 | 1.09 |
| | `2,2,1`, every leg | 3.87% of 1032 | 7.04% of 480 | 13.45% of 1211 | 41.63% of 1018 | 17.65% | 2.389 | 3.39 | 2.01 |
| | Born-level | 11.59% of 1224 | 7.00% of 474 | 28.78% of 2153 | 42.41% of 994 | 25.10% | 4.034 | 0.96 | 0.96 |
| | `2,2,1`, Born-level | 4.56% of 1047 | 6.99% of 478 | 19.72% of 1452 | 42.21% of 1007 | 19.89% | 2.758 | (a) | (a) |

Merged 0+1+2, one seed of 20k × 5 (modulus in pb):

| option | S, 0 | H, 0 | S, 1 | H, 1 | S, 2 | H, 2 | all | cost factor |
|---|---|---|---|---|---|---|---|---|
| none | 10.62% of 1216 | 7.04% of 476 | 28.41% of 2116 | 48.40% of 950 | 44.33% of 2433 | 55.71% of 1061 | 35.06% | 11.2 |
| `2,2,1` | 4.18% of 1024 | 7.04% of 476 | 20.50% of 1481 | 48.03% of 938 | 41.68% of 1748 | 53.83% of 995 | 31.44% | 7.25 |
| `2,2,1`, every leg | 4.10% of 1015 | 7.04% of 476 | 13.86% of 1217 | 48.34% of 950 | 33.48% of 1183 | 52.76% of 1064 | 28.12% | 5.22 |
| Born-level | 10.62% of 1216 | 7.04% of 476 | 28.46% of 2097 | 48.41% of 951 | 44.42% of 2432 | 55.82% of 1068 | 35.15% | 11.3 |

Read this table for its pattern only. It is one seed with a lighter training (3 rounds of 300 points instead of 5 of 2000), σ of H with two jets is −121 ± 55, −76 ± 39, −59 ± 49 and −124 ± 56 pb, and S with two jets
has errors of 42 to 107 pb. A cost factor this steep in the fraction moves a lot for one point of it. There is **no usable cost**: compilations and test runs shared the machine
(the times read 350, 1652, 3260 and 686 µs, and the last should equal the first). The order of the options is that of 0+1, and every leg gains most with two jets.

"9.18% of 1194" is the negative fraction of a modulus of 1194 pb. H does not change between rows except by its statistics.
(a) Its time, 398 µs, was taken while a compilation ran and is not used; the evaluations are those of `2,2,1`.
The ★ rows were timed beside a compilation too, so they have no cost. The setup is not E1's (flavours, no one-loop amplitude), so absolute fractions differ from E1's table.

**H summed over its sectors** is not a row because it is not implemented; section 2 has its effect as ratios.

**What the reweighting of arXiv:2502.08053 would have to beat.** One class and one region: H events with one jet and the softest
parton at 3 to 20 GeV. That region has 74% of the one-jet H modulus and 90% of its negative part; a gluon off an incoming leg makes 73% of the negative part over all regions.
Summing H over its sectors leaves two thirds of that negative weight, so what remains is a real configuration where the sum of the counterterms exceeds
the real emission. No sum within H can remove it; it has to be cancelled against S events whose first emission lands on the same configuration,
which is what the reweighting does and why it needs the generator's own first emission. In the merged sample with S folded 2,2,1 over every leg, H with one jet is
64% of all negative weight. If S were entirely positive and H stayed as it is, the merged sample would still be about 14% negative, a cost factor of 1.9:
that is the floor of every method in this session without the H sum. With the H sum's ratios it would be about 10% and 1.6. The reweighting pays if it goes
below that for less than the shower and analysis of the extra events. At hadron colliders it has not been demonstrated ([S4](S4-report.md), sections 5 and 8).

# What later sessions call

- `mcatnlo::start::BornLevel<S>(pub S)`: `StartingScales` with S events at a scale of the Born. The range and `s_event` of the choice within must be functions of the Born.
- `ShowerStart { range, scales, born_level }`, `ShowerStart::vetoes_counterterm()`.
- `RunCard::starts_at_the_born()` (`s_event_start = radiation | born`), `RunCard::folds_over_legs()` (`folding_over_legs`). A leading-order run refuses either.
- Test code only: `MatchedIntegrand::{ways, reached}`, `RadiationMap::uniforms`, `fks::integrand::onto_a_beam`.

**Seams in the files X3 edits.** `integrand.rs`: two `#[cfg(test)] mod` lines, nothing else. `fxfx/weights.rs`: `MergedStart::start` passes `born_level` on. `fxfx/matched_tests.rs`: one
pattern and one new test. `fks/map.rs`: `xi_min` taken out of `point`, without a change of value. `fks/integrand.rs`: the exponent of `from_a_beam` is a constant of the module.

# Deviations

- The H sum is not implemented (section 2), so its option, its rule for the event's scale and its seeds for σ_H do not exist. Its per-point oracles do, in test code.
- `p p > e+ e-` at two values of `α_s`: done at points picked where the option acts, not on a cross section, because the region is under one point in a thousand and would not be seen in an integral.
- Merged 0+1 has three seeds in most rows and two jets one, with short runs.

# Oracles

| test | against | cannot see |
|---|---|---|
| `a_born_level_start_does_not_see_the_radiation` | one scale for all sectors and radiation points of a Born; unmerged without and with a jet, merged | whether that scale is right |
| `the_counterterm_is_damped_by_the_scales_that_are_written` | the undamped counterterm times the fraction of written scales above its hardness | its size; the veto, too rare there |
| `the_born_starts_its_shower_as_high_as_the_counterterm_assumes` | the damping at five hardnesses; aMC@NLO's choice is kept beside it as the known difference | anything beyond lowest order |
| `a_born_level_start_keeps_the_cross_section` | σ_S, σ_H and the sum, five seeds; equal to the bit without a jet | the scales; with a jet, a bias below its error of 1 in 44 |
| `a_born_level_start_changes_the_merged_cross_section_beyond_next_to_leading_order_only` | the same points at three couplings; the scales of H events there | how σ divides between S and H |
| `folding_moves_the_starting_scale_at_a_fixed_born` (extended) | the same points unfolded, < 1e-12 with the option | the scale of one point |
| `a_drawn_event_is_reached_in_its_own_way` | Born to 1e-7, radiation variables to 1e-6, density (to 1e-6 away from the collinear edge) | a factor common to draw and inverse |
| `the_ways_to_a_configuration_add_up_to_the_real_emission` | the squared amplitude over the flux with its densities, no counterterm | the counterterm; partons below 1e-5 √ŝ, which the maps do not reach |
| `cli_matched::a_born_level_start_moves_the_scale_of_s_events_alone` | the run without the line, event by event | the shape of the scale's distribution |
| `cli_matched::an_average_over_the_legs_leaves_fewer_negative_events` | the run without the line | the shares of the legs (E1's per-point test sees those) |

The brief asks for 1e-10 on the H sum. It holds to 5e-8: `1 − y` of a nearly collinear pair is a small difference of large numbers, and the worst points are there.

**Planted errors** (each by a switch in a scratch copy; the copy without one passes):

| error | fails |
|---|---|
| wrong Jacobian of one kind of map, `(1 − ξ)` too much for an outgoing mother | both H-sum tests |
| one way left out of the sum | both |
| the slope of the beam draw left out | both |
| the inverse's azimuth a quarter turn off | both |
| S events keep aMC@NLO's scale with the option on | radiation, Born's shower |
| the veto of the counterterm stays | merged, three couplings |
| the counterterm damped by the root of `D` | damping, cross section |
| the range taken from the real configuration | radiation |
| H scales of formerly vetoed points changed | merged, three couplings |
| the card's line `s_event_start` ignored | CLI |
| the card's line `folding_over_legs` ignored | CLI, legs |
| S events keep aMC@NLO's scale with the option on, under folding | the extended folding test |

My first version of the merged test did not look at H scales, and nothing else did. It does now.

# Gate

At `faf6243b`; only this report changed since.

| command | result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| the same with `--features extended-validation` | exit 0 |
| `cargo test --workspace --no-fail-fast` | 3172 passed, 0 failed, 58 ignored |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | 3172 passed, 0 failed, 58 ignored |
| `python3 -m pytest validation/pythia/test_nlo_shower.py validation/pythia/test_nlo_bank.py` | 50 passed |
| `python3 scripts/kb.py lint` | 0 errors, 11 warnings, none in this file |

It was not green at once. At `e0205fc9` the test of MadGraph's card record failed in both checkouts, because its list of next-to-leading-order keys lacked the two new ones;
`faf6243b` is that fix. The first runs at `faf6243b` shared the machine with the two-jet table, and `a_second_signal_takes_the_default_action` timed out in both (see Found).
It then passed five times alone and in the runs above. Nothing behind `extended-validation` was run, only compiled.

# For the manager's host

Commands for the showered comparison with the Born-level start are in my message of the same title and here:

```
cp validation/nlo/dy13_4f_matched_run_card.dat born.dat;  echo " born = s_event_start" >> born.dat
cp born.dat bornfold.dat;  echo " 4, 4, 1 = folding" >> bornfold.dat
for F in "" fold; do for s in 21 22 23 24 25; do
  vibegraph integrate validation/nlo/dy13_nlo_proc_card.dat --run-card born$F.dat \
    --param-card validation/nlo/amcatnlo/param_card.dat --matched pythia8 \
    --fixed-budget --neval 400000 --niter 6 --seed $s --out born${F}_$s
  vibegraph generate born${F}_$s/matched.bin.zst --nevents 100000 --seed $s --out born${F}_$s/events.lhe
done; done
```

1. The claim: `nlo_bank.py compare --shower qed_off`, the folded runs against a bank made of the option's unfolded runs. Expect PASS.
2. For the record: both against `validation/nlo/fxfx/bank/dy4f_0j`. Expect a difference in `pT(ee)` at about 20 to 45 GeV. The manager has accepted this reading and is running both at `ced7f05b`; the result is not in yet.

For the legs: the merged card plus ` 2, 2, 1 = folding` and ` True = folding_over_legs`, σ per part against the unfolded run.

# For downstream sessions

- With `born = s_event_start` a folded sample can be compared with its own unfolded one. Without it, only with one of the same folding.
- Spreading the Born terms over the radiation needs a Born-level start to be exact, as S4 says. The option provides it.
- For merged samples prefer `2, 2, 1` with `folding_over_legs` to `4, 4, 1`.
- Measure a change to H by the modulus and the negative part both: the sum over sectors lowers the modulus by 30% and the fraction by 3 points.

# Errors in the brief

- "With a Born-level scale the folded sample no longer fails against the unfolded bank" assumes that the option's scale has aMC@NLO's distribution. It does not (section 1).
- The 1e-10 of the H sum is below what the inverse maps can give near the collinear edge.

# Found

- aMC@NLO's S events start higher than its counterterm assumes, at relative `α_s` in the hardest emission between the ends of the range. Whether the difference shows
  in `pT(ee)` against data or a higher order is not known. It deserves a look before the option is recommended as more than a tool against negative weights.
- The paper's FxFx rule for S events (start at the lowest clustering scale, no draw, sharp damping). With the draw, emissions between the drawn scale and the lowest
  clustering scale are suppressed neither by the merging's Sudakov factors nor by the shower; the paper counts this among the old construction's faults. The option keeps it.
- Colour flows: the paper also asks that the flow of an S event be drawn with the probabilities of the counterterm. With up to one jet there is one flow. With two I did not check it.
- How much `folding_over_legs` moves the default starting scale is not measured.
- `cli_batch_stop::a_second_signal_takes_the_default_action` waits 60 s for the first iteration of 20 million points, which a busy machine does not finish. When it gives up it
  leaves its `vibegraph integrate` running without end; two of them took a core and a half here for an hour. The harness should kill its child when it is dropped.
