---
type: Backlog Item
title: "The merged two-jet cross section is a skewed estimator whose spread is not measured"
description: "Ten 0+1+2 integrations give 410 to 453 pb with two jets, three at 410 and seven above 434; single draws of 90 to 120 records rule bins. Twenty seeds, the repository's rule, are not run."
area: validation
state: open
priority: medium
closes_when: "The two-jet S and H parts have a measured spread over twenty or more seeds at the gate's budget and at four times it, and the comparison tool's error for a bin ruled by one draw is stated against that spread."
blocked_by: []
opened: 2027-01-01
tags: [nlo, fxfx, heavy-tail, seeds, two-jets, overweight]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: log, resource: "../../sprints/fxfx-drell-yan/log.md", title: "fxfx-drell-yan manager's log"}
  - {id: r8, resource: "../../sprints/fxfx-drell-yan/sessions/R8-report.md", title: "fxfx-drell-yan R8 report"}
---
The 0+1+2 integrations of the sprint (4 000 000 points × 6, seeds 1 to 10) give a
two-jet part of 437.4, 436.2, 449.4, 452.6, 410.2, 443.4, 434.7, 439.2, 412.0 and
410.0 pb: mean 432.5 ± 5.1 from the spread, quoted errors 14 to 36. H alone runs from
−45 to −94. A run that draws one of the rare large negative weights reads 410, one
that does not reads 440; the mean of few runs is then above the true value more
often than below, and the spread of few runs understates the error.

In the event files the same tail shows as draws of 89 to 121 identical records, all
two-jet events with a parton at 10 to 15 GeV that the merging veto discards; one
draw of 67 copies that survived the veto made a `d12` bin fail until the comparison
counted draws. aMC@NLO has the tail too and drops it: 8.7% of the absolute two-jet
weight lies above its unweighting bound and carries a net −20 pb
([R8](../../sprints/fxfx-drell-yan/sessions/R8-report.md)).

Not done: twenty seeds at the gate's budget and a second rung at four times the
points, which is the repository's rule before a heavy-tailed row's spread is
believed. Related: the sampling work that might narrow it
([item](../performance/merged-sampling-work-unmerged-on-a-branch.md)).

The reference has the same property. aMC@NLO's `q g` directories at fixed order,
banked at 62.20 ± 0.35 pb, read 62.79 ± 0.30 on 95.6 million further points
([R6](../../sprints/fxfx-drell-yan/sessions/R6-report.md)): runs that miss the rare
large positive weights read 0.4 pb low with a small quoted error. Ours is 63.05 ±
0.19 from five seeds. So the one-sided two-jet readings of the sprint (+1.3σ at
fixed order, +2.1σ merged before the shower, every gate inside its rule) are what two
skewed estimators give; a difference of 1% is excluded by neither. Closing this item
means the seeds on our side and, for the reference, about 40 CPU-hours more on the
`q g` directories and a by-points reading of the merged bank's integrals.

At fifteen integrations (2027-01-02) the two-jet part is 427.9 ± 5.0 pb against
417.4 ± 4.8, +1.5σ: seeds 1 to 7 average 437.7 ± 5.3, seeds 8 to 15 419.4 ± 7.2, and
they differ in H, not in S. Seed 15 reads 382.8 ± 37.4 on large weights, which also
reached the one-jet S part of seed 14. Five more seeds and a trace of seed 15's
points are running in R8's session.

**Seed 15 traced** (R8, a print-only build that reproduces every iteration): one
point of four million, −135.9 pb in S with two jets (`u u > e+ e- u u`), moved the
seed by about −34 pb. Born jets at 10.05 and 12.17 GeV against the cut at 10; a
soft gluon (ξ = 0.0066) whose real event has its lowest clustering scale at 9.992
GeV, so the cut drops the event and keeps its soft and collinear counterterms
(−136, −118, +118 pb). With ξ halved, or towards the collinear limit, the event
passes and the weight is about 1 pb: the cancellation is there in both limits. Of
the 877 two-jet points above 0.5 pb, the class "Born passes, event fails" holds 95%
of the squared weight in S, 93 of its 108 points negative; H's large points are of
another kind (shower counterterm with both passing) and mostly positive.

What follows (manager's reading, not checked): the rare large weights of S are
negative, so a run that misses them reads S high with a small error, which is the
shape of the first seven seeds against the later eight. And the tail is the cut's,
not a defect's: a Born a distance δ above the cut has counterterms of order 1/ξ
unmatched for ξ above about δ, so the variance goes as ∫dδ/δ and diverges
logarithmically. A denser draw of ξ does not cure that; what would is sampling the
Born's distance to the cut and the emission together, or a cut smoothed over a
small width in the counterterms and the event alike. aMC@NLO has the same
boundary, which may be part of why its own directories have rare large weights.

**Twenty integrations** (2027-01-02): 425.6 ± 4.1 pb against 417.4 ± 4.8, +1.3σ;
S 496.1 ± 3.0, H −70.5 ± 2.8, seed scatter χ² 20.2 for 19. Seeds 1 to 7 average
437.7 ± 5.2, seeds 8 to 20 419.1 ± 4.9; 2.6σ apart on one build, cards and budget.
The runs' errors are right on average but not run by run: a low S comes with a
large error (correlation −0.71), so an error-weighted mean is biased high by 2.5 pb.
H with one jet also scatters beyond its errors (χ² 24.5 for 12), not followed up.

