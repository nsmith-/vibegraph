---
type: Session Report
title: "Y1 report: hygiene review of sampling, cuts, generation and the command line"
description: "Findings of the review, each with its evidence and state. Three changes that broke the code passed every test and are now caught. A signal late in scan-maxima warns of a refusal that does not happen."
status: draft
tags: [sprint-p, hygiene, tests, signals, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: brief, resource: "Y1.md", title: "Y1 brief"}
---
Reviewed: `git diff 776b77f4...5f5352f` over the files of the brief. Line numbers
are at `dbf6d714`. `support.rs` was added to the files during the session. The final gate has not been run yet.

## Findings

Points: 1 comments and docs, 2 duplicates, 3 tests, 4 visibility, dead code, panics
and messages. "Checked" was run; "read" was only read.

### Fixed

| id | point | place | what was wrong | evidence | commit |
|---|---|---|---|---|---|
| F1 | 3 | `cli_batch_stop.rs`, second signal | two signals 100 ms apart can merge | checked: 20 of 20 under 8 busy loops on 4 cores; the old test failed | `5f5352f2` |
| F2 | 3 | `cli_batch_stop.rs`, the other tests | a 1 s sleep stood for "sampling has begun", a 200 ms timeout for "the stream has ended"; a failing test left its endless run behind | checked: the file passes 20 of 20 under the same load; a forced panic in a test that uses `Run` leaves 1 process with the old file, 0 with the new. The plain-text test was missed here: see F9 | `859337c9` |
| F3 | 2 | `vibegraph-cli/tests` | several ldjson parsers, model-copy loops and hand-sent signals | checked: the 14 default test files pass; `cli_smeft_contact_sigma` is only compiled | `cb18b4e5` |
| F4 | 2, 4 | `madevent_table.rs`, `refused_cards.rs`, `cli_onshell_veto.rs` | three readers of the reference rows' `overrides`; an unread field `compiled` | checked with a throwaway test: 96 and 13 card texts are identical, old against new, and 2 cards parse alike | `34ff1300` |
| F5 | 3 | `multiplicity.rs:1040` | with every flavour group called "passed the cuts" (M21), all tests run passed | checked: the new test fails on M21 | `5cfc5947` |
| F6 | 3 | the offset of a part's configurations among the shares | a wrong offset (M22) passed | checked: four tests fail on M22 now | `5cfc5947` |
| F7 | 3 | `proton/low_shat.rs` | not counting the powers of α_s (M8) passed | checked: the test fails on M8 now | `5cfc5947` |
| F8 | 1 | `signals.rs`, `output.rs`, headers of the refused-card tests | the docs left out `scan-maxima`, and called rows refused that agree | read | `dbf6d714` |
| F9 | 3 | `cli_batch_stop.rs` (plain text), `cli_phase_timing.rs`, `cli_scan_maxima.rs`, `cli_generate_output.rs` | each starts a long run outside the guard of F2 and left it behind on a failure; one waited 200 ms for "an iteration is under way"; one had to be signalled within a 4 s scan | checked: a forced panic in each of the four leaves 0 processes; each file, and `cli_worker_panic.rs`, passes 20 of 20 under 8 busy loops | `df276260` |
| Q1 | 4 | `scan_maxima.rs`, `signals.rs`, `main.rs` | a first SIGTERM after the scan warned that no artifact would be written, and it was written: 60 of 60 | the warning speaks of an unfinished scan only, and the run says that the artifact is written. The new test fails without that line. Exit status unchanged | `c5011ebc` |
| P1 | 2 | `proton/calibration.rs`, `proton/lanes.rs` | the same gather of momenta into lanes | checked: `p p > l+ l- j`, 4000 × 4, seed 3: the artifact is the same file before and after, at `--lanes 1` and at 4 | `537dd82d` |
| P2 | 4 | `hadronic.rs`, two places | `# Panics` omitted the panic of a pairing veto without `with_pairing_vetoes`. Read: both library callers go through it, so no card reaches it | documentation | `a50aabe8` |
| P3, P5 | 4 | `ConvergenceReport::largest_variance_share`, `MIN_EFFECTIVE_POINTS` (`support.rs`) | `pub`, used only inside the library | it compiles | `be7aa4ce` |
| P4 | 3 | `cli_mssm_sigma.rs` | read the submodule's models without naming them when absent | checked: with the model moved away the test says what it needs; with it, the three rows agree | `e3a83f41` |

