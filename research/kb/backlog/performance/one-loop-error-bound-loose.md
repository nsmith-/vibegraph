---
type: Backlog Item
title: "The one-loop engine's error bound overstates the error by orders of magnitude"
description: "The bound holds everywhere it was tested but exceeds the error by up to 1e5 at rank four and 1e6 for collinear Borns, so points with good digits are given no value."
area: performance
state: open
priority: medium
closes_when: "The response to each scalar integral is propagated separately (or another bound is found), the overstatement at rank four on the near-beam scan is below 1e3, and no tested point exceeds its bound."
blocked_by: []
opened: 2026-12-31
tags: [nlo, one-loop, numerical-stability, tensor-reduction]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: l2, resource: "../../sprints/one-loop-engine/sessions/L2-report.md", title: "one-loop-engine L2 report, Found"}
  - {id: l3, resource: "../../sprints/one-loop-engine/sessions/L3-report.md", title: "one-loop-engine L3 report, Found 2 and 3"}
  - {id: w1, resource: "../../sprints/one-loop-engine/sessions/W1-report.md", title: "one-loop-engine W1 report, Found 2"}
  - {id: h1, resource: "../../sprints/one-loop-engine/sessions/H1-report.md", title: "one-loop-engine H1 report, \"Routed\""}
---
Errors of coefficients that share a source are added as if independent ([L2](../../sprints/one-loop-engine/sessions/L2-report.md)). The
size depends on what is read:

| quantity | bound over error | report |
|---|---|---|
| near-beam contractions, rank 1 / 2 / 3 / 4 | 7–67 / 37–3.6e3 / 1e2–6.7e4 / 2e2–4.2e5 | [H1](../../sprints/one-loop-engine/sessions/H1-report.md) |
| rank-four contractions on the Gram sequences | up to 5e6 | [L3](../../sprints/one-loop-engine/sessions/L3-report.md) |
| poles of a whole amplitude, collinear Born | about 1e6 | [W1](../../sprints/one-loop-engine/sessions/W1-report.md) |

It costs points, not correctness: with the provider's cut of 1e-2 there is no value at
`y = 5e-6` and below, where the poles suggest that most digits remain. The poles are no
proof for the finite part. On flat points at most 0.75% have a bound above 1e-6
([measurement](../../validation/one-loop-amplitudes-against-madloop.md)).

A second, smaller cause: one `scalar_precision` for all integrals, set by the least
accurate family ([L3](../../sprints/one-loop-engine/sessions/L3-report.md), Found 3).
