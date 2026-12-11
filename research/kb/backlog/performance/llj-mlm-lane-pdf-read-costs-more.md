---
type: Backlog Item
title: "A 4-lane PDF read retires 1.5–1.9× the instructions of four scalar reads, worst on llj_mlm"
description: "In S2's callgrind the packed read cost 1.52× four scalar reads on jj, llj_dyn and ttx, and 1.94× on llj_mlm, with packs about 3.96 of 4 full. The llj_mlm excess is undiagnosed."
area: performance
state: open
priority: medium
closes_when: "The lane read's extra instructions are attributed per stage (locate, interpolation, padding, band or grid edges), the llj_mlm excess explained, and the lane read measured in time against four scalar reads at --lanes 4 on the four clustered rows."
blocked_by: []
opened: 2026-12-11
tags: [pdf, lanes, simd, cost]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-11}
---
Found by `vg-sprint-O-speed` in S2 (branch `sprinto-clustered-pdf-packs`),
from exact call-edge Ir into the PDF reads (`--lanes 4`, 4000 × 4, `-j 1`,
release-debug x86-64-v3, cloud):

| row | scalar reads replaced | lane / scalar Ir per point |
|---|---|---|
| jj_default | 27 724 | 1.52× |
| llj_dyn | 27 332 | 1.52× |
| ttx_decay_chain_dyn | 30 368 | 1.52× |
| llj_mlm | 47 490 | 1.94× |

Padding is not the cost: packs fill to about 3.96 of 4 lanes.
[scalar-libm-in-lane-path](scalar-libm-in-lane-path.md) records 1.32× on
Drell–Yan and points at `Band::locate`'s log, which runs per lane through
glibc. For llj_mlm, speed suspects more packs straddle band or grid edges;
unmeasured. Ir cannot decide a lane question, so the result in time is what
counts.
