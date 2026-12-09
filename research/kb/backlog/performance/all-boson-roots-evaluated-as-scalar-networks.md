---
type: Backlog Item
title: "Amplitudes rooted at a triple-gluon vertex are closed as scalar networks, not as one current · leg dot product"
description: "On gg→tt̄gg, 23 040 of 68 299 instructions are (J·J)(p·J) products from roots at triple-gluon vertices. A fermion-vertex rooting probe measured 1.26× scalar and 1.43× at 4 lanes."
area: performance
state: open
priority: medium
closes_when: "All-boson roots are closed as J_c · V(J_a, J_b) with the current shared across helicities and diagrams, covering gg→gg as well; |M|² matches the amplitude oracle and the rooting-soundness harness passes; eval_strategies is re-timed on gg_to_ttxgg, gg_to_gg and gg_to_ttxg."
blocked_by: []
opened: 2026-12-09
tags: [evaluator, rooting, helicity-recycling, qcd, simd]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
Found in the MadGraph7 SIMD benchmark ([SIMD speedups vs MadGraph7](../../performance/simd-speedup-vs-madgraph7.md), 2026-12-09, Emerald Rapids).

**The census.** `canonical_root` closes many gg→tt̄gg diagrams at an internal
triple-gluon vertex, where each one is a network of three dot-product products.
MadGraph7 instead closes every amplitude as one dot product with a shared
off-shell current, with the coupling inside the current. This is the "partial
amplitude factors" level of helicity recycling.

**The probe.** A test-only override roots each diagram at a fermion vertex
(`scripts/mg7_simd_bench/rooting_probe.patch`). Medians of 7 interleaved
rounds, |M|² agreeing to 7e-15:

| row | instructions | scalar | lanes4 | lanes8 (v3) |
|---|---|---|---|---|
| gg_to_ttxgg | 68.3k → 48.9k | 1.26× | 1.43× | 1.30× |
| gg_to_ttxg | | 1.07× | | |
| gg_to_ttx | | no change | | |

The probe is not a design. A fermion-vertex rule can't apply to gg→gg, which
has no fermion vertex. The design must re-check `canonical_root`'s
cross-diagram CSE argument ([diagram rooting](../../performance/diagram-rooting.md)).
