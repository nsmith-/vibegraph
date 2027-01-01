---
type: Backlog Item
title: "The pinned aMC@NLO predates the correction of the FxFx starting scale"
description: "The FxFx reference is MadGraph 3.7.1 as pinned; Frederix and Torrielli's later correction of the shower starting scale in merged samples is not in it, and vibegraph reproduces the pin."
area: validation
state: open
priority: medium
closes_when: "The correction is implemented as an option, a reference from a MadGraph version that has it is banked, and the merged gate passes against it; or the decision to stay with the pin is reviewed."
blocked_by: []
opened: 2027-01-01
tags: [fxfx, amcatnlo, reference, pin]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: s4, resource: "../../sprints/fxfx-drell-yan/sessions/S4-report.md", title: "fxfx-drell-yan S4 report, Found"}
---
[S4](../../sprints/fxfx-drell-yan/sessions/S4-report.md) (Found): the pin has the older prescription. The sprint's gates compare
like with like, so they say nothing about which prescription is better physics.
The same report notes the newer code's FxFx clustering is much faster, which
matters to the cost of any new reference.
