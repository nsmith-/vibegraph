---
type: Session Report
title: "X3 report: FxFx scales, factors and cut on the matched point"
description: "Every weight row of the FxFx dump agrees; integrate --matched and generate give one merged 0+1 jet file from an ickkw = 3 card. First σ per multiplicity agrees with the bank; nothing is showered yet."
status: draft
tags: [nlo, fxfx, merging, matching, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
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
contents are in, for S and H and for several multiplicities in one run, and `p p > e+ e- +
0, 1 j` goes through `integrate --matched pythia8 --virtual loops` and `generate` into one
file. Every comparable row of R3's dump agrees. **σ per multiplicity:** the first line of the
manager's run with the real densities agrees with R7's bank at 0.3 % (no jet) and 2 % (one
jet); the five-seed result of that test was not in when this was written. **Nothing has been
showered.**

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

// nlo::events: the leading order beside each value
struct LeadingOrder { all, without_virtual }              // moduli, at a point or integrated
EventIntegrand::value_and_leading_order(channel, u) -> (f64, LeadingOrder)   // default: value, zeros
MatchedPart::{leading_order_pb, without_virtual_pb};  MatchedArtifact::without_virtual() -> share
MATCHED_FORMAT_VERSION = 3
// BoundFks::born_terms and MatchedPoint::born_terms return whether the virtual had a value

// nlo::mcatnlo::run_card
enum MatchedScales { Fixed(Scales), Clustered(MergingSettings) };  matched_scales(&RunCard)
matched_processes(&[DiagramSet], &EvaluatedModel, &dyn VirtualProvider, &RunCard) -> Result<Vec<FksProcess>, _>
merged_sample(&[FksProcess], &RunCard) -> Option<artifact::Merging>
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

**One mutant survived:** `ALPHA_QCD` at `μ_F`. With 0 or 1 parton in the Born the two scales
are the same number (asserted over the same events), so it changes nothing there; no test
of the event layer would see it with two.

# Cross sections

The manager's run of `validate_fxfx_sigma` at `58e159c8`, real densities, its first line
(whole events, one seed, 400 k × 5), in pb. Reported to me, not run here:

| | vibegraph | aMC@NLO (R7) |
|---|---|---|
| no jet | 1794.8 ± 4.8 | 1793.4 ± 1.7 |
| one jet | 918.9 ± 17 | 911.6 ± 4.4 |
| negative fraction | 19.51 % | 20.0 % |

With **made-up densities** here (the values mean nothing), the test's two ways to integrate
agree, pulls +2.1 and +1.4: S and H without the virtual plus the virtual apart, against whole
events. The virtual takes nine tenths of the time and little of the variance.

Through the command, same densities, 150 k × 5 points and 20 000 events, `generate`'s own
estimate against the integration: S 0j +0.21, H 0j +0.27, S 1j −0.81, H 1j −1.71.

# Heavy tails with one jet

Of 1.5 M points ten carry 58 % (S) and 67 % (H) of the sum of squares; with fixed scales and
no merging 60 % and 77 %, so it is the matched point's, not the merging's. Share of the sum of
v² / of |v| over 1.2 M uniform points, `ptj` = 10, merged, toy densities:

| | S | H |
|---|---|---|
| radiation coordinate of ξ above 0.9 | 94 % / 32 % | 88 % / 25 % |
| coordinate of y below 0.2 (collinear) | 79 % / 28 % | 97 % / 43 % |
| lowest scale of the Born between 8 and 12.5 GeV | 6 % / 20 % | 10 % / 17 % |
| lowest scale of the Born below 8 GeV | 0 | 18 % / 14 % |

**The tail is hard radiation, not the jet threshold.** In all of the 24 largest points the FKS
parton has ξ above 0.82 and the Born's jet below 0.44, at an event √ŝ several times the
Born's. For an incoming mother that is z → 0; the 1/z of the splittings is the likely cause,
but I have not separated incoming from outgoing mothers. `r = 1 − (1 − v)²` for ξ lowered the
error by 17 % (S) and 44 % (H) in one comparison with one seed; I changed no map.

It reaches the sample: 1014 of the 20 000 events above are repeats of overweight ones, 5 % of
the modulus, the largest at 49 times its maximum. An error that takes events as independent is
too small there.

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

Toolchain as pinned; `CARGO_PROFILE_DEV_OPT_LEVEL=1`, no debug info.

| Command | On | Result |
|---|---|---|
| `cargo fmt --all --check` | final | clean |
| `cargo clippy --workspace --all-targets -- -D warnings` | final | clean |
| `cargo clippy -p vibegraph-lib --all-targets --features extended-validation -- -D warnings` | final | clean, and with `-p vibegraph` |
| `cargo test --workspace --no-fail-fast` | `fb739ef7` | 3130 passed, 0 failed, 48 ignored |
| `cargo test --locked --workspace --no-fail-fast`, `../hermetic` without the submodule, its own build directory | final | 3130 passed, 0 failed, 48 ignored |
| `cargo test -p vibegraph-lib --features extended-validation --lib nlo::fxfx` | final | 25 passed, 2 ignored |
| `python -m unittest discover -s validation/pythia -p 'test_nlo_*.py'` | `fb739ef7` | 46 passed |
| `python3 scripts/kb.py lint` | final | 0 errors |

"Final" is `87dd5a67`; after `fb739ef7` it changes one test and the user documentation.

`cli_batch_stop::a_second_signal_takes_the_default_action` failed twice, in runs that shared
four cores with another suite: once in the workspace run on `f73aec9c`, once in the hermetic
one on `fb739ef7`. The run stops on the first signal before the second, sent 100 ms later,
reaches it. Alone it passed in 8 of 8 repeats; this branch does not touch what it tests.

**For the manager**, with the PDF set (`pixi run fetch-pdf-4f`):

```
cargo test -p vibegraph-lib --profile release-debug --features extended-validation --test validate_fxfx_sigma -- --nocapture
```

(`pixi run validate-fxfx-sigma` is the same.) Five seeds; asserts each multiplicity within
3.5 combined errors of 1793.4 ± 1.7 and 911.6 ± 4.4 pb, own errors below 0.2 % and 1.2 %, the
negative fraction within 0.015 of 0.200, and the split against whole events. Running at
the manager's; its first line took 430 s there. If only one jet is off, σ there depends on
`MC·(Δ_S − Δ_H)`, which no jet does not see.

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
- **Artifact format 3**: a matched run integrated before `fb739ef7` has to be integrated again.
- One-jet errors from one seed are not to be trusted, for the tails above.

# Errors found

- **R3's dump prints prefactors also for inactive counter-events**, and with one parton its
  virtual rows after the first are of one helicity; neither is a disagreement.
- The four-flavour matched card had an unreadable `tag_1` line; fixed on the sprint branch.

# Found

- The one-loop engine's error bound is far above the true error at most lost points (table
  above). A tighter bound or a retry at rotated momenta would recover nearly all.
- One-jet matched runs need an importance map for radiation with ξ near its maximum; see the
  tails above. The 0+1 file had an efficiency of 1.25 %.
- The fixed-order command could take its limit on lost points by weight too.
- `cli_batch_stop::a_second_signal_takes_the_default_action` depends on timing under load.
