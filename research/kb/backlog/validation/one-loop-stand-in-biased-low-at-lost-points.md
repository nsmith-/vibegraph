---
type: Backlog Item
title: "The stand-in for a lost one-loop point is biased low"
description: "Where the loop engine has no value to two digits the fitted stand-in is used; near that cut the true virtual is +1.5 Born above it, so 0.15 to 0.7% of the two-jet leading order is missing."
area: validation
state: open
priority: medium
closes_when: "The virtual at points the engine cannot evaluate to two digits is unbiased at the level of the run's error (a stand-in fitted in the unstable region, a higher-precision evaluation there, or a measured correction), shown on the two-jet rows."
blocked_by: []
opened: 2027-01-01
tags: [nlo, one-loop, stability, stand-in, two-jets]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: x3, resource: "../../sprints/fxfx-drell-yan/sessions/X3-report.md", title: "fxfx-drell-yan X3 report"}
---
A point whose one-loop amplitude is not known to two digits counts with the fitted
stand-in, and the run reports the share of the leading order that did so (1e-3 to
4.5e-3 in the two-jet runs of the sprint, 355 of 285 951 points at fixed order).

X3 measured the stand-in on 17 113 two-jet points at `ptj = 10` (toy densities, each
doubtful point evaluated up to 12 times with turned and boosted momenta, the median
taken as the value): right on average over all points (0.000 ± 0.006 Born), but low
by +0.37, +0.80, +0.99 and +1.50 Born where the estimated error is up to 1e-5, 1e-4,
1e-3 and 1e-2. The unstable points are the ones near a soft or collinear limit,
where the virtual over the Born is large (+1.4 on average for points accepted by
poles and rotation, +1.9 ± 0.4 for the lost ones) and the stand-in, fitted on the
bulk, is not.

If +1.5 Born holds on the lost share, the two-jet cross sections miss +0.15% to
+0.7% of the leading order. That is the opposite sign to the two-jet readings of
the sprint, which are above aMC@NLO. The lost share rests on 12 points in X3's
sample; the first step is to measure the bias on the lost points of a real run.
