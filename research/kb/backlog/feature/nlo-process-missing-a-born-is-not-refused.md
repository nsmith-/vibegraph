---
type: Backlog Item
title: "A [QCD] process line that leaves out a Born its real emission reaches is accepted"
description: "u u~ > e+ e- g g [QCD] alone gives 776 ± 100 pb for a leading order of 1.0 pb: its real emission has collinear limits on Borns the line does not list, so nothing subtracts them."
area: feature
state: open
priority: medium
closes_when: "Compiling a [QCD] process checks that every singular pair of every real subprocess leads to a Born of the list, refuses with the missing Born named otherwise, and a test holds the refusal for g u > e+ e- u g."
blocked_by: []
opened: 2027-01-01
tags: [nlo, fks, refusal, infrared-safety]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: k4, resource: "../../sprints/fxfx-drell-yan/sessions/K4-report.md", title: "fxfx-drell-yan K4 report, Found 1"}
  - {id: x3, resource: "../../sprints/fxfx-drell-yan/sessions/X3-report.md", title: "fxfx-drell-yan X3 report, Found"}
---
Seen twice, independently: [K4](../../sprints/fxfx-drell-yan/sessions/K4-report.md) (Found 1) with `u u~ > e+ e- g g [QCD]`, and
[X3](../../sprints/fxfx-drell-yan/sessions/X3-report.md) with `g u > e+ e- u g`, whose heavy H tail was first misread as a sampling
problem. A process written with the multiparticle labels (`p p > e+ e- j j`) has
every Born and is unaffected; the hazard is a hand-written single line, which is
what a debugging session writes.

The check is available where the sectors are built: each FKS pair of a real
subprocess names its underlying Born, and that Born must be in the process's list.
