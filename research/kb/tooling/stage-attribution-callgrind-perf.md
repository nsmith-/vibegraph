---
type: Procedure
title: Per-stage cost attribution with callgrind and perf
description: "Split integrate's VEGAS phase into per-point stages: callgrind gives exact instructions on any host, perf gives time on a quiet one. They agree within 2–8 points of share on one build, except where a shared frame makes callgrind's caller split wrong."
status: draft
verified: [{by: claude-code/claude-opus-5-5, at: 2026-12-09}]
tags: [profiling, callgrind, perf, stages, lanes, measurement, performance]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
measured:
  - commit: 13242fd
    host: "cloud containers (vg-sprint-N-core, vg-sprint-N-chain); callgrind instruction counts only"
    command: "RUSTFLAGS=\"-C target-cpu=x86-64-v3 -C force-frame-pointers=yes\" VIBEGRAPH_DEFAULT_LANES=4 CARGO_INCREMENTAL=0 cargo build --profile release-debug -p vibegraph; valgrind --tool=callgrind vibegraph integrate <card> --fixed-budget --neval <NE> --niter 4 --seed 1 -j 1 --lanes {1,4}; python3 scripts/callgrind_stages.py scripts/callgrind_stages/{proton,fixed_beam}.json callgrind.out"
  - commit: 13242fd
    host: "vg-validator, Ice Lake KVM guest, no CPU PMU exposed"
    command: "same build; perf record -e cpu-clock:u -F 10000 --call-graph fp -- vibegraph --output-ldjson integrate <card> --fixed-budget --neval <NE> --niter 4 --seed 1 -j 1 --lanes {1,4}; perf script -F ip,sym --no-inline | perf_stages.py <map>.json (nsmith-/vibegraph-valdb steering/c4iii-lanes @ 40afbe9, steering/c4iii-perf/)"
sources:
  - {id: closeout, resource: "../sprints/v04-lane-batching/closeout.md", title: "Sprint N close-out"}
  - {id: profiling, resource: "profiling.md", title: "Profiling and stage timing (samply)"}
  - {id: toggle, resource: "../backlog/hygiene/callgrind-toggle-follows-inlining.md", title: "Callgrind toggle-collect follows inlining"}
---
# Per-stage cost attribution with callgrind and perf

How sprint N split integrate's VEGAS phase into the per-point stages (draw,
map, cuts, regroup, scales and clustering, αs, PDFs, matrix element, channel
weight, census), and how far each tool can be trusted. For whole-program
sampling with samply, see [Profiling and stage timing](profiling.md).

## Which tool answers what

| | callgrind | perf (cpu-clock) |
|---|---|---|
| Measures | Instructions retired (Ir), exact | Time, sampled |
| Host | Any: host noise cannot move Ir, so cloud containers are fine | A quiet, dedicated host (vg-validator); cloud wall times are not measurements |
| Calling context | None: a frame's cost is split among its callers in proportion to their Ir | Full stack per sample |
| Blind to | Time per instruction: a 256-bit lane instruction does four points' work, cache misses and branch mispredictions cost nothing | Why a stage is slow, on a host without a PMU (no cycles, IPC or cache counters) |

Read lane-width decisions from time, never from Ir: at `--lanes 4` a stage's
Ir falls less than its time does.

## The build

Profile `release-debug` (thin LTO, `debug = 1`) with
`-C target-cpu=x86-64-v3 -C force-frame-pointers=yes`. Fat LTO, the shipped
`release` profile, inlines the stage roots (`ChannelPoints::point`,
`lanes::<N>`), `cluster_scales` and most of the `eval_m2` chain into their
callers, so the stage map cannot see them. On llj_mlm at N=4 a fat-LTO perf
run put the matrix element at 1.9%; the frames were missing from the stack,
the time was not.

At 13242fd the profiling build ran at 0.949–1.034× the fat-LTO build's VEGAS
ns/eval, and its N=4/N=1 ratios matched within 0.025 on all ten rows. Record
that comparison whenever the build line changes.

## The stage maps

