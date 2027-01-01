---
type: Backlog Item
title: "Five banked aMC@NLO rows cannot be checked for the bias of MINT's iteration weighting"
description: "aMC@NLO weights a job's iterations by 1/error, which reads low at loose accuracy. Three rows bank a by-points reading; the five older rows have no logs to recompute from."
area: validation
state: open
priority: low
closes_when: "The five rows (ee91_jj, ee500_jj, dy13_m60_120_mu_mz, dy13_m200_400_mu_mz, wp13_mlnu50) are regenerated with their logs kept and bank the by-points reading, or their difference between the two readings is measured and recorded as below their errors."
blocked_by: []
opened: 2027-01-01
tags: [nlo, amcatnlo, reference, bias]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: r6, resource: "../../sprints/fxfx-drell-yan/sessions/R6-report.md", title: "fxfx-drell-yan R6 report, Found 1"}
---
aMC@NLO weights the iterations of an integration job by 1/error, which reads low at loose accuracy (0.15% on the two-jet leading order). Three rows now bank a by-points reading; the five older rows have no logs to recompute from.

[R6](../../sprints/fxfx-drell-yan/sessions/R6-report.md) (Found 1 and the addendum): redoing MINT's average from the iterations
reproduces all 40 banked seeds of the three jet rows to 2e-4, and the extractor
enforces it. The older rows were run at tighter requests on simpler processes,
where the weights have no long tail, and their closed-form K values agree with
both programs, so a bias above their errors is unlikely; it is unmeasured. The
detail is in the [comparison concept](../../validation/nlo-amcatnlo-comparison.md).
