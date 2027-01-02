---
type: Backlog Item
title: "Matched Drell-Yan folded 2,2,1 and merged 0+1+2 folded are not gated after the shower"
description: "Folding passes the showered gate at 4,4,1 for matched Drell-Yan and at 2,2,1 for merged 0+1; matched Drell-Yan at 2,2,1 and any folded sample with two jets are not compared after the shower."
area: validation
state: open
priority: low
closes_when: "Five matched runs at 2,2,1 pass against dy4f_0j_fold221; a folded merged sample with up to two jets is gated or recorded as not worth its reference."
blocked_by: []
opened: 2027-01-01
tags: [nlo, matching, folding, negative-weights]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: e1, resource: "../../sprints/fxfx-drell-yan/sessions/E1-report.md", title: "fxfx-drell-yan E1 report, Found"}
  - {id: r7, resource: "../../sprints/fxfx-drell-yan/sessions/R7-report.md", title: "fxfx-drell-yan R7 report"}
---
Folding of S events passes the showered gate at 4,4,1 for matched Drell-Yan against aMC@NLO's bank of the same folding. The 2,2,1 setting, and any FxFx-merged folded sample, have not been compared after the shower; validate_matched_amcatnlo compares folded σ only.

[E1](../../sprints/fxfx-drell-yan/sessions/E1-report.md) (Found and "For the manager's host", which has the commands). A folded
sample must be compared with a reference of the same folding: the S event carries
one fold's scale, and both programs' folded samples fail against the unfolded bank
in `pT(ee)` and the leading jet. The same report saw the written negative fraction
above the integration's in two merged classes (1.8 and 2.4σ of fourteen
comparisons); one larger sample would settle it.

Done since: merged 0+1 at `2, 2, 1` passes at qCut 20 and 30 against
`dy4f_fxfx01_fold221` ([R7](../../sprints/fxfx-drell-yan/sessions/R7-report.md), five
runs in its session). R7's caution stands: the same runs also pass against the
unfolded bank at qCut 20, so that cell does not tell a folded starting scale from an
unfolded one.
