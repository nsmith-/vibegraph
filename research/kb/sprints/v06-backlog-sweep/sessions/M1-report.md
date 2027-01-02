---
type: Session Report
title: "M1 report: scan-maxima, grid format 31, and the two numbers of generate"
description: "vibegraph scan-maxima scans a grid's maxima once and stores them, generate reads a chosen scan by default, format 31 records the scan and each process line's cross section, and generate reports its largest weight and most copies."
status: draft
tags: [sprint-p, report, unweighting, maxima, artifact, generate, cli]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Brief: [M1](M1.md). Design: [the production maxima scan](../../../events/production-maxima-scan.md),
built as written but for the deviations below. Branch `sprint-p/M1` from `27a5600`, with the
integration branch merged in.

## What changed

| Commit | Change |
|---|---|
| `428b52e` | Every global option pins its `display_order` |
| `34478ff` | `generate`'s result: `largest_weight_over_maximum`, `most_copies`, `acceptance`, `max_scale`, `maxima_scan`; `integrate` and `inspect` carry `maxima_scan` |
| `59169c4` | **P10, alone:** the `maxima …` header line and the two words in the closing comment |
| `378b19d` | `write_to_path` writes a hidden sibling and renames it |
| `a1c69b8` | **Format 31:** `maxima_scan`, `process_lines`, `StoredScanBudget::ScaledShare` |
| `227722e` | The scan `integrate` stores no longer repeats the decomposition's log |
| `fac2233` | The recipe rule: flag, else a chosen scan, else the default |
| `37af173` | `vibegraph scan-maxima` |
| `c0c84c4` | documentation and concepts |
| `c659889` | `-o` on a directory refused before the scan; test 6 strengthened |

**Reverting alone.** `git revert 59169c4` applies cleanly on `c1cb130` and builds, and the library's tests pass.
Two later tests read the comments, so the revert must drop the header check in `a_bare_generate_reads_the_chosen_scan` and the
closing-comment check in `the_largest_weight_and_the_most_copies_are_the_files` with it; the other 13 of that file pass.
**The format bump cannot be reverted alone:** the command needs the record it stores. It reverts after the
commits built on it (`c659889`, `c0c84c4`, `37af173`, `fac2233`, in that order) without a conflict, and the workspace then
compiles at format 30. Its tests were not run in that state.

