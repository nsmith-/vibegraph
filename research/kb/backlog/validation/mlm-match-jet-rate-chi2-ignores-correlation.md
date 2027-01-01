---
type: Backlog Item
title: "mlm_match.py's jet-rate χ² uses the bins' diagonal errors for normalised shapes"
description: "A normalised histogram has correlated bins; the enforced MLM gate compares jet rates with diagonal errors only. compare_histogram in the NLO tools carries the covariance."
area: validation
state: open
priority: low
closes_when: "mlm_match.py's shape comparison uses the covariance of the normalised bins and the recorded gate results are re-recorded."
blocked_by: []
opened: 2027-01-01
tags: [mlm, statistics, gate]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: d1, resource: "../../sprints/fxfx-drell-yan/sessions/D1-report.md", title: "fxfx-drell-yan D1 report, Found"}
---
[D1](../../sprints/fxfx-drell-yan/sessions/D1-report.md). Not changed in the sprint: it is an enforced gate with recorded results.
The NLO comparison tool (`validation/pythia/nlo_bank.py`) was written with the
covariance from the start.
