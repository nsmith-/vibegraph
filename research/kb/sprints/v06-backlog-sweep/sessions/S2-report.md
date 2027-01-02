---
type: Session Report
title: "S2 report: the W angle disagreement is the banked sample's own fluctuation"
description: "vibegraph's W angle and cross section follow the quadrature of MadGraph's |M|^2 on 20 of 20 seeds; the banked sample is a p = 0.003 draw that every seed was compared with. Both shape cells gate again, against the exact distribution."
status: draft
tags: [samples-gate, ee-to-ww, madgraph-parity, shapes, madevent, sprint-p]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Branch `sprint-p/S2`. Starting commit `f543d96`.

## Answer

**The banked MadGraph sample owns the disagreement, and the comparison hid it.**
vibegraph's events, amplitude and cross section are right. No production code
changed.

- The W⁺ angle at fixed beams is a one-dimensional integral. By quadrature of
  MadGraph's own |M|², σ = 7.196024 pb for `ee_to_wpwm`. The banked run reports
  7.212 ± 0.011, and vibegraph reads −2.26e-3 of that bank (the manifest's earlier
  ladder), which is 7.1961.
- The banked 10 000 events depart from the exact distribution with KS D 0.0180,
  p 3.0e-3. Every seed on this side was compared with that one draw, so the 20
  readings were correlated.
- Twenty samples of 20 000 events **drawn from the exact distribution itself**
  read below 0.05 against the banked sample on 15.4 seeds on average, with median
  p 0.016. The census read 15, with median 0.013.

## Evidence

### 1. Reproduced on the starting commit

`cargo test … --test validate_samples -- --ignored --nocapture probe_wpwm_sampler_census`
gave the item's table exactly:

| pass | y(w+)/cos(w+) KS p: min | median | below 0.05 |
|---|---|---|---|
| serial | 1.480e-4 | 9.237e-3 | 15/20 |
| blocked | 5.742e-5 | 1.304e-2 | 15/20 |

Distances against the banked sample are 0.014 to 0.028. Against the exact
distribution the same seeds read 0.003 to 0.011.

### 2. The comparison

The KS statistic, its tie handling, the effective sizes and the p-value formula
are sound:

| pairing, KS on cos(w+) | pairs | median p | below 0.05 |
|---|---|---|---|
| iid uniform, 20 000 against 10 000 (simulation) | 2000 | | 4.4 % |
| vibegraph against vibegraph, independent seeds | 20 | 0.658 | 2 |
| vibegraph against vibegraph, `ee_to_wpwm_cw` | 20 | 0.699 | 2 |
| MadGraph against MadGraph, disjoint pairs, default survey | 19 | 0.374 | 2, one at 1.8e-26 |

What was wrong is reading 20 seeds against one reference as 20 tests. Two thirds
of the variance of each CDF gap, `n/(n + m)` at n = 20 000 and m = 10 000, is the
reference's. For an *ordinary* iid reference, 15 or more of 20 happens with
probability 0.004, so the count is not explained by correlation alone: the
reference has to be an unusual draw, and section 3 measures that it is.

### 3. Against the exact distribution

Twenty seeds per row (`probe_exact_angle_census`):

| row | comparison | min p | median p | below 0.05 | below 1e-4 |
|---|---|---|---|---|---|
| `ee_to_wpwm` | KS cos(w+), 20 000 events | 2.27e-2 | 0.449 | 1 | 0 |
| | KS, smallest over all columns | 2.27e-2 | 0.309 | 1 | 0 |
| | χ², 20 bins, 2 000 000 events | 5.45e-2 | 0.637 | 0 | 0 |
| `ee_to_wpwm_cw` | KS cos(w+) | 1.23e-2 | 0.516 | 1 | 0 |
| | KS, smallest over all columns | 1.20e-2 | 0.354 | 1 | 0 |
| | χ² | 2.72e-2 | 0.535 | 1 | 0 |

All 40 000 000 events of a row pooled give χ² 27.0/19 (p 0.10) and 32.8/19
(p 0.026). The two rows share their seeds, so this is one mildly high reading and
not two.

### 4. MadGraph's side

