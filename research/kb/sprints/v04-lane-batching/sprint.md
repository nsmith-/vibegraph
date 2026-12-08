---
type: Sprint
title: "Sprint N: lane-batched integration to production, v0.4.0"
description: "The lane mask trait, the sampler seam, a lane-generic per-point chain (αs, cuts, PDF, clustering) and the batched integrate driver on the x86-64-v3 asset, tagged as v0.4.0."
status: stable
active: false
tags: [v0.4, simd, lanes, real-trait, sampler, performance, sprint-n]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-05}
sources:
  - {id: split, resource: "../../decisions/v03-branch-after-v023.md", title: "The v0.3 line splits from main at the v0.2.3 tag"}
  - {id: trait, resource: "../../performance/lane-scalar-trait.md", title: "Per-lane decisions in the scalar trait (draft)"}
  - {id: lanes, resource: "../../performance/simd-lane-evaluation.md", title: "Lane-batched evaluation of eval_m2"}
  - {id: m, resource: "../v03-wide-split-sampling/closeout.md", title: "Sprint M record"}
---
## Goal and scope

v0.3.0 is tagged at 36c42ab2. The user set this sprint's scope on 2026-12-05:
lane batching through production, the work sprint M left out. At the end,
`integrate` runs lane-batched end to end on the x86-64-v3 release asset at
N = 4, and v0.4.0 is tagged.

Claimed items: `real-has-no-lane-masks-or-bin-search`,
`sampler-hardwired-to-vegas-grid`, `sampler-draw-not-lane-generic`,
`per-point-chain-f64-only`, `lane-eval-shares-one-alpha-s`,
`per-point-branches-f64-only`, `pdf-lookup-f64-only`,
`jet-clustering-f64-only` (released on 2026-12-07; see P5),
`lane-batching-not-in-production`.

Out of scope:
- Step 2 of the trait staging (fold the companion trait into `Real` and drop
  `Float`, `PartialOrd`, `NumCast`). It is filed for after v0.4.0, unless a
  session shows it is cheaper inside its own PR.
- `artifact-has-no-sampler-kind`. It joins only if the driver needs it, on
  `vg-planner`'s approval.
- Other samplers (FOAM, VEGAS+, flows) built on the seam.

## Design decisions in force

From [the trait draft](../../performance/lane-scalar-trait.md):
- Option 3 is the target: comparisons return masks.
- Staging B: a companion trait first.
- `Num` and `num_complex` are kept, and `==` on `LaneField` is
  uniform-or-panic.
- Clustering narrows graphs with a per-lane bitset.

The user settled the two open questions on 2026-12-05:
- **`Mask::uniform()` in release builds** takes lane 0's answer at no cost.
  Debug builds and tests assert that every lane agrees.
- **Per-lane index type** (`[u32; N]` or `usize` lanes) is measured in C1.
  C1's report gives the cost of both on the VEGAS draw and the PDF lookup
  before choosing.

C1 records both decisions in the draft, and promotes it to stable.

## Contract

- **At `F = f64` every PR except C4 is a byte-identity refactor.**
  - The checks are `grid.bin.zst` at `-j 1` and `-j 4`, a fixed-seed
    `generate` LHE, and an empty `pixi run --skip-deps validate` report diff.
  - The no-change claim rules apply
    ([no-change claims](../../validation/no-change-claims.md)).
  - Banked σ lines stay bit for bit.
- **Each lane port has a lane-vs-scalar test from the same inputs.** It
  compares per lane: values, masks, bin indices and pass/fail. Use bit
  equality only where the operation is exact. Otherwise set the tolerance
  from the measured difference, never ulp-exact.
- **C4 alone may move σ.** Its gate has two levels:
  - per point: lane and scalar weights from the same draws;
  - σ: lanes4 against scalar over ≥5 seeds (unweighted mean, spread, seed
    χ²/dof) on every banked row, clustered and MLM rows included.
  - Banked lines it moves are re-recorded in the same PR, with old and new
    values.

## Sessions

Two sprint sessions, both performance-dev on Opus, and the validator:

