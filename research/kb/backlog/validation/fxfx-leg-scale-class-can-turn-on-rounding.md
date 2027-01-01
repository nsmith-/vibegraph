---
type: Backlog Item
title: "A leg's scale is written 0.001 below SCALUP, exactly one unit of the merging hook's comparison"
description: "Pythia's FxFx hook compares trunc(1000·scale) of a leg with the largest scale's; an unmatched leg is written 0.001 below SCALUP, so rounding could make them equal. Not observed."
area: validation
state: open
priority: low
closes_when: "A scan over a written sample counts the events within one rounding unit of the tie, and the margin is widened if any exist, or the count is recorded as zero at the gate sizes."
blocked_by: []
opened: 2027-01-01
tags: [fxfx, events, pythia]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: e0, resource: "../../sprints/fxfx-drell-yan/sessions/E0-report.md", title: "fxfx-drell-yan E0 report, Found"}
---
Pythia's FxFx hook compares trunc(1000·scale) of a leg with that of the largest scale; an unmatched leg is written 0.001 below SCALUP, so where SCALUP's later digits are zero, rounding in either product could make the two equal. aMC@NLO writes the same margin. Not observed.

[E0](../../sprints/fxfx-drell-yan/sessions/E0-report.md) (Found).