### Waiting for an answer

| id | point | place | what is wrong | proposal | risk |
|---|---|---|---|---|---|
| Q2 | 4 | `support.rs`, `TooFewEffective` and `OneIteration` | the refusal says why and not what to do; only a signed proton run on the inverse-square map gets a hint. Read. | add that more points (`--neval`, `--niter`, or `--max-points` for a target run) may carry it. I recommend it. | the text of a refusal changes, which the brief rules out without your word |

### Held until you say that I1 is merged

Answered: not yet, its later commits are still in their gate.

| id | point | place | what is wrong | change |
|---|---|---|---|---|
| H1 | 2 | `proton.rs:4205`, `4599`, `4781`, `lanes.rs:957` | the pair of `OrderingLuminosity` is built four times, twice almost alike | a constructor for the two that match |
| H2 | 4 | `proton.rs:3265` | as P2 | the same sentence |
| H3 | 4 | `with_neutral_colourless`, `missing_et_is_set` (`cuts.rs:861`, `cuts.rs:164`), `line_slot_count` (`proton/process_lines.rs:78`) | `pub`, used only inside the library | `pub(crate)` |
| H4 | 1 | `cuts.rs:2384` | a doc line of 140 characters | wrap it |

### What I would leave alone

- **Panics.** The other added `panic!`, `expect` and asserts are invariants between our
  own functions. I found none that a card or a model reaches; this is by reading.
- **Long functions** the sprint made longer: `integrate.rs::run` 422 to 481 lines,
  `integrate_hadronic` 174 to 221, `budget::run_stage` 471 to 484. More than half a day.
- **The five-seed comparison** in `madevent_table`, `refused_cards` and
  `cli_onshell_veto`. Their limits differ, and one function would hide that.
- **`channel_cuts`** is `pub` for `validate_kt_cluster.rs`, a real outside use.
- **The two matches in `generate.rs::log_mismatch`**, and the two sums of the maxima.
- **`docs/` and the README**: read against the code; no mismatch found.
- **Comments that tell history or name a plan**: none found by a search of the added
  lines.

## Mutations

25 changes to the code, one build, the change chosen by an environment variable, in a
worktree at `5f5352f2`. Each was run against the unit tests of its modules and the CLI
test that names it, not against the whole suite. Without a change, all of them pass.

| result | changes |
|---|---|
| caught by the tests as they were | 1, 2, 4, 6, 7, 9 to 15, 17 to 20, 23, 24, 27, 28 |
| caught by `cut_decisions.rs`, outside the first set | 5 (isolation outside the partonic frame) |
| survived, caught now | 8, 21, 22 |
| survives | 3 |

**Change 3** drops the symmetry factor from a line's luminosity in
`proton/process_lines.rs`. `count_in_lines` divides by the sum over the lines, so a
factor that the whole group shares cancels. It can show only in a flavour group whose
members have different factors, and I know no card that makes one. I wrote a test on
`u u~ > g g` beside `c c~ > g g`; it passed with the change in, so I removed it.

20 and 28 remove two checks for the same fault, one at a time, and each is caught.

## Backlog items met

- `second-signal-test-races-under-load` (F1).
- `batch-stop-tests-leave-children-running` (F2).
- `cli-test-ldjson-parser-five-copies` (F3).

## Found

- `proton/process_lines.rs:139`, `record_line_luminosity`: no test notices when the
  member's symmetry factor is dropped (change 3 above). It needs a flavour group whose
  members have different factors.
- `process_lines.rs` (Y2's file): `split_part` and `slots_of` each work out the slot
  list. Read only.
- `refused_cards::pdf_dir` is one more copy for `cli-tests-define-pdf-dir-per-file`.
- `scan_maxima.rs:94`, `check_output`, is one more for `overwrite-refusal-five-copies`.
- `cache/lhapdf.rs:40`: `CVMFS_SETS_VAR` is `pub` and used only there. The file is in
  neither half's list.

## Gate

Not run yet. At `5cfc5947` and before the documentation
commit, `cargo fmt --all --check` and clippy, with default and with all features, were
clean. The workspace tests, the clean clone, `cargo doc`, the tracked-files check and
the feature-gated tests have not been run.
