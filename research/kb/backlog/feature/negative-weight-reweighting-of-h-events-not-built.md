---
type: Backlog Item
title: "The reweighting that cancels negative H weights against S events is not built"
description: "After folding, merged Drell-Yan stays 14% to 19% negative, two thirds of it H with one jet at a soft second parton; only trading H against the first emission of S reaches that."
area: feature
state: open
priority: medium
closes_when: "The first emission of S events is generated on the generator side with the shower kernel, the reweighting of arXiv:2502.08053 redistributes weight between the two pathways, the negative fraction of the merged 0+1 sample falls below 10% at a stated cost, and the showered gate passes against an unweighted-equivalent reference."
blocked_by: []
opened: 2027-01-01
tags: [nlo, matching, negative-weights, arcane]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: e1, resource: "../../sprints/fxfx-drell-yan/sessions/E1-report.md", title: "fxfx-drell-yan E1 report"}
  - {id: e2, resource: "../../sprints/fxfx-drell-yan/sessions/E2-report.md", title: "fxfx-drell-yan E2 report"}
  - {id: r7, resource: "../../sprints/fxfx-drell-yan/sessions/R7-report.md", title: "fxfx-drell-yan R7 report"}
  - {id: s4, resource: "../../sprints/fxfx-drell-yan/sessions/S4-report.md", title: "fxfx-drell-yan S4 report"}
---
After folding and the exact sums, the merged Drell-Yan sample stays 14% to 19% negative, and about two thirds of that is H with one jet at a soft second parton. Only a scheme that trades H against the first emission of S reaches it.

What was measured ([E1](../../sprints/fxfx-drell-yan/sessions/E1-report.md), [E2](../../sprints/fxfx-drell-yan/sessions/E2-report.md), aMC@NLO's own
numbers in [R7](../../sprints/fxfx-drell-yan/sessions/R7-report.md)): merged 0+1 with real densities is 20.0% negative
unfolded, 14.6% at `2, 2, 1`, 13.5% at `4, 4, 1` in aMC@NLO, and vibegraph's folding
reproduces the matched numbers (7.8% → 2.1%); H with one jet stays at 45 to 47%
negative under every option. Summing H over all sectors of one real configuration
lowers its negative modulus by a third and its fraction by three points, at 5.5
times the cost of a point, with no clean rule for the event (measured, not
implemented). No option pays for the generator alone: cost times cost factor rises
at every setting.

What the reweighting needs is in [S4](../../sprints/fxfx-drell-yan/sessions/S4-report.md) and the
[design](../../pipeline/nlo-negative-weights-design.md): a generator-side first
emission, and a starting scale that depends on the Born alone. The second exists
as the run card's `born = s_event_start`; the first does not. The same authors'
earlier route (MC@NLO-Δ) is the alternative S4 names.