- **`vg-sprint-N-core`**: C1–C4, the trait, the sampler and the driver; and,
  since 2026-12-06, P4 and P5.
- **`vg-sprint-N-chain`**: P1–P3, the per-point chain.
- **`vg-validator`**: the timing re-measurements on its x86 host, C4's
  multi-seed σ gate, and anything over ~20 min per seed or 8 GB. Requests go
  to `vg-planner`, naming branch, head SHA, rows, seeds and the expected
  answer. The user approves batch time.

The user moved P4 and P5 from chain to core on 2026-12-06, after C3 merged,
so that core works on them while chain does P3. P3 was split into P3a (cuts),
P3b (couplings, scales and flux) and P3c (the phase-space draw), three PRs that
share one item; only P3c deletes it.

Every PR is based on the latest `main`, and none is stacked. When a PR needs
another that has not merged, it waits. `vg-planner` merges on green CI and
tells both sessions.

| Wave | core | chain |
|---|---|---|
| 1 | C1, then C2 | P1, then P2 |
| 2 | C3 (after C1, C2); then P4, P5 (after C1) | P3a, P3b, P3c (after C1, P1) |
| 3 | C4 (after everything) | review C4's chain stages; fix what it finds |

## Core PRs (vg-sprint-N-core)

### C1: the mask vocabulary (`sprintn-lane-masks`)

Item: `real-has-no-lane-masks-or-bin-search`.

- **The companion trait** is implemented for `f64` and `LaneField<N>`. It
  holds:
  - masks, with `any`, `all` and `uniform`;
  - `select`;
  - per-lane `floor_index`, `gather` and `from_index`;
  - an order-preserving scatter-add.
- **Debug checks on `LaneField`:** its `PartialOrd`, `PartialEq` and
  `ToPrimitive` panic on lane disagreement in debug builds.
- **The index-type measurement** comes first, as above.
- **The design concept** specifies how VEGAS refine is vectorised over bins
  in `f64` (damping, smoothing, edge rebuild, `bound_bin_width`), and goes
  from draft to stable.
- **Tests** pin both implementors.
- **No call site changes behaviour.** At `f64` every method is the scalar
  operation.

### C2: the sampler seam (`sprintn-sampler-seam`)

Item: `sampler-hardwired-to-vegas-grid`. It is independent of C1, and its
signatures are generic over `F: Real` but implemented at `f64` only.
- It follows the item's `closes_when` and its "what to build" section.
- It switches to `u64_to_uniform`, pinned equal on every draw.
- It adds a uniform non-adapting implementor.
- It closes on byte identity.

### C3: the lane draw (`sprintn-lane-draw`)

Item: `sampler-draw-not-lane-generic`. It needs C1 and C2.
- `VegasGrid` and the uniform sampler draw and accumulate at `LaneField<N>`.
- Refine is vectorised over bins in `f64` as C1's concept says.
- At `f64` the accumulation runs in point order, so the grid bytes do not
  move.

### C4: the batched driver (`sprintn-lane-driver`)

Item: `lane-batching-not-in-production`. It needs everything else.
- **Before the adoption decision**, `vg-validator` re-measures lane ratios on
  the current program: lanes2, lanes4 and lanes8 against scalar, at
  x86-64-v3 and at baseline x86-64. The item's table predates constant
  collection and `mul_add_fast`.
- **The driver** batches the sampler draw, map, cuts, scales and clustering,
  αs, PDFs, matrix element and weight. A stage that an item recorded as
  scalar-by-gather stays scalar.
- **Release build:** the x86-64-v3 asset uses N = 4. The PR records whether
  the baseline asset batches, with the measurement behind it.
- **`generate`'s** per-accepted-event work stays scalar.
- **The gate** is in the Contract above.

