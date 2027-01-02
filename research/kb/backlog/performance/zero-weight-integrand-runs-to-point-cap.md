---
type: Backlog Item
title: "An integrand that no point passes runs to the max-points cap before refusing"
description: "On GJ-4Jets HT-40to100 (σ = 0 at LO by its cuts) integrate ran 181 iterations to the 400M-point cap: ~520 of 741 s on iterations that could not change the outcome."
area: performance
state: open
priority: medium
closes_when: "integrate refuses with the existing 'none passed the cuts' refusal at the first kept iteration in which no point has passed the cuts, with a test, and cards with passing points are bit for bit."
blocked_by: []
opened: 2026-11-19
tags: [vegas, refusal, batch, cms-gridpacks]
generated: {by: claude-code/claude-opus-5-5, at: 2026-11-19}
---
Found by K-G1 ([report](../../sprints/v022-smeft-and-refusals/sessions/K-G1-report.md), Found 1).

**Not a cause of the v022-1009 timeouts (sprint L, 2026-11-23).** Every card in the 21-card phase-timed sample that reached VEGAS had passing points ([L-T2 report](../../sprints/v023-orders-majorana-timeouts/sessions/L-T2-report.md)). This item stays open on its own evidence.

**State after sprint P's [M3](../../sprints/v06-backlog-sweep/sessions/M3-report.md) (2027-01-02).** Such a run is refused
once `K·ln(1000)/20` points have carried no weight, `K` being the most points the estimate could average: 20.8M
instead of 119.8M on a default card, 70.7M instead of 393.4M at this card's iteration size. The rule worded above, the first
empty kept iteration, would refuse cards that a longer run integrates, so it was not built. The item waits for the
user to accept the other wording
([P2](../../sprints/v06-backlog-sweep/decisions/P2-refuse-empty-integrand-after-enough-points.md)).
