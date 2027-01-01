---
type: Backlog Item
title: "The Born-level starting scale keeps the random draw under FxFx"
description: "born = s_event_start makes the S scale a function of the Born alone; under FxFx the paper it follows also drops the random draw and draws the colour flow by the counterterm's probabilities."
area: feature
state: open
priority: low
closes_when: "The FxFx rule (Q = d_min of the Sudakov scales, no draw) and the flow rule are options, each with its per-point identity test, and the two-jet flow probabilities are checked."
blocked_by: []
opened: 2027-01-01
tags: [nlo, matching, fxfx, starting-scale]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: e2, resource: "../../sprints/fxfx-drell-yan/sessions/E2-report.md", title: "fxfx-drell-yan E2 report, Found"}
---
The option born = s_event_start makes the S scale a function of the Born alone and drops the veto of the counterterm above the softest jet. The paper it follows goes further under FxFx: start at the lowest clustering scale with no draw, and draw the colour flow with the counterterm probabilities.

[E2](../../sprints/fxfx-drell-yan/sessions/E2-report.md) (Found): with the draw, emissions between the drawn scale and
the lowest clustering scale are suppressed neither by the merging's Sudakov factors
nor by the shower, which the paper (arXiv:2611.06769) counts among the old
construction's faults; the option keeps it. With up to one jet there is one colour
flow; with two the flow's probabilities were not checked. How much
`folding_over_legs` moves the default starting scale is not measured either.
