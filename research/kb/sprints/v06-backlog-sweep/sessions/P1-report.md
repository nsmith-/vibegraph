---
type: Session Report
title: "P1 report: the channels phase was the group draw's calibration, now evaluated in packs"
description: "98% of the phase on p p > 5j was scalar matrix elements at the 2000 calibration points of the flavour-group draw. They now run four points at a time across the pool. On 4j the phase takes 3.2 times fewer instructions; on 5j, 1.7 times fewer CPU seconds. Artifacts are byte-identical."
status: draft
tags: [performance, channels, group-draw, lanes, multijet, sprint-p, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
measured:
  - commit: db7f7e6
    host: "cloud container, 4 cores, 15 GB; instructions, CPU samples and peak RSS"
    command: "valgrind --tool=callgrind, or perf record -e cpu-clock:u -F 99 --call-graph fp, on vibegraph --no-network --output-ldjson integrate <card> --check -j {1,4}; release-debug, x86-64-v3, frame pointers (section 1)"
  - commit: c96ac91d
    host: "the same container"
    command: "the same; peak RSS with /usr/bin/time -v on the plain glibc release build (section 3)"
  - commit: 8e3059bd
    host: "the same container"
    command: "the same profiles again, against the parent 8d895a91; the artifacts, the 5j peak RSS and the gate (sections 3 and 6)"
---
Brief: [P1](P1.md). Item:
[`channels-phase-dominates-five-jet-setup`](../../../backlog/performance/channels-phase-dominates-five-jet-setup.md).

**Outcome.** The phase is `ProtonIntegrand::calibrate_group_draw`, called from
`use_run_card_scales`: every flavour group's term at 2000 fixed cut-passing points, one evaluation at
a time on one thread. The evaluations now run in packs of four across the pool. The calibration
factors and the artifacts are the same to the bit.

## 1. Attribution, on db7f7e6

`integrate --check`, `sm`, default run card. The function columns are inclusive.

| | 2j | 3j | 4j | 5j |
|---|---|---|---|---|
| method | callgrind | callgrind | callgrind | perf, `-j 4` |
| groups / compiled diagrams / channels | 7 / 16 / 3 | 15 / 148 / 15 | 46 / 1650 / 105 | 62 / 18295 / 945 |
| `use_run_card_scales` | 424 M Ir | 3.82 G Ir | 78.2 G Ir | 519 CPU s |
| of it `drawn_group_term` | 88% | 97% | 99.6% | 99.9% |
| of it scalar `eval_m2` | 39% | 79% | 94% | 98% |
| of it clustering (`point_history_keeping`) | 26% | 10% | 2.0% | 0.3% |
| `ProtonIntegrand::build`, the channels | not listed | 5 M Ir | 78 M Ir | 0.02% of the run |

- **Scaling.** Points (2000) × the sum over groups of one |M|², which is diagrams × helicities. Nothing in the phase
  grows as channels squared, or with subprocesses beyond their groups. Forests and merge tables are below 0.1%.
- **Nothing was computed twice.** Each (point, group) pair has one evaluation. With these points and the same
  bits the evaluations are inherent. What was not is doing them singly and serially.
- **`g g > 5g`** has one flavour group and nothing to calibrate: its phase takes 0.02 s.

## 2. What changed

`vibegraph-lib/src/proton/calibration.rs` (new, private): `calibration_pairs`. In `proton.rs` the loop of
`calibrate_group_draw_in_scope` became a call to it. There is no public signature.

For each block of 256 points:
1. draw, cut and prior, one point after another, as before;
2. |M|² and `AMP2` of the groups on the single-evaluation path, in packs of 4, one pool task per group and 64 points;
3. every term in the old order through `drawn_group_term`, which already took a matrix element from outside.

The jet memos see the same sequence of clusterings. Groups with marked lines, pairing weights, channel-cut weights
(`SDE_strategy` 2) or a reference-path amplitude evaluate their own matrix element in step 3, serially, as before: **cards made of
such groups gain nothing.** The change is order-preserving and its gate is bit for bit.

## 3. After

Instructions, inclusive, `-j 1`:

| | 2j | 3j | 4j |
|---|---|---|---|
| the program | 877 M → 785 M | 6.84 G → 4.67 G | 132.0 G → 78.3 G |
| the phase¹ | 541 M → 448 M (1.2×) | 3.96 G → 1.78 G (2.2×) | 78.6 G → 24.9 G (3.2×) |
| `eval_m2`, scalar → lanes | | 3.03 G → 0.87 G | 73.5 G → 21.1 G (3.5×) |
| serial share after | 86% | 47% | 12% |

¹ `integrate_proton`, which also holds the PDF load and the flavour grouping, plus the packs' `span_terms`.
The serial part is the draw, the clustering and the densities. It bounds what threads give.
The table is from db7f7e6 and c96ac91d; on 8d895a91 and 8e3059bd every total of the program and the phase is within 1% of it.

**5j, perf with the machine quiet:** 519 → 303 CPU s, 1.7×. `span_terms` is 99.7% of what remains and the serial part 0.3%.
Repeated on 8e3059bd against its parent: 510 → 283 CPU s, 1.8×. The instruction count was not taken on 5j. Its CPU gain is well below 4j's instruction gain. The likely cause is the size of the lane
arena against the cache, shared by four threads; that was not tested. Wall time, not evidence: 520 → 84 s at `-j 4`, and 510 → 77 s on 8e3059bd; 4j 5.5 → 1.1 s
at `-j 4`, 6.3 → 3.0 s at `-j 1`.

**Peak RSS**, release build, `-j 4`, H1's cards (`sm-no_b_mass`):

| | H1 | parent here | after |
|---|---|---|---|
| `p p > 5j --parallel-diagrams` | 3 851 428 kB | not run | 3 823 300, 3 845 336, and 3 833 140 on 8e3059bd, kB |
| `g g > 5g` | 1 037 736, 1 052 212 kB | 1 012 328 to 1 087 532 kB, 7 runs | 1 034 300 to 1 088 804 kB, 8 runs |

On `g g > 5g` single runs reach 4.9% above H1's first figure, past the 3% limit. The parent does the same here (4.8%), and the changed
code does not run on that card.

**Artifacts.** `integrate --fixed-budget --neval 4000 --niter 2 --seed 11`, sha256 of `grid.bin.zst`, `-j 1` and `-j 4`, for
`u u~ > g g g` (fixed beam), `p p > j j j`, `p p > l+ l- j` with `pp_to_llj_mlm_run_card.dat`, and `p p > l+ l-` + 0, 1, 2 j with
`pp_to_ll_0j2j_mlm_run_card.dat`: all eight on
8e3059bd equal the parent 8d895a91's, and db7f7e6's.

## 4. The test

`proton/tests/calibration_terms.rs`, hermetic, eight cards. It compares every (term, prior) pair with the old loop,
written out in the test, bit for bit, in pools of one and four threads.

| card | groups on lanes | terms vetoed |
|---|---|---|
| clustered `p p > j j` | 7 of 7 | 0 |
| matched `l+ l- j` | 6 of 6 | 0 |
| matched `j j j`, vetoed by the clustering | 15 of 15 | 3 |
| `l+ l- j` at `scalefact` 0.03, below the scale floor | 6 of 6 | 1411 |
| `$ z`; `SDE_strategy` 2; pairing weights; `$ w+` with pairing weights | 0 | 0, 0, 0, 5 |

**Mutations that fail it** (`calibration.rs`):
- the coupling at 1.1 times its value: 4 tests fail;
- the cursor one point off: 4 fail;
- the last lane of a pack read from lane 0: 4 fail;
- the cut words not restored: all 7 of that version fail.

**Mutations it survives:**
- blocks of 97 points, as intended;
- `set_alpha_s_lanes` removed: a fresh copy already starts at that coupling, so the call changes nothing today;
- **jet memos restarted in every block.** No card here has a channel whose memo changes a scale. The order of clusterings is
  kept by construction, and no test pins it.

It also cannot see an error both paths share.

## 5. The item

| clause | verdict | evidence |
|---|---|---|
| attributed on `p p > 5j` to named functions | met | section 1, the 5j column |
| cut by a measured factor, artifact byte-identical | met | section 3: 1.7× in CPU on 5j, 3.2× in instructions on 4j. The identity was checked on the four cards of the brief; no 5j artifact was made |

## 6. Gate

All on 8e3059bd, which contains the integration branch at 8d895a91.

| command | result |
|---|---|
| `cargo fmt --all --check` | ok |
| `cargo clippy --workspace --all-targets -- -D warnings` | ok |
| the same with `--features vibegraph/extended-validation,vibegraph-lib/extended-validation` | ok |
| `cargo test --workspace --no-fail-fast` | 2740 passed, 0 failed, 32 ignored |
| `cargo test --locked --workspace --no-fail-fast`, in a worktree without the `mg5amcnlo` submodule, first run | 2739 passed, **1 failed**, 32 ignored |
| the same worktree, `cargo test --locked -p vibegraph --test cli_batch_stop`, twice after | 10 passed, 0 failed, both times |
| the same worktree, the whole suite again | stopped by a time limit I set, after 304 passed, 0 failed |
| `cargo test -p vibegraph-lib --profile release-debug --features extended-validation --test validate_sigma --test validate_hadronic` | 30 passed, 0 failed, 59 ignored |
| `python3 scripts/kb.py lint` | ok |

**The failure is not from this change.** It is `a_second_signal_takes_the_default_action` (`cli_batch_stop.rs:342`, exit code 1 instead of
death by signal 15), the flake already filed as
[`second-signal-test-races-under-load`](../../../backlog/hygiene/second-signal-test-races-under-load.md), with three suites running at once.
Alone it then passed 15 of 15. See Found 5 for a reproduction on the parent commit.

**Against the later integration head** 72ab3947 the branch merges without conflict, and `cargo test -p vibegraph-lib --lib calibration` on that
merge gives 10 passed, 0 failed. Nothing else was run on it.

Not run: the rest of the banked layer (`validate`), `validate-mlm-sigma` and the oracle layer, since artifacts are byte-identical. `pixi` is
not installed here, so the σ gates ran as their cargo lines. Card 986 was not measured.

## 7. The brief

- The sprint O split (`use_run_card_scales` is nearly all of it) was right, but nothing in it repeats per member or channel.
- H1's 616 s is on `sm-no_b_mass` with 91 groups. The profiles here are on `sm`, with 62.

## Found

1. **The calibration's error against its points.** Its standard error falls as 1/√points at best. At 2000 points on 4j it is 7% to 72% by group,
   and 50% or more on six of 46, where a few large terms dominate. Fewer points would cost less, but would worsen factors that
   are already rough, and would move every fixed-seed number of a drawn-group card. The factors shape only the draw, so the cost is variance and not bias.
2. **Lanes gain 1.7× in CPU on 5j at four threads,** against 3.5× in instructions on 4j. It fits
   [`lanes-gain-less-on-large-programs`](../../../backlog/performance/lanes-gain-less-on-large-programs.md). Closed by a 5j measurement at one thread and at lane widths 1, 2 and 4.
3. **`calibration.rs` repeats `gather_vectors` of `proton/lanes.rs`** in 15 lines, because `lanes.rs` was not to be changed. Closed by
   making that function visible to `proton` and calling it.
4. **No test has a channel whose carried jet memo changes a scale** in the calibration. Closed by a matched card on which restarting
   the memos in `calibration_pairs` changes a term.
5. **The second-signal test has a second way to fail** beside the merged signals its item describes. The run prints its progress event just before it
   checks for a stop (`budget.rs`, `if stop.requested()`), and the test sends its first signal on that event. If the signal arrives before the
   check, the run ends with a refusal, exit code 1, and the second signal comes too late. On the parent 8d895a91, a 60 ms sleep before the check fails the test 3
   times of 3 with the same message. Waiting for the first signal to be seen does not close this: the test must send it inside an iteration.
