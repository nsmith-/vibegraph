---
type: Measurement
title: "The grid refinement guard: no reshaping on fewer accepted points than bins"
description: "A channel's VEGAS grid is refined only after an iteration in which it accepted at least 64 points (the bin count). On card 252 the first refinement of every γ+4j grid had rested on a median of 2 accepted points. The guard is necessary but not sufficient there: over 20 seeds it reads 0.964 (γ+4j median 0.62), and with --map-tau log as well it reads 1.006 ± 0.016 (γ+4j 0.997 ± 0.055)."
status: draft
tags: [vegas, grid, adaptation, multichannel, mlm, cms-gridpacks, conservative-sampling]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-04}
sources:
  - {id: pr259, resource: "https://github.com/nsmith-/vibegraph/pull/259", title: "#259: the refinement guard, screened and made the default"}
measured:
  - {commit: d78dacf, host: "vg-validator's Linux host, -j 4", command: "vibegraph integrate <card 252 | 232> --param-card <gridpack's> --fixed-budget --neval 120000 --niter 3 --seed 1..5 [--allocate neyman] [--grid-max-bin-width 2|none] [--map-tau log]"}
  - {commit: f67bb78, host: "vg-validator's Linux host, -j 4", command: "VIBEGRAPH_MIN_REFINE_ACCEPTED={64,32} vibegraph integrate <card 252> --fixed-budget --neval 120000 --niter 3 --seed 1..5"}
  - {commit: f67bb78, host: "vg-validator's Linux host, -j 4", command: "VIBEGRAPH_MIN_REFINE_ACCEPTED=64 vibegraph integrate <card 252> --fixed-budget --neval 120000 --niter 3 --seed 1..20 [--map-tau log]"}
  - {commit: 93381c9, host: "vg-validator's Linux host, -j 4", command: "vibegraph integrate <card 32> --fixed-budget --neval 120000 --niter 3 --parallel-diagrams --seed 1..20 [--map-tau inverse-square]; <card 232> --seed 1..5"}
  - {commit: 93381c9, host: "4-core cloud container", command: "vibegraph integrate pp_to_aj_0j2j_mlm --fixed-budget --neval 120000 --niter 3 --seed 1..40 [--map-tau inverse-square]"}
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

## Evidence (card 252, ByAlpha, `--fixed-budget --neval 120000 --niter 3`)

Values are σ_part / MadGraph's per-P sum (`SubProcesses/P*/G*/results.dat`),
the unweighted mean ± sem.

Five seeds:

| arm | total | γ+3j | γ+4j |
|---|---|---|---|
| step 0 (default, K = 6) | 0.905 ± 0.022 | 0.883 ± 0.045 | 0.301 ± 0.161 |
| Neyman | 0.859 | 0.785 | 0.249 |
| A1 `--grid-max-bin-width 2` | 0.931 | 0.873 | 0.849 (median 0.25; one seed 2.92) |
| A2 `--grid-max-bin-width none` | 0.887 (4 seeds; 1 refused) | 0.808 | 0.198 |
| A3 `--map-tau log` | 0.912 | 0.947 | 0.213 |
| guard 64 | 1.020 ± 0.041 | 1.002 ± 0.040 | 1.26 ± 0.37 |
| guard 32 | 1.033 ± 0.046 | 1.039 ± 0.052 | 1.26 (identical per seed) |

**The 5-seed guard-64 reading was a lucky draw.** Twenty seeds:

| arm | total | γ+3j | γ+4j mean (median) | γ+4j χ²/dof | seeds > 3σ low or high | refused |
|---|---|---|---|---|---|---|
| guard 64 | 0.964 ± 0.016 (pull −2.24) | 0.931 ± 0.024 (−2.85) | 0.851 ± 0.128 (0.623) | 15.3 | 9 of 18 | 2 of 20 |
| guard 64 + `--map-tau log` | **1.006 ± 0.016 (+0.35)** | **0.999 ± 0.033** | **0.997 ± 0.055 (0.994)** | **1.58** | 1 of 20 | 0 |

- **Guard alone:** the typical seed reads γ+4j at 0.45–0.65 with a quoted error of
  10–20%, which is confidently low. A few seeds read high through single heavy
  weights, and seeds 1–5 happened to include three of them.
- **Guard with log τ:** γ+4j's median is 1 and its quoted errors are honest. Each
  run takes about 163 s, against 204 s for the guard alone.
