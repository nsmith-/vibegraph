---
type: Backlog Item
title: "Cards 425 and 427, an interference with two photons and two jets, converge badly"
description: "Five seeds at 20 million points average 0.95(13) of MadGraph, one at 0.4(8) and the others high. 2 to 3% of the points are zeroed as degenerate. Isolation is not the cause."
area: performance
state: open
priority: high
closes_when: "Five seeds on card 425 reach 2% and agree with MadGraph, and the points zeroed as degenerate are explained; or the cause is measured and what a user must set is documented."
blocked_by: []
opened: 2027-01-02
tags: [vegas, interference, photon, isolation, heavy-tail, degenerate, cms]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: k1, resource: "../../sprints/v06-backlog-sweep/sessions/K1-report.md", title: "K1 report, sprint P, Found"}
---
`p p > a a j j` with `QCD^2==2`. The same card with a fixed `draj` in place of the isolation converges as badly. Not diagnosed. First things to try: the logarithmic τ map, which helps the
[signed weak-boson cards](../validation/interference-only-vbs-card-refused-on-effective-sample.md), and what the degenerate points have in common ([guard](../validation/degenerate-point-guard-masks-structural-errors.md)).
