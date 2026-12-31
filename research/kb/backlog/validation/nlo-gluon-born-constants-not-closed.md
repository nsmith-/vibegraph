---
type: Backlog Item
title: "No gluon-initiated Born is compared with a physical NLO rate"
description: "The finite constants K_g, K̄^gg, K̃^gg and the q → g kernels rest on the printed forms and their derivation; no coefficient function or cross section with a gluon Born checks them."
area: validation
state: open
priority: medium
closes_when: "The operators reproduce the inclusive g g > h coefficient functions in the heavy-top limit (a synthetic two-gluon Born with B_01 = −C_A B is enough), and a changed K_g constant fails that test."
blocked_by: []
opened: 2026-12-31
tags: [nlo, insertion-operators, gluon, higgs, blind-spot]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: i1, resource: "../../sprints/nlo-fixed-order/sessions/I1-report.md", title: "nlo-fixed-order I1 report, Found 1"}
  - {id: h1, resource: "../../sprints/nlo-fixed-order/sessions/H1-report.md", title: "nlo-fixed-order H1 report, Found 2"}
---
For quark Borns the deep-inelastic and Drell–Yan coefficient functions close, which
excludes a finite constant common to `I` and `K` ([I1](../../sprints/nlo-fixed-order/sessions/I1-report.md)). For gluon Borns
nothing does. The analytic virtual provider admits no gluon Born, so no shipped cross
section uses these constants today.

The moments of the `g g > h` coefficient function are in hep-ph/0501178, the source
the Drell–Yan reference already uses. MadLoop's poles on `g g > g g` and others agree
with `−I`, but a pole is blind to a finite constant ([M2](../../sprints/nlo-fixed-order/sessions/M2-report.md)).

2026-12-31: the one-loop engine supplies virtuals for gluon Borns in the library, and its finite
parts agree with MadLoop
([measurement](../../validation/one-loop-amplitudes-against-madloop.md)). That says nothing about
`K_g`, `K̄^gg` or `K̃^gg`, which belong to the subtraction, so this item gains weight once the
engine is [reachable from the CLI](../feature/cli-cannot-use-the-loop-engine.md).