- **γ+3j under guard plus log τ** has χ²/dof 2.72, and almost all of it is one
  seed: s16 reads 0.738 ± 0.041, −6.4σ from the mean, with its γ+4j also the
  lowest of the 20 (0.66 ± 0.09). The other 19 give χ²/dof about 0.6. γ+3j's
  median is 0.956: the central values cluster at 0.91–0.96, and a few
  heavy-weight seeds (1.32, 1.42) restore the mean. It is the same shape as
  γ+4j under the guard alone, much milder.
- **The guard is necessary:** log τ without it (A3) read γ+4j at 0.21, because
  the grids walked off the tail.
- **It is not sufficient:** under the default inverse-square τ, the high-√ŝ tail
  reaches γ+4j only as rare heavy weights.
- **Why 64 over 32:** they read the same γ+4j on every one of the 5 seeds
  compared (no γ+4j channel reaches 32 accepted either). On γ+3j, 32 refines
  more and its mean sits further from 1 (1.039 against 1.002). 64 is the more
  conservative choice, and the bin count gives it a reason.
- Neyman made 252 worse (−14%): re-splitting on iteration 1's spreads starves
  channels that have not yet found their region.

## Card 232 and the inert cards

On card 232 (γ + 0–3 jets, HT 600–1000, photon pT 100–200), vg-validator
measured the guard on and off at `--fixed-budget --neval 120000 --niter 3`,
seeds 1–5 (`--version` f67bb78, which includes #256's dead-part share):

- guard on: 0.966 ± 0.039 of MadGraph (sd 0.087, χ²/dof 1.90), 5 of 5 seeds,
  about 300 s per run;
- guard off: 0.814 ± 0.096 (sd 0.192, χ²/dof 3.49), 4 of 5 seeds (one refused
  on support), about 505 s per run, and confidently low on 2 of the 4 (0.72 ±
  0.13, 0.64 ± 0.06).

The guard runs about 40% faster there and does not read low. On the uūg target
and `pp_to_ll_0j2j_mlm` (target and fixed), where no channel accepts fewer than
64 points, guard on and off are bit-identical on all 15 seed pairs.

## What it leaves

Under the default τ map the guard leaves γ+4j heavy-tailed and confidently low
on the typical seed (above). That is a coverage question for the maps.

The coverage screen at MadGraph's own γ+4j events (untrained mixture, uniform
α) found `--map-tau log` the only existing map choice that shrinks the weight
tail. There the top 10% of events carry 52% of ΣW against 84% at the default
inverse-square τ, and the largest W/σ falls about 70×. The split-angle and
rung-order variants do not help. With the guard, log τ closes 252 (table
above). Inverse-square stays the default elsewhere: it was chosen on
`p p > j j` and `p p > b b~`, where it takes 0.77× and 0.65× the evaluations.
The rule below picks log τ on cards like 252 by their own criterion. With both,
the 4-jet parts still keep a narrower per-seed tail (card 32 below).

## The τ rule that goes with it

`Auto` settles the log `τ` map when the run card bounds the jets' `HT` from
above, below the collider energy (`0 < htjmax < √s`), on a final state of two
jets or more (`ProcessShape::bounded_multijet_ht`). CMS writes an open-ended
bin's maximum as `100000`, above `√s`, and that keeps inverse-square. The run
logs which `τ` map `Auto` chose and why.

On card 252 the rule is what the guard needs (the 20-seed table above). On our
own bank's `pp_to_aj_0j2j_mlm` (γ + 0–2 jets, `htjmax` 70, MadGraph's ten-seed
581647 pb), 40 seeds a side at `--fixed-budget --neval 120000 --niter 3` with
the guard:

| τ map | total | γ+3j (median) | γ+3j χ²/dof | refused |
|---|---|---|---|---|
| log (the rule) | 1.021 ± 0.013 | 1.053 ± 0.026 (1.024) | 2.18 | 0 of 40 |
| inverse-square | 1.006 ± 0.011 | 1.018 ± 0.023 (0.993) | 3.11 | 1 of 40 |

Neither map is off by 2σ there, and both leave γ+3j heavy-tailed. The rule costs
about 1.5× the variance of the total and buys nothing measurable on that card.
At 20 seeds it had read γ+3j at +2.6σ. The second 20 seeds took that to +2.0σ,
not the +3.7σ a real offset would reach, and the median is 1.02. A card of at
most three jets has no γ+4j corner for the map to cover.

