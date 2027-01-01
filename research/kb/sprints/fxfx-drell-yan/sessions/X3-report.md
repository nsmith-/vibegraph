---
type: Session Report
title: "X3 report: FxFx merging of zero, one and two jets on the matched point"
description: "0+1 jets pass the gate after the shower (manager's runs); 0+1+2 jets run, with every comparable two-parton weight of MadGraph reproduced. A faster sampling of two jets is on the session's branch: less time per point, the same heavy tail, not merged."
status: draft
tags: [nlo, fxfx, merging, matching, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-01}
sources:
  - {id: point, resource: "https://github.com/nsmith-/vibegraph/commit/29024233c7d4ab6708d84fd4491505267c16ab44", title: "Scales, factors and cut on the FKS point"}
  - {id: matched, resource: "https://github.com/nsmith-/vibegraph/commit/0607746295b52929c236d682d5b505774670b31c", title: "The merging on matched S and H events"}
  - {id: run, resource: "https://github.com/nsmith-/vibegraph/commit/1ab5c6fbd2433fad8594fb673423636a84851b0c", title: "ickkw = 3 for --matched"}
  - {id: lost, resource: "https://github.com/nsmith-/vibegraph/commit/4bf2039d2d3873969aa26600ea094aac7691431f", title: "A point without a one-loop amplitude"}
  - {id: sigma, resource: "https://github.com/nsmith-/vibegraph/commit/58e159c8d3e0080da1f2e6e99573d80aa773dffb", title: "The cross-section test at its final budget"}
  - {id: weight, resource: "https://github.com/nsmith-/vibegraph/commit/823ad5c8", title: "The limit on lost points, by weight"}
  - {id: merge, resource: "https://github.com/nsmith-/vibegraph/commit/fb739ef7", title: "0+1 jets through the command"}
  - {id: s3, resource: "S3-report.md", title: "S3: FxFx in aMC@NLO and Pythia 8"}
  - {id: x1, resource: "X1-report.md", title: "X1: the clustering walk"}
  - {id: m2, resource: "M2-report.md", title: "M2: the matched point"}
---
Brief: [X3](X3.md).

**State.** Scales, Sudakov factors, first-order subtraction, cut, shower scales and event
contents are in, for S and H and for several multiplicities in one run.

