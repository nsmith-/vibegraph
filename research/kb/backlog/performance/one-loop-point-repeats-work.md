---
type: Backlog Item
title: "A one-loop point repeats work that could be shared or kept"
description: "Loop couplings are evaluated at every point, reductions are not shared between numerators, tree currents are rebuilt per loop and the Born flows are evaluated twice."
area: performance
state: open
priority: low
closes_when: "The bound counterterms are kept while μR and the parameters stay, the Born flows are evaluated once, and the timing table is re-measured; the integral and current steps are done or shown not worth it."
blocked_by: []
opened: 2026-12-31
tags: [nlo, one-loop, performance]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: f1, resource: "../../sprints/one-loop-engine/sessions/F1-report.md", title: "one-loop-engine F1 report, \"What limits the next factor\""}
  - {id: l4, resource: "../../sprints/one-loop-engine/sessions/L4-report.md", title: "one-loop-engine L4 report, Found 1"}
  - {id: h1, resource: "../../sprints/one-loop-engine/sessions/H1-report.md", title: "one-loop-engine H1 report, Found 3 and H5"}
---
From the profile of [F1](../../sprints/one-loop-engine/sessions/F1-report.md)
([time per point](../../performance/one-loop-time-per-point.md)):

1. `LoopModel::evaluate` runs at every point and depends on `μR` and the parameters only:
   0.08 ms, 70% of a point of `e+ e- > u u~`. The cheapest gain, and the largest share for
   the processes the CLI can integrate today.
2. `reduce` is 20% of `g g > g g`. It depends on the propagators only ([L4](../../sprints/one-loop-engine/sessions/L4-report.md)); clearing
   full-size tables for bubbles and triangles is a suspected, unconfirmed cost.
3. External and tree currents are rebuilt by each step of the walk.
4. Short-lived vectors in `WalkSum`.
5. `RenormalisedAmplitude` evaluates the Born flows twice ([H1](../../sprints/one-loop-engine/sessions/H1-report.md)).

F1 estimates two to three for the first four together. The per-flow, per-helicity and
per-diagram entry points are slow by design and documented so.
