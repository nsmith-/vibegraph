---
type: Backlog Item
title: "The helicity sum evaluates both members of C-parity pairs that are exactly equal"
description: "Where the C-parity flip is exact, pairs of helicity rows give equal |M|². A prototype halving the sum measured 1.28–1.73× on gg_to_ttx, gg_to_gg and uux_to_uux. Not exact on gg→tt̄gg with widths."
area: performance
state: open
priority: low
closes_when: "Pairing applies only where a structural argument (not a numeric scan) proves the flip exact for the process, with a test that fails when a width or coupling breaks it; |M|² unchanged within the oracle tolerance on the MG suite; the paired rows are re-timed."
blocked_by: []
opened: 2026-12-09
tags: [helicity, symmetry, evaluator, performance]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
Found in the MadGraph7 SIMD benchmark ([SIMD speedups vs MadGraph7](../../performance/simd-speedup-vs-madgraph7.md), 2026-12-09).

**What MadGraph7 does.** It pairs helicity rows under C-parity after a numeric
scan, and computes one row of each pair. With its default
`zerowidth_external=True` the internal top width is zero. The pairing is then
exact on gg→tt̄gg, and only 32 of its 64 helicity rows are computed.

**What we measured.** A vibegraph prototype measured 1.28–1.73× on gg_to_ttx,
gg_to_gg and uux_to_uux. With widths kept (vibegraph's convention, and
MadGraph 3.x's), the pairs on gg→tt̄gg differ by 7e-4. So a numeric scan would
accept an inexact pairing on a nearby process.

The validation rules here require the exactness to be proven from the
amplitude's structure, with a test that would fail if it were false.
