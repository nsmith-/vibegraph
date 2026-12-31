---
type: Backlog Item
title: "A massless b without its t leaves an axial anomaly that nothing detects"
description: "With five light flavours the b triangle of u u~ > z g has no partner; the finite part moves by 0.17% at the one point tried, and neither the Ward identity nor MadLoop's bank sees it."
area: validation
state: open
priority: medium
closes_when: "The provider refuses loop content whose axial couplings to a colourless boson do not add up to zero, with a test, or the t loop is included and a five-flavour u u~ > z g agrees with MadLoop."
blocked_by: []
opened: 2026-12-31
tags: [nlo, one-loop, axial-anomaly, blind-spot]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: p1, resource: "../../sprints/one-loop-engine/sessions/P1-report.md", title: "one-loop-engine P1 report, Found"}
  - {id: w1, resource: "../../sprints/one-loop-engine/sessions/W1-report.md", title: "one-loop-engine W1 report, \"A design for the CLI\""}
  - {id: r2, resource: "../../sprints/one-loop-engine/sessions/R2-report.md", title: "one-loop-engine R2 report, For downstream sessions"}
---
In `u u~ > z g` the light doublets cancel each other's axial triangles. With a massless
`b` in the loops and no `t`, one triangle is left ([P1](../../sprints/one-loop-engine/sessions/P1-report.md)). The gluon's Ward identity
holds to 1e-15 all the same, and the bank has four-flavour points only for this process.
The provider's documentation says so and does not refuse it.

That the 0.17% is the anomaly is P1's inference; no session separated the axial part. The
default restriction of `loop_sm` keeps `b` massive, so only a five-flavour restriction
reaches this. [W1](../../sprints/one-loop-engine/sessions/W1-report.md) makes the decision a condition of a
[CLI option](../feature/cli-cannot-use-the-loop-engine.md). The full cure is
[massive quark loops](../feature/one-loop-massive-quark-loops-missing.md).
