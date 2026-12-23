---
type: Backlog Item
title: "When the two-stage stop's pilot reaches max_iters, the reported stage often runs only 37–80 iterations"
description: "On 667, 5 of 10 seeds' pilots ran to the 500-iteration cap, leaving 37–80 reported iterations; 7 of 10 ended above the 1% target (mean quoted error 1.72%)."
area: performance
state: open
priority: medium
closes_when: "The two-stage stop's handling of a pilot that reaches max_iters is decided (for example, a reserved share of the iteration and point budget for the reported stage, or a stop reason that says so) and pinned by a test, with 667's ten-seed run repeated to show the reported stage's size."
blocked_by: []
opened: 2026-12-23
tags: [vegas, two-stage-stop, budget, stop-rule]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-23}
sources:
  - {id: dsp, resource: "../validation/vbf-double-peripheral-channel-starved.md", title: "The 667 channel whose run showed it"}
---
Found by `vg-planner` and `vg-sprint-O-physics` in Sprint O P2's two-stage
re-read of card 667 (`vg-validator`, main 59df3434, 10 seeds, `--neval 120000
--target-rel 0.01`; data in valdb `steering/sprinto-p2-667-inputs/twostage/`).

- **Pilots at the cap:** seeds 2, 5, 7, 8 and 9 ran their pilots to 500
  iterations and stopped on `max_iters`. Seeds 4 and 6 met the target in the
  pilot but stopped on `target_forecast`.
- **Thin reported stages:** the reported stage then ran 37–80 iterations, except
  seed 5 (500).
- **Errors above target:** mean quoted error 1.72% against the 1% target; seed
  sd/quoted 1.47.

What ends the reported stage early is not established. Seed 5 ran 500
reported iterations after a capped pilot, so it is not a shared iteration cap
alone; the points budget (#335 gives half of `--max-points` to the pilot) is
the first suspect. The quoted error then rests on a fraction of the work, and
the stop reason does not say so.
