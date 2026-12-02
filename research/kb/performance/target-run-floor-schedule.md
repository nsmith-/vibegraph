---
type: Measurement
title: "Target runs and the floor schedule: warm-up floor and earliest stop rejected"
description: "On the post-S2 baseline, the --target-rel runs the stop-rule minimum holds finish in about a minute and the 1068-channel card is variance-limited, so neither a lower warm-up floor nor an earlier stop is worth a schedule change."
status: draft
tags: [performance, vegas, stop-rule, target-rel, mlm, cms-gridpacks]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-02}
sources:
  - {id: pr247, resource: "https://github.com/nsmith-/vibegraph/pull/247", title: "#247: minimum-wall warning for --target-rel runs"}
  - {id: pr248, resource: "https://github.com/nsmith-/vibegraph/pull/248", title: "#248: the floor schedule screen, its rejection, and the projection"}
measured:
  - {commit: 31a5550, host: "vg-validator's Linux host, -j 4", command: "vibegraph integrate <card 32 | 196 | 744> --param-card <gridpack's> --target-rel 0.01 --seed 1 -j 4 --parallel-diagrams --no-network --output-ldjson"}
  - {commit: bce9f1b, host: "4-core cloud container", command: "vibegraph integrate pp_to_ll_0j2j_mlm --target-rel 0.01 [--min-iters 4] --seed 1..5 -j 4, with and without VIBEGRAPH_WARMUP_FLOOR_DIVISOR=4"}
---
# Target runs and the floor schedule

A `--target-rel` run cannot stop before iteration `max(--min-iters, warm-up + 2)`,
6 by default, and every iteration spends each channel's accepted-point floor.
On 1068-channel MLM cards, before sprint M's S2, that minimum alone was
estimated at 2150–3957 s against a 1200 s campaign cap. Two schedule levers
were screened against it for `--target-rel` runs only:

- **L1, a lower warm-up floor.** Each channel's floor divided by 4 during the
  two discarded warm-ups.
- **L2, an earlier stop.** The stop rule allowed to fire at warm-up + 2 = 4
  when the target is met, screened as `--min-iters 4` so the flag keeps its
  meaning.

Both are **rejected**. The schedule is unchanged.

## The post-S2 baseline (31a5550, one seed each)

Measured by `vg-validator`, values as it reported them.

| card | channels | wall | VEGAS phase | stop | iterations | first below target | 6-iteration Σ ns×points | earliest-stop bound | σ / MadGraph |
|---|---|---|---|---|---|---|---|---|---|
| 32 GJets-4Jets HT-100to200 | 1068 | 37 814 s | 37 361 s | max evals | 191 | none | 937.8 s | 115 s | 228 441 ± 2938 / 228 800 ± 371 pb |
| 196 aQGC W+W+jj | 108 | 89.7 s | 50.7 s | target met | 11 | 5 | 26.5 s | 18.1 s | 2.0838 ± 0.0197 / 2.0594 ± 0.0128 pb |
| 744 ZννWJJ QCD | 101 | 56.7 s | 17.9 s | target met | 6 | 4 | 17.8 s | 4.5 s | 14.590 ± 0.085 / 14.511 ± 0.024 pb |

What each lever could buy:

- **744** is the one held to 6 by the minimum (below target at iteration 4). L2
  saves its iterations 5 and 6, about 6 s of a 57 s run.
- **196** is not an early-stop case. Its widened error met the target at
  iteration 5, rose above it again, and the run stopped at 11 (χ²/dof 3.52).
- **32** is limited by variance, not by the floor. At iteration 4 its quoted error
  was 7.97%, and the run reached 1.29% only after 398M points, at its
  evaluation cap. The two warm-ups L1 cheapens cost about 126 s of 37 361 s
  (0.3%), and the six iterations the stop rule requires cost 937.8 s (2.5%).
  Its 5-leg multiplicity (945 channels, χ²/dof 5.61, trained 107.5 ± 2.8 nb
  against its α-survey's 86.3 ± 7.0) carries the variance.

S2's one-group-per-point draw cut card 32's first iteration from about 352 s
(v0.2.2) to 6.5 s. That is what removed the floor's cost on the clustering
path.

## The local screen (37 channels)

pp_to_ll_0j2j_mlm at `--target-rel 0.01`, seeds 1–5, branch bce9f1b. With the
switch unset, the branch matched main 31a5550 bit for bit on five card/mode
pairs.

| arm | mean σ (pb) | seed sd | mean quoted err | iterations | points | wall |
|---|---|---|---|---|---|---|
| base | 1067.95 | 6.42 | 3.63 | 6 | 891k | 10.69 s |
| L1 (÷4) | 1065.31 | 5.26 | 3.86 | 6 | 835k | 10.28 s |
| L2 (`--min-iters 4`) | 1069.72 | 7.35 | 5.72 | 4 | 598k | 9.36 s |
| L1 + L2 | 1065.46 | 5.85 | 5.90 | 4 | 547k | 8.99 s |

Every seed in every arm met the target at iteration 3, so under L2 all five
stopped early and no stopping-iteration spread existed to correlate with σ.
On this card `--neval` sets most of each iteration, so the levers save 6–39%
of points and 4–16% of wall. Fixed overhead dominates the wall.

## What changed instead

The warning half of the problem stays. The iteration-1 line bounds only the
earliest stop, and it was 1.5–8× low on the baseline, because ns/eval rises
after warm-up 1 (4× on 744, 5–9× on 32). A run is now also projected from its
error once two iterations are kept, and it warns when the caps will end it
short of the target. See
[the stop rule](../phase-space/convergence-stop-rule.md).
