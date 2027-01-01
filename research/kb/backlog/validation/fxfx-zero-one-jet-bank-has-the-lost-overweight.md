---
type: Backlog Item
title: "The banked FxFx sample with up to one jet lacks the weight aMC@NLO drops above its bound"
description: "aMC@NLO writes points above its unweighting bound with unit weight: +0.24% on the merged σ at qCut 20 for the 0+1 bank, whose events were not kept to restore it."
area: validation
state: open
priority: low
closes_when: "The 0+1 bank is regenerated with the overflow record (five runs, about 4 CPU-hours), banked restored as the 0+1+2 bank is, and the 0+1 gate is read against it."
blocked_by: []
opened: 2027-01-01
tags: [fxfx, amcatnlo, reference, unweighting]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: r8, resource: "../../sprints/fxfx-drell-yan/sessions/R8-report.md", title: "fxfx-drell-yan R8 report, Found"}
  - {id: r7, resource: "../../sprints/fxfx-drell-yan/sessions/R7-report.md", title: "fxfx-drell-yan R7 report, Found"}
---
aMC@NLO's event files write points above the unweighting bound with unit weight; R7 measured +0.24% on the merged σ at qCut 20 for the 0+1 bank, whose events were not kept, so the weight cannot be restored.

[R8](../../sprints/fxfx-drell-yan/sessions/R8-report.md) (Found 1), [R7](../../sprints/fxfx-drell-yan/sessions/R7-report.md). The gate for `njmax = 1` passed against the
as-written bank at both merging scales (σ pulls +0.19 and −0.55), so the effect is
inside the errors there; for `njmax = 2`, where 8.7% of the two-jet modulus is
lost, the gate reads the restored bank. The 0+1 gate should read the same kind of
reference.
