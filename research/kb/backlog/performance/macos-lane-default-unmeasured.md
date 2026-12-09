---
type: Backlog Item
title: "The Intel macOS release asset runs scalar because its lane ratio was never measured"
description: "The Linux and Apple Silicon assets default to --lanes 4. The x86_64-apple-darwin asset stays at N = 1: no lane-ratio measurement exists for Intel macOS."
area: performance
state: open
priority: low
closes_when: "VEGAS-phase ns/eval at --lanes 1 and 4 is measured on Intel macOS, on at least dy_mmll, zj, llj_mlm and ee_mumu, with sprint N's C4 (iii) protocol, and the x86_64-apple-darwin leg's default is set from it."
blocked_by: []
opened: 2026-12-09
tags: [lanes, simd, release, macos, x86_64]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
Decided by the user on 2026-12-09, at sprint N's close: unmeasured targets ship
scalar. `--lanes 4` remains available on macOS.

The Linux measurements and protocol are in `nsmith-/vibegraph-valdb`, branch
`steering/c4iii-lanes` (e4c6d1c). On x86-64-v3 the ratio at N = 4 is
0.46–0.96×, and 0.61–0.98× on baseline x86-64. Apple Silicon's 128-bit NEON
holds two doubles, so N = 4 is two instructions per operation there, as on
baseline x86-64. The baseline numbers are only a guide, not a measurement of
Apple Silicon.

Apple Silicon was measured on the M3 Max on 2026-12-09 (geometric mean of
N = 4 over N = 1: 0.887 on the asset, over ten rows), and #311 set that leg's
default to 4. The tables are in [lane throughput](../../performance/lane-throughput.md).
