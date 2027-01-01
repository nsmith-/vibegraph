---
type: Backlog Item
title: "Pythia moves the massless final charm vibegraph writes to its own mass"
description: "Events carry massless c; Pythia restores its mass by shuffling momentum between final partons before showering. Both sides of every comparison take that route."
area: validation
state: open
priority: low
closes_when: "The size of the effect on one gated distribution is measured (massless against Pythia-mass charm in the event file) and recorded, or the writer offers the shuffle itself."
blocked_by: []
opened: 2027-01-01
tags: [pythia, events, masses]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: s2, resource: "../../sprints/fxfx-drell-yan/sessions/S2-report.md", title: "fxfx-drell-yan S2 report, Found"}
---
Events are written with massless c (and b where massless); Pythia restores its mass by shuffling momentum between the final partons before showering. The MLM and NLO samples go through that, as aMC@NLO samples with massless charm do.

[S2](../../sprints/fxfx-drell-yan/sessions/S2-report.md) (section 6 and Found). Both sides of every comparison in the sprint take
the same route, so no gate sees it.
