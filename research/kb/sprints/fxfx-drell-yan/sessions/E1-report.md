---
type: Session Report
title: "E1 report: negative fractions by class, and folding of S events"
description: "S events can be folded over their radiation by the run card: matched 11.3% to 2.5% negative, merged 0+1 22% to 14% with made-up densities; what is left is mostly H events with one jet, and the starting scale moves."
status: draft
tags: [nlo, matching, fxfx, negative-weights, folding, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-01}
sources:
  - {id: fold, resource: "https://github.com/nsmith-/vibegraph/commit/582db5cd26a2dcd2980efecf4928bff00fc7ab11", title: "Folding of S events, the card's line, fractions by class in the records"}
  - {id: merge, resource: "https://github.com/nsmith-/vibegraph/commit/f4e1340def74b3ff7fd2cc25543d274b9c36d06e", title: "Merge with the flavour copies of the two-jet work"}
  - {id: strata, resource: "https://github.com/nsmith-/vibegraph/commit/000c26d2132c318be6e9d0541732f866f0e7bae8", title: "Strata of a trained grid"}
  - {id: tests, resource: "https://github.com/nsmith-/vibegraph/commit/2fb1f4fbaaea023adfad80c18349321e65fdc6c4", title: "Two tests that saw too little"}
  - {id: fixture, resource: "https://github.com/nsmith-/vibegraph/commit/1fa5bedff1fd3e2edfb95d0e7b48e13221d71102", title: "The reader's event files name the folding"}
  - {id: s4, resource: "S4-report.md", title: "S4: what ARCANE needs and leaves"}
  - {id: m2, resource: "M2-report.md", title: "M2: the matched point"}
  - {id: r7, resource: "R7-report.md", title: "R7: aMC@NLO's samples"}
---
Brief: [E1](E1.md). Design:
[fewer negative weights](../../../pipeline/nlo-negative-weights-design.md),
steps 2.1 to 2.3.

**In short.** `4, 4, 1 = folding` in the run card averages sixteen radiation
points into an S event. The negative S events all but vanish with no jet
(13% to 0.5%) and fall from 25% to 9.6% with one; cross sections do not move. H
events are untouched, and after folding they are most of what is left: in
the merged 0+1 sample H events with one jet alone are about 70% of the negative
modulus. Folding is not neutral for the shower, in aMC@NLO neither: the
starting scale of S events falls by about 4%.

**Which densities.** No PDF set may be fetched here. Unless a line says
"real", the numbers are from the sprint's matched and merged cards with
**made-up densities** (a one-loop evolution of toy inputs, written as a grid).
Fractions are higher with them (11.3% matched against 7.8% real). Ratios
between foldings are the result, absolute values are not. The real numbers are the
manager's runs.

# The table the brief asks for

Matched, no jet: five seeds, 100k × 5, `000c26d2`. Merged 0+1: three
foldings, five seeds, 200k × 5, with a build of the strata change before its commit
(strata trained on 4000 × 6 points, not 2000 × 5). σ in pb, error the
quoted one of the mean, `χ²` per degree of freedom over the seeds.
"Cost" is the CPU time of the whole `integrate` at a fixed number of points,
relative to unfolded; "product" is that times the cost factor `(1 − 2f)⁻²`, relative.

