---
type: Measurement
title: "The grid refinement guard: no reshaping on fewer accepted points than bins"
description: "A channel's VEGAS grid is refined only after an iteration in which it accepted at least 64 points (the bin count). On card 252 the first refinement of every γ+4j grid had rested on a median of 2 accepted points, and the run read 0.905 of MadGraph; with the guard it reads 1.020 ± 0.041."
status: draft
tags: [vegas, grid, adaptation, multichannel, mlm, cms-gridpacks, conservative-sampling]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-04}
sources:
  - {id: pr259, resource: "https://github.com/nsmith-/vibegraph/pull/259", title: "#259: the refinement guard, screened and made the default"}
measured:
  - {commit: d78dacf, host: "vg-validator's Linux host, -j 4", command: "vibegraph integrate <card 252 | 232> --param-card <gridpack's> --fixed-budget --neval 120000 --niter 3 --seed 1..5 [--allocate neyman] [--grid-max-bin-width 2|none] [--map-tau log]"}
  - {commit: f67bb78, host: "vg-validator's Linux host, -j 4", command: "VIBEGRAPH_MIN_REFINE_ACCEPTED={64,32} vibegraph integrate <card 252> --fixed-budget --neval 120000 --niter 3 --seed 1..5"}
---
# The grid refinement guard

`integrate` refines a channel's grid only after an iteration in which that
channel accepted at least `--min-refine-accepted` points. The default is
`MIN_REFINE_ACCEPTED` = `VEGAS_NBINS` = 64, about one accepted point per bin of
each coordinate. A channel below it keeps the grid it sampled with. `0` refines
every channel after every iteration, as v0.2 did. The artifact records the
value (format 28; a version-27 file reads as `None`, meaning every iteration).

## The mechanism it removes

`refine_grid` ([the integrator](vegas-integrator.md)) histograms `(f·w)²` per
bin and coordinate. With few accepted points most bins are empty, held at
`1e-100`. On the mapped hadronic channels Lepage's damping uses α = 0.5, so an
empty bin ends about 0.066 × the average and a hit bin about 1.7 ×. The
three-bin smoothing and the K = 6 bin-width bound leave a missed region at
least 1/6 of uniform density per coordinate, which multiplies across a
channel's roughly ten coordinates.

Nothing stopped a grid refining on a handful of points, and warm-ups are
dropped from the estimate, not from adaptation. On card 252
(GJets-4Jets HT 40–70, 1068 channels in parts of 3 / 15 / 105 / 945) the
accepted points per γ+4j channel had a median of **2 / 52 / 138** at
iterations 1 / 2 / 3, with acceptance 0.42% → 2.7% → 7.1%. The first reshape
rested on 2 points. The grids then fed the accepted bulk 17× more
efficiently and dropped the rare high-√ŝ, wide-η-span tail that carries most of
252's γ+4j σ. Card 232 (HT 600–1000, photon pT 100–200) follows the same
acceptance curve from 6 points, but its σ is not in such a tail, and it read
consistent with MadGraph.

The α-survey, which samples flat grids, saw γ+4j on every arm (mean 28 nb
against MadGraph's 31.6). The trained estimate lost it on every arm until the
guard.

## Evidence (card 252, ByAlpha, `--fixed-budget --neval 120000 --niter 3`, seeds 1–5)

Values are σ_part / MadGraph's per-P sum (`SubProcesses/P*/G*/results.dat`),
the 5-seed unweighted mean ± sem.

| arm | total | γ+3j | γ+4j |
|---|---|---|---|
| step 0 (default, K = 6) | 0.905 ± 0.022 | 0.883 ± 0.045 | 0.301 ± 0.161 |
| Neyman | 0.859 | 0.785 | 0.249 |
| A1 `--grid-max-bin-width 2` | 0.931 | 0.873 | 0.849 (median 0.25; one seed 2.92) |
| A2 `--grid-max-bin-width none` | 0.887 (4 seeds; 1 refused) | 0.808 | 0.198 |
| A3 `--map-tau log` | 0.912 | 0.947 | 0.213 |
| **guard 64** | **1.020 ± 0.041** | **1.002 ± 0.040** | **1.26 ± 0.37** |
| guard 32 | 1.033 ± 0.046 | 1.039 ± 0.052 | 1.26 (identical per seed) |

- With the guard, γ+4j's acceptance stays at 0.41–0.53% for all three
  iterations: its grids never refine. γ+1j and γ+2j stay at 1.01–1.02 and
  0.98–0.99.
- Each run takes 202–206 s, against 308–315 s unguarded, because flat grids
  accept fewer points and cost less per point.
- **Why 64 over 32:** they read the same γ+4j on every seed (no γ+4j channel
  reaches 32 accepted either). On γ+3j, 32 refines more, and its mean sits
  further from 1 (1.039 against 1.002) at no gain in spread. 64 is also the
  more conservative choice, with a reason behind it, the bin count.
- Neyman made 252 worse (−14%): re-splitting on iteration 1's spreads starves
  channels that have not yet found their region.

## What it leaves

γ+4j is still heavy-tailed under the guard. Its seed sd is 0.82 and its
χ²/dof about the mean against quoted errors is 61. One seed reads
0.372 ± 0.057, confidently low, and another 2.36 ± 3.9. Flat grids reach the
tail only as rare heavy weights. That is a coverage question for the maps.

The coverage screen at MadGraph's own γ+4j events (untrained mixture, uniform
α) found `--map-tau log` the only existing map choice that shrinks the weight
tail. There the top 10% of events carry 52% of ΣW against 84% at the default
inverse-square τ, and the largest W/σ falls about 70×. The split-angle and
rung-order variants do not help.

The guard follows the conservative-sampling principle in
[the multichannel estimator](multichannel.md): a grid reshapes only once its
own evidence exists.
