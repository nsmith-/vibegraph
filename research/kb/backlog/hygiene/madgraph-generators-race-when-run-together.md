---
type: Backlog Item
title: "Two MadGraph generations at once in one fresh pinned tree race while building CutTools"
description: "Both compile CutTools in the tree, one fails, and MadGraph exits 0. The generators run their own generations in sequence; nothing stops a second script."
area: hygiene
state: open
priority: low
closes_when: "The generators take a lock on the tree (or build CutTools once up front), and the failure is detected by the missing output."
blocked_by: []
opened: 2027-01-01
tags: [madgraph, tooling]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: k2, resource: "../../sprints/fxfx-drell-yan/sessions/K2-report.md", title: "fxfx-drell-yan K2 report, Found"}
  - {id: r2, resource: "../../sprints/fxfx-drell-yan/sessions/R2-report.md", title: "fxfx-drell-yan R2 report, Found"}
  - {id: r1, resource: "../../sprints/fxfx-drell-yan/sessions/R1-report.md", title: "fxfx-drell-yan R1 report, Found"}
---
Both compile CutTools in the tree, one fails, and MadGraph exits 0. gen_madloop_poles.py and the FKS generators run their generations one after the other for that reason; nothing prevents a second script from starting.

[K2](../../sprints/fxfx-drell-yan/sessions/K2-report.md), [R2](../../sprints/fxfx-drell-yan/sessions/R2-report.md) (Found). Related: `gen_nlo_sigma.sh` runs the pinned checkout
itself and once left `vendor/StdHEP/fail` in the submodule ([R1](../../sprints/fxfx-drell-yan/sessions/R1-report.md)); the
generators with a patch run on a copy, and `mes_p1d_tree` names every patched copy
`mg5amcnlo-p1d` whatever the patch.
