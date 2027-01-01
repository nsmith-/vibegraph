---
type: Backlog Item
title: "No standing test holds a generated event file against stored bytes"
description: "The writer changed for signed weights and the NLO record; its tests compare fields, and no test would notice a change of layout in a whole file."
area: hygiene
state: open
priority: low
closes_when: "One small generated file per kind (leading order, matched, merged) is compared with a committed copy at a tolerance on the numbers and exactly on the layout."
blocked_by: []
opened: 2027-01-01
tags: [lhef, tests]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: g1, resource: "../../sprints/fxfx-drell-yan/sessions/G1-report.md", title: "fxfx-drell-yan G1 report, Found"}
---
[G1](../../sprints/fxfx-drell-yan/sessions/G1-report.md) (Found and Gate). The shower reader's tests hold two stand-in files
(`validation/pythia/data/standin-*.lhe`), which caught a header change once; they
are written by a test command, not compared with the writer's output on each run.
