---
type: Backlog Item
title: "generate's trials evaluate one point at a time; lane batching covers integrate only"
description: "Sprint N batches integrate's points in lane groups; generate's trials stay scalar. Phase 2 would bucket trials by channel and evaluate full buckets, keeping accept/reject in trial order."
area: performance
state: open
priority: low
closes_when: "generate draws N channel selections, buckets them by channel and evaluates full buckets at LaneField<N>, with accept/reject applied in trial order so the event stream at N = 1 is byte-identical and at N > 1 is pinned by a permutation test. The rule for a grid's recorded N against generate's --lanes (refuse or inherit) is decided and tested. The generate-phase speedup is measured."
blocked_by: []
opened: 2026-12-08
tags: [lanes, simd, generate, unweighting]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-08}
---
Found by `vg-sprint-N-core` in sprint N's C4 (i) (PR 285). The sprint ruled that
`generate`'s per-trial work stays scalar (phase 1). Its stored maxima come from
its own scalar scan, so a grid integrated at any N replays the same in
`generate`. C4 (ii) is to record N in the grid (format 29); `generate` will read the
field but not act on it. Acting on it is part of this item.

The hard part is trial order. A trial picks a channel first, so a lane group of
consecutive trials mixes channels, and the batched path evaluates one channel
at a time. Bucketing by channel and releasing events in trial order keeps the
unweighted stream deterministic at a fixed seed.
