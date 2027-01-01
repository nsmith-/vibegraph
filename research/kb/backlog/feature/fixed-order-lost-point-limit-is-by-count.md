---
type: Backlog Item
title: "The fixed-order command limits one-loop points without a value by their number, not their weight"
description: "The matched run refuses when the points counted with the fitted stand-in carry more than 0.5% of the leading order; the fixed-order command only counts them."
area: feature
state: open
priority: low
closes_when: "vibegraph integrate for a fixed-order [QCD] process reports the share of the leading-order cross section carried by points without a one-loop value and refuses above a limit, as the matched run does, with a test."
blocked_by: []
opened: 2027-01-01
tags: [nlo, one-loop, accuracy]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: x3, resource: "../../sprints/fxfx-drell-yan/sessions/X3-report.md", title: "fxfx-drell-yan X3 report, Found"}
---
[X3](../../sprints/fxfx-drell-yan/sessions/X3-report.md). In the merged 0+1+2 runs the share moved between 9.2e-4 and 4.5e-3 of the
leading order from one seed to the next at about the same count (565 and 500
points), so the count does not say what the weight does.
