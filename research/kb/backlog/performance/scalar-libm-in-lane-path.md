---
type: Backlog Item
title: "Lane-batched code calls scalar libm once per lane"
description: "At --lanes 4, log, log1p, pow, exp and expm1 inside lane code run once per lane through glibc: 11.5% of t > b e+ ve's VEGAS instructions (log1p), 5–6% of e+ e- > mu+ mu- and Drell–Yan (cuts' log)."
area: performance
state: open
priority: medium
closes_when: "Every libm call site on the lane path in the table below evaluates its pack with a vector routine, or is recorded as not worth it from a measurement; each changed site has a lane-vs-scalar test with a tolerance set at the routine's measured error, and VEGAS ns/eval at --lanes 4 is re-measured on the affected rows."
blocked_by: []
opened: 2026-12-09
tags: [lanes, simd, libm, cuts, phase-space, pdf]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
Sprint N's close-out profiles (main 13242fd, release-debug at x86-64-v3 with
frame pointers) found these scalar calls inside lane code, as exact callgrind
call counts at `--lanes 4`:

| site | row | calls | Ir share of the VEGAS phase |
|---|---|---|---|
| `diagram_channel::shaped_split::<LaneField<4>>` → log1p | t > b e+ ve | 12 per point | 11.5% |
| `Cuts::pass_own::<LaneField<4>>` → log | e+ e- > mu+ mu- | 4 per point | 5.2% |
| `Cuts::pass_own` → log, lane plus refill candidates | dy_mmll | 6.38M + 2.88M | 5.6% |
| proton x and τ draw, inlined in `value_lanes::<4>` → pow, exp, log | dy_mmll | 2, 2, 1 per lane slot | 3.7% |
| `diagram_channel::sample_branch::<LaneField<4>>` → exp, expm1 | t > b e+ ve | 1 each per point | 1.8% |
| `pdf::interp::Band::locate::<LaneField<4>>` → log | dy_mmll | 1.47M | 0.9% |

The other proton rows make the same x and τ draw calls (zj 54M, jj 27M,
llj_dyn 42M, llj_mlm 70M, ttx 14M Ir). In time, perf on vg-validator put log
at 4.0% of e+ e- > mu+ mu- at N = 4, and log 3.9% plus pow 1.8% of
Drell–Yan. S2's callgrind (#332) shows the lane PDF lookup's extra cost is
mostly its knot gathers, not the `Band::locate` log: libm is 4–10% of the
lane read's excess on the clustered rows
([gathers](pdf-read-not-vectorised-across-flavors.md)).

Per AGENTS.md, use an existing vector-math crate rather than writing these
routines. Their last-ulp results may differ from glibc's, so the lane-vs-scalar
gates on these sites move from bitwise to a tolerance at the routine's
measured error.

Sources: core's and chain's close-out callgrind tables; vg-validator's perf
breakdown, `nsmith-/vibegraph-valdb` `steering/c4iii-lanes` @ 40afbe9.
