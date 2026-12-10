---
type: Backlog Item
title: "VBF heavy-resonance cards 665 and 653 read 3–5% low at the campaign's fixed budget on both builds"
description: "At neval 120000 × 3, five seeds put card 665 (VBF Z'→WW, M1000) at 0.957–0.972 of MG and 653 (VBF W'→WH, M7000) at about 0.95, before and after PR 5; the released 1% proxy runs read about 1.00."
area: validation
state: open
priority: medium
closes_when: "For 665, 667 and 653, either an estimate whose iteration count is fixed before its reported iterations are drawn (fixed budget or two-stage stop), ≥10 seeds by unweighted mean, agrees with MG within 2σ combined with seed sd/quoted in 0.7–1.5; or the difference is traced to a missed region (channel named, σ share measured) or to the reference (MG 3.7.1 refine to ≤0.2%)."
blocked_by: []
opened: 2026-11-24
tags: [vbf, sigma, budget-convergence, cms, campaign]
generated: {by: claude-code/claude-opus-5-5, at: 2026-11-24}
---
The sprint L validator ran these on PR 5's set B (#184, 2091a26f) and on main
6eb11d1c, from before PR 5. Both used the campaign argv: `--fixed-budget --neval
120000 --niter 3 --parallel-diagrams`, with 5 seeds per build.

| card | MG | PR 5 vg/MG | main vg/MG | per-seed (PR 5) | per-seed (main) |
|---|---|---|---|---|---|
| 665 (VBF Z'→WW, M1000) | 54.27 ± 0.16 | 0.9570 ± 0.0127 | 0.9719 ± 0.0110 | 0.915, 0.974, 0.979, 0.975, 0.941 | 1.008, 0.952, 0.966, 0.982, 0.952 |
| 653 (VBF W'→WH, M7000) | 2.78e-5 | 0.9843 ± 0.0406 | 0.9490 ± 0.0122 | 0.947, 1.142, 0.941, 0.922, 0.970 | 0.990, 0.935, 0.940, 0.930, 0.950 |

For 653 on PR 5, seed 2 is a tail seed (±12.5%), and χ²/dof is 7.96. Without it
the mean is about 0.945.

The two builds agree: on 665, PR 5 − main is −0.015 ± 0.017. So this is not a
PR 5 effect.

The released campaign read about 1.00 on both cards, but its `vg_run` rows were
`proxy:target_rel=0.01` with `fixed_budget=0`, so they are not comparable.

Five mutually consistent seeds reading low together is the budget-convergence
axis in AGENTS.md, not a seed-scatter question. The ladder is the test.

The 8-hour rerun of v0.3.0 timeouts (2026-12-07) adds card 667 (VBFZprimeTo2W M7000 narrow) at −4.0%, −4.4σ, from one seed converged to 1%. So the deficit is not only a fixed-budget effect.

**Sprint O ladder, v0.4.0, 2026-12-09** (`vg-validator`, diagnosed by
`vg-sprint-O-physics`; data: `nsmith-/vibegraph-valdb` `survey-v030`,
`p2_report.py`):

| card | rung | seeds | mean vg/MG | corr(log k, ratio) |
|---|---|---|---|---|
| 665 | 1% target | 20 | 0.9840 ± 0.0029 | +0.85 |
| 665 | 0.3% target | 5 | 0.9922 ± 0.0008 | +0.19 |
| 667 | 1% target | 20 | 0.9673 ± 0.0061 | +0.79 |
| 653 | 1% target | 20 | 1.0179 ± 0.0022 | +0.67 |

Most of 665's deficit is the stop rule's optional-stopping bias, filed as
[target-stop-biased-low-on-heavy-tails](../performance/target-stop-biased-low-on-heavy-tails.md).
667 keeps a 3–4% deficit that long runs recover only sometimes: a rarely
sampled region, to be named from per-channel tables (seed 11 at 0.940 against
seed 9 at 0.999). 653 reads high, and longer runs read higher. MG 3.7.1
refined to 0.33% agrees with the 2.9.18 reference (0.9986), so the reference
is not low and 653's excess was vibegraph's own: the decay-chain window was
floored at MadGraph's minimum width, not the propagator's, fixed by #321. On
#321's head, 10 seeds at `--fixed-budget --neval 2000000 --niter 12` read
vg/MG = 0.9923 ± 0.0046 (pull −1.69, seed sd 0.0102 of MG), measured by
`vg-validator`. The leptonic variant of the chain reads 1.002 (reported by
`vg-sprint-O-physics`), so the −0.8% left on the quark chain is within 2σ and
not pursued. For 653 this item now closes only on the fixed-budget deficit.
The fixed 120000 × 3 budget is too small for 667: 3 of 10 seeds were refused
for too few effective points.


**Alpha floor, 2026-12-09** (`vg-validator`, v0.4.0 v3, 1% target,
`--alpha-floor 0.01`, each seed the same as its batch run; data in valdb
`steering/sprinto-b4-inputs` @ acac027e, `afloor/`). The paired Δ against batch
is +0.0100 ± 0.0119 on 665 (5 seeds) and +0.0117 ± 0.0098 on 667 (10 seeds):
not significant. On 667, ch17 (group 159, pairs 27) sits at α ≈ 0.009 on 9 of
10 seeds, reads 3.6e-09 to 7.6e-07 pb, and has per-channel χ²/dof 1e7–1e13: a
spiky region found only occasionally, not a starved one. On 665,
corr(ch17 σ/MG, ratio) = +1.00, and the other channels sum to 0.9646 ± 0.0015
of MG.
