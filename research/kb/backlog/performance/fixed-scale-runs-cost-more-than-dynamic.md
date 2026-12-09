---
type: Backlog Item
title: "A fixed-scale run costs 4–7.5× a dynamic-scale run of the same card"
description: "On card 653 at the same budget, fixed_ren_scale/fixed_fac_scale runs took about 1500 s against 200 s with the dynamical scale (chain), and 4× on production alone. A fixed scale should be cheaper."
area: performance
state: open
priority: medium
closes_when: "The fixed-scale cost on card 653 (chain and production) is attributed with the stage tool, and a fixed-scale run costs no more per point than the dynamic one, or the reason it must is recorded."
blocked_by: []
opened: 2026-12-09
tags: [scales, pdf, cost, vbf]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
Found by `vg-sprint-O-physics` in sprint O's B4, and reported, not checked here.
Card 653's cards (valdb `steering/sprinto-b4-inputs` @ acac027e) were run with
`--fixed-budget --neval 2000000 --niter 12`, and again with
`fixed_ren_scale = fixed_fac_scale = T` and every scale at 91.188 GeV.
Nothing else changed.

| run | dynamic scale | fixed scale |
|---|---|---|
| chain (vc > h vw, vw > q q) | about 200 s | about 1500 s |
| production (vc stable) | — | about 4× dynamic |

A fixed scale needs no per-event scale computation, and its PDF and αs
values are constant. It should cost no more per point. A fixed scale may change
how the sampler adapts (more iterations or more points to a given state), or
it may take a slower path. The phase times will tell which.
