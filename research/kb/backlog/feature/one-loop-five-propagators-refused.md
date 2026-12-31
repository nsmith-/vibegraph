---
type: Backlog Item
title: "One-loop amplitudes stop at four loop propagators"
description: "A process whose loops have five or more propagators (e+ e- > u u~ g g, or 2 -> 3 parton scattering) is refused by name; the tensor reduction ends at N = 4."
area: feature
state: open
priority: low
closes_when: "A reduction of five-point tensor integrals to four-point ones is implemented without an inverse Gram determinant of five legs, and a 2 -> 3 process with pentagons agrees per helicity with MadLoop."
blocked_by: []
opened: 2026-12-31
tags: [nlo, one-loop, tensor-reduction, pentagon]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: g1, resource: "../../sprints/one-loop-engine/sessions/G1-report.md", title: "one-loop-engine G1 report, Interface and refusals"}
  - {id: l2, resource: "../../sprints/one-loop-engine/sessions/L2-report.md", title: "one-loop-engine L2 report, Public interface"}
---
`LoopRefusal::TooManyPropagators` names the process. The limit is one of the integral
library (`MAX_LOOP_PROPAGATORS`); diagrams, numerators and colour are written for any
number of propagators but tested to four ([G1](../../sprints/one-loop-engine/sessions/G1-report.md), [L2](../../sprints/one-loop-engine/sessions/L2-report.md)).

For five propagators in four dimensions the tensor integral reduces to boxes without a
five-point Gram determinant (hep-ph/0509141, the source the present reduction follows).
A process like `u u~ > z g g` needs this and rank five.