**V+jets HT bins: the rule applies, unmeasured.** The 17 gpdb DY/W/Z + 0–4 j
HT-bin cards with `0 < htjmax < √s` take log `τ` under the rule, and none has
been measured. Card 986 (DYJets HT 70–100) was the planned arm: it enumerated
443 490 diagrams in 2 235 subprocesses in 543 s, then was killed during
compilation at 658 s under the 4.5 GB memory cap of the host that ran it.
MadGraph's per-multiplicity sums for it are @1 96.89, @2 293.94, @3 298.13,
@4 123.30 pb (812.27 pb in all). The read waits for a larger host:
[tau-ht-rule-unmeasured-on-vjets-ht-bins](../backlog/validation/tau-ht-rule-unmeasured-on-vjets-ht-bins.md).

### Cards 32 and 232

vg-validator ran both at `--fixed-budget --neval 120000 --niter 3` (ByAlpha,
guard on, `--version` 93381c9), about 440 s (32) and 300 s (232) per run.
Values are σ / MadGraph's per-P sum. The second pull adds the gridpack's own
error in quadrature: on card 32, MadGraph's P0–P3 sums carry 2.54%, 2.59%,
1.27% and 0.80%.

Card 32 (GJets 4j, HT 100–200), 20 seeds a side:

| τ map | part | mean | sd | pull | pull with MadGraph's error | χ²/dof | seeds beyond 3× quoted | median |
|---|---|---|---|---|---|---|---|---|
| log (the rule), 20 of 20 | γ+1j | 1.022 | 0.044 | +2.27 | +0.82 | 1.28 | 0 | 1.033 |
| | γ+2j | 0.982 | 0.067 | −1.23 | −0.61 | 1.27 | 0 | 0.980 |
| | γ+3j | 1.012 | 0.088 | +0.62 | +0.52 | 1.49 | 1 | 0.997 |
| | γ+4j | 0.958 | 0.132 | −1.41 | −1.36 | 2.12 | 4 | 0.935 |
| | total | 0.983 | 0.066 | −1.18 | −1.06 | 1.20 | 1 | 0.976 |
| inverse-square, 19 of 20 | γ+1j | 1.030 | 0.036 | +3.57 | +1.11 | 1.05 | 0 | 1.031 |
| | γ+2j | 0.990 | 0.087 | −0.50 | −0.31 | 1.76 | 2 | 0.970 |
| | γ+3j | 1.004 | 0.081 | +0.22 | +0.18 | 1.46 | 0 | 0.980 |
| | γ+4j | 0.987 | 0.211 | −0.26 | −0.26 | 2.79 | 2 | 0.878 |

- Every part is within 2σ under the rule once MadGraph's error is counted.
- γ+1j reads high in both arms, so not through `τ`. MadGraph's 2.54% on its
  599.8 pb accounts for it.
- Inverse-square seed 14 was refused on support (4.3 effective points against
  20), its γ+4j having trained to 284 ± 190 nb against MadGraph's 107. The rule
  arm had no refusal.
- γ+4j keeps the confidently-low signature in both arms, narrower under the
  rule: sd 0.13 against 0.21, median 0.935 against 0.878. Four rule seeds miss
  by more than 3× their quoted error (s3 0.782 ± 0.053, s4 0.818 ± 0.045, s14
  0.846 ± 0.051, s19 0.800 ± 0.054). That residual is
  `sampler-under-trains-thousand-channel-multiplicities`.

Card 232 (HT 600–1000), 5 seeds; the inverse-square arm is the guard-on seeds
above (f67bb78):

| τ map | γ+2j | γ+3j | γ+4j | total |
|---|---|---|---|---|
| log (the rule) | 1.023 (+0.40) | 0.947 (−1.20) | 0.949 (−0.86) | 0.952 (−1.09) |
| inverse-square | 0.965 (−0.60) | 0.967 (−0.83) | 0.969 (−0.65) | 0.968 (−0.82) |

The pulls are without MadGraph's error. MadGraph's γ+1j on 232 is 0. One rule
seed reads γ+4j beyond 3× its quoted error (s2 0.784 ± 0.066).


The guard follows the conservative-sampling principle in
[the multichannel estimator](multichannel.md): a grid reshapes only once its
own evidence exists.