Fresh directories of the pinned 3.7.1, the banked cards, `iseed` set. The banked
sample's provenance holds: `iseed` 21 reproduces its σ and all 10 000 events, up
to the last printed digit on six lines.

| MadEvent runs | result against the exact distribution |
|---|---|
| 40 seeds, 10 000 events, default survey | one delivered 774 events; three missed part of the forward peak (σ 6.679, 7.053, 7.164, quoting ± 0.013 or less); 3 of 39 KS p at or below the banked sample's 3.0e-3 |
| 8 seeds, 100 000 events | one missed it again (σ 7.078 ± 0.004, KS p 7e-24); the other seven pooled hold 1.2 ± 0.4 % too few events in the lowest decile (KS p 2e-6) |
| 1 seed, 1 000 000 events | σ 7.195 ± 0.001, KS D 0.0007, p 0.66 |
| 40 seeds, 10 000 events, `hard_survey = 2` | none short, no low σ (spread 0.0073 pb against 0.085), 1 of 40 KS p at or below 3.1e-3 (it reads 1.8e-5) |

So the banked draw is unusual for iid events (1 in 330) and ordinary for
MadEvent at its default survey (3 in 39). That is the known
[default-survey bias](../../../validation/madevent-default-survey-bias.md), here
on a 2 → 2 process with a neutrino pole at cos θ = 1.0015.

`ee_to_wpwm_cw`'s banked sample was drawn at the same `iseed` 21 and shows the
same fluctuation: D 0.0173, same sign and same bins. The second row was never
independent confirmation.

## What changed

- `validation/madgraph/gen_w_pair_angle.py`, new, and the table it writes,
  `w_pair_angle_reference.json` (34 kB): σ and 1000 equal-probability quantiles
  of cos θ per row. Halving its grid moves the integral by 2e-8. I checked its
  |M|² against a separate standalone build to 4e-14.
- `vibegraph::validation::pair_angle`, new, feature-gated: `PairAngle::load`,
  `PairAngle::as_sample(template, pdg) -> EventSample`,
  `PairAngle::fit(&[(cos, weight)]) -> AngleFit`.
- `tests/validate_samples.rs`: `EXACT_ANGLE_ROWS` replaces `KS_INFO_ROWS`. On the
  two rows the KS columns are read against the exact distribution, and a χ² on
  2 000 000 events per seed gates beside them. Both are recorded in the row's cell
  (`cos(w+) exact`). The banked sample's own p is printed, not enforced. SPINUP,
  beams and scales are still read against the banked sample. `P_FLOOR` is
  untouched.
- `probe_wpwm_sampler_census` became `probe_exact_angle_census`. The
  serial-against-blocked arm went with it, since its question is answered.
- `validation/manifest.toml`: both `samples` cells are `gate`, with new notes;
  the `_cw` `integrals` note says that the offset is the reference's.
