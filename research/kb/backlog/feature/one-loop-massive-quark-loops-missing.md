---
type: Backlog Item
title: "The one-loop engine has no massive quark loops"
description: "Loops of b and t are left out of diagrams and counterterms together, and a massive line in a loop is refused: triangles and boxes with internal masses are not implemented."
area: feature
state: open
priority: low
closes_when: "Triangles and boxes with internal masses are implemented against COLLIER, the provider includes massive closed loops, and u u~ > z g agrees per helicity with MadLoop run with b and t in the loops."
blocked_by: []
opened: 2026-12-31
tags: [nlo, one-loop, massive-quarks, scalar-integrals]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: l1, resource: "../../sprints/one-loop-engine/sessions/L1-report.md", title: "one-loop-engine L1 report, For downstream sessions"}
  - {id: p1, resource: "../../sprints/one-loop-engine/sessions/P1-report.md", title: "one-loop-engine P1 report, Found and Mutations"}
  - {id: u1, resource: "../../sprints/one-loop-engine/sessions/U1-report.md", title: "one-loop-engine U1 report, For downstream sessions"}
---
The first scope is the theory with the heavy quarks decoupled ([design](../../pipeline/one-loop-engine-design.md)). `scalar` has massive
tadpoles and bubbles and refuses internal masses in `C_0` and `D_0` ([L1](../../sprints/one-loop-engine/sessions/L1-report.md)). The tensor
reduction takes masses, and the banked COLLIER tables hold massive triangles and boxes
that are refused today.

Two mutants of [P1](../../sprints/one-loop-engine/sessions/P1-report.md) survive because massless content cannot see them, so this work
must pin them first:

- `½δZ` of an external leg added a second time, without the Born: it is zero for
  massless content;
- `μR²` passed for `μR` to the counterterms: with massless content they do not depend
  on `μR`.

`loop_sm`'s massive `δZ` and mass counterterms are read already ([U1](../../sprints/one-loop-engine/sessions/U1-report.md)). MadLoop
points with heavy loops exist for poles in `validation/nlo/madloop_poles.json`. Massive
external legs also need the [massive dipoles](nlo-massive-coloured-partons-refused.md).
