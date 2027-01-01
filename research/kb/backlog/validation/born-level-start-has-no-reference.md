---
type: Backlog Item
title: "The Born-level starting scale is tested for consistency only"
description: "With born = s_event_start folded equals unfolded after the shower, but the one-jet rate moves -10.6% against the pinned aMC@NLO and no reference with the new construction is banked."
area: validation
state: open
priority: medium
closes_when: "A sample from an aMC@NLO release that implements the construction of arXiv:2611.06769 is banked for matched Drell-Yan and the option passes the showered gate against it; or the difference from it is explained term by term."
blocked_by: []
opened: 2027-01-01
tags: [nlo, matching, starting-scale, reference]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: e2, resource: "../../sprints/fxfx-drell-yan/sessions/E2-report.md", title: "fxfx-drell-yan E2 report"}
---
With born = s_event_start a folded sample equals the unfolded one after the shower, but the option moves the one-jet rate of matched Drell-Yan by -10.6% against the pinned aMC@NLO 3.7.1, and no reference with the new construction is banked.

Manager's runs at E2 `ced7f05` (five each, 100 000 events, real densities): folded
`4, 4, 1` against unfolded, both with the option, passes (pulls below 1, shapes p
0.14 to 0.98); against `dy4f_0j` σ agrees and the rates are 1457 against 1419 pb
with no jet, 282 against 316 with one, 54.6 against 58.1 with two. The paper quotes
up to 12% near `pT(ee)` of 30 GeV for its whole new construction, the same
direction. The pin predates it
([item](pinned-amcatnlo-predates-the-fxfx-starting-scale-correction.md)), and the
paper names no release number ([E2](../../sprints/fxfx-drell-yan/sessions/E2-report.md)).
