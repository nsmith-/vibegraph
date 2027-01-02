---
type: Session Report
title: "E1 report: the ssWW card's record, and the four-jet candidate walk"
description: "Card 703 enumerates in 137 s wall, 345 s user and 1.3 GiB where the starting commit took 469 s, 646 s and 3.6 GiB; W+0-4j's enumeration no longer walks its 15.9M-candidate products. Every artifact is byte-identical."
status: draft
tags: [sprint-p, enumerate, memory, performance, multijet, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
measured:
  host: "cloud container, 4 vCPU, linux-64, 2027-01-02"
  command: "vibegraph enumerate CARD --svg none --no-network --output-ldjson -j N, release-debug"
sources:
  - {id: brief, resource: "E1.md", title: "E1 brief"}
---
Starting commit `490e502`. The walk is `4d8f60d`, the record `7d6b0aa`, the parameter
report `6d79415`, further tests `aa18d1c`, the concept `ffc22d3`. Cloud wall times are
recorded here and **not claimed**; the evidence is user time, instruction counts, peak
RSS and bytes.

## Item 1: card 703

**What held the memory on the starting commit was the record, not the teardown.** The
RSS series of the whole card (354 528 diagrams, 864 subprocesses, `-j 4`):

| phase, starting commit | ends at | RSS |
|---|---|---|
| enumeration | 95 s | 1147 MiB |
| encoding the artifact | | 1779 MiB peak |
| both files on disk | 154 s | |
| the parameter report (one thread, silent) | 465 s, the last log line | 1361 MiB |
| the result record, built as a JSON tree | about 2 s later | **3620 MiB** |
| exit | | never rises |

A kill after the last log line is the item's symptom, and here that is the record being
built. I did not reproduce the item's own 3880 s and 4.2 GB, which predate the
conserved-number prune.

| card 703, `-j 4` | wall s | user s | peak RSS MiB |
|---|---|---|---|
| starting commit | 469.0 | 646.3 | 3620 |
| now | 137.2 | 345.2 | 1333 |

By phase, from a second pair of runs (the starting commit's enumeration shared the machine
with a build, so its wall is high). "Now" includes the smaller record below.

| phase, card 703 at `-j 4` | starting commit, wall / user s | now, wall / user s |
|---|---|---|
| enumeration | 114.7 / 288.7 | 70.5 / 272.8 |
| the artifact, its digest and `diagrams.json` | 58.9 / 58.8 | 59.1 / 59.1 |
| the parameter report | 295.3 / 295.2 | 3.8 / 3.8 |
| the result record | 2.3 / 2.1 | below 0.1 |
| peak RSS, MiB | 3648 | 1294 |

The changes, by what they remove:

- **The record is small** ([P18](../decisions/P18-enumerate-record-drops-per-diagram-rows.md)): the
  totals, one row per subprocess with its counts, and `summary_path`. On card 703 it is
  628 KB for 864 subprocesses, where it was 134 MB (`diagrams.json`, 327 MB, is indented).
  It is a commit of its own, `enumerate: the result record counts diagrams…`. An earlier
  commit streamed the full record; with a small one that path had no use, and it and its
  test are gone.
- **`diagrams.json`, the artifact and its digest** are serialized straight into their file,
  compressor and hash. None is held whole.
- **The parameter report** looked up every particle and coupling of every diagram, per
  external parameter. Each interaction and particle is now analysed once.
- **The teardown is skipped** (`report_last`): the run's state is forgotten once the
  record is flushed. Every file is complete by then, because each is written by a function
  that closes it before returning, and no handle is part of the forgotten state.

**What the teardown costs**, last byte of stdout to exit, card 703: 0.84 s when the state is
dropped, 0.07 s now. Peak RSS is 1305 MiB and 1351 MiB, so neither shows a rise and the
difference is run-to-run scatter (1287 to 1372 over six runs).

### The budget of the 14 cards

**One budget fits all of them: 1200 s and 2 GiB at 4 threads.** The cards differ in the
operator alone. On a few-flavour line of the same process (`u d~`-type beams, 810
diagrams), every operator of the model that gives a diagram gives the same number:
M0, M1, M7, S0–S2 and T0–T3, 810 diagrams each with `^2==1` and 6 with `^2==2`. The
other eleven give none.

| whole card | operator | diagrams / subprocesses | wall s | user s | peak MiB |
|---|---|---|---|---|---|
| 703 | M0 | 354 528 / 864 | 137.2 | 345.2 | 1333 |
| 709 (760 is the same line) | T1 | 354 528 / 864 | 173.9 | 360.9 | 1312 |
| 764 | M7 | 354 528 / 864 | 194.9 | 363.7 | 1287 |
| 703, `-j 1` | M0 | 354 528 / 864 | 348.3 | 333.5 | 1372 |

709 and 764 ran beside test builds, so their wall is high. The user time of each is below the
1200 s cap, and 703 fits on one thread as well. **Not measured:** 704, 705, 707, 708, 762,
763, 765 and 766, whose process cards are not in the inputs; the budget holds for them if
they are this process with another operator, as the item says.

## Item 2: the four-jet walk

**The candidate walk dominated, and most of it need not happen at all.** Two
candidates are one subprocess when each *side* has the same unordered content, so the
first of a content in the whole product is the pair of firsts on each side. The new
`diagrams/candidates.rs` expands and deduplicates each side alone and walks only the
pairs: 66 × 9 009 for the 15 944 049 candidates of a 4j line. That was enough; the walk
is not split across threads. Assignment in feyngraph, which the pool already shares,
dominates now.

| | starting commit | now |
|---|---|---|
| one 4j line, `-j 4`: wall / user s | 146.8 / 245.7 | 66.2 / 202.6 (this change alone) |
| W+0–4j, `-j 4`: whole run, wall / user s | 252.8 / 546.3 | 134.8 / 418.9 |
| W+0–4j, `-j 4`: the enumeration, wall s | 214.7 | 100.2 |
| W+0–4j, `-j 4`: peak MiB | 1875 | 787 |
| W+0–4j at `-j 2`, `-j 1`: wall / user s | not run | 291.6 / 487.9, 421.0 / 394.7 |

**Instructions** (callgrind, `-j 1`; a 4j line is too long for it):

| card | starting commit | now | of which the walk |
|---|---|---|---|
| one W+3j line | 55.37 G | 35.62 G | 20.87 G → 1.75 G |
| few-flavour ssWW line | 55.67 G | 46.39 G | the gain is the parameter report, 9.38 G |

## The artifact is unchanged

The starting commit at `-j 4` against the new build, byte for byte on all four files
(`diagrams.bin.zst`, `diagrams.json`, `param_card.dat`, `parameters.json`):

| cards | new build at | result |
|---|---|---|
| 107 cards: the manifest's rows, the decay-chain census, a few-flavour ssWW line | `-j 1, 2, 4`, and `-j 4 --parallel-diagrams`; the record too | identical |
| 3 census cases that are refused | the same | the same refusal |
| W+0–4j (169 884 diagrams, 3 456 subprocesses) | `-j 1, 2, 4` | identical |
| card 703 | `-j 4` and `-j 1` | identical |

Three manifest rows name a shell script without a process line (`covered-by`
`pp_to_ll`) and are not in the count. A first pass refused the model of 25 rows, because
of my paths, on both builds alike; it was rerun with the models in place, and the table
is the rerun. The 107 cards were compared again with the merged head's binary: identical, but
for the build's own commit in `parameters.json` (`"version"`), which was replaced for
the comparison. On the merge with L4, the integration head's binary `e110dc4` against the
merged one's: 119 cards identical, 5 refused alike, none different.

On the merge with A1, the integration head's binary `0198fa1` against the merged one's, at
the same thread counts: **136 cards identical, 5 refused alike, none different**. That set adds the 15
MSSM processes of the standalone tables, an MSSM card with multiparticle labels, and both directions of the split toy
model. `parameters.json` holds the verdict of every external parameter, so this compares the
cached report with the uncached one on the SM, SMEFTsim and the MSSM. The record was compared
after counting the integration head's lists. W+0–4j and the whole card 703 were not repeated
on this merge.

The comparisons of the record with the starting commit were made before P18. With P18 the record differs by design:
a set has `configuration_count` and `contact_count` in place of `configurations` and `contact`,
and no `diagram_list`; `subprocesses` and `diagrams` are new totals. The four files are
unchanged, card 703's included. Readers were searched for again: nothing in this repository
reads the dropped rows, and the three survey scripts on `vibegraph-valdb` that do read
`diagram_list` read it from the file.

## Tests

| test | compares | cannot see |
|---|---|---|
| `the_result_is_reported_before_any_teardown` | the state is alive at the report and never dropped | whether `run` reports through it, or a file left unflushed |
| `the_record_does_not_grow_with_the_diagrams` | the record's size for 1 and 5000 diagrams | a list added to the flavour-group preview |
| `the_ldjson_result_is_the_summary` (changed: the relation is new) | the record with the file, lists counted | a run with a card given |
| `a_charged_vertex_reads_the_couplings_it_binds` | the report of one vertex's diagrams with its partner's couplings | the second direction, where both readings give the same parameters |
| `the_summary_text_is_never_held_whole` | bytes out when each element is serialized | the memory the value itself holds |
| `deduplicating_each_side_is_deduplicating_the_product` | the sides' product with a naive walk of every candidate | the charge and conserved-number filters |
| `a_refused_polarization_ends_the_expansion` | what is kept before a refusal | the walk |
| `a_refused_polarization_refuses_the_line` | `{00T}` on `a`, `z` and both, on each side | which of two refusals comes first |
| `a_parallel_walk_gives_the_serial_walk_byte_for_byte` (existing) | the rendered sets, serial and pooled | an error both share |
| `amplitude_monomials_follow_the_diagrams`, `the_entering_list_follows_the_couplings` (extended) | a width that is in no coupling | a wrong support of an interaction neither process has |

Mutations, each run over the `diagrams`, `reweight::poly` and `ufo::report` unit tests, or
the binary's `output` and `enumerate` ones:

| mutation | fails |
|---|---|
| state dropped after the report | `the_result_is_reported_before_any_teardown` |
| a set's contact diagrams listed in the record | `the_record_does_not_grow…`, `the_ldjson_result_is_the_summary` |
| `diagrams.json` built as text first | `the_summary_text_is_never_held_whole` |
| a side's content not sorted | `deduplicating_each_side…`, the byte-for-byte test, two more |
| exchanged beams not marked | the same four |
| identical beams marked exchanged | **none at first**; a line with a repeated particle was added: `deduplicating_each_side…` |
| a refused polarization treated as dropped | both refusal tests |
| a refusal not returned, outgoing or incoming | **none at first**; `a_refused_polarization_refuses_the_line` was added |
| a batch's sets in reverse order | the byte-for-byte test, `digest_is_independent_of_the_enumeration_pool`, `a_refusal_inside_the_pool…` |
| an interaction's monomials lost | `amplitude_monomials_follow_the_diagrams` |
| masses and widths never move | **none at first**; the same test, extended |
| an exchanged particle's mass and width not read | **none at first**; `the_entering_list…`, extended |
| `vertex_support` or `reads` takes the vertex's own couplings | `a_charged_vertex_reads_the_couplings_it_binds`, on `yb`, either way |
| the digest misses the sets' count | `enumeration_output_matches_the_pinned_version` and one more |

## Signatures

- New, crate-private: `diagrams::candidates::{Side, Combination}`; in the binary
  `enumerate::{report_last, SummaryCounts}`.
- Changed: `diagrams::flavour_balanced` takes two `Combination`s. Removed:
  `subprocess_key`, `is_exchanged_ordering`. No public signature, format number or
  schema moved.

## The merge with A1

A1 changed the loops that this session cached, in `reweight/poly.rs` and `ufo/report.rs`: a vertex
now binds its partner's couplings. The binding depends on the interaction alone, so the resolution
keeps both caches and iterates `model.bound_coupling_ids(interaction)` inside them.

## Deviations from the brief

- **Three files outside the list**: `vibegraph-cli/src/output.rs` (now its schema text alone),
  `vibegraph-lib/src/reweight/poly.rs` and `vibegraph-lib/src/ufo/report.rs` (the
  parameter report). Two thirds of card 703's wall time and its memory peak were there.
- P18 names no spelling for the new keys, so the counts follow
  `integrate`'s (`configuration_count`).
- The brief expects the teardown to hold the memory; the record did.
- Walk progress is reported once per incoming combination and per assigned subprocess,
  where it was also reported every 4096 pruned candidates.

## Gate

Run at the merge `e2ef111` of `0198fa1`, with A1, D2, T1, I1, L4 and D1 in it.

| command | result |
|---|---|
| `cargo fmt --all --check` | rc 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | rc 0 |
| the same with `--features vibegraph/extended-validation,vibegraph-lib/extended-validation` | rc 0 |
| `cargo test --workspace --no-fail-fast` | rc 0: 97 result lines, 2865 passed, 0 failed, 33 ignored |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | rc 0: 97 result lines, 2865 passed, 0 failed, 33 ignored |
| `pixi run -e madgraph --skip-deps validate-diagrams` | rc 0: 63 passed, 0 failed |
| `pixi run --skip-deps validate-reweight` (after `fetch-refdata`, `fetch-pdf`) | rc 0: 1 and 3 passed, 0 failed |

Not run: `pixi run validate` as a whole, and the long tier. The change reaches no amplitude,
phase space or sampling code.

## `closes_when`

**ssww-enumerate-oom-in-teardown: met**, with one assumption in the last clause.

- *The record comes before the teardown, and the teardown does not raise the peak*: yes;
  there is no teardown, and 1305 MiB with one.
- *Peak RSS and wall recorded for one card*: 703, 709 and 764.
- *A stated budget, fitting the cap*: 1200 s and 2 GiB at 4 threads; the eight cards without a process
  card here are covered by the operator count alone.

**four-jet-enumeration-walk-serial: met.** The 4j line was profiled by phase and a 3j line by callgrind; the walk
has no allocation per candidate; W+0–4j was measured before and after, digest unchanged.

## Concepts corrected

- `process/subprocess-enumeration.md`: deduplication is per side and the product is
  not walked; the conserved-number filter is listed; the footnote names the current functions.
- `pipeline/diagrams-json.md`, `pipeline/enumerate-and-diagram-ranking.md`, `tooling/cli-output-modes.md`:
  what the record holds.

## Found

- **The zstd-19 encode is one thread and about 40 % of card 703's wall** (about 58 of 137 s).
  The orchestrator decided to leave the level and the thread, so that the bytes stay stable.
- **feyngraph's assignment is 43 % of a W+3j line's instructions**, over half of that
  collecting `Vec<usize>` in `AssignWorkspace::assign`
  (`feyngraph-assign-counts-allocation` has it).
- With a run card, `flavour_preview` clones every diagram set. Not measured.
