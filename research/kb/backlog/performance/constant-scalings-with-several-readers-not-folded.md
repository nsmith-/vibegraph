---
type: Backlog Item
title: "Constant scalings read by two or three sums stay as instructions: the folding passes take single-reader products only"
description: "On gg→tt̄gg, 21 312 instructions are constant scalings whose result feeds 2–3 colour sums; after re-rooting they are 44% of the program. Estimated (not measured) 1.2–1.3× more."
area: performance
state: open
priority: medium
closes_when: "A constant scaling with several readers is distributed into each reader's AddScaled weight, |M|² bitwise or within the oracle tolerance, and gg_to_ttxgg's instruction count and eval_strategies time are measured before and after."
blocked_by: []
opened: 2026-12-09
tags: [evaluator, constants, colour, simd]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
Found in the MadGraph7 SIMD benchmark ([SIMD speedups vs MadGraph7](../../performance/simd-speedup-vs-madgraph7.md), 2026-12-09).
`collect_constant_factors` and `fuse_scaled_sums` fold a constant into its
consumer only when the scaled value has one reader. On gg→tt̄gg, 21 312 of the
68 299 instructions are constant scalings whose result has 2–3 readers, mostly
colour sums. Once [all-boson roots](all-boson-roots-evaluated-as-scalar-networks.md)
are re-rooted, these are 44% of the program.

The estimate, with no measurement behind it: another 1.2–1.3×, taking scalar
gg→tt̄gg to about 170 µs. MadGraph7 takes 128.7 µs there with widths kept.
Folding into several weights changes rounding, so the tolerance must be set
from the measured difference.
