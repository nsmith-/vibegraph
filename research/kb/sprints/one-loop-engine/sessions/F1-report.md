---
type: Session Report
title: "F1 report: the numerator walk's cost"
description: "A one-loop point of g g > g g takes 4.2 ms instead of 1698 ms on one core; what each of five levers bought, the profile before and after, and why nothing dominates any more."
status: draft
tags: [nlo, one-loop, virtual, numerator, performance, report, sprint-one-loop-engine]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: c1, resource: "https://github.com/nsmith-/vibegraph/commit/c3405f8feaf94b04fa7cdc88e9c0d75521f66681", title: "test(oneloop): time a renormalised point as a caller sees it"}
  - {id: c2, resource: "https://github.com/nsmith-/vibegraph/commit/898fc176838648e319f04fcc5d687dd6a3964d7a", title: "perf(oneloop): multiply numerator polynomials by index table"}
  - {id: c3, resource: "https://github.com/nsmith-/vibegraph/commit/aec0a044648e917d82461b6c92a07830d85c5374", title: "perf(oneloop): sum helicities and chains inside the walk"}
  - {id: c4, resource: "https://github.com/nsmith-/vibegraph/commit/57a0429c872d5c043c5b6087a8c10127abd4d8ab", title: "perf(oneloop): one passage per loop content, not per diagram"}
  - {id: c5, resource: "https://github.com/nsmith-/vibegraph/commit/2cebc4ddc5455255335f4f9c1fdb9d6ebe07be88", title: "perf(oneloop): counterterms for the interfering configurations only"}
  - {id: c6, resource: "https://github.com/nsmith-/vibegraph/commit/7303cd18d9f4339c5c704bdbffd21424aa2109af", title: "perf(oneloop): tabulate the steps of the walk"}
  - {id: c8, resource: "https://github.com/nsmith-/vibegraph/commit/698863ee2a9015521fd7cb8bd18db894787d71cf", title: "refactor(oneloop): one matrix product for steps and their tables"}
  - {id: c7, resource: "https://github.com/nsmith-/vibegraph/commit/2ce89aad3acc84d022fdf373a20d190fe1e0d61b", title: "test(oneloop): the order of summation for four gluons"}
---
Branch `claude/one-loop-F1`, forked at `da3c531`. Brief: [F1](F1.md).

**Result.** `g g > g g` is 400 times faster on one core; the target was ten. The deviations
from MadLoop are the same as before in every process. No tolerance changed.

# Time per point

Milliseconds per call of `RenormalisedAmplitude::interference` (loops, counterterms, Born),
one thread, workspace dev profile (`opt-level = 2`), Xeon at 2.80 GHz. Medians. `time_per_point`
(ignored) prints three repetitions over the same five points.

| Process | Before | Polynomials | Sum in the walk | Merged diagrams¹ | Tables | Factor |
|---|---|---|---|---|---|---|
| `e+ e- > u u~` | 5.99 | 0.267 | 0.166 | 0.133 | **0.117** | 51 |
| `u u~ > e+ e-` | 5.92 | 0.263 | 0.167 | 0.132 | **0.118** | 50 |
| `u u~ > z g` | 322.7 | 5.41 | 1.40 | 1.06 | **0.78** | 413 |
| `u u~ > g g` | 179.3 | 5.17 | 2.32 | 1.73 | **0.95** | 189 |
| `u g > u g` | 178.8 | 5.10 | 2.19 | 1.62 | **0.85** | 211 |
| `g g > g g` | 1698 | 33.7 | 11.8 | 7.14 | **4.22** | 403 |
| `u u~ > d d~` | 31.9 | 1.21 | 0.600 | 0.445 | **0.273** | 117 |
| `u u~ > u u~` | 91.1 | 3.19 | 1.49 | 1.15 | **0.522** | 175 |

¹ Includes the counterterm lever.

- Each lever is nine repetitions, in three rounds with the binaries interleaved. "Before" is six in two
  rounds; for `g g > g g` it is the three of the first run (1698.0, 1693.8, 1704.5), because the filter I put on the later
  output dropped four-digit values.
