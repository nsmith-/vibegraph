---
type: Backlog Item
title: "A [QCD] run with massive quarks in the model leaves their loops out without saying so"
description: "With --virtual loops on loop_sm (massive b and t) the run integrates with no heavy-quark loops and logs nothing; aMC@NLO on the same card includes them, so a survey would compare unlike things silently."
area: validation
state: open
priority: medium
closes_when: "A [QCD] run whose model has massive quarks says at warn level, and in its record, which loops it leaves out; and the size of the b and t loops in p p > e+ e- j is measured against MadLoop once."
blocked_by: []
opened: 2027-01-01
tags: [nlo, one-loop, massive-quarks, cards, gridpacks]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: log, resource: "../../sprints/fxfx-drell-yan/log.md", title: "fxfx-drell-yan manager's log, the card probes"}
---
Asked whether a survey of CMS gridpacks could run on the NLO code, the manager put a
CMS-style FxFx Drell–Yan card set through the tip's binary
([log](../../sprints/fxfx-drell-yan/log.md)). With five massless flavours the run is
refused with a reason (the top's loops are missing and the result would be anomalous).
With `import model loop_sm`, four massless flavours and massive b and t, the run
integrates: b and t loops are left out together, which is the theory the sprint
validated against aMC@NLO run with `/ b t`. The option's help says so; the run's
output and its record do not, and `/ b t` itself is refused on a `[QCD]` line.

aMC@NLO on the same card keeps those loops. The difference is expected to be small for
Drell–Yan with jets and is not measured here. Until the loops exist
([item](../feature/one-loop-massive-quark-loops-missing.md)), a comparison against a
four-flavour aMC@NLO gridpack made without `/ b t` compares two different
calculations, and nothing in the output says so.
