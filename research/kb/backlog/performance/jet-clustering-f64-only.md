---
type: Backlog Item
title: Jet clustering is f64-only and cannot run lane-parallel
description: "The kT clustering behind dynamic scales and MLM (coupling/cluster) is f64 with data-dependent branches and merge order, so a lane batch must drop to scalar at every clustered event."
area: performance
state: open
priority: low
closes_when: "The clustering in coupling/cluster is generic over F: Real using the lane-mask extension, with a lane-vs-scalar test showing identical scales and merge histories per lane on the clustered rows, and byte-identical output at F = f64; or a measurement records that clustering is too small a share of per-event time to be worth it."
blocked_by: []
opened: 2026-10-17
tags: [simd, lanes, clustering, scales, mlm, real-trait, user-requested]
generated: {by: claude-code/claude-opus-5-5, at: 2026-10-17}
---
The user asked (2026-10-17) for jet clustering to be parallelisable on the
same footing as the matrix element and the sampler.

`coupling/cluster` (`kt.rs`, `setclscales.rs`, `rewgt.rs`; ~5000 lines) takes
`[f64; 4]`/`[f64; 5]` momenta and returns `f64` scales. Its hot path is
branchy: `dj`/`djb` pick a measure by flavour and mass (`kt.rs:238-290`), each
step takes the smallest pair distance, and the merge order — so the number of
steps and which particles survive — differs event by event. That divergence is
the core design problem; a lane mask alone does not make it vectorise.

**Measured in sprint N (2026-12-07, `vg-sprint-N-core`).** Clustering was
the largest per-point cost on the clustered rows (callgrind Ir inside
`value_in_channel`): 82% `ttx_decay_chain_dyn`, 71% `llj_mlm_merged`, 46%
`llj_dyn`, 33% `jj_default`. Two scalar passes, byte-identical at `f64`, cut the
bookkeeping: P5a (dense tables, channel bitsets, scratch reuse) took those to
57%, 51%, 30% and 23%, and P5c continues with the remaining allocations and
pair-measure reuse. Of what was left after P5a, only the distance arithmetic
(2.4–5.7% of a row) would vectorise. Pair search, admissibility sets, the
scale tree and history building are per-lane data-dependent. A lane port
would save only about 1.5–3.5% of a row, so the user declined it for sprint N.
Clustering runs per-lane scalar behind C4's gather, and this item stays open.

**What is left:** an algorithmic reduction rather than a layout one. The
largest candidate is
[jet-memo-rebuilt-per-point](../validation/jet-memo-rebuilt-per-point.md):
every point clusters at least twice, and up to half the cost may be
redundant. A lane port is worth revisiting only if the arithmetic's share
grows after that.

Related: [per-point-chain-f64-only](../../performance/per-point-chain-audit.md) (the rest of
the per-point chain), [SIMD lane evaluation](../../performance/simd-lane-evaluation.md) (the
lane-batched integration clustering runs inside).
