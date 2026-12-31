---
type: Backlog Item
title: "The virtual-amplitude trait cannot report an unstable point"
description: "VirtualAmplitude::interference returns three numbers and no error or accuracy, so an integrand cannot count, veto or bound a numerically unstable virtual; it can only meet a NaN."
area: feature
state: open
priority: medium
closes_when: "interference returns a fallible or accuracy-carrying result, the NLO integrand counts and reports the points it drops, and a test with a provider that fails on chosen points pins both."
blocked_by: []
opened: 2026-12-31
tags: [nlo, virtual, numerical-stability, interface]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: p1, resource: "../../sprints/one-loop-engine/sessions/P1-report.md", title: "one-loop-engine P1 report, Found 2"}
---
The trait is in `vibegraph-lib/src/nlo/virtuals/mod.rs`. The analytic provider is
exact, so nothing is wrong with the shipped cross sections. A numerical provider has
unstable points: the [one-loop-engine P1 report](../../sprints/one-loop-engine/sessions/P1-report.md)
returns `NaN` for a point without two certain digits.

The pole assertion in `BoundBorn::one_loop` (debug builds, 1e-10) has the same gap.
A provider less exact than that near collinear Born kinematics fails it, and a `NaN`
always does; the bound should follow the accuracy the provider states.
