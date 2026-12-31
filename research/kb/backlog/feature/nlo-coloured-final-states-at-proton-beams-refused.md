---
type: Backlog Item
title: "NLO at proton beams supports colour-singlet final states only"
description: "ProtonNlo refuses a Born with an outgoing parton: the real part has sampling maps for initial–initial dipoles only, not for final–initial, initial–final or final–final ones."
area: feature
state: open
priority: medium
closes_when: "ProtonNlo integrates a Born with one outgoing parton (e.g. p p > e+ e- j with an infrared-safe cut) through sampling maps for dipoles with an outgoing emitter or spectator, and σ_NLO agrees with a banked aMC@NLO row."
blocked_by: []
opened: 2026-12-31
tags: [nlo, phase-space, sampling, proton-beams]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: x2, resource: "../../sprints/nlo-fixed-order/sessions/X2-report.md", title: "nlo-fixed-order X2 report, Deviations 1"}
  - {id: a1, resource: "../../sprints/nlo-fixed-order/sessions/A1-report.md", title: "nlo-fixed-order A1 report, For downstream sessions"}
---
The refusal is `ProtonNloError::ColouredFinalState` ([X2](../../sprints/nlo-fixed-order/sessions/X2-report.md)). The matrix-element
side (`nlo/integrand/process.rs`) has no such limit, and the subtraction and
integrated terms for a Born with a jet are tested at fixed partonic energy by the
dipole-cut study ([A1](../../sprints/nlo-fixed-order/sessions/A1-report.md)).

What is missing is an emission channel for each configuration with an outgoing leg,
like the initial–initial one in `proton.rs` and the final–final one in
`emission_map.rs`. After subtraction an inverse square root in the splitting variable
is left, which the map has to absorb: flat phase space has infinite variance there
([X1](../../sprints/nlo-fixed-order/sessions/X1-report.md)). A cross section also needs a
[jet definition](nlo-jet-definition-missing.md) and a virtual for three coloured legs.

2026-12-31: the virtual for three coloured legs exists in the library: `OneLoopProvider` gives
`u u~ > z g` in agreement with MadLoop
([measurement](../../validation/one-loop-amplitudes-against-madloop.md)). The sampling maps and
the jet definition remain, and the [CLI](cli-cannot-use-the-loop-engine.md) cannot select it.
