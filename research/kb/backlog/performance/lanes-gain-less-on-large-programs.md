---
type: Backlog Item
title: "Four lanes gain only 2.05× on gg→tt̄gg against 2.6–3.2× on smaller programs"
description: "eval_strategies at x86-64-v3: lanes4 over forward is 2.05× on gg_to_ttxgg and 2.6–3.2× on the other nine rows. Its 508 KiB arena is the suspect; untested."
area: performance
state: open
priority: low
closes_when: "After the all-boson-root and multi-reader-constant items, gg_to_ttxgg's lanes4 gain is re-measured; if it is still below 2.6×, the cause (arena size against cache, or another) is measured and fixed or recorded."
blocked_by: [all-boson-roots-evaluated-as-scalar-networks, constant-scalings-with-several-readers-not-folded]
opened: 2026-12-09
tags: [lanes, simd, cache, evaluator]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
Found in the MadGraph7 SIMD benchmark ([SIMD speedups vs MadGraph7](../../performance/simd-speedup-vs-madgraph7.md), 2026-12-09, Emerald Rapids, one
core). gg→tt̄gg's lane arena is 508 KiB. That would explain the shortfall if
the working set falls out of L2 at four lanes, but nobody has tested it. Both
blocking items shrink the program, so measure after them.
