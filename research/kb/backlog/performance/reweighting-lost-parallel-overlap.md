---
type: Backlog Item
title: "Reweighting in generate no longer overlaps across threads: CPU equals wall at v0.4.0, against CPU near 2× wall at v0.2.0"
description: "On the M3 Max, 20 000 e+ e- > t t~ events reweighted at 45 hypotheses took 0.94 s CPU in 0.49 s wall at v0.2.0 and 0.73 s CPU in 0.75 s wall at v0.4.0, so the added wall time rose 20–50%."
area: performance
state: open
priority: medium
closes_when: "The change that serialised reweighting is identified, by bisection or by reading generate's threading, and reweighting again runs in parallel (CPU above wall at -j > 1), or the item records why it must be serial; the M3 and x86 reweighting rows are re-timed."
blocked_by: []
opened: 2026-12-09
tags: [reweighting, generate, threads, regression, macos]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
Found by the M3 Max session while re-measuring the README's performance
column at v0.4.0 (2026-12-09). The measurement adds `generate`'s wall time
with reweighting on, minus the same run without it, as the median of 5
interleaved repeats. The card is the v0.2.0 harness's 45-hypothesis
`e+ e- > t t~` card (`basis8.py`).

| | v0.2.0 | v0.4.0 |
|---|---|---|
| exact path, µs per event (20 000 events) | 98 | 117 |
| polynomial path, µs per event | 24.5 | 37.5 |
| polynomial, 20 000 events: CPU / wall | 0.94 s / 0.49 s | 0.73 s / 0.75 s |
| ratio to MadGraph (1000 events, exact / polynomial) | 351× / 1015× | 307× / 797× |

The CPU cost is flat or lower. The wall time grew because the work stopped
running in parallel, which alone explains the lower ratio. Not bisected.

Related: [reweighting-not-lane-batched](reweighting-not-lane-batched.md).
Restoring the parallel overlap is independent of lane batching, and probably
cheaper.

On x86 at v0.4.0, `vg-validator` measured reweighting's own CPU cost as
unchanged from v0.2.1. It also found that the tool's wall difference mixes in
`generate`'s parallelism
([bench-reweight-reports-wall-difference](../hygiene/bench-reweight-reports-wall-difference.md)).
Check the M3 rows by CPU before bisecting. If reweighting's CPU is unchanged
there too, this item merges into
[generate-wall-regression-on-pp-llj](generate-wall-regression-on-pp-llj.md).