| sample | folding | class | σ | χ² | modulus | negative | all | cost factor | cost | product |
|---|---|---|---|---|---|---|---|---|---|---|
| matched | 1,1,1 | S | 919.5 ± 1.4 | 1.60 | 1246.6 | 13.12% | 11.32% | 1.671 | 1 | 1 |
| | | H | 400.4 ± 0.9 | 1.98 | 459.7 | 6.45% | | | | |
| | 2,2,1 | S | 920.3 ± 0.9 | 0.30 | 975.4 | 2.83% | 3.97% | 1.180 | 1.96 | 1.39 |
| | | H | 400.1 ± 0.7 | 0.82 | 458.8 | 6.40% | | | | |
| | 4,4,1 | S | 920.1 ± 0.8 | 1.31 | 929.9 | 0.53% | 2.48% | 1.107 | 5.21 | 3.45 |
| | | H | 400.0 ± 0.7 | 0.64 | 459.0 | 6.43% | | | | |
| merged | 1,1,1 | S, 0 jets | 921.0 ± 2.2 | 1.01 | 1244.5 | 13.00% | 22.24% | 3.244 | 1 | 1 |
| | | H, 0 | 395.9 ± 1.4 | 0.75 | 456.9 | 6.68% | | | | |
| | | S, 1 | 737.7 ± 5.2 | 2.69 | 1474.0 | 24.97% | | | | |
| | | H, 1 | 61.5 ± 4.1 | 0.36 | 636.2 | 45.17% | | | | |
| | 2,2,1 | S, 0 | 921.5 ± 1.6 | 0.36 | 974.9 | 2.74% | 15.63% | 2.116 | 2.75 | 1.79 |
| | | H, 0 | 396.5 ± 1.2 | 2.08 | 455.3 | 6.46% | | | | |
| | | S, 1 | 742.0 ± 2.9 | 0.38 | 1012.3 | 13.35% | | | | |
| | | H, 1 | 55.2 ± 3.4 | 0.27 | 634.4 | 45.65% | | | | |
| | 4,4,1 | S, 0 | 919.4 ± 1.4 | 0.64 | 929.4 | 0.54% | 14.00% | 1.929 | 5.98 | 3.56 |
| | | H, 0 | 395.9 ± 1.1 | 1.06 | 455.4 | 6.53% | | | | |
| | | S, 1 | 739.0 ± 2.4 | 0.61 | 914.0 | 9.58% | | | | |
| | | H, 1 | 57.5 ± 3.4 | 0.54 | 634.2 | 45.47% | | | | |

**Does a setting pay?** Not for the generator alone: the product rises in every row
(1.4 to 1.8 at `2, 2, 1`, 3.5 at `4, 4, 1`). It pays when an event costs more after
the generator (shower, detector, analysis) than before it. The CPU times merged include
runs under load; read them to about 10%.
The quoted error of the matched σ_S per seed falls from 3.05 to 2.02 and 1.79 pb: for the same CPU that is slightly better
than unfolded at `2, 2, 1` and worse at `4, 4, 1`.

# 1. The baseline as a record

`integrate` records per part (S or H, Born multiplicity) `negative_fraction` beside σ and the
modulus, and a `cost_factor` in total. `generate` records `signs.parts[]`: events
written, negative events, and the integration's modulus and fraction beside them. The same is in
the text output and the `part:` lines of the event file's header.

Integration against written events, made-up densities:

| sample | events | S, 0 jets | H, 0 | S, 1 | H, 1 | all |
|---|---|---|---|---|---|---|
| matched 1,1,1 | 150k | 13.22% (13.18) | 6.24% (6.50) | | | 11.33% |
| matched 2,2,1 | 150k | 2.85% (2.81) | 6.32% (6.45) | | | 3.96% |
| matched 4,4,1 | 150k | 0.55% (0.53) | 6.47% (6.49) | | | 2.50% |
| merged 1,1,1 | 20k | 13.14% (12.99) | 6.40% (6.68) | 24.18% (25.34) | 47.20% (44.82) | 22.32% |
| merged 2,2,1 | 60k | 2.85% (2.62) | 7.17% (6.44) | 13.87% (13.32) | 45.72% (45.32) | 15.88% |
| merged 4,4,1 | 20k | 0.68% (0.51) | 6.72% (6.54) | 10.42% (9.31) | 44.88% (45.24) | 14.18% |

In brackets: that seed's integration. Most agree within the events' binomial error;
H with no jet at merged 2,2,1 is 2.8 such errors high and S with one jet at merged 4,4,1 is 3.0,
before the integration's own error is counted; with it (about 0.3% on each fraction, estimated from
the quoted σ errors) they are 1.8 and 2.4. Two such among fourteen comparisons is not evidence of a fault, and not proof of none.

