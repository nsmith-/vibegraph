---
type: Backlog Item
title: "llj_mlm's matrix-element stage does not shrink at --lanes 4"
description: "From --lanes 1 to 4 the matrix-element stage's Ir falls 25% on jj, 17% on llj_dyn and 9% on ttx, but 0.6% on llj_mlm; base llj_mlm gains about nothing from lanes in time."
area: performance
state: open
priority: medium
closes_when: "Where llj_mlm's matrix element is evaluated at --lanes 4 is measured in the VEGAS phase (bucketed pack or scalar inside the drawn term), and it either takes the pack's value with grids byte-identical, or the item records why it cannot; VEGAS ns/eval at --lanes 1 and 4 re-measured on x86."
blocked_by: []
opened: 2026-12-11
tags: [lanes, mlm, matrix-element, cost]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-11}
---
Found by `vg-sprint-O-speed` on main 8fa73237 (callgrind stage split, VEGAS
phase, neval 4000 × 4, seed 1, `-j 1`, `--lanes 1` → `--lanes 4`):

| stage | jj_default | llj_mlm |
|---|---|---|
| total | 1112.5 → 866.0M (−22%) | 2523.4 → 2319.6M (−8%) |
| 5a proposal clustering | 377.3 → 287.6M | 575.9 → 565.3M |
| 5b term clustering | 1.6 → 0.8M | 672.6 → 588.3M |
| 7 PDFs and luminosity | 300.6 → 232.8M | 566.3 → 522.4M |
| 8 matrix element | 316.4 → 236.7M (−25%) | 244.8 → 243.4M (−0.6%) |

In time on x86 (vg-validator), base llj_mlm_merged ran 6036.5 ns/eval at
`--lanes 1` and 6001.4 at `--lanes 4`. Not the evaluator-size effect of
[lanes-gain-less-on-large-programs](lanes-gain-less-on-large-programs.md).
Speed suspects the matched term evaluates |M|² scalar inside
`drawn_group_term` instead of taking the pack's bound value; unmeasured.
Stages 5a, 5b and 7 are covered by their own items.
