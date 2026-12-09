---
type: Sprint Record
title: "Sprint N: v0.4.0, lane-batched integration"
description: "integrate evaluates four points per LaneField<4> pack through the whole per-point chain, bit-identical in σ to one point at a time; the Linux release assets default to it. Clustering stays scalar, rewritten twice."
closed: 2026-12-08
status: stable
tags: [release, v0.4.0, simd, lanes, clustering, sprint-n, sprint-record]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-08}
sources:
  - {id: plan, resource: "sprint.md", title: "Sprint N plan"}
  - {id: trait, resource: "../../performance/lane-scalar-trait.md", title: "Per-lane decisions in the scalar trait"}
  - {id: lanes, resource: "../../performance/simd-lane-evaluation.md", title: "Lane-batched evaluation of eval_m2"}
  - {id: audit, resource: "../../performance/per-point-chain-audit.md", title: "Per-point chain audit"}
---
Two sprint sessions did the work, `vg-sprint-N-core` (C1–C4, P4, P5) and
`vg-sprint-N-chain` (P1–P3, C4 ii-c). `vg-validator` ran the C4 (iii) lane-ratio
re-measure and the five-seed σ gate on its Ice Lake virtual machine, with the
user's approval of the batch time. The planner filed findings and merged on
green CI.

## What landed

| PR | Squash | Session | What it established |
|---|---|---|---|
| #265 | f451d8a5 | core | `integrate` stores no maxima for a signed-interference card and writes the grid, fixing a v0.3.0 regression. |
| #267 | 37c5da0c | C1 | The `Lanewise` mask vocabulary on `f64` and `LaneField<N>`; `Mask::uniform()` takes lane 0 in release and asserts agreement in debug. |
| #268 | dd06bd3e | P1 | The per-point chain audit in a kb concept; its straight-line class generic in `F`. |
| #270 | 5d4a9f72 | C2 | Sampler traits between the VEGAS grid and the integrators, and a uniform non-adapting implementor. |
| #272 | 19089145 | P2 | Per-lane αs in lane-batched evaluation. |
| #274 | a874b226 | C3 | A lane-generic VEGAS draw and a refine vectorised over bins. |
| #275 | 6e358e6c | P3a | Cuts on lane masks; `select_with`. |
| #277 | f7df2a34 | P4 | PDF and αs lookups generic over the scalar; the scalar PDF total fell 12.6% on `p p > l+ l- j`. |
| #278 | 574376ed | P3b | Couplings, scales and flux on lane values. |
| #279 | a9ee501e | P5a | Clustering: dense merge tables, channel bitsets, reused scratch. VEGAS wall per point −18% to −55% on the clustered rows. |
| #282 | 5e71dfa4 | P5c | Clustering keeps final-state pair measures across steps: a further 7–15% of instructions. |
| #284 | 0249e76a | P3c | The phase-space draw generic over lane packs. |
| #285 | da643d5b | C4 (i) | Lane groups in the VEGAS iteration; `--lanes`, recorded in the result line. |
| #287 | 9988e5ef | C4 (ii-a) | The proton lane path; artifact format 29 records the width. |
| #290 | 33a38c3a | C4 (ii-a2) | Refill: a cut stage on packs, then the post-cut stages on packs of passing points only. |
| #293 | 64a20f10 | C4 (ii-b) | The clustered route's matrix element batched per drawn flavour group. |
| #292 | 145b02ef | C4 (ii-c) | The fixed-beam (e+e−) lane path. |
| #295 | 13242fd5 | C4 (iii) | Both Linux release assets default to `--lanes 4`; widths 1 and 4 only. |

Every PR before C4 was byte-identical at `f64`. Each C4 layer gated per lane
bitwise against the scalar evaluation of the same point, at widths 2, 4 and 8.

## How C4 (iii) was decided

The validator measured the VEGAS phase's time per point at `--lanes 4` against
`--lanes 1` on ten banked rows, at x86-64-v3 (musl and glibc) and baseline
x86-64. The table is in the [v0.4.0 notes](../../../../docs/release-notes/v0.4.0.md).
Unclustered rows read 0.46–0.54× at v3, Drell–Yan 0.76–0.78×, and the rows
whose time goes to scalar clustering 0.84–0.96×. Baseline gains everywhere,
0.61–0.98×. musl matches glibc within 0.02 except `e+ e- > mu+ mu-`
(0.512 against 0.487).

The σ gate: five seeds a side on all ten rows, 50 of 50 seed pairs
bit-identical in σ and its error. The N = 4 grid equals the N = 1 grid but for
the lane field.

The user's rulings on 2026-12-08:
- `--lanes 4` is the default on both Linux assets, baseline and v3.
- Widths are 1 and 4 only. Width 8 pays only with AVX-512, which no asset
  targets; the binary is 4–5% smaller without the other widths.
- macOS stays at 1 until it is measured (`macos-lane-default-unmeasured`).

## How the reading changed

- **Ir against wall.** Callgrind's instruction counts track wall time poorly
  across lane widths: a lane op is one instruction for four points. Width
  decisions were read from wall time on the validator's host; callgrind served
  stage attribution at a fixed width.
- **Toggle-collect follows inlining.** A `--toggle-collect` on a function the
  compiler inlined miscounted a stage seven-fold. Stage attribution moved to
  `scripts/callgrind_stages.py`, which reads frames by file and function
  (`callgrind-toggle-follows-inlining`).
- **Per-call scaling against a partial root** put llj_mlm's proposal
  clustering at 30% of the VEGAS phase. The stage tool reads 23%, with the
  term's clustering at 26% (`clustered-points-cluster-twice`).
- **A small cost budget distorts width comparisons.** At 600 × 2 a row's
  padding and fixed costs dominate; width comparisons were rerun at the row's
  real budget.
- **Refill** was not in the plan. (ii-a) cost Drell–Yan +33% at N = 4, because
  lanes paid for points the cuts had rejected. The user split it into its own
  PR before (ii-b).

## What it leaves

- `jet-clustering-f64-only` stays open past v0.4.0: clustering runs per lane in
  point order, and is now the largest cost on clustered rows.
  `clustered-points-cluster-twice` records that each clustered point clusters
  twice.
- `generate-trials-scalar`: `generate` evaluates one trial at a time.
- `fixed-beam-configuration-draw-gathers`: the e+e− path's configuration draw
  is a scalar gather.
- `macos-lane-default-unmeasured`.
- Step 2 of the trait staging (fold the companion trait into `Real`) was
  out of scope and remains filed.

## Exit criteria

- **Claimed items:** seven closed in their PRs; `lane-batching-not-in-production`
  closed in #295. `jet-clustering-f64-only` left the claims on 2026-12-07 by the
  user's decision.
- **Byte identity** before C4: each PR description holds the evidence.
- **C4's σ gate** passed on every banked row; the v3 asset batches at N = 4,
  and the baseline asset does too, on the validator's measurement.
- **Release:** this record and the v0.4.0 notes merge, then `vg-validator` tags
  v0.4.0 on `main`.