`scripts/callgrind_stages.py` with `scripts/callgrind_stages/proton.json` and
`fixed_beam.json` (#297) attributes each frame to a stage by regex. A matched
frame keeps its own stage; unmatched frames inherit their caller's. The VEGAS
phase is the waves frames less their mutual calls.

Checks every table must pass before it is quoted:
- the stages sum to the phase (within rounding);
- stage 1 (the iteration outside the point root) is not negative;
- the phase is at least the point root's subtree.

The maps broke three times on the v3 frame-pointer build, each caught by those
checks:
- **The rayon closure.** At `-j 1` the per-chunk work still runs in
  `<&vibegraph::vegas::adapt_blocks_iteration_in_waves<…>::{closure#3} as FnMut<…>>::call_mut`.
  A `^vibegraph::` anchor misses it, and stage 1 read −11,870M Ir on ee_mumu.
  The anchor is now `^(<&)?vibegraph::vegas::adapt_blocks_iteration(_in_waves)?(::)?<`.
- **Inlined callees** surface only as closure frames (`gather_vectors`) or
  vanish into a caller (`ChannelSet::channel_cuts` at N=4). Name the surviving
  frame, or the cost lands in "other".
- **Substring frame lookups** matched a rayon frame whose generic arguments
  contain the name. Name frames by `file:function`.

Collecting with `--toggle-collect` on a function pattern moves with inlining
and once counted 7× too much; collect everything and read inclusive Ir
([backlog item](../backlog/hygiene/callgrind-toggle-follows-inlining.md)).

## Where callgrind's split is wrong

When one frame has callers on different routes, callgrind shares its cost
among them by caller Ir, whether or not each caller paid it. In sprint N,
`ProtonIntegrand::drawn_group_term` has three callers: the scalar `shape`
(survey), `use_run_card_scales`, and the lane path's `value_lanes::<4>`. On the
lane path the term takes the lane-evaluated |M|² and calls no `eval_m2`, but
the split still charged it part of the survey's scalar `eval_m2`. On the
clustered rows at N=4 the tool read the matrix element at 2–3× its real
share:

| row, N=4 | tool's stage 8 | exact edge Ir into lane eval_m2 | perf stage 8 |
|---|---|---|---|
| jj_default | 16.7% | 7.2% | 6.6% |
| llj_dyn | 8.8% | 3.6% | 3.6% |
| llj_mlm_merged | 8.1% | 2.1% | 2.1% |
| ttx_decay_chain_dyn | 13.0% | 4.5% | 4.4% |

The same split made clustering and PDF Ir appear to fall at N=4 on scalar code,
which looked like skipped work. perf showed equal time per point at both widths.

Where a stage's frames are shared across routes, take its cost from the exact
call-edge Ir into the frame, from perf, or from a callgrind run with
`--separate-callers=2`. The tables are reliable at N=1, where there is one
route, and on rows whose routes share no costed frame.

## How well they agree

On one build (13242fd), Ir share against time share of the VEGAS phase:

| row, width | stage | Ir | time |
|---|---|---|---|
| dy_mmll N=4 | PDFs | 53.8% | 51.8% |
| dy_mmll N=4 | matrix element | 13.7% | 13.6% |
| zj N=4 | PDFs | 41.1% | 41.0% |
| zj N=4 | matrix element | 36.9% | 35.0% |
| ee_mumu N=1 | matrix element | 63.3% | 57.6% |
| jj N=1 | PDFs | 50.5% | 42.7% |
| jj N=1 | proposal clustering | 21.4% | 26.9% |
| ttx N=1 | proposal clustering | 53.3% | 48.0% |

Dense arithmetic (matrix element, PDF interpolation) takes slightly less time
than its Ir share. Clustering ran either way across rows. Without hardware
counters the reason is not measured. Ir and time also agree on the lane
matrix element's per-point cost: N=1/N=4 is 3.3–4.0× in Ir and 3.3–3.6× in time
on jj, llj_dyn, llj_mlm and ttx.

An earlier read that "PDFs cost more time than their Ir" compared perf on the
v3 build with callgrind on a baseline x86-64 build. On one build it vanished.
Compare the two tools only on the same binary.
