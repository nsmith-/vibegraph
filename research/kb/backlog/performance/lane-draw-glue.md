---
type: Backlog Item
title: "The lane VEGAS draw and pack loops cost more per point than the scalar draw"
description: "At --lanes 4 the iteration's own work (stage 1) uses 15–30% more instructions than at N = 1 on every row, and driver plus lane glue is 15–29% of the time on the fastest rows (e+ e- > mu+ mu- 28.9%)."
area: performance
state: open
priority: low
closes_when: "Stage 1's instructions per VEGAS point at --lanes 4 are no more than at --lanes 1 on dy_mmll and ee_mumu, or a measurement records what remains and why; grids stay byte-identical across N."
blocked_by: []
opened: 2026-12-09
tags: [lanes, simd, vegas, driver]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
On main 13242fd the lane draw and push are inlined into the waves closure at
N = 4. On dy_mmll, core's callgrind read of stage 1 by inlined source, N = 1 →
N = 4: `core::iter::adapters::zip` 52.7M → 102.3M Ir, unsigned-integer ops
0 → 24.5M, `lanewise.rs` 70.4M → 76.8M, `vegas.rs` 98.9M → 84.6M. That is
about 115 instructions per point more, likely the per-lane bin-index work.

In time (perf, vg-validator), the combined driver and root self time ("1+11")
at N = 4 is e+ e- > mu+ mu- 28.9% (waves closure 9.8%, `value_lanes::<4>`
self 9.5%), Drell–Yan 23.5%, t > b e+ ve 16.8%, Z + jet 15.3%. Part of
`value_lanes::<4>`'s self time is pack loops, copies and `Vec` work inlined
from `proton/lanes.rs`; the scalar libm part is filed separately in
scalar-libm-in-lane-path.