- Concepts corrected: `validation/samples-gate.md` (new section "When the
  reference is one draw"; the row to watch) and `validation/gate-thresholds.md`.

## Tests

| test | compares with | cannot see | fails on |
|---|---|---|---|
| `unweighted_samples_agree_with_madgraphs_banked_ones`, two rows | MadGraph's |M|², integrated | an |M|² error common to both; correlations between columns; σ | dropping the exact reference in `compare_row`: seed 0x5a4d0003 KS y(w+) p 5.742e-5, below the floor |
| `the_exact_angle_rejects_a_two_percent_tilt` | the same, on weighted events | one seed only | `ANGLE_EVENTS` 20 000: the +2 % tilt passes at p 4.7e-2 |
| `pair_angle::tests::the_laid_out_events_follow_the_distribution` | its own bins | a wrong table | the sign of the named leg flipped in `as_sample` |
| `pair_angle::tests::the_fit_counts_a_weighted_sample_at_its_effective_size` | arithmetic by hand | a wrong table | the effective-size factor dropped in `fit` |

**Sensitivity.** A tilt `1 + 0.02 cos θ` moves the CDF by 0.0019 at most, because
the distribution is peaked forward. KS at 20 000 events cannot see it. The χ² at
2 000 000 rejects it at 1e-4 on 18 and 19 of 20 seeds, and the gate has three
seeds. Against the banked sample no event count on this side could reach it.

## Deviations, and errors in the brief

- The brief asks for a 2 % tilt and names KS. KS at the gate's size cannot see
  one, hence the χ².
- The committed table and its generator are outside the files the brief lists.
  Its step 5 asks for the table. I added no pixi task and no row in
  `validation/madgraph/README.md`, which are other files.
- **Decision to confirm:** the rows' KS columns no longer read the banked sample.
  If the owner wants MadGraph's *events* as the reference, the alternative is a
  new bundle with a 1 000 000-event or `hard_survey = 2` sample.

- **Merge note for X1:** of the two `select_event` calls in `validate_samples.rs`,
  the one in `generate` is untouched and the one in the serial census is deleted.

## Gate

All on 9358cbe7, which has the integration branch merged in. The commit after it
changes this report only.

| command | result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| the same with both `extended-validation` features | exit 0 |
| `cargo test -p vibegraph-lib --profile release-debug --features extended-validation --test validate_samples` | 8 passed, 0 failed, 4 ignored |
| `cargo test -p vibegraph-lib --profile release-debug --features extended-validation --lib` | 1724 passed, 0 failed |
| `cargo test --workspace --no-fail-fast` | 2620 passed, 0 failed |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | 2620 passed, 0 failed |

`pixi run validate` was not run as a whole, because no library code outside the
validation module changed. CI compiles `pair_angle`'s unit tests only with the
feature on. An earlier commit of this branch (e99bb504) had one failing there, a
panic at χ² = 0, which the hermetic suite could not see; it is fixed, and the
mutations above were run again after the fix. The census of section 3 ran on the
tree of e99bb504, where no χ² was 0.

## The item

`ee-to-wpwm-angular-shape-disagrees-with-madgraph-sample`:

- *The cause is found*: met. The banked sample's statistics, seen through a
  comparison whose seeds are correlated.
- *Both shape cells gate again, with a pass rate over at least 20 seeds*: met,
  20 of 20 on each row.

## Found

1. **Most banked samples share one random stream.** 61 of the 69 banked runs with
   a banner were made at `iseed` 21. Rows with the same final-state structure
   carry the same fluctuation: the 50-bin azimuth histograms of `ee_to_ttx` and
   `ee_to_ttx_smlimit` correlate at 0.99, `ee_to_ttx` and `ee_to_ttx_dipole` at
   0.88, `ee_to_wpwm` and `ee_to_wpwm_cw` at 0.96. The samples gate counts such rows as
   independent evidence, and its `P_FLOOR` comment counts trials as if they were.
   It would close with distinct seeds per row at the next re-bank.
2. **Other rows with the same exposure.** In the five-seed headroom probe no other
   gated row sits near the floor because of its reference except possibly
   `ud_to_epemud_qcd0` (`m(e+,u)`, 4.9e-4 on one seed). The three e⁺e⁻ → tt̄ rows
   all read lowest on `phi(t)` at seed 0x5a4d0001, which is Found 1. The azimuth is
   exactly uniform at unpolarized beams, so it could take an exact reference on
   every row: 52 banked samples read against uniform give a smallest p of 0.02, so
   none is at fault there. Any other fixed-beam 2 → 2 row can take its angle from
   the same generator.
3. **The σ references of both rows could be exact.** 7.196024 and 7.286727 pb, by
   quadrature, against MadEvent's 7.2123 ± 0.0111 and 7.3037 ± 0.0114. The
   `ee_to_wpwm` and `_cw` `integrals` tolerances (up to 0.03 and 0.008) are sized
   around the bank's 0.2 % offset and could be several times tighter.
4. **MadEvent loses the forward peak of a 2 → 2 process.** At the default survey, 3
   of 40 runs at 10 000 events and 1 of 8 at 100 000 report σ 0.4 to 7 % low with a
   quoted error under 0.2 %, and one of 40 stops at 774 events. `hard_survey = 2`
   removed all of them in 40 seeds. This is a small reproducer for the
   default-survey entry among the unfiled MadGraph reports: seeds 1008, 1011 and
   1030.