- **0+1 jets: done.** σ per multiplicity, and after the shower every rate and shape at both
  merging scales, agree with aMC@NLO ([below](#cross-sections), run by the manager).
- **0+1+2 jets: runs, compared by the manager** at `a6ef691d`, not here: the density set and the
  reference sample are not on this host. Every comparable weight of MadGraph's two-parton calls is reproduced.
- **The sampling of two jets: changed on `claude/fxfx-X3`, not in the sprint branch, not finished.** The same
  number of points takes less time. Its error is **not** smaller, and the heavy tail remains
  ([below](#the-sampling-of-two-jets-not-merged)).
- This branch carries the sprint branch up to `e00c4207`, so not E2. Everything up to `c21aaa8a` is merged there.

# Signatures

```rust
// nlo::fxfx::weights
struct MergingSettings { ptj, maxjetflavor, bwcutoff, sudakov: bool }
Merging::new(&FksProcess, MergingSettings) -> Result<Merging, MergingError>
Merging::{born(born, momenta), event(born, sector, momenta)} -> Result<Clustered, FxfxError>
Merging::reweighting(&Clustered, &Coupling) -> Result<Reweighting, SudakovError>
struct Clustered { fxfx: FxfxScales, scales: Scales, cut: CutRecord }
struct Reweighting { scales: Scales, sudakov: SudakovExponent }
struct PointReweighting { s, h: Option<Reweighting> }     // .of(Role) -> (Scales, factor)
enum Role { Projected, Real, MonteCarloS, MonteCarloH }   // From<Term>, From<&MatchedContribution>
Role::{scales, factor, cut}(self) -> Kinematics
subtract_first_order(impl IntoIterator<Item = &mut Contribution>, &SudakovExponent)
shower_scales(&ShowerScales, born: &Clustered, event: Option<&Clustered>) -> ShowerScales
struct MergedStart { merging: Arc<Merging>, unmerged: Arc<dyn StartingScales> }   // : StartingScales
struct HalfTransverseMass                                 // : ScaleChoice, for the Ellis–Sexton scale

// nlo::fxfx::sample: integrands side by side, : ChannelIntegrand + EventIntegrand
Multiplicities::new(Vec<I>) -> Result<Self, MultiplicitiesError>;  members, channels_of, shares_of

// on the integrands
FksIntegrand::merged(self, Arc<Merging>) -> Self
MatchedIntegrand::new(fks, settings)                      // merges if `fks` does
MatchedIntegrand::virtual_points() -> VirtualPoints;  BoundFks::virtual_points()

// nlo::events: a point, and the two steps in which an event is accepted
struct LeadingOrder { all, without_virtual }              // moduli, at a point or integrated
struct PointValue { value, modulus, leading_order }
EventIntegrand::point(channel, u) -> PointValue           // what is integrated
EventIntegrand::envelope(channel, u) -> f64               // what trials are accepted on
EventIntegrand::event_value(channel, u) -> f64            // the event's own weight; EventCandidate::value
// the defaults of the three are one value: an integrand that samples nothing has one step
MatchedPart::{leading_order_pb, without_virtual_pb};  MatchedArtifact::without_virtual() -> share
MATCHED_FORMAT_VERSION = 4;  MatchedSetup::trained: Vec<TrainedEvents>
// BoundFks::born_terms and MatchedPoint::born_terms return whether the virtual had a value

// nlo::mcatnlo::run_card
enum MatchedScales { Fixed(Scales), Clustered(MergingSettings) };  matched_scales(&RunCard)
matched_processes(&[DiagramSet], &EvaluatedModel, &dyn VirtualProvider, &RunCard) -> Result<Vec<FksProcess>, _>
merged_sample(&[FksProcess], &RunCard) -> Option<artifact::Merging>
MatchedIntegrand::{train(Survey, seed), trained() -> TrainedEvents, restore(&TrainedEvents)}
Multiplicities::<MatchedIntegrand>::{train(seed), trained(), restore(&[TrainedEvents])}
Multiplicities::<MatchedIntegrand>::from_run_card(&[FksProcess], &PdfMember, AlphaSSource, &RunCard)
// nlo::integrand::run_card
merging_settings(&RunCard) -> Result<MergingSettings, UnsupportedRunCard>
```

| Role | Contributions | μ_R, μ_F | Factor | Cut |
|---|---|---|---|---|
| `Projected` | Born, virtual, integrated, counter-events, remnants, the FKS limits in place of the Monte Carlo term | S | Δ_S | S |
| `Real` | the real matrix element, its share in S included | H | Δ_H | H |
| `MonteCarloS` | the Monte Carlo term in S | H | Δ_S | S |
| `MonteCarloH` | minus it, in H | H | Δ_H | S |

Factors are `min(Δ, 1)`. The first-order term is `−α_s(μ_R) min(E₁, 0) B Δ_S`, inside the
integrated term. Shower scales: S at `lowest()` of S, H at `lowest()` of H, and `ref_H`
keeps its distance from the H scale; the range of the draw stays the unmerged one.

# The dump, record by record

`weight_tests.rs`, all banked configurations, largest relative difference. The rows with
larger tolerance contain `α_s` at another scale, where MadGraph's table is interpolated.

| Row | No parton: rows, worst | One parton: rows, worst | Tolerance (one parton) |
|---|---|---|---|
| 1 real in S | 6, 7.6e-14 | 24, 1.9e-6 | 4e-5 |
| 3 integrated, with the first-order term | 4, 4.6e-14 | 30, 3.7e-13 | 1e-9 |
| 4, 5, 6 soft, collinear, both | 2, 9.0e-14 (type 4) | 23, 18, 11; 2.5e-13 | 1e-9 |
| 8 remnant | 2, 1.0e-13 | 7, 2.6e-13 | 1e-9 |
| 11 real in H | 2, 8.7e-14 | 7, 1.1e-6 | 4e-5 |
| 12 Monte Carlo in S | 2, 4.7e-14 | 29, 8.6e-13 | 1e-9 |
| 13 Monte Carlo in H | 2, 4.7e-14 | 29, 4.3e-6 | 4e-5 |
| 14 virtual | 4, 1.2e-12 | 6, 4.0e-13, the engine's (`extended-validation`) | 1e-9 |
| `g_s` of every row | 5.0e-6 | 1.2e-5 | 3e-5 |
| Sudakov factor S / H | 0 / 0 | 36, 3.8e-6 / 51, 5.1e-6 | 2e-5 |
| first-order term | 4, 0 | 36, 6.9e-13 | 1e-9 |
| smallest scale of the cut S / H | 1.5e-14 / 2.6e-14 | 2.2e-13 / 2.0e-12 | 1e-9 |
| `shower_S`, `shower_H`, `ref_H` | 1.5e-14, 2.6e-14, 8.0e-14 | 2.2e-13, 2.0e-12, 1.5e-12 | 1e-9, 1e-9, 1e-7 |

**Two partons in the Born** (the dump's 45 two-parton calls, over
`u ū → g g`, `g g → u ū`, `u u → u u`, `g u → u g`, `u ū → d d̄`): 44 calls agree and one differs by a tie.

| Row | Rows, worst | Tolerance |
|---|---|---|
| 1 real in S | 67, 1.2e-6 | 4e-5 |
| 3 integrated | 32, 1.4e-13 | 1e-9 |
| 4, 5, 6 soft, collinear, both | 32, 54, 32; 5.2e-12 | 1e-9 |
| 8, 9, 10 the same in H | 31, 23, 26; 5.2e-12 | 1e-9, over the digits `Π` has there |
| 11 real in H | 53, 1.2e-6 | 4e-5 |
| 12, 13 Monte Carlo in S, H | 66, 66; 1.2e-7, 1.6e-5 | 4e-5 |
| `g_s` | 1.1e-5 | 3e-5 |

Rows 1, 8 to 10, 12 and 13 contain the no-emission factor `Π`, which aMC@NLO takes as one minus a
number near one. After M1 wrote ours without that loss the two were 1.6e-9 apart at one call
with a tiny `Π`; the tolerance there is M1's `loss_of_digits`. Not compared: two-parton virtuals, and the
remnants of three rows whose rapidity the dump lacks.

**The tie** (`u ū → g g`, call 221): where the last propagator of the clustering can belong
to either end, MadGraph's choice follows from round-off; ours takes the end with fewer external
legs (`Clustering::tied()`). At such a point the scales can differ.

Two gluons in the Born (`gluon_lines`, 6 configurations): S factor 2.5e-6, first-order term
2.3e-13, cut and shower scale 5.4e-14. Not compared: the magnitude of 11 rows of type 1
whose Born fails its cuts, and with one parton the virtual rows after the first at a point,
which the pin takes from one helicity.

# Other oracles

| Test | Against | Cannot see |
|---|---|---|
| `calls_*_are_those_of_the_reference` | the dump, above | the draw of a point, densities, anything the dump's points do not reach |
| `a_merged_point_is_the_unmerged_one_reweighted` | the unmerged FKS point times factors taken from the clustering | an error in the clustering itself |
| `the_factors_change_the_cross_section_beyond_next_to_leading_order_only` | σ without factors, at `α_s`, `/4`, `/16` | an error of relative order `α_s²` |
| `s_and_h_are_the_merged_fixed_order_point_and_the_counterterm` | the merged FKS integrand; S + H with factors and cut off is it to 2.6e-16 | anything common to FKS and matched |
| `merged_events_carry_their_own_clustering` | clustering of the event's own Born and real momenta | the distribution of the drawn scale |
| `a_card_with_two_multiplicities_is_one_merged_run` | each multiplicity alone; records in their own process | a wrong relative normalisation present in both |
| `a_merged_card_is_read_or_refused_with_every_setting_named` | the settings `banner.py` forces for `ickkw = 3` | — |
| `a_point_without_a_virtual_keeps_its_other_terms_and_is_counted` | the same point with a value | how good the engine's bound is |
| `the_leading_order_without_a_virtual_is_measured_by_its_weight` | the Born term at uniform points, on both sides of the edge below which a toy provider has no value | the size of the missing amplitudes |
| `cli_matched::a_merged_run_is_integrated_and_generated` | the command, no jet | a Born with a jet |
| `cli_matched::a_merged_run_of_two_multiplicities_is_one_file` | the printed cross sections, per process number | whether a leg's mark is the right one |
| `test_nlo_shower.py::test_the_command_writes_a_merged_sample` | the shower driver's reader and input checks | Pythia itself |

**First order.** Change of σ by factors and subtraction, over σ_LO:

| | `α_s` = 0.118 | `/4` | `/16` |
|---|---|---|---|
| u ū, `ptj` 10 | −0.010067 | −0.000886 | −0.000055 |
| u ū, `ptj` 30 | −0.000580 | −0.000023 | −0.000001 |
| u g, `ptj` 10 | −0.077091 | −0.003630 | −0.000211 |
| u g, `ptj` 30 | −0.051408 | −0.002116 | −0.000121 |

The last step falls by 16 to 18, which is second order; a first-order remainder falls by 4.

**Ties (X1's open point).** With 0 and 1 jet they change nothing in the weight. Of 10491
one-jet H points 58 are tied; the scales never move, the matched flag of a leg differs at
17. A tie needs both partons above the pair's transverse mass, over 60 GeV, so both are
jets either way and the cut stays. With two gluons in the Born `μ_F` moves at 26 of 32084
points; ties carry 0.12 ± 0.04 % of the two-gluon Born, and the applied Δ never differs.

# Mutations

All compiled in one throwaway build behind a switch, each run over `nlo::fxfx`,
`nlo::mcatnlo`, the FKS point tests, the run-card tests and `cli_matched` (82 + 3 tests).
The unmutated build passes.

| Mutation | Tests that fail |
|---|---|
| `MonteCarloS` at the S scales | dump (0 and 1 parton), S + H |
| Δ not capped at 1 | dump, reweighted point, first order, S + H |
| `MonteCarloH` with Δ_S | dump, S + H |
| no first-order term | dump, reweighted point, first order |
| S shower scale unmerged | dump, events |
| `ref_H` = H scale | dump (0 and 1 parton) |
| limits taken as `Real` in H | dump (0 and 1 parton), S + H |
| terms on the Born under the H cut | S + H, events, two multiplicities |
| H cut ignored | S + H |
| no first-order term in S | S + H |
| `MergedStart` left out | events, S + H |
| H events' flags from the Born | events, two multiplicities, command |
| `ALPHA_QCD` at 2 μ_R | events |
| channel offset off by one | multiplicities side by side, two multiplicities |
| card's merging dropped | two multiplicities, command |
| sample not marked merged | two multiplicities, command |
| maximal multiplicity off by one | two multiplicities |
| `ptj` also applied as a jet cut | merged card |
| lost point not counted / its value kept | point without a virtual, and the fixed-order twins |

The rules added after the merge, over `matched_tests`, `cli_matched` and the command's unit tests:

| Mutation | Tests that fail |
|---|---|
| lost share counted in points | share by weight, merged file |
| no point marked as lost | share by weight |
| integrated term counted as leading order | share by weight, after it was given the absolute size: it had survived the ratio alone |
| process number 0 for every multiplicity | merged file |
| the command's limit on points | the limit's unit test |
| `generate` with the analytic virtual | one jet, merged file |

**Of the two-step acceptance only one mutation has been run:** the modulus of a sampled point without its
correction fails `a_sampled_virtual_changes_no_weight_modulus_or_event`. Twelve more are prepared. The two-parton
dump test has had none.

**One mutant survived:** `ALPHA_QCD` at `μ_F`. With 0 or 1 parton in the Born the two scales
are the same number (asserted over the same events), so it changes nothing there; no test
of the event layer would see it with two.

# Cross sections

All against aMC@NLO by the manager, real densities, in pb. None was run here.

**0+1 jets, `validate_fxfx_sigma`** (5370 s, PASS), whole events by five seeds:

| | vibegraph | aMC@NLO (R7) | pull | χ²/dof of the seeds |
|---|---|---|---|---|
| no jet | 1792.51 ± 1.08 | 1793.37 ± 1.70 | −0.43 | 1.98 |
| one jet | 914.84 ± 2.06 | 911.55 ± 4.36 | +0.68 | 0.94 |

Negative fraction 0.1951 against 0.200. This ran on the older form of the test, with the plain
draw of the emission; the present form has not been run.

**0+1 jets after Pythia**, `nlo_bank.py compare`, five runs at `fb739ef7`, PASS at both merging scales:

| | qCut 20: R7 / here (pull) | qCut 30: R7 / here (pull) |
|---|---|---|
| merged | 1875 ± 4.4 / 1876 ± 3 (+0.19) | 1884 ± 3.4 / 1881 ± 3.5 (−0.55) |
| from no jet | 1319 ± 2.5 / 1318 ± 1.7 (−0.64) | 1529 ± 1.9 / 1525 ± 1.5 (−1.47) |
| from one jet | 555.3 ± 4.2 / 558.3 ± 2.7 (+0.59) | 354.9 ± 2.6 / 355.7 ± 2.9 (+0.22) |
| 0 jets | 1405 ± 2.8 / 1403 ± 1.9 (−0.50) | 1418 ± 2.2 / 1414 ± 1.6 (−1.53) |
| 1 jet | 334.2 ± 2.6 / 338 ± 2 (+1.13) | 331 ± 1.7 / 333.2 ± 1.8 (+0.90) |
| 2 jets | 97.48 ± 0.85 / 96.58 ± 0.82 (−0.76) | 96.45 ± 1.1 / 96.53 ± 1.1 (+0.05) |
| 3 or more | 38.51 ± 0.5 / 38.39 ± 0.61 (−0.16) | 38.11 ± 0.5 / 37.23 ± 0.49 (−1.26) |

p-values of the seven shapes are 0.26 to 0.93 and 0.07 to 0.62; the largest pull of a bin is 2.16.

**0+1+2 jets, one seed** at `a6ef691d`, 4M × 6 points, against R8's grids. An early look, no gate:

| Born jets | vibegraph | aMC@NLO (R8) | pull |
|---|---|---|---|
| 0 | 1792.0 ± 2.3 | 1795.7 ± 3.8 | −0.8 |
| 1 | 911.1 ± 4.9 | 909.0 ± 7.2 | +0.2 |
| 2 | 437.4 ± 13.8 | 417.4 ± 8.1 | +1.25 |

26.8 % negative; 565 of 138 976 one-loop points without an amplitude, with 9.2e-4 of the leading order. 74
minutes on shared cores. 20 000 events took 73 ms each, at an efficiency of 4.0e-3, with 3.8 % of the modulus in overweights
and 517 repeats; their signs give 3143 ± 42 against 3140.5 ± 14.8. Pythia's FxFx veto accepts them without an error.

**The two-jet number is no test yet**: its error is twice aMC@NLO's.

# Two jets in the Born

**One flavour for many.** Borns that differ by a flavour have one amplitude
(`FksProcess::folded`): 62 Borns and 1192 channels for 0+1+2. A matched point has the weights of
every flavour, and its event is one of them, picked by its weight. `MatchedIntegrand::new`
accepts a folded process; K4's note that it panics on one is overtaken.

**The one-loop amplitude in two steps.** An evaluation takes 10 to 64 ms, a point without it
about 0.1 ms. So:

1. The integral evaluates it at 2 % of the S points (1 % with two partons) and uses K4's fitted stand-in elsewhere.
   σ and the modulus are both unbiased sums over the same points.
2. A trial of an event is accepted on an *envelope*: the modulus with the stand-in, plus half the Born.
3. Only an accepted trial evaluates the amplitude. The event is kept with the probability
   |value| / envelope, and is overweight where that is above one.

The weight of an event therefore has no tail from the sampling. With toy densities 5629
evaluations gave 4731 accepted points, **1.19 per event**; 5.9e-4 of the modulus was above the
envelope, at most 1.27 times. Points without an amplitude keep the stand-in, in the integral and in the event.

The margin of half a Born follows from what the fit leaves over (units of the Born, `ptj` 10, toy densities):

| Born | rms | Cost of the amplitude |
|---|---|---|
| one jet | 0.05 to 0.09 | — |
| g g → q q̄ | 0.07 to 0.08 | 57 to 64 ms |
| q q̄ → g g | 0.13 to 0.15 | 57 to 64 ms |
| g q | 0.14 to 0.37 | 57 to 64 ms |
| same flavours | 0.20 to 0.27 | 22 to 28 ms |
| different flavours | 0.09 to 0.13 | 10 ms |

The 90 % quantiles are 0.16 to 0.6 and the largest values 0.45 to 2.1.

**An artifact holds what was trained**: shares of maps, sectors and emitting legs, and the fit. A
point's value depends on all of them, so `generate` restores them and checks stored probe points.

# The draw of the emission

**Hard radiation off a beam with one jet** was the tail of the first version: `1/z` at a small
momentum fraction. K4's map (`from_a_beam`) draws it. Twelve seeds each, toy densities, one jet:

| | plain: mean, spread of seeds | with the map |
|---|---|---|
| S | 230.05 ± 1.88, 6.5 | 230.70 ± 0.53, 1.8 |
| H | 32.55 ± 1.50, 5.2 | 36.33 ± 0.82, 2.8 |

H moves by 2.2σ in the direction of a tail that the plain draw missed; that is the reason to adopt it.

**The emitting leg** is drawn by its share of the variance, for S and H apart, as K4 draws sectors at
fixed order. One pair of seeds with two jets showed no difference beyond noise, so the gain is **not shown**.

**What two jets need is points per channel.** `p p > e+ e- j j`, toy densities:

- The variance is finite: no part of it gathers at soft or collinear Borns (6M points for H, 3M for S).
- The error of a point over the modulus is 75 (S) and 71 (H) with flat draws, but about 130 after VEGAS
  with 800 k points an iteration. 1088 channels share those, and a grid of a few hundred points learns noise.
- At 4M an iteration (the manager's run above) it is about 20 (S) and 25 (H), if the budget was split evenly.

**A trap.** `g u > e+ e- u g` by itself is not finite. `u u > e+ e- u g u` has the gluon collinear to a
beam, which belongs to the Born `u u > e+ e- u u` of another process. One point of 2M had 1e11 pb. Seeds
on that process, mine among them, say nothing; test with all Borns of `p p > e+ e- j j`.

# The sampling of two jets, not merged

On `claude/fxfx-X3` up to `454a2b92`, after the merged `c21aaa8a`. `p p > e+ e- j j`, toy densities, no loops.

| Change | Why |
|---|---|
| A VEGAS grid per Born map, trained on the Born alone, for S and H apart | 1088 channels share an iteration; a Born costs little |
| A tenth of the Borns drawn without that grid, weight by the density of the mixture | the channels' density knows nothing of the grids, so a grid's Jacobian was an unbounded weight |
| One sector per H point | 222 against 442 μs |
| A point is evaluated with a probability that grows with its Born's size, 0.05 at least | 50 μs a point on average |
| The outer integration keeps the Born's coordinates nearly uniform | two grids on one coordinate multiply their noise; single points reached 63 pb |
| `1 − y` near a beam as the fifth power of a uniform, not the third | the largest S weight of a static sample falls 4 times |

Matched artifact format 6, to be reconciled with E2's.

**What the seeds say**, 4M × 6 points, seeds 31 to 38, in pb:

| | mean | scatter of the seeds | quoted error, median | χ²/dof |
|---|---|---|---|---|
| S | 297.5 ± 5.0 | 14.1 | 9.3 | 2.1 |
| H | −81.8 ± 5.8 | 16.5 | 8.4 | 2.5 |
| S + H | 215.7 ± 6.4 | 18.1 | 12.9 | 1.9 |

- **No gain per point is shown.** The manager's five runs of the old code, at as many points, scatter by 16.7 pb
  in S + H. That is with real densities and loops, so the two are not the same measurement.
- **Three seeds of the old code** with the same toy densities (21, 31, 32; two more were lost to a restart of the host):
  S 295.5 ± 3.1, H −65.6 ± 13.1, S + H 229.9 ± 16.1, scatter of S + H 28.0. Both codes give the same cross section;
  three seeds do not say which scatters less.
- **The time is shorter:** 630 s on four quiet cores, 190 of them training. One seed of both codes under the same load
  took 602 and 3438 s. That was with the third power. The one old seed
  quotes 7.5 (S) and 11.1 (H), less than the new one's 9.1 and 12.3.
- **The quoted error of one run is not to be trusted**, here as in the merged code: most runs quote half of the
  scatter, and seed 36 quotes 34.6 for H from one point worth −33 pb.
- A same-code comparison of the two powers of `1 − y` has three seeds each. It is too few to rank them.

**Where the tail is.** In other channels with every seed (H 195, 63, 43, 185; S 59, 71, 357). Of the points I took apart
in five channels, the largest of H are real emissions off a Born *below* the jet cut, where the thinning has divided by up to
0.05; the largest of S are soft and collinear counter-events at small angles to a beam. So the next thing to try is the least
probability of the thinning and a size that knows the emission, not more training.

**What did not help:** 16000 instead of 4000 training points a round (3.00 against 3.5 for the relative spread of the Born, five times
the time); half the damping of Borns below the cut, or a larger least share of a sector, in static samples whose own error is
about as large as the differences.

**Not measured:** the real densities, loops, merged weights, and the quantity that the showered gate feels: the distribution of
`|w|/w_max` above 1 for S and H, and what of it survives a cut on the softest parton.

Mutations, each over `nlo::mcatnlo::integrand`, `nlo::fxfx::matched` and the training tests:

| Mutation | Tests that fail |
|---|---|
| weight not divided by the probability; that of the other kind; outer grids adapt to the Born | thinned points |
| the last uniform not rescaled after the decision | thinned points, the decision |
| sizes, or grids, not restored | what was trained |
| no uniform part in the mixture; its uniform not rescaled | grids of the Born |
| one sector never drawn for H | S + H, and three more |

**A test of the fixed-order integrand was changed:** `the_subtracted_emission_has_a_finite_variance` asked the event *without*
counter-events, its control, to grow 3 times over the last two decades of the cutoff. It grows 2.9 times with the new power,
because the smallest `1 − y` ever drawn (5e-7) ends the growth there. It now has to grow 10 times over four decades (14
measured). The subtracted variance, which is the claim, stays constant to 1e-4 down to a cutoff of 1e-8.

# The virtual with two partons

Two tests in `nlo/fxfx/weight_tests.rs`, both `extended-validation`, test only, each to be taken alone by the sprint branch:

| Test | Against | Result |
|---|---|---|
| `virtual_weights_with_two_partons_are_those_of_madloop` (`14b9b061`) | R5's MadLoop points, 24 on six processes, in the folded `p p > e+ e- j j` of the command | 5.2e-11 |
| `calls_with_two_partons_and_the_engines_virtual_are_those_of_the_reference` (`6a40b8fd`) | R3's integrand calls, 54 on seven subprocesses: amplitude over Born, and entry over the Born's | 52 to 3e-9, one 1.9e-6, one 6.1e-4 |

The two others are `u u~ > u u~` at 7.0 TeV and `g g > u u~` at 9.4 TeV of partonic energy. There the engine's own value changes
by as much, with either sign, when all momenta are turned: rounding, below the 1e-2 it accepts. Their tolerance is ten times that change.

- Mutations caught: `u` and `d` folded (first test, which at first did not see it, as it was built without folding); legs in
  another order (first); the virtual 1 % high (second).
- Blind to: the stand-in at lost points, and points closer to a limit than these. Of the folded copies only the charges are compared.

How a value is accepted, over the leading order of `p p > e+ e- j j` at ptj = 10 (toy densities, 17 113 points, one run;
`V`/Born at the point's own `μR`; "best" is the median of up to 12 evaluations with turned and boosted momenta):

| Accepted by | Share of the leading order | Mean V/Born | Mean (best − stand-in)/Born | Used − best, in Borns |
|---|---|---|---|---|
| its rounding bound | 93.4 % | +0.48 | −0.04 | not evaluated again |
| the poles and a rotation | 6.6 ± 0.5 % | +1.37 | +0.49 ± 0.05 | median 1e-8, 99 % below 2e-4, largest 2e-3 |
| neither: lost (12 points) | 0.042 ± 0.02 % | +1.9 ± 0.4 | **+1.5 ± 0.5** | – |

- The stand-in is too low where a point is lost, so σ misses +6e-4 of the leading order: it reads low, not high. The bias grows
  towards the cut on the error: +0.37, +0.80, +0.99, +1.50 for estimated errors up to 1e-5, 1e-4, 1e-3, 1e-2.
- Averaged over all points the sampled correction is 0.000 ± 0.006 of the leading order.
- MadLoop is compared at four points accepted by a rotation, all with a least `s_kl/ŝ` above 1.4e-2 (1e-9 or better, 1.9e-6, 6.1e-4).
  Of the 6.6 %, 4.6 % is below 1e-3, where no reference value is banked. The repeated evaluations do not see an error they share.

# What pins the measure of S with two partons

| Test | What it shows | Result |
|---|---|---|
| `calls_with_*` in `nlo/fxfx/weight_tests.rs`, now with the "probability of the leg that emits" | the emission's measure in the real entry, over the factor that spreads the Born's entries, is aMC@NLO's up to one number: one over the number of legs that can emit. Before, that number was fitted and not looked at | 1e-9 at every sector whose rapidity the dump fixes; not checked at 55 of 262, all beam emissions |
| `the_two_kinds_of_event_add_up_to_the_fixed_order_integrand`, now with six two-parton Borns | S + H is the fixed-order weight at every point of the hypercube, averaged over the emitting leg | 1.4e-16 |
| `trained_shares_of_the_legs_that_emit_change_no_sum` | the same with trained, unequal shares | within 1 % |

Mutations caught: a trained share not divided out (third only); the slope of the draw near a beam dropped (second, third).
Blind to: the measure of the Born itself, common to all entries of a call, and the densities. A shower term in S cancels in S + H.

**A heavy-tail-free comparison of S** needs no run. aMC@NLO's `log_MINT1.txt` has a line `Born` per iteration: the Born entry of S,
Sudakov factor included, summed over the points that evaluated the virtual only (`mint_module.f90`, `fks_singular.f`). Over the
`virtual_fraction` of the step, the first number of the line `AVE` of `mint_grids`, it is the Born's part of S. Ours is `leading_order_pb` of the S part.

The manager reports 421.5 ± 1.0 pb for aMC@NLO's Born entry with two jets (R8, its own born mode) against 420.4 ± 1.0 here:
the excess is not in the Born, its Sudakov factor, scales or densities.

**A wrong commit handed over.** "17 passed on `02f17807`" was measured with `12c3071c` and `2f7af486`, which were never pushed. I named
`e7c58ac8` and `2cd45cda`, their copies on this branch, without testing those on the tip. In `e7c58ac8` the removal of the old
`let groups = 2 + jets` was lost in the cherry-pick, as this branch has other lines there, so on the tip the two-jet sum
failed for `u u > e+ e- u u`. The manager fixed it in `559a5fe`. The integrand was right; the test was wrong.

`cross_sections_by_born` (ignored, `ARTIFACTS=a,b,…`) prints S and H of every Born in matched artifacts. On one small run its sums are the run's own.

# Points near a limit for MadLoop

`validation/oneloop/near_limit_points.json`: 22 points on six processes, 12 with `q g`, least `s_kl/ŝ` from 1.5e-5 to 9.7e-4, all accepted on
their poles and a rotation. Coefficients as in `madloop_reference.json`. Selection and units are in the file. MadLoop agrees at all 22, at worst
to 1e-4 of the Born (R3's run, as the manager reports it).

# Points without a one-loop amplitude

The engine returns no value where it cannot promise two digits. On a merged run that used
to reach the sum as `NaN`. It now counts as zero and is counted, as at fixed order.

| One-jet Born, uniform draw, `pT` > 10 | u ū | u g |
|---|---|---|
| points lost | 13.6 % | 5.5 % |
| share of the Born weight | 0.03 % | 0.08 % |
| missing virtual over the Born | 0.015 % | 0.045 % |
| error by rotating the momenta: median, 90 %, 99 % | 5.6e-7, 6e-4, 8e-2 | 4.7e-7, 7e-4, 1e-1 |

Toy densities. After adaptation 1.3 to 1.9 % are lost. The bound is loose, the values are mostly good.

With two jets, or wherever the integral samples the amplitude, such points keep the stand-in
instead of zero; the limit is the same.

**A matched run is limited by weight, not by points:** it is refused where more than 0.5 % of
the leading-order cross section is at points without an amplitude, and states both numbers.
What is missing from σ is that share times the size of the virtual there, which was below 0.65 of
the Born in every bin I looked at, so below about 0.3 %. The number of points measures the
grid: it falls as VEGAS moves away from them while the missing part stays. Fixed order's 1 % of
points would refuse the 0+1 run, whose 9684 of 563 684 points (1.7 %) carry 2.2e-4 of the
leading order. The share is integrated from the same points as σ, with the grid's Jacobian; the test's
provider loses 5.03 % of the weight (5.06 % by an independent sum) and 11.4 % of the points.
I left the fixed-order command's limit alone.

# Costs

Development profile at `opt-level = 1`, one thread, per point, no virtual:

| | u ū, no jet | u g, one jet |
|---|---|---|
| draw, unmerged / merged | 4.9 / 7.6 μs | 20.4 / 19.7 μs |
| clustering of Born / event | 0.9 / 1.5 μs | 1.6 / 2.2 μs |
| Sudakov factor of the event | 0.01 μs | 7.1 μs |

The merged one-jet draw is not slower because the cut drops points before their real
matrix element. With the engine's virtual a matched value costs about 135 μs without and
340 μs with a jet.

# Gates

Toolchain as pinned; `CARGO_PROFILE_DEV_OPT_LEVEL=1`, no debug info. On `c21aaa8a`, which is merged, and on
`454a2b92`, which is not; what follows the latter changes this report only.

| Command | `c21aaa8a` | `454a2b92` |
|---|---|---|
| `cargo fmt --all --check` | clean | clean |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean | clean |
| `cargo clippy -p vibegraph-lib -p vibegraph --all-targets --features extended-validation -- -D warnings` | clean | clean |
| `cargo test --workspace --no-fail-fast` | 3151 passed, 0 failed, 49 ignored | 3165 passed, 0 failed, 53 ignored |
| `cargo test --locked --workspace --no-fail-fast`, a checkout without the submodule, its own build directory | 3151 passed, 0 failed, 49 ignored | 3165 passed, 0 failed, 53 ignored |
| `cargo test -p vibegraph-lib --features extended-validation --lib nlo::fxfx` | 26 passed, 2 ignored | 26 passed, 2 ignored |
| `python3 -m unittest discover -s validation/pythia -p 'test_nlo_*.py'` | 46 passed | 49 passed |
| `python3 scripts/kb.py lint` | 0 errors | 0 errors |

`cli_batch_stop::a_second_signal_takes_the_default_action` failed twice, in runs that shared
four cores with another suite: once in the workspace run on `f73aec9c`, once in the hermetic
one on `fb739ef7`. The run stops on the first signal before the second, sent 100 ms later,
reaches it. Alone it passed in 8 of 8 repeats; this branch does not touch what it tests.

**For the manager**, with the PDF set (`pixi run fetch-pdf-4f`):

```
cargo test -p vibegraph-lib --profile release-debug --features extended-validation --test validate_fxfx_sigma -- --nocapture
```

(`pixi run validate-fxfx-sigma` is the same.) Five seeds of whole events, 2M × 8 points each, over one trained
integrand; asserts each multiplicity within 3.5 combined errors of 1793.4 ± 1.7 and 911.6 ± 4.4 pb, own
errors below a limit and the negative fraction within 0.015 of 0.200. It is rewritten since it passed.

Three multiplicities, with the card below as `proc012.dat`:

```
import model sm
generate p p > e+ e- [QCD] @0
add process p p > e+ e- j [QCD] @1
add process p p > e+ e- j j [QCD] @2
```

```
vibegraph integrate proc012.dat --run-card validation/nlo/dy13_4f_fxfx_run_card.dat \
  --param-card validation/nlo/amcatnlo/param_card.dat --matched pythia8 --virtual loops \
  --fixed-budget --neval 4000000 --niter 6 --seed 1 --out out012
vibegraph generate out012/matched.bin.zst --seed 101 --nevents 20000 --out e012.lhe
```

# Deviations and decisions

- **Merging is not a `ScaleChoice`.** The brief suggests that; it cannot tell the Monte Carlo
  rows apart nor carry a factor or a cut, so it is a hook of its own on `FksIntegrand`.
- **A card that contradicts what MadGraph forces for `ickkw = 3` is refused**, naming the
  field: fixed scales, `dynamical_scale_choice ≠ −1`, `jetradius` or `jetalgo ≠ 1`. So are
  `etaj ≥ 0` and `scalefact ≠ 1`. Nothing is switched silently.
- **Multiplicities must be consecutive**, and several without `ickkw = 3` are refused.
- **`ptj` is the merging cut only** on such a card, not a jet cut as well.
- `ickkw = 3` stays refused at leading order and for a fixed-order NLO run.

# For downstream sessions

- **Merged file:** `integrate … --matched pythia8 --virtual loops` with
  `validation/nlo/dy13_fxfx01_proc_card.dat` and `dy13_4f_fxfx_run_card.dat`, then
  `generate`. `<init>` has one line per multiplicity; `npNLO` is the part's
  `born_multiplicity`, the same for S and H; `matching` covers every outgoing leg.
- Expect 110 μs per point and 10 ms per event on four cores at `opt-level = 1`. The rate of
  repeated events is printed by `generate`; more points per iteration should lower it.
- **Artifact format 4**: a matched run integrated before `a6ef691d` has to be integrated again, also one
  with format 4 from an earlier commit of this branch.
- An integrand that is not trained is correct and much slower to converge; `integrate` trains.
- Two-jet errors at a few hundred points per channel are not to be trusted.

# Errors found

- **R3's dump prints prefactors also for inactive counter-events**, and with one parton its
  virtual rows after the first are of one helicity; neither is a disagreement.
- The four-flavour matched card had an unreadable `tag_1` line; fixed on the sprint branch.

# Found

- The one-loop engine's error bound is far above the true error at most lost points (table
  above). A tighter bound or a retry at rotated momenta would recover nearly all.
- **Channels of Borns with like topology could share a grid**, with the Born as one more coordinate. 544 channels per
  kind of event with two jets is what makes small budgets fail.
- **A process whose Borns do not cover the collinear limits of its real emission is accepted** (`g u > e+ e- u g`)
  and has an infinite cross section. A refusal that names the missing Born would be better.
- The fixed-order command could take its limit on lost points by weight too.
- `cli_batch_stop::a_second_signal_takes_the_default_action` depends on timing under load.
