---
type: Backlog Item
title: "The PDF read is vectorised across points, gathering each knot, instead of across flavors at one point"
description: "A 4-lane xfx_all costs 26 000 Ir for 4 points against 4 340 for one scalar read, mostly knot gathers. Flavors are contiguous per knot, so lanes over flavors would load each knot once."
area: performance
state: open
priority: high
closes_when: "One point's xfx_all reads each knot's flavors with vector loads (no per-lane gather), its values within the stated tolerance of today's scalar read, with Ir and VEGAS ns/eval at --lanes 1 and 4 re-measured on x86 on Drell–Yan and the four clustered rows; or a measurement records why not."
blocked_by: []
opened: 2026-12-11
tags: [pdf, lhapdf, simd, lanes, cost]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-11}
sources:
  - {id: s2, resource: "https://github.com/nsmith-/vibegraph/pull/332", title: "S2, closed as a measurement"}
  - {id: llj, resource: "llj-mlm-lane-pdf-read-costs-more.md", title: "The lane PDF read's cost"}
---
Found by `vg-sprint-O-speed` from S2's callgrind (#332, jj_default,
`--lanes 4`). Packing four points into one read costs more than four scalar
reads: the lane read gathers every knot per lane (`LaneField::gather` is four
bounds-checked scalar loads), and `Band::x_cubic`'s knot fetch is 125.3M of
its 161.8M Ir. On x86, S2 made the clustered rows 3.3–16.9% slower at
`--lanes 4`.

The grid stores the flavor index fastest, so one knot's flavors are
contiguous. With lanes over flavors at one point, each knot fetch becomes a
vector load, and the cell geometry (`dlogx`, `tlogx`, edge masks) becomes
shared scalars. That speeds up every read, scalar routes included, so packing
points (S2's approach) would not be needed.

A smaller step inside today's design: compute the (ix, iq) base index once per
Q² knot, add the flavor offset per flavor, and force the gather inline.