Against aMC@NLO with **real** densities (the manager's and R7's numbers, quoted from
the sprint log and R7's bank, not run here):

| | vibegraph | aMC@NLO |
|---|---|---|
| matched 1,1,1 | 7.77% | 7.80% (S 7.99%) |
| matched 4,4,1, `000c26d2` | 2.07% (S 0.08%) | 2.12% (S 0.21%, H 7.10%) |
| matched 2,2,1 | not run | 2.69% (S 0.97%) |
| merged 0+1, 1,1,1 | 19.5 to 19.7% | 20.0% (0 jets: 8.93%; 1 jet: 30.29%) |

# 2. What is summed before the sign

- **S.** One weight per flavour copy of the Born: the Born terms and the counterevents
  of **every sector of the one mother leg drawn**. aMC@NLO sums the same
  (`fks_singular.f:3220-3335`, `sum_identical_contributions`: all FKS configurations and folds
  of S before the modulus), its configurations of a point being those of one group
  (`driver_mintMC.f`, `sigintF`, l. 693–968; the group is picked at the first fold only).
- **H.** One weight **per sector and copy**, picked by modulus. aMC@NLO sums H contributions only
  where flavours, momenta and shower scale agree.
- **Latent: the mother leg** (two with no jet, three with one), drawn with trained shares. Summing it
  at fixed Born is exact for S. It is there as the library option `Folding::every_mother`, tested per
  point, and **not** reachable from the card, as aMC@NLO has nothing like it.
  For H it is not a sum at all: another mother is another momentum configuration, a different event.
- **Latent: the flavour copy.** The copies have different labels in the event, so they cannot be summed.
- **Latent: the channel** (the Born's phase-space map). Not summed. The channel enters as a positive factor
  (map weight over density) common to every term at a Born point, so it changes no sign there; this is an
  argument, not a measurement.

`every_mother`, toy Borns of the library test, modulus-based fractions of S:
no jet 1.28% → 0.82% unfolded and 0.21% → 0.11% at 2,2,1 (40 seeds or 5 long ones);
one jet, where it does more:

| one jet, toy Born set | S negative | µs per S point | with every leg: negative | µs |
|---|---|---|---|---|
| 1,1,1 | 31.1% | 26 | 26.8% | 36 |
| 2,1,1 | 27.1% | 22 | | |
| 1,2,1 | 25.3% | 22 | | |
| 1,1,2 | 29.2% | 22 | | |
| 2,2,1 | 20.9% | 42 | 15.3% | 119 |
| 4,4,1 | 15.6% | 154 | 9.4% | 461 |
| 4,4,2 | 14.2% | 302 | | |
| 8,8,1 | 13.2% | 602 | | |

(H points: 34 µs, 39.8% negative, at every setting.) With one jet three legs at 2,2,1 (12
evaluations, 119 µs) reach what 4,4,1 (16, 154 µs) reaches with one, and at 4,4,1 they reach 9.4% for 461 µs where 8,8,1
with one leg stays at 13.2% for 602 µs. So **with a jet, past about 2,2,1, the leg is a better sum than more folds**. It stays an option
(the pin has no counterpart to gate it against) and was not run on the merged sample.

# 3. Folding

The card's `folding` (three of 1, 2, 4, 8, as `banner.py:5706,5927-5932`; ξ, y, φ as `driver_mintMC.f:187-200`;
another value is refused). Layout as `mint_module.f90:815-853` (`get_random_x`): cells
of a trained grid in `n` adjacent groups per variable, **one** draw that gives the same
cell of every group and the same place in the cell, all combinations of groups. Common to all points of a fold:
the Born, the mother leg, the one decision on evaluating the one-loop amplitude (the pin:
`fks_singular.f:7079-7120`, `virt_wgt_save`).

What did and did not help (matched, no jet, made-up densities):

- **Trained strata matter.** Equal lengths leave 7.04% of S negative at 2,2,1 and
  1.55% at 4,4,1, at the same cost; groups of trained cells 2.83% and 0.53%.
- **φ gains nothing** with no jet: 1,1,2 leaves 13.05% of 13.12%, and 2,2,2 what 2,2,1 does, for 1.7 times the cost. With one
  jet it gains a little (table above).
- Each of ξ and y helps, y more; 8,8,1 reaches 0.24% (equal lengths) at 20 times the cost.

**Deviation from the pin.** aMC@NLO trains its grid with folding off and
folds that grid (`amcatnlo_run_interface.py:2236-2239`). Here the strata come from a grid of their own, trained on the
unfolded S integrand, and VEGAS then adapts to the **folded** integrand on top. The mean is the same by construction; only the variance depends on it.

# 4. The starting scale under folding

**What the pin does.** `update_shower_scale_Sevents_v2` (`fks_singular.f:3469-3625`) picks one fold in proportion to the
modulus of its whole S weight, then in that fold one FKS configuration in proportion to the modulus of its weight
without the Born and n-body terms (those only if there is nothing else), and writes that configuration's scale.
vibegraph does the same: `FoldedWeights::point_of_scale`, then M2's `sector_of_scale`. `StartingScales` and the default are unchanged.

**How much it moves.** At fixed Borns, folded against the same radiation points taken as events of their own
(test `folding_moves_the_starting_scale_at_a_fixed_born`; no sampling noise between the two, since they share the points;
bins of a factor √2):

| Borns | folding | of the cross section at another scale | geometric mean, GeV | with a Born-only scale |
|---|---|---|---|---|
| no jet, 1000 Borns × 2000 | 2,2,1 | 1.84% | 28.28 → 27.99 | 9e-19 |
| | 4,4,1 | 1.77% | 28.28 → 28.01 | 2e-18 |
| one jet, 1000 × 2000 | 2,2,1 | 3.60% | 33.77 → 34.11 | 4e-18 |
| one jet, 60 × 500 | 4,4,1 | 5.03% | 39.45 → 40.47 | 8e-18 |

These Borns are drawn uniformly in the grid variables with densities of the library test, so the size differs from that of a
sample; the long one-jet row at 4,4,1 did not finish in its time and the short run stands in.

In 150k written matched events (signed `SCALUP` of S): 6.7% of σ_S in other bins at 2,2,1 (geometric mean 29.6 → 28.4 GeV), 7.8% at 4,4,1
(→ 28.2), against 0.2% between two unfolded seeds and 0.1 to 0.3% for H. aMC@NLO's own
folded sample shifts in the same direction (mean of the signed spectrum 30.37 → 29.96 at 2,2,1 → 29.77 GeV at 4,4,1, real densities; the manager's message). vibegraph's: 30.96 → 29.79 → 29.62 (± 0.04), made-up densities, H unmoved
(36.9, 36.8). The shift is two to three times aMC@NLO's; part is expected, as 13% of S is negative here and 8% there, but the two are not like for like and I cannot separate
the rest. The manager's run with real densities is the test, and passes. The sample and fails the gate against its unfolded bank, as
vibegraph's folded sample does; each passes against the other at equal folding.

**Would a Born-level scale remove it?** Yes, exactly at fixed Born: with the same points and a scale drawn from the Born alone
the difference is zero to round-off (< 1e-12, asserted). The mechanism: points of both signs are averaged, and the event carries the scale of one
with the weight of all.

**How this fits with "nothing moves with no jet"** in my interim message: that statement was wrong, see the correction below. A fixed-Born spectrum and the sample's are the same
measurement, the second averaged over Borns with their cross section.

**What step 2.4 needs.** An implementation of `StartingScales` whose range is a function of the Born alone, used for S only. Today the range of an S event with jets depends on the sector
and the radiation through `SectorShower::written` (status of the counterterm, hardness). The counterterm must then use the same scale function, or the
cancellation between S and H breaks beyond the order of the calculation; hence the fixed-order check the design names. The identity test is in place: `compare_scales` already
draws from a Born-only range and asserts no shift.

**Correction.** My interim message gave 19% for one jet and no shift without a jet. That was six Borns with flat densities; it is withdrawn.

# 5. What is left

60k merged events at `2, 2, 1`, made-up densities; shares of **all** negative events:

| class | of the class negative | of all negative | where |
|---|---|---|---|
| H, 1 jet | 45.7% | 58.8% | softest parton 3 to 20 GeV holds 53 of the 58.8 points (59 to 61% negative between 3 and 10 GeV, 17% at 20 to 40, 3% above); nearly flat in the hardest parton's pT (47 to 50% from 10 to 30 GeV) |
| S, 1 jet | 13.9% | 28.7% | hardest parton 10 to 15 GeV, next to the generation cut: 28% negative, 17.7 points; 5 to 8% above 20 GeV |
| H, 0 jets | 7.2% | 6.7% | pT below 10 GeV, and 6.2 of the 6.7 points in q q̄; 0 to 1% above 15 GeV |
| S, 0 jets | 2.9% | 5.7% | |

**Which sectors the negative H weight comes from** (a probe not committed: 400k random H points per multiplicity on the library test's Borns, lepton pairs
with u quarks and gluons, at a 20 GeV jet cut; splittings backwards in time for incoming legs):

| splitting, one jet | of the H modulus | negative | of the negative modulus |
|---|---|---|---|
| incoming g, emits g | 41.6% | 40.1% | 44.6% |
| incoming q, emits g | 15.8% | 52.9% | 22.4% |
| outgoing g → g g | 6.7% | 94.9% | 17.0% |
| outgoing q → q g | 12.8% | 26.0% | 8.9% |
| all others | 23.0% | 7 to 35% | 7.0% |

With no jet, q emitting g is 93% of it. So 93% is soft-gluon emission for both multiplicities.

**Would a sum over sectors help H?** Three cases.

- *Within one mother leg*: no. Those sectors share the momenta but have different real flavours; summing equal ones changes the fraction
  by nothing (37.38% before and after; 7.01% with no jet).
- *Over all sectors that reach one real configuration*, other legs included: **not measured**. It may matter: an outgoing g → g g sector is 95% negative, since
  the FKS function gives its leg a small share of the real emission where the counterterm of that leg is not small, and in the soft limit
  only the sum over legs of the counterterms equals the real emission. To measure it one needs, at a given real configuration, the underlying Born
  of every other sector (the inverse of each map), its counterterm and its densities. The point evaluates one leg's map only.
  The starting scale of such an event would have to be chosen among the legs, too.
- Whatever it gives, aMC@NLO does not do it (section 2), so there would be no reference fraction.

At `4, 4, 1` the integration's negative modulus is 288 pb in H with one jet, 88 in S with one, 30 in H with none, 5 in S with none:
70%, 21%, 7%, 1%. So no folding can bring this merged sample below about 11.6% negative (S entirely positive, H as it is), and
**what step 2.5 has to beat is H with one jet at a soft second parton** (MC counterterm above
the real emission). Folding does not touch it by construction.

# What later sessions call

- `mcatnlo::integrand::Folding { xi, y, phi, every_mother }`, `Folding::new`, `From<[usize; 3]>`; `MatchedSettings::folding`.
- `RunCard::folding() -> [usize; 3]`.
- `MatchedIntegrand::folded_weights(channel, &u) -> FoldedWeights { points: Vec<(share, MatchedWeights)> }`, with `sum`, `point_of_scale(copy, draw)`.
- `events::artifact::cost_factor(f)`, `MatchedPart::negative_fraction()`; JSON as in section 1.
- `MATCHED_FORMAT_VERSION` is 5: artifacts of earlier builds are refused.

**Seams in the files X3 edited.** `integrand.rs`: fields `folding` and `strata`; `evaluate` takes `same: &mut SameBorn` (acceptance, Born value, Born-kinematics terms of
the first point) and builds the Born terms unspread, then `MatchedWeights::spread`; `picked_from` and `modulus` moved to `FoldedWeights`; a fifth
label draw `POINT_OF_START`. `training.rs`: strata trained last, saved and restored. `run_card.rs`: one setting. `integrand_tests.rs`: helpers `pub(super)`.
`point.rs` and `nlo/fxfx/`: nothing. Outside: `VegasGrid::xi()` is no longer test-only.

# Oracles

Library tests in `nlo/mcatnlo/integrand/fold/tests.rs`.

| test | against | cannot see |
|---|---|---|
| `a_folded_weight_is_the_mean_of_single_points` | unfolded weights at the same radiation, per copy, 1e-12; `1,1,1` and all H to the bit | an error of the single point; where the strata lie |
| `the_points_of_a_fold_share_one_evaluation…` | one decision on the one-loop amplitude for all points | its value |
| `strata_cover_their_variables`, `trained_strata_keep_the_mean` | measure of the strata, and the mean with them | whether they are well placed |
| `every_mother_is_averaged_over` | one-leg weights with unequal shares, 1e-12 | the same as the first |
| `folding_moves_the_modulus_and_no_cross_section` | σ of S and H at 1,1,1, 2,2,1, 4,4,1 and every leg at 2,2,1, ten seeds | a bias below its 4σ (about 0.9 of 426); the starting scale |
| `folding_moves_the_starting_scale_at_a_fixed_born` | the same points unfolded; a Born-only scale moves nothing | the scale of one point |
| `cli_matched::folding_leaves_fewer_negative_events` | the card's line reaches both commands | correctness of the average |
| `validate_matched_amcatnlo` (extended, **compiled, not run here**) | σ, S and H of `dy4f_0j` at 2,2,1 and 4,4,1 | anything after the shower |

σ over 40 seeds (toy, no jet, 20k × 6), S: 1798.70 ± 1.15, 1798.29 ± 0.94 (2,2,1), 1797.12 ± 0.84 (4,4,1), χ² 1.11, 1.23, 1.05; H: 237.44, 237.54,
237.70, each ± 0.63 or less. At 160k × 6, five seeds: S 1796.99 ± 0.91 and 1796.91 ± 0.82.

**Planted errors** (each by a switch in a scratch copy, tests run for each; the copy without one passes all seven):

| error | fails |
|---|---|
| a fold without the strata's measure | σ, strata, mean, scale |
| y always in its first stratum | single points, σ, strata, mean, one-loop |
| H averaged | single points, σ, mean, one-loop |
| scale always of the first point | single points, mean, one-loop |
| each point decides on the one-loop amplitude | one-loop |
| legs averaged with equal shares | every leg |
| Born terms spread as at the first point | six of seven |
| the card's line ignored | CLI |

Two of these (the one-loop decision and the legs' shares) passed every test at first; `2fb1f4fb` sharpened the two tests concerned.

**Unfolded is unchanged.** Against the sprint tip `01386b90`, matched card: one iteration equal to the last bit in σ, error and modulus of S and H;
two iterations to 5e-10, five to 2e-7. The Born terms are now multiplied by the spread after the sum, which
rounds differently, and grid adaptation amplifies it.

# Gate

At `1fa5bedf`, the last commit with code or data (later ones touch this report only):

| command | result |
|---|---|
| `cargo fmt --all --check` | clean |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| the same with `--features extended-validation` | clean |
| `cargo test --workspace --no-fail-fast` | 3160 passed, 0 failed, 53 ignored |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | 3160 passed, 0 failed, 53 ignored |
| `python3 -m pytest validation/pythia/test_nlo_shower.py test_nlo_bank.py` | 46 passed |

Merging the sprint branch at its tip of the hand-back gives no conflict and brings no Rust (`git merge-tree`); it is not merged here.
The extended tests are compiled and not run.

`pixi` is not installed here; the bundle was checked with `python3 scripts/kb.py lint`.

**For the manager's host** (real densities):

- σ, S and H folded: `cargo test -p vibegraph --features extended-validation --test validate_matched_amcatnlo -- --nocapture`
- merged 0+1 at `2, 2, 1`, five seeds (about 2.8 times the CPU of an unfolded run of the same size; choose `neval` as for the unfolded gate), then `nlo_bank.py compare` with the
  choices of the unfolded merged gate against the bank of the same folding when it exists:

```
cp validation/nlo/dy13_4f_fxfx_run_card.dat run221.dat; echo " 2, 2, 1 = folding" >> run221.dat
for s in 21 22 23 24 25; do
  vibegraph integrate validation/nlo/dy13_fxfx01_proc_card.dat --run-card run221.dat \
    --param-card validation/nlo/amcatnlo/param_card.dat --matched pythia8 --virtual loops \
    --fixed-budget --neval 400000 --niter 6 --seed $s --out m221_$s
  vibegraph generate m221_$s/matched.bin.zst --nevents 100000 --seed $s --out m221_$s/events.lhe
done
```
- after the shower: five runs of the matched card plus `4, 4, 1 = folding`, `nlo_bank.py compare` against the bank **of the same folding**. Done by the manager
  at `000c26d2`: PASS (log). Not done: `2, 2, 1`, and the merged sample folded.

# For downstream sessions

- Compare a folded sample only with a reference of the same folding.
- `2, 2, 1` takes most of the gain with no jet at twice the CPU; `4, 4, 1` is for expensive events.
- Two jets folded was not run. The Born's merging weight is evaluated once per fold, the radiation's at every point.
- H with jets is the next target, not more folds.

# Errors found

- My first strata had equal lengths, which is not what the pin does; runs of `f4e1340d` are of that version.
- The brief puts the module at `nlo/mcatnlo/fold.rs`. It is `integrand/fold.rs`, as it needs the integrand's private parts.

- I ran only filtered tests before the gate. The full run found the two committed event files of the shower reader's tests out of date by one line
  (the header's run card now has `folding`); rewritten with the test's own command.

# Found

- `validate_matched_amcatnlo` compares folded σ only; a `2, 2, 1` and a merged folded gate after the shower are open.
- The excess of negative written events over the integration in two merged classes (section 1) deserves one larger sample.
