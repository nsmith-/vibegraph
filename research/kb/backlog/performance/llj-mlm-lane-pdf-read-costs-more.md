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
Sprint N's close-out profile put Drell–Yan at 1.32× and pointed at
`Band::locate`'s log; that log is a vector routine since #336. Attributed by speed on #332's callgrind (jj, one lane `xfx_all` = 26 000 Ir for
4 points against 4 340 for one scalar read): `Band::x_cubic` is 161.8M, of
which the knot-fetch closure is 125.3M (1.57M calls × 80 Ir); `LaneField::gather`
does four bounds-checked scalar loads per fetch and recomputes the flat index
per flavor; `Band::locate` with both logs is 10.8M. On llj_mlm, packs with any
lane outside the grid also run `extrap` for every flavor (`xfx_q2`, 30 016
calls, 101.5M). In time on x86, S2 ran 3.3–16.9% slower at `--lanes 4`.
Flavour vectorisation (#345) replaced the per-lane gather: a lane pack now
reads each lane's point with one vectorised all-flavor pass, and the
all-flavor PDF read is 55–62% fewer Ir. x86 VEGAS ns/eval at `--lanes 4`
fell 6–37% on the clustered rows. Whether any lane read still costs more
than four scalar reads is unmeasured since.
