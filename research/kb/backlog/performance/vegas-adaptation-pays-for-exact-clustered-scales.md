---
type: Backlog Item
title: "VEGAS adaptation iterations pay for exact clustered scales that only shape the grid"
description: "Clustered rows compute the full clustering scale on every adaptation point. A grid is unbiased for any integrand shape, so training on a cheap stand-in scale may cost little variance."
area: performance
state: blocked
priority: medium
closes_when: "On llj_dyn, adaptation trained on a stand-in scale is compared with exact training: σ over ≥5 seeds per arm and variance per point at a fixed budget, after the measured share of points spent adapting; adopted as an option, or the item records why not."
blocked_by: [clustered-points-cluster-twice]
opened: 2026-12-09
tags: [vegas, adaptation, clustering, scales, proton, cost]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
Raised by the user on 2026-12-09, as a way to fold scale choice into VEGAS
training. The scale is a fixed function of the momenta, not a variable VEGAS
could sample. But the adaptation iterations use the integrand only to shape the
grid and the channel weights. A VEGAS estimate is unbiased for any grid, so a
grid trained on a weight with a different scale changes only the variance.

**What to try.** During adaptation, use a stand-in for the clustered scale:
H_T/2, or the drawn configuration's scale without the search over pairs. Switch
to the exact scale for the iterations that enter σ and for the maxima scan.
Adaptation-phase σ estimates must be discarded, not combined into σ.

**The risk.** The scale changes the weight by a smooth factor of order one, but
where the stand-in's shape differs, the grid under-samples. That gives the
confidently low σ that AGENTS.md describes. Hence the gate: seeds and variance
per point, not one pull.

**Measure first.**
- What share of a clustered row's points is spent adapting. The saving is at
  most that share times clustering's share after the duplicate clustering is
  gone; the blocking item removes it.
- Where the clustering also decides the MLM veto, the stand-in changes which
  points pass. Start with llj_dyn, which clusters only for its scale; take MLM
  rows second, if at all.

Related: [generate-clusters-every-point-before-accept-reject](generate-clusters-every-point-before-accept-reject.md).