**Process lines (from M2's list).** The artifact holds σ and its error per line, and why it is zero.
`inspect` reports them as `integrate` did, and `null` for an older file. Every run of
`cli_process_lines` now compares the two.

**Repeated warnings (from M2's list).** On `p p > e+ e-` with `+ j`, the starting commit warns of the
two multiplicities twice, and this branch once. The log loses those lines and nothing else. The
scan still *decomposes* the card again, in silence: sharing the integrand would change the signature of
`scan_maxima`, for a cost that is small beside the scan.

## The defect on the starting commit

Binary of `27a5600`: `generate --max-truncation 0 --scan-points 'share*2'` scans in every job, and no command
stores such a scan. `integrate` on the two-multiplicity card prints the `ickkw = 0` warning at two places
in its log. `write_to_path` was `std::fs::write` on the target.

## Evidence

### An unchanged command line keeps its events

`release-debug` binaries of `27a5600` and `37af173`, 2000 events per job, `--seed 5`. Three cards:
`e+ e- > u u~ g` at fixed beams, `p p > e+ e-` with `+ j`, and `pp_to_ttx_0j1j_mlm`. Each under `quota`, `unit`
and `buffer`, and three more with flags (`share*2` at 0, `0.01` with `--max-scale 2`, `--rescan`).

- New binary on the old binary's format-30 grids: SHA-256 of the event records equal in 12 of 12.
- New binary on grids it integrated itself: equal in 12 of 12.
- The whole file, on the proton card: one header line and two words in the closing comment are new.

### M0's table, with the shipped command

`scan-maxima --seed s`, then `generate --seed s --nevents 10000` under `quota`; ten seeds a row, mean and its
error. The grids are M0's commands again: ee 89.19 ± 0.31 fb as M0 has it, DY 685.0 ± 1.3 pb.
"Expected" is the acceptance that `scan-maxima` printed.

| Grid | truncation, budget | copies % | M0 | acceptance % | M0 | realised / expected | largest weight over maximum, median and most |
|---|---|---|---|---|---|---|---|
| ee | 0.01, `share` | 1.347 ± 0.123 | 1.44 | 3.03 ± 0.17 | 3.83 | 0.987 ± 0.003 | 9.2, 24.1 |
| ee | 0.003, `share` | 0.820 ± 0.074 | 0.75 | 2.27 ± 0.12 | 2.50 | 0.988 ± 0.003 | 11.3, 50.7 |
| ee | 0.003, `share*16` | 0.342 ± 0.036 | 0.31 | 1.51 ± 0.14 | 1.22 | 0.994 ± 0.003 | 5.4, 21.5 |
| ee | 0, `share` | 0.622 ± 0.041 | 0.59 | 2.10 ± 0.08 | 2.32 | 0.993 ± 0.004 | 9.5, 11.3 |
| ee | 0, `share*4` | 0.256 ± 0.032 | 0.24 | 1.27 ± 0.04 | 1.30 | 0.995 ± 0.003 | 5.2, 11.3 |
| ee | 0, `share*16` | 0.096 ± 0.014 | 0.098 | 0.73 ± 0.05 | 0.67 | 0.995 ± 0.002 | 3.5, 5.0 |
| DY | 0.01, `share` | 0.984 ± 0.059 | 0.98 | 14.00 ± 0.58 | 14.6 | 0.996 ± 0.004 | 6.0, 15.0 |
| DY | 0.003, `share` | 0.353 ± 0.054 | 0.35 | 7.81 ± 0.34 | 8.01 | 0.999 ± 0.002 | 4.8, 18.3 |
| DY | 0.003, `share*16` | 0.287 ± 0.022 | 0.29 | 6.86 ± 0.24 | 6.38 | 1.009 ± 0.004 | 3.5, 7.8 |
| DY | 0, `share` | 0.126 ± 0.022 | 0.12 | 3.19 ± 0.31 | 2.99 | 1.004 ± 0.003 | 4.2, 18.3 |
| DY | 0, `share*4` | 0.039 ± 0.011 | 0.041 | 2.40 ± 0.16 | 2.17 | 1.002 ± 0.002 | 2.6, 10.2 |
| DY | 0, `share*16` | 0.023 ± 0.007 | 0.018 | 1.85 ± 0.11 | 1.92 | 1.008 ± 0.002 | 2.5, 7.1 |

The realised acceptance falls below the expected one by the share of σ above the maxima, 1.2% on ee's default row. DY's
last row reads 1.008 ± 0.002; on 16 fresh seeds of 20 000 events and one stored scan it is 1.0029 ± 0.0018, and the
integration's own error adds 0.0019.

The ee rows at `share` scatter: M0 has 3.83% at 0.01, this table 3.03 ± 0.17%. That is the scan seeds (one scan spreads by 1.2
points). Another 20 seeds give 3.88 ± 0.26%, and another 20 give 3.37 ± 0.27%. Exactly: on twelve seeds, the
starting commit's `generate --max-truncation 0.01` scanning for itself, and `scan-maxima` on that scan seed
followed by a bare `generate`, write the same event records, 12 of 12.

What this cannot see: a region the grid never samples.

### Shards share one scan, and merge to the long run

`scan-maxima --max-truncation 0.01 --scan-points 'share*16'`, then 40 shards on 40 seeds against one run
with their total. `buffer` writes each weight, so the region is the share of the cross section whose weight is above
1, 2 and 4 times the stored maximum. Errors: the spread of the 40 shards, and of 40 blocks of the long run.

| Grid | weight above | 40 shards merged | one run | pull |
|---|---|---|---|---|
| ee | 1 | 2.871 ± 0.079% | 2.838 ± 0.078% | +0.30 |
| ee | 2 | 1.044 ± 0.066% | 1.027 ± 0.076% | +0.17 |
| ee | 4 | 0.378 ± 0.050% | 0.386 ± 0.055% | -0.11 |
| DY | 1 | 3.719 ± 0.081% | 3.775 ± 0.084% | -0.48 |
| DY | 2 | 0.960 ± 0.064% | 0.919 ± 0.056% | +0.49 |
| DY | 4 | 0.122 ± 0.022% | 0.087 ± 0.026% | +1.01 |

2500 events a shard, 100 000 in the long run.

The `maxima …` header line and `maxima_scan` are the same in all 41 files of each grid. This shows the
merge is fair. It is not evidence for a bias without the shared scan: M0 found none.

### Help

The commit that adds the command changes `docs/src/cli/reference.md` by 72 added lines and none removed: its own section, and
its line in the command list.

### The design's 18 tests, and the mutation that fails each

`cli_scan_maxima.rs` unless another file is named. Mutations were applied one at a time.

| # | Test | Mutation → output |
|---|---|---|
| 1 | `the_recipe_of_integrate_reproduces_its_maxima` | the scan seeded with the artifact's seed → scan seed 7 for 1554455161, other maxima |
| 2 | `a_bare_generate_reads_the_chosen_scan` | the chosen scan ignored by the recipe → log levels `[]` for `["INFO"]` |
| 3 | `buffer_reads_a_chosen_scan_and_no_other` | `integrate`'s scan counted as chosen → `"integrate"` for `"generate"` |
| 4 | `a_rescan_on_the_stored_seed_writes_the_same_file` | the header's seed taken from the source of the maxima → files differ |
| 5 | `a_flag_against_a_chosen_scan_warns_and_keeps_the_other_setting` | mismatch logged at `info` → `["INFO"]` for `["WARN"]`; unnamed budget from the default → `share` for `share*4` |
| 6 | `a_larger_budget_never_lowers_a_maximum` | scan seed mixed with K → a maximum falls within four budgets, and test 1 gets seed 1554449721 |
| 7 | `a_format_30_artifact_generates_as_before`; `a_version_30_artifact_is_read_with_no_scan_record` (`artifact.rs`) | the reader's 30 arm removed → both fail: the file is not read |
| 8 | `the_stored_budgets_keep_their_tags` (`artifact.rs`) | a variant inserted first → tag `[1, 0, 0, 0]` for `[0, 0, 0, 0]` |
| 9 | `only_the_maxima_and_their_record_change` | another digest recorded → digests differ |
| 10 | `an_existing_output_needs_force` | the check dropped → kind `artifact` for `io` |
| 11 | `a_failed_write_leaves_the_old_file` (`artifact.rs`) | the plain write restored → the failed write has changed the old file |
| 12 | `the_largest_weight_and_the_most_copies_are_the_files` | the first part's ratio for all → the file's copies exceed the reported ratio |
| 13 | `buffer_reports_the_weight_it_writes_over_its_maximum` | the ratio taken before `--max-scale` → twice the file's |
| 14 | `the_expected_acceptance_is_what_a_run_does` | the unit factor dropped → 2.98e7 for 0.0766 |
| 15 | `the_closing_records_copies_and_largest_weight_are_read_by_name` (`lhef/emit.rs`) | the two pairs on a line of their own → `None` for `Some(4)` |
| 16 | `a_signed_card_is_refused_as_generate_refuses_it`, `a_stopped_scan_writes_nothing` | the refusal reworded → kind `artifact` for `run`; the stop request not passed on → a file is written |
| 17 | `cli_reference_docs`; `every_global_argument_pins_its_place_in_the_help` (`main.rs`) | one global without `display_order` → fails |
| 18 | `the_results_carry_the_scan_under_fixed_keys` | `empty_channels` renamed → key lists differ |
| M2 | every run of `cli_process_lines` | the lines not stored → `inspect` reports `null`, fails |
| M2 | `the_stored_scan_repeats_no_warning_of_the_integration` (`cli_stored_maxima.rs`) | the guard off → 2 warnings for 1 |

On the first pass **mutation 6 was caught only by test 1**: with four channels and one step, unrelated scans pass
`a_larger_budget_never_lowers_a_maximum` 4 times in 10. It now climbs four budgets. What each cannot see is in its doc comment;
all are blind to a region neither side samples.

### Gates

The full gate on `c1cb130`, which has the integration branch of 2027-01-02 06:05 UTC merged in:

| Command | Result |
|---|---|
| `cargo fmt --all --check` | rc 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | rc 0 |
| the same with `--features vibegraph/extended-validation,vibegraph-lib/extended-validation` | rc 0 |
| `cargo test --workspace --no-fail-fast` | rc 0; 94 binaries, 2768 passed, 0 failed, 32 ignored |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | rc 0; 94 binaries, 2768 passed, 0 failed, 32 ignored |
| `bash validation/validate.sh` (holds `validate_unweighting`, `validate_samples`, `validate_samples_proton`, `validate_lhef`, `cli_generate_proton`) | rc 0; 125 binaries, 3342 passed, 0 failed, 120 ignored; 215 of 220 measured cells pass, 5 are warnings the manifest does not enforce |

The integration branch then gained T1, I1 and D2. That merge had three conflicts (`line_totals` and `line_results` in
`integrate.rs`, one pattern in `generate.rs`, one sentence in `overview.md`). On the merge, `38d055f`: `fmt` and both
`clippy` lines rc 0; the workspace run and the second checkout's run rc 0, each 96 binaries, 2805 passed, 0 failed, 32
ignored. `validate.sh` was still running on it at the hand-back.

Before both merges, on `c659889`: the workspace run had the one failure described below, and the second checkout's run had
none (2753 passed).


### A failure seen once, and not from this change

`cli_batch_stop::a_second_signal_takes_the_default_action` failed in one workspace run, made while two other
builds ran: exit 1 in place of death by SIGTERM. [M2](M2-report.md) saw the same. This branch edits
`signals.rs`, so the starting commit's binary and this branch's were compared, taking turns:

| | starting commit | this branch |
|---|---|---|
| two SIGTERMs 100 ms apart, machine loaded | 1 of 4 exit 1 | 1 of 4 |
| the same, idle | 0 of 10 | 0 of 10 |
| the process paused while both arrive | 7 of 8 | 7 of 8 |

## The backlog items, clause by clause

- **stored-maxima-scan-chosen-once: met.** A command scans an existing grid at a chosen truncation (0
  included) and budget (`share*K` included) and stores the result with its settings and expected
  acceptance; `generate` reads it by default; its result has the two numbers; the refusal is decided
  ([P9](../decisions/P9-no-refusal-above-a-weight-threshold.md): none).
- **new-subcommand-reorders-global-options: met,** if the command's line in the top-level list counts as its
  own. It cannot be avoided.

## Public library interface

**Changed**
- `generate::GenerateOptions`: `scan_points: Option<ScanBudget>`, `max_rule: Option<MaxRule>`; `max_rule_named` is gone
- `generate::GenerateSummary` gains `scan: ScanSummary`, `acceptance: f64`
- `lhef::emit::EmitSummary` gains `most_copies`, `largest_ratio`; `SampleRecord` gains `most_copies`, `largest_weight` (both `Option`)
- `artifact::IntegrateArtifact` gains `maxima_scan`, `process_lines`; `StoredScanBudget` gains `ScaledShare(u64)`, last

**Added**
- `artifact::{MaximaScanRecord, ScanOrigin, ProcessLineTotal, LineZero}`
- `generate::{ScanSummary, ScanSource, expected_acceptance, describe_scan_budget, describe_rule}`
- `lhef::emit::EventSource::largest_ratio`, with a default of 0
- `From` between `StoredScanBudget` and `ScanBudget` both ways; `Display for ScanBudget`

`StoredMaxima`, `StoredChannelMaximum` and the signature of `scan_maxima` are unchanged. On `feat-nlo`,
`generate/matched.rs` must call `recipe(options, None)` and pass its result with the channel count to
`stored_maxima_mismatch`, as the design says; both are private to `generate`.

**Colour flows.** The artifact stores nothing indexed by colour flow: maxima are per channel, on the full weight, and
`generate` compiles the flow tables again from the stored diagrams. A change of flow order needs no new format.

## Deviations from the design

- **No warning per empty channel from the command.** The library's scan already warns of channels without a point, and
  since M2 tells those without cross section from those with a share to miss. A second line per channel would contradict it.
- **`channels` and `empty_channels` are counts** in `scan-maxima`'s result, as schema 4 bounds a result by the card.
- **The summed maximum prints as `20.22 nb`,** not `2.022e1 nb`: the formatter the other commands use.
- `-o` in a directory that does not exist, or on a directory, is refused before the scan (kind `io`).
- A new phase name, `maxima_scan`, for the ldjson `phase` records.
- `integrate`'s closing text and `inspect`'s do not print the scan; their ldjson results do.

## Concepts corrected

- [Unweighting](../../../events/unweighting.md): `integrate` stores at 0.003, not 1%; the recipe rule.
- [LHEF weight strategy](../../../events/lhef-weight-strategy.md): what the scan budget buys, the two comments.
- [generate](../../../events/generate.md): the artifact floor is 24, not 22.
- [Artifact format versioning](../../../pipeline/artifact-format-versioning.md): current version 31, and how 26 to 30 are read.
- `docs/src/cli/overview.md`: the command, the recipe rule, the `share*K` sentence, the result keys.

## M0's list of defects

All four are fixed: the 1%, the `share*K` sentence, `write_to_path`, and the misplaced doc comments of `generate.rs`.

## Decisions

Taken: none beyond the design. Wanted: none.

## Found

- **`a_second_signal_takes_the_default_action` can fail on a loaded machine** (above). M2 and P1 met it too. Two signals
  merge when the process is not scheduled between them.
- **`integrate`'s maxima scan decomposes the card a second time.** Only its log is silenced; see above.

## Not run

- `pixi` is not installed, so its tasks' scripts were run directly. The oracle-layer and Pythia tasks of the
  `extended-validation` skill were not run (`validate-pythia` needs Pythia 8). `validate-unweighting`, `validate-generate-proton`
  and the samples and LHEF gates are test binaries of `validate.sh`.
- The tt grid of M0's table.