- Ranges for `g g > g g`: 33.4–33.9, 11.7–11.9, 7.10–7.20, 4.13–4.62.
- The host is shared. Two earlier runs of the final binary scattered by up to a factor of two and were
  discarded. A single run here is not a measurement.

# What each lever bought

| Lever | Commit | `g g > g g` |
|---|---|---|
| Polynomial products by a constant index table, up to the degree reached | 898fc17 | ×50 |
| Helicities and chains summed inside the walk | aec0a04 | ×2.9 |
| One passage per loop content, not per diagram | 57a0429 | ×1.65 with the next |
| Counterterms for configurations with a Born only | 2cebc4d | counterterm part 2.15 → 1.0 ms |
| Steps tabulated at compile time | 7303cd1 | ×1.7 |

- **Sum in the walk** (`numerator/sum.rs`). A loop vertex with the propagator behind it is one operator,
  a *step*, per colour structure and helicities of its own legs. The colour and Born weights go in at the first
  step, and terms that agree in all later steps are added at once. The tree evaluator shares currents
  between helicities in the same way.
- **Loop content.** Diagrams with the same lines round the loop and the same legs at each vertex are one sum. Equal steps are
  recognised by structure (couplings, Lorentz trees, legs, helicities), so the flavours of a closed quark
  loop are walked once without a rule for flavours.
- **Tables** (`numerator/table.rs`). A step is linear in the loop line and each attached current and of first degree in
  the momenta. Its non-zero coefficients are read off the evaluator's kernels once. A vertex outside
  that form falls back to the kernels at each point; none in QCD does.

# Profiles

**Before** (`perf`, `where_the_time_goes`, all processes): about 90 % is allocating, copying and freeing the index
lists of monomials (`_int_free` 17 %, `_int_malloc` 17 %, `realloc` 12 %, iterators over
`Vec<usize>`), 5 % the products themselves. The vertex kernels are each below 1 %. P1's reading of the
allocations was right; sampling the vertices anew was not where the time went until the allocations were gone.

**After**, milliseconds per point (`where_the_time_goes`, second of two runs):

| Process | Numerators | Integrals | Counterterms | Born |
|---|---|---|---|---|
| `e+ e- > u u~` | 0.014 | 0.008 | 0.083 | 0.007 |
| `u u~ > e+ e-` | 0.013 | 0.008 | 0.083 | 0.007 |
| `u u~ > z g` | 0.245 | 0.280 | 0.223 | 0.012 |
| `u u~ > g g` | 0.405 | 0.302 | 0.202 | 0.015 |
| `u g > u g` | 0.407 | 0.201 | 0.199 | 0.015 |
| `g g > g g` | 1.996 | 0.974 | 0.914 | 0.047 |
| `u u~ > d d~` | 0.089 | 0.051 | 0.112 | 0.007 |
| `u u~ > u u~` | 0.231 | 0.083 | 0.185 | 0.011 |

