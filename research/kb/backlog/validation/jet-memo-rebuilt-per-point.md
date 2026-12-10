---
type: Backlog Item
title: "The per-channel jet-count memo is rebuilt for every point"
description: "JetMemo is documented as remembered per channel, but scales.rs builds a fresh one per point, so each point clusters at least twice; which one matches MadEvent, and does it change scales or only cost?"
area: validation
state: open
priority: medium
closes_when: "MadEvent's lifetime for the remembered jet count (setclscales' saved state per channel) is read from its source and shown on a replay; vibegraph matches it, with a test pinning the memo's lifetime and the scales on the replayed events, and the clustering-share change on the clustered rows recorded."
blocked_by: []
opened: 2026-12-07
tags: [clustering, scales, mlm, madevent-parity, performance]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-07}
---
Found by `vg-sprint-N-core` while breaking down clustering's cost in sprint N,
and checked by the planner on main.

`JetMemo` (`vibegraph-lib/src/coupling/cluster/setclscales.rs:239`) is
documented as "the jet count remembered per integration channel, `-1` until
the channel's first event has filled it". The scale path builds a fresh
`JetMemo::default()` for every point (`vibegraph-lib/src/coupling/scales.rs:661`).
So the first `setclscales` call on every point clusters restricted to the
channel to fill the count, then clusters again unrestricted to compare. MLM
rows cluster three or more times per point.

Two questions, in order:
1. **Physics.** If MadEvent keeps the count across a channel's events, later
   events take a different path, and their scales may differ from
   vibegraph's. The per-event scale replays (`validate-kt-cluster`, the MLM
   dumps) are the oracle. Read MadEvent's own save semantics before changing
   anything.
2. **Cost.** If the restricted clustering is redundant after a channel's first
   event, about half of clustering's cost goes. Clustering is 23–57% of a
   point on the clustered rows after sprint N's scalar passes
   ([jet-clustering-f64-only](../performance/jet-clustering-f64-only.md)).

A memo that persists per channel must also be per thread or per block, so the
result does not depend on `-j` or on lane order.

S1 (#328, `vg-sprint-O-speed`) read MadEvent 3.7.1's `reweight.f`
(:588–592, :662–679, :985–1030):
- `njetstore(iconfig)` lives per job and channel.
- A channel's first event clusters restricted, stores the count, then
  re-clusters unrestricted and compares.
- Every later event clusters unrestricted once, and re-clusters restricted only
  on a mismatch.

vibegraph's per-point memo keeps scales identical only where the restricted
count is constant per channel. That has been measured on the five reference
rows, not proven. Following MadEvent changes scales wherever the count varies,
and makes them depend on point order, so the lifetime is a parity decision,
not a refactor. Restricted clusterings are about half of all clusterings
(3.59 of 7.18 per point on jj_default; reported, cloud).
