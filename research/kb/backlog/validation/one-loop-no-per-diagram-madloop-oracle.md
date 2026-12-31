---
type: Backlog Item
title: "The engine has no per-diagram comparison with MadLoop"
description: "The finest external oracle is one number per helicity, the interference with the Born split into loops, R2 and UV: blind to imaginary parts, Born-less configurations and compensating diagrams."
area: validation
state: open
priority: low
closes_when: "The per-group interferences of MadLoop's ML5_0_LOOPRES are banked for g g > g g and u u~ > g g with a map to the engine's diagrams, and a test compares them group by group."
blocked_by: []
opened: 2026-12-31
tags: [nlo, one-loop, madloop, oracle, blind-spot]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: r2, resource: "../../sprints/one-loop-engine/sessions/R2-report.md", title: "one-loop-engine R2 report, Found"}
  - {id: p1, resource: "../../sprints/one-loop-engine/sessions/P1-report.md", title: "one-loop-engine P1 report, oracle table"}
---
After a call for one helicity MadLoop's common block `ML5_0_LOOPRES` holds the
interference of each group of loop diagrams with the Born; the driver of
`validation/madgraph/gen_madloop_poles.py` does not write it ([R2](../../sprints/one-loop-engine/sessions/R2-report.md)). It needs a map
from MadGraph's groups to the engine's diagrams, whose counts already agree.

Every comparison so far passes, so this is a tool for the next disagreement and for what
the present oracle cannot see: an imaginary part, a phase shared with the Born, a
configuration without a Born ([P1](../../sprints/one-loop-engine/sessions/P1-report.md)).
