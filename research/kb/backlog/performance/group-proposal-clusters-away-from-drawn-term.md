---
type: Backlog Item
title: "Most drawn terms cluster in a different channel from the group proposal, so they cannot reuse its clustering"
description: "After #328, terms reuse the proposal's clustering only on the same channel and momenta; 77–99.9% of terms still cluster apart. Aligning them changes the proposal prior, a statistical change."
area: performance
state: open
priority: medium
closes_when: "The proposal clusters where the drawn term will (or an equivalent shares the clustering), with σ re-gated on ≥5 seeds on the clustered rows against MG, and the clustering calls per point and VEGAS ns/eval re-measured on jj_default, llj_dyn, llj_mlm and ttx_decay_chain_dyn; or a measurement records why the prior cannot move."
blocked_by: []
opened: 2026-12-11
tags: [clustering, scales, proton, cost, sampling]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-11}
---
Found by `vg-sprint-O-speed` in S1 (#328). The group proposal keeps its
cluster history, and a drawn term with the same channel and momenta takes it.
The share of terms that still cluster away from the proposal (reported by
speed, scratch counters, cloud):

| row | terms clustering apart |
|---|---|
| jj_default | 99.9% |
| llj_dyn | 99% |
| ttx_decay_chain_dyn | 91% |
| llj_mlm | 77% |

The proposal reads the sampling channel and the term reads the channel the
point drew. Moving the proposal to the term's channel changes the prior that
`group_prior` samples from, so σ's estimator changes even where its
expectation does not: it needs a statistical gate, not byte identity.
Related: [jet-memo-rebuilt-per-point](../validation/jet-memo-rebuilt-per-point.md).
