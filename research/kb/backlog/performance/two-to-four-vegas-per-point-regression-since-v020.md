---
type: Backlog Item
title: "u d > e+ e- u d costs about 10% more per VEGAS point than at v0.2.0, outside the matrix element"
description: "On the M3 Max at --lanes 1, identical draws take 5117–5208 ns/eval at v0.4.0 and v0.3.0 against 4652–4661 at v0.2.0; eval_m2 alone got faster (3406 to 3310 ns). Not bisected."
area: performance
state: open
priority: low
closes_when: "The change that added the cost is found by bisection between v0.2.0 and v0.3.0, then the cost is removed or the item records why it stays, with VEGAS ns/eval on u d > e+ e- u d at --lanes 1 on aarch64-darwin and on x86."
blocked_by: []
opened: 2026-12-09
tags: [regression, vegas, phase-space, macos, two-to-four]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
Found by the M3 Max session while re-measuring the README's performance
column at v0.4.0 (2026-12-09). The run is `integrate --target-rel 0.001 -j 1`
at seed 20260719, interleaved in one sitting. The draws are bit-identical
across versions: the same 35 iterations, with the same values per iteration.

| version | CPU (s) | VEGAS ns/eval |
|---|---|---|
| v0.2.0 | 20.79, 20.68 | 4661, 4652 |
| v0.2.4 | 21.81 | 4951 (load 4.1–4.4, above the gate: soft) |
| v0.3.0 | 23.50 | 5121 |
| v0.4.0 | 23.34, 23.37 | 5117, 5208 |

The matrix element alone got faster over the same span (`eval_m2` bench 3406 →
3310 ns), so the added cost is in phase space, the density sum or the VEGAS
bookkeeping. It was in place by v0.3.0, and perhaps partly by v0.2.4.

On x86, the v0.4.0 release notes put this row at 1.03× v0.3.0 at `--lanes 1`
(within noise), so the step is before v0.3.0 there too, if it exists on x86.
The row still reads 0.30× MadEvent on the M3 (0.26× at v0.2.0).
