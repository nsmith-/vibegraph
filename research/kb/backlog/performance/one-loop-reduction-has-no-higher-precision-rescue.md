---
type: Backlog Item
title: "An unstable one-loop point has no rescue beyond another first propagator"
description: "The reduction is in double precision and tries the cyclic choices of the first propagator; near a vanishing Gram determinant all of them can fail, and the point is then a NaN."
area: performance
state: open
priority: low
closes_when: "A rescue (an expansion in the small determinant, or a re-evaluation in higher precision) gives values on the banked Gram sequences to 1e-6, or a measured fraction of rejected points in a real NLO run shows it is not needed."
blocked_by: []
opened: 2026-12-31
tags: [nlo, one-loop, numerical-stability, tensor-reduction]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: l4, resource: "../../sprints/one-loop-engine/sessions/L4-report.md", title: "one-loop-engine L4 report, the measured scans"}
  - {id: r1, resource: "../../sprints/one-loop-engine/sessions/R1-report.md", title: "one-loop-engine R1 report, Found"}
  - {id: l3, resource: "../../sprints/one-loop-engine/sessions/L3-report.md", title: "one-loop-engine L3 report, \"What a caller should cut on\""}
---
Decision [E1](../../sprints/one-loop-engine/decisions/E1-in-tree-tensor-integrals.md)
leaves the rescue to later work and names a linked library as the fallback. With the
choice of the first propagator, the fraction of rank-four boxes above a cut of 1e-2 is at
most 1.1% over the scans of [L4](../../sprints/one-loop-engine/sessions/L4-report.md). No four-leg process lost a flat point to the cut.

A [tighter bound](one-loop-error-bound-loose.md) comes first, since part of what the cut
rejects is accurate. Reference values below a normalised determinant of 1e-4 need more
than quadruple precision ([R1](../../sprints/one-loop-engine/sessions/R1-report.md)).