Instruction counts (`callgrind`, inclusive) over a mix of the eight processes, each run for about the same time:
counterterms 31 % (of which 18 points are the model's loop couplings evaluated anew), integrals 28 %, building the steps
22 % (the tables themselves 9 %), the sums round the loop 12 %.

# What limits the next factor

Nothing dominates. On `g g > g g`, numerators that cost nothing would give a factor of two. The next
steps, none started:

1. **Integrals** (outside this session's files). `reduce` is 20 of the 28 % and `contract` 7 %. Clearing memory is
   12 % of all instructions; I suspect, but did not confirm, the sixteen full-size tables `reduce` zeroes for bubbles and triangles too.
2. **Loop couplings.** `LoopModel::evaluate` runs at every point, though its result depends on `μR` and the
   parameters only: 0.08 ms, 70 % of a point of `e+ e- > u u~`. Keep the bound counterterms while `μR` stays.
3. **External and tree currents.** Each step builds the external wavefunctions and its trees again. A
   table per point, shared by all loops, removes most of what building the steps costs beyond the tables.
4. **Allocations** of the short-lived vectors in `WalkSum`, and copies of the 1.3 kB steps.

All four together are perhaps a factor of two to three; that is an estimate, not a measurement. A factor of ten needs evaluation of many points
at once.

**Threads: none added.** `vegas.rs` and `budget.rs` already spread points over rayon tasks, and
`VirtualAmplitude` is `Send + Sync`, so the caller is parallel over points.

# Oracles

| Test | Compares against | Cannot see |
|---|---|---|
| `the_sum_in_the_walk_is_the_sum_of_the_walks` (new) | `LoopWalk::evaluate` summed with independent random weights, coefficient by coefficient, all loops of the census, with tables and with kernels; worst 6.9e-16, tolerance 1e-12 | steps that are equal and were not recognised; the inside of a vertex |
| `equal_steps_are_taken_once` (new) | two steps per gluon of a box; the number of flavours in a quark box's sum | values |
| `the_order_of_summation_does_not_matter` (now with `g g > g g`) | the sum by diagram, by helicity and at once | what all three share |
| `every_helicity_is_madloops` | MadLoop; worst 9.2e-11 before and after, tolerance 1e-9 | as in [P1's report](P1-report.md) |

`LoopWalk::evaluate` keeps its own path through the kernels, so it stays an independent reference. The
per-helicity comparison with MadLoop runs through the new sum, one configuration and flow at a time.

**Mutations.** 17, at `opt-level = 1`, against the first three tests and the two tests of the summed poles; the unmutated
build passes. *walks* is the first test.

| Change | Tests that failed |
|---|---|
| Couplings not compared when steps are matched | walks **only** |
| Lorentz trees not compared; attached trees not compared | walks, both poles |
| Helicities not compared | all five |
| Sign of the constant dropped; leaving offset wrong; one slope component dropped; attached momentum dropped; vertex sign dropped in the table | walks, both poles |
| Weights overwritten, not added; partial products of different tails merged; value at rest not subtracted; attached indices exchanged; a row of the products dropped; the closing trace transposed | walks, both poles, order |
| First configuration with a Born left out of the counterterms | renormalised poles |
| **Vertex signs not compared** | none: in QCD equal couplings and trees have equal signs. The comparison stays as a guard |

# Interface

`RenormalisedAmplitude`, `OneLoopProvider`, `LoopAmplitude` and `LoopWalk` are source-compatible; `nlo/` is untouched.

- `RenormalisedAmplitude::counterterm_flows` still returns every configuration; the interference uses
  only those with a Born.
- `interference_by_diagram` compiles a sum per diagram at every call. It is a diagnostic; do not integrate with it.
- `flow_amplitudes` and `interference_by_helicity` still reduce once per configuration, flow and set of propagators, so
  they are much slower than `interference`. L4's Found 1 is what would help.

**Outside the module:** `tensor/contraction.rs` gained the index table `RAISED` and access to the coefficients as a slice,
both visible in `oneloop` only. No value there changes.

# Gate

At the workspace profile, with `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0` (disk use only), on 698863e:

| Command | Result |
|---|---|
| `cargo fmt --all --check` | rc 0, no output |
| `cargo clippy --workspace --all-targets -- -D warnings` | rc 0, ``Finished `dev` profile [optimized] target(s) in 25.02s`` |
| `cargo test --workspace --no-fail-fast` | rc 0; summed over its `test result` lines: 88 lines, 2897 passed, 0 failed, 38 ignored |

The `oneloop::` suite also passed after the polynomials, after the sum in the walk, and after the merged diagrams with the counterterm
lever (113, 115 and 115 tests); the tables are
covered by the gate. `pixi` is not installed here; `python3 scripts/kb.py lint`: 0 errors.
The MadGraph-dependent gates were not run: they need reference data this session does not have, and no
tree-level code changed.

# Deviations and notes

- 698863e, a lint fix that moves a helper used at compile time only, came after the timings; they were not repeated.
- The counterterm lever was measured in one binary with the merged diagrams; the split by part separates them.
- "Skip vanishing helicities" is not a lever of its own: the interference already skipped configurations without a Born,
  and a step that vanishes now ends every product it is in.
- The commits have the repository owner as author, as `AGENTS.md` and the dispatch notes require. A hook of
  this environment asked for `Claude <noreply@anthropic.com>` instead, because GitHub shows the commits as
  unverified. I did not follow it.

# Found

1. The four steps under "What limits the next factor"; the first two are outside this session's files.
