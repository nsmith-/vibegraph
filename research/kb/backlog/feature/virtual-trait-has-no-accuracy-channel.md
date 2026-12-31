---
type: Backlog Item
title: "The NLO integrand neither counts nor drops points where the virtual has no value"
description: "VirtualAmplitude states a rounding bound beside the value, but only the debug pole assertion reads it; one NaN from a numerical provider spoils the sum, and nothing counts such points."
area: feature
state: open
priority: medium
closes_when: "The NLO integrand reads the accuracy a provider states, counts and reports the points it drops, and a test with a provider that fails on chosen points pins both."
blocked_by: []
opened: 2026-12-31
tags: [nlo, virtual, numerical-stability, interface]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: p1, resource: "../../sprints/one-loop-engine/sessions/P1-report.md", title: "one-loop-engine P1 report, Found 2"}
  - {id: w1, resource: "../../sprints/one-loop-engine/sessions/W1-report.md", title: "one-loop-engine W1 report, Found 3"}
  - {id: h1, resource: "../../sprints/one-loop-engine/sessions/H1-report.md", title: "one-loop-engine H1 report, Found 6"}
---
The trait is in `vibegraph-lib/src/nlo/virtuals/mod.rs`. The analytic provider is
exact, so nothing is wrong with the shipped cross sections. A numerical provider has
unstable points: the [one-loop-engine P1 report](../../sprints/one-loop-engine/sessions/P1-report.md)
returns `NaN` for a point without two certain digits.

2026-12-31: the trait has a second method, `rounding_bound`, zero by default and
infinite where the value is `NaN`. The pole assertion in `BoundBorn::one_loop` accepts
1e-10 or that bound, so it no longer stops a debug run at a point the provider gave up
([W1](../../sprints/one-loop-engine/sessions/W1-report.md)). What remains is the
integrand: the `NaN` enters the sum, the CLI then refuses the whole result as
non-finite, and no count says how many points did it.
None of 9376 Born points of the shipped processes had this
([measurement](../../validation/one-loop-virtual-in-the-nlo-integrand.md)). It is a
condition for [using the engine from the CLI](cli-cannot-use-the-loop-engine.md).
