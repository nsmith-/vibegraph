---
type: Backlog Item
title: "A [QCD] run refuses the default run card for drjj, draj and drjl"
description: "The leading-order default card sets separation cuts between partons, which are not infrared safe at NLO and are refused, so the default card cannot be used as it is."
area: feature
state: open
priority: low
closes_when: "Either the separation cuts are read as cuts on jets that pass ptj (with a row against aMC@NLO where it has the same cut) or a [QCD] run ignores their default values with a stated message, and the default run card runs."
blocked_by: []
opened: 2027-01-01
tags: [nlo, run-card, cuts]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: j1, resource: "../../sprints/fxfx-drell-yan/sessions/J1-report.md", title: "fxfx-drell-yan J1 report, Found"}
---
The leading-order default card sets separation cuts between partons, which are not infrared safe at NLO and are refused; aMC@NLO fixed-order cards have no such fields, so the default card cannot be used as it is.

[J1](../../sprints/fxfx-drell-yan/sessions/J1-report.md): the jet definition (anti-kT on the real and the subtraction kinematics)
made `ptj` and `etaj` safe; `drjj`, `draj` and `drjl` are still refused whenever
they are non-zero, and the default card has them non-zero. `drjl` could be read as
a cut between a lepton and the jets that pass `ptj`; aMC@NLO's fixed-order card has
no such field, so there would be no reference row without `custom_fcts`.
