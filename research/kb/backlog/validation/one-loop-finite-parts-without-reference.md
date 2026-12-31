---
type: Backlog Item
title: "Finite parts of some admitted one-loop processes have no external reference"
description: "u u~ > z z, u u~ > w+ w- and e+ e- > u u~ g are within scope, but MadLoop finite parts are banked for seven other processes; these are checked by poles only."
area: validation
state: open
priority: low
closes_when: "MadLoop points per helicity are banked for u u~ > z z, u u~ > w+ w- and e+ e- > u u~ g at four flavours, and every_helicity_is_madloops enforces them at its tolerance."
blocked_by: []
opened: 2026-12-31
tags: [nlo, one-loop, madloop, oracle]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: p1, resource: "../../sprints/one-loop-engine/sessions/P1-report.md", title: "one-loop-engine P1 report, renormalised poles"}
  - {id: r2, resource: "../../sprints/one-loop-engine/sessions/R2-report.md", title: "one-loop-engine R2 report, banked configurations"}
  - {id: l3, resource: "../../sprints/one-loop-engine/sessions/L3-report.md", title: "one-loop-engine L3 report, Coefficients against COLLIER"}
  - {id: w1, resource: "../../sprints/one-loop-engine/sessions/W1-report.md", title: "one-loop-engine W1 report, section 4"}
---
`u u~ > z z` and `u u~ > w+ w-` have the poles of the insertion operator per flow and
helicity to 6.5e-13 ([P1](../../sprints/one-loop-engine/sessions/P1-report.md)). A pole does not see an error of the finite part, and the
Ward identity needs an external gluon, which these two lack. Boxes with two opposite massive
legs are the boxes whose tensor coefficients agree least well with COLLIER (1.3e-8 at
rank four, one entry, inside its bound).

`e+ e- > u u~ g` stays within four loop propagators. Its poles cancel to 3.0e-11 at 300
generic points ([W1](../../sprints/one-loop-engine/sessions/W1-report.md)); its finite part
is in no comparison.

The generator, `validation/madgraph/gen_madloop_poles.py`, takes a process list, so the
points are one more run of it ([R2](../../sprints/one-loop-engine/sessions/R2-report.md)).
