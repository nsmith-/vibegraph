---
type: Backlog Item
title: "Clustered proton points run the clustering twice: once for the group proposal, once for the drawn term"
description: "On llj_mlm at N = 4, clustering is about 44% of the lane path: group_prior's quiet_scales clusters in the sampling channel, then term_at clusters again for the drawn group."
area: performance
state: open
priority: high
closes_when: "Where the proposal's clustering and the term's clustering take the same inputs (event, channel, configuration), the term reuses the proposal's result, with σ and bytes unchanged at N = 1 and a test that pins reuse only in the matching case. Where the inputs differ, the item records why both are needed. The change in clustered-row Ir is measured."
blocked_by: []
opened: 2026-12-08
tags: [clustering, scales, proton, cost]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-08}
---
Found by `vg-sprint-N-core` in sprint N's C4 (ii-b). Per-stage callgrind split
of llj_mlm at N = 4, 1349M Ir of lane path:

| stage | share |
|---|---|
| group draw (proposal) | 41% |
| scalar drawn term | 42% |
| bucketed matrix element and AMP2 | 5% |

Clustering accounts for about 44% (≈ 595M, estimated by per-call scaling),
because it runs twice per point:
- `ProtonIntegrand::quiet_scales` (`proton.rs`) clusters in the sampling
  channel for `group_prior`, the group proposal. It records nothing, because
  the proposal is a prior.
- `term_at` clusters again for the drawn group's term.

The cost is scalar and holds at every N, including N = 1. Whether the two
clusterings can share a result depends on whether they see the same channel
and configuration; the proposal reads the sampling channel, and the term reads
what the point drew. MadEvent's own order (whether it clusters once per point)
is the reference to read first. Related: [jet-memo-rebuilt-per-point](../validation/jet-memo-rebuilt-per-point.md),
[jet-clustering-f64-only](jet-clustering-f64-only.md).

At N = 1 (llj_mlm, 4000 × 2, pre-v0.4.0 main, release-debug at baseline x86-64), the stage tool (`scripts/callgrind_stages.py`, proton map) puts the proposal's clustering at 23% of the VEGAS phase and the term's at 26%. PDFs and luminosity take 25.5%, and the matrix element 9.5%. The shared clustering body is split between the two by edge cost, which is the tool's stated approximation. An earlier per-call estimate of 30% scaled against too small a root and is superseded. Over the whole run (survey, VEGAS and generation), the proposal's clustering is 17.6% of program Ir, measured directly.