**As split, 2026-12-08.** C4 lands in six PRs:
- **(i)**, `vg-sprint-N-core`, PR 285, merged: the integrand seam and lane groups in the VEGAS iteration; `--lanes`, recorded in the result line only.
- **(ii-a)**, core: grid format 29 records N; a lane `MultiChannel` for the run's N. The proton integrand's draw, map, cuts, density sweep and the shared-scale route are lane-batched. The clustered route's term and shares run per lane behind a scalar gather.
- **(ii-a2)**, core, decided by the user on 2026-12-08: refill. The lanes seam splits into a cut stage on packs and a post-cut stage on packs of passing points only, so lanes stop paying for points that failed the cuts. (ii-a) cost dy_mmll +33% at N = 4. Values are pushed in point order; bytes at N = 1 are identical to (ii-a)'s.
- **(ii-b)**, core: the clustered route's matrix element batched per drawn group, with AMP2 per lane for the configuration draw and shares. Bytes at N = 1 are identical to (ii-a)'s.
- **(ii-c)**, `vg-sprint-N-chain`, after (ii-a2), in parallel with (ii-b): the fixed-beam (e+e−) integrand's lane path. The capstone's "every banked row" includes it.
- **(iii)**: the validator's lane-ratio re-measure, the ≥5-seed σ gate and the release-asset default.

Each of (ii-a)–(ii-c) gates per lane bitwise against scalar. A site that cannot be bitwise is listed to the planner before gating.

## Chain PRs (vg-sprint-N-chain; P4 and P5 moved to core)

### P1: the per-point audit (`sprintn-chain-audit`)

Item: `per-point-chain-f64-only`.
- **The audit** lists every `f64`-only function on the per-point chain, the
  map's construction included. Each goes in one of three classes:
  - `f64` by necessity;
  - `f64` by default, straight-line;
  - `f64` by default, branching on a value.
- **The audit lives in a kb concept.** P3 and C4 work from its list.
- **The straight-line class** becomes generic in `F: Real`, byte-identical at
  `f64`.

### P2: per-lane αs (`sprintn-lane-alphas`)

Item: `lane-eval-shares-one-alpha-s`. The lane evaluation takes a per-lane
αs, with the coupling scaling fused into the constant loads. It matches
per-point scalar evaluation.

### P3: cuts and branchy code (`sprintn-lane-cuts`)

Item: `per-point-branches-f64-only`. It needs C1 and P1.
- Every function in P1's branching class moves onto masks, cuts first.
- Each moved function gets a lane-vs-scalar test.
- An early exit fires when every lane fails.

### P4: PDF lookup (`sprintn-lane-pdf`)

Item: `pdf-lookup-f64-only`. It needs C1.
- `xfx_q2` and the αs knot lookup are generic, using the bin search and
  select from C1.
- The tests cover subgrid boundaries and both extrapolation branches.

### P5: clustering (`sprintn-lane-clustering`)

Item: `jet-clustering-f64-only`. It needs C1.
- **Either:** clustering goes generic with a per-lane graph bitset, and per
  lane it gives the same scales and merge histories as scalar on the
  clustered rows.
- **Or:** a measurement shows clustering is too small a share of per-event
  time to be worth porting. The PR then records the scalar gather that C4
  uses.

**As decided, 2026-12-07.** Core measured clustering as the largest per-point
cost on the clustered rows. The user set a 5% close threshold, approved P5a, a
scalar data-structure pass, and then, on core's breakdown after P5a, declined
the lane port: only the distance arithmetic (2.4–5.7% of a row) would
vectorise. P5 became:
- **P5a** (`sprintn-cluster-tables`) and **P5c**: scalar passes, byte-identical
  at `f64`, under the item without closing it;
- no P5b. Clustering runs per-lane scalar behind C4's gather.

`jet-clustering-f64-only` leaves the sprint's claims and stays open past
v0.4.0. The capstone no longer lists it in `blocked_by`.

## Exit criteria

- Every claimed item's `closes_when` holds, with its oracle measured on the
  PR head.
- Every PR before C4 is byte-identical at `f64`, and its description holds
  the evidence.
- C4's σ gate passes on every banked row. The v3 asset batches at N = 4, and
  the baseline decision is recorded.
- A close-out record and v0.4.0 release notes merge, then `vg-validator` tags
  v0.4.0 on `main`.
