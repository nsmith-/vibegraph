---
type: Session Report
title: "M2 report: σ per process line, a bounded result record, and sampled faults that stop the run"
description: "The ldjson result (schema 4) counts configurations and channels instead of listing them and gives each process line its own cross section, naming the cut that zeroes one; the scan warning leaves out channels without cross section; a fault on a sampled point stops the run through the stop signal."
status: draft
tags: [sprint-p, report, ldjson, result-record, process-lines, cuts, unweighting, stop-signal]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Brief: [M2](M2.md). Branch `sprint-p/M2` from `f543d96`, with the integration
branch merged in. Decision taken by the orchestrator:
[P1](../decisions/P1-result-record-drops-channel-rows.md).

## What changed

One commit per item, in this order; item 1 is two, so the channel arrays can be
reverted alone.

| Commit | Change |
|---|---|
| `43756ff` | `configurations` leaves the ldjson result for `configuration_count`. Schema 3 → 4 |
| `b19bb5e` | `channels` leaves it for `channel_count`; `channel_points`, `channel_accepted`, `channel_floors` leave each iteration for one debug event, `points per channel` |
| `5fc6f6a` | A sampled-point fault raises the run's `StopSignal`; no event file is renamed into place after one |
| `473fe73` | The scan warning counts only channels whose banked σ is not zero, and says what share they carry |
| `610f7c1` | `process_lines` in the result, the warnings that name a zeroed line or phase space |
| `87ab7fa`, `7b01fe5`, `9144d49` and two more | tests, and the schema notes |

**Record, schema 4.** `process_lines` holds one entry per `generate`/`add process`
line, in card order: `line`, `process`, `process_id`, `sigma`, `sigma_err`,
`sigma_missing`, `zeroed_by`. `zeroed_by` is `null` or tagged `cuts` (`cut`, `why`),
`vanishing_matrix_element`, `no_weight`. `process_lines` is `null` from `inspect`:
the artifact does not hold it, and its format stays 30. The keys M1 adds
(`largest_weight_over_maximum`, `most_copies`, `acceptance`, `maxima_scan`, `max_scale`) are not
used here, and no `generate` field carries the acceptance already.

**Public library interface added.**
- `cuts::Cuts::unmet_rank_minimum() -> Option<UnmetRankMinimum>`
- `process_lines`: `SetLines::{of_enumeration, of_recorded, slots, slot_of, split_part}`,
  `PartLines::slots`, `SlotTotal`, `ZeroCause`, `CutCause`, `hadronic_totals`,
  `part_causes`, `fixed_energy_totals`
- `ProtonIntegrand::{use_process_lines, line_slot_count, groups_passed_cuts,
  configuration_share_count, stop_at_fault}`
- `FixedBeamIntegrand::{use_process_lines, configuration_share_count, stop_at_fault}`
- `MultiplicitySum::{groups_passed_cuts, stop_at_fault}`

`share_count()` on both integrands now includes the line slots; without
`use_process_lines` it is what it was.

**How a line's σ is measured.** From the run's own points. A phase space of one line
gives the line its σ. In one of several, each point's value is split over the lines
by further shares beside the configurations' shares. A flavour group that mixes lines
divides its term by the members' luminosities, under each ordering's cut, pairing
weight and matched reweighting.

## The defects on the starting commit

Binary of `f543d96`; card `p p > z j` + `p p > z j j`, `ptj = 20`, `ptj2min = 30`,
seed 1, `--neval 4000 --niter 3`:
- the `result` line is 36 380 bytes, with 157 `configurations` rows and 18 `channels` rows;
- `multiplicities[0]` has `sigma: 0.0` and no `WARN` names the process or `ptj2min`;
- `generate`: `3 of 18 channels produced no point in the weight scan and will never be
  drawn from ([0, 1, 2]); their share of the banked cross section is missing from the
  sample`, where their σ is 0.

Vanishing group, `g u > w+ d` + `g u > w+ b` under `sm-ckm` with `lamWS = 0`:
`2 of 4 channels produced no point in the weight scan … ([2, 3]); their share of the
banked cross section is missing from the sample`.

The sampled fault cannot be raised on the starting commit without the injection. The
mutations `no_stop_*` and `emit_check` below put its behaviour back one part at a time.

## Evidence

### Gates, on `86b7765`

| Command | Result |
|---|---|
| `cargo fmt --all --check` | rc 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | rc 0 |
| the same with `--features vibegraph/extended-validation,vibegraph-lib/extended-validation` | rc 0 |
| `cargo test --workspace --no-fail-fast` | rc 0; 91 binaries, 2710 passed, 0 failed, 32 ignored |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | rc 0; 91 binaries, 2710 passed, 0 failed, 32 ignored |
| `bash validation/validate.sh` (what `pixi run --skip-deps validate` runs; holds `validate_unweighting` and `cli_generate_proton`) | rc 0; 121 binaries, 3283 passed, 0 failed, 120 ignored; 215 of 220 measured cells pass, 5 are warnings the manifest does not enforce |

`pixi` is not installed in this container, so the scripts behind its tasks were run
directly. The three allowed fetches were made with `VIBEGRAPH_FETCH_CONSENT=1`; `zstd` was
installed from apt to unpack the reference bundle.

### An unchanged card keeps its numbers

Grid artifact and event file (`.lhe`, its header line with the artifact path removed)
of eight cards at a fixed seed, `release-debug` binary of `f543d96` against this
branch's before any other session's work was merged (`610f7c1`): `e+ e-`, one-line and
two-line `z j`, an HT scale, MLM, a decay, the zeroed-line card, and two lines under an
HT scale. All identical, at `--lanes 1` and at `--lanes 4`.

### Cost of the line slots

Instructions retired (`valgrind --tool=callgrind`, `-j 1`), from the difference of two
budgets so that setup cancels; and peak RSS of a run at `-j 4`.

| Card | lanes | base, instr./point | branch | change |
|---|---|---|---|---|
| one line | 1 | 99 023 | 99 125 | +0.10% |
| one line | 4 | 93 879 | 93 759 | −0.13% |
| two lines | 1 | 84 902 | 85 875 | +1.15% |
| two lines | 4 | 82 243 | 82 987 | +0.90% |

The one-line card's ±0.1% has both signs, so it bounds the difference and does not show
it to be zero. Peak RSS grows by 0.9 to 1.0 MB for 1, 2 and 24 lines alike (97.6 → 98.5 MB;
103.1 → 104.1 MB with 24 lines, 138 configurations, 26 channels): the shares are folded
over channels, so a line costs one sum and no per-channel table. Card 66 itself was not run.

Result line on those cards: 36 630 → 6 535 bytes (24 lines), 5 233 → 2 431 (one line).

### A line's σ against the line integrated alone

`g u > z u` + `g c > z c`, both `@3`, one phase space; 8 seeds, unweighted mean, 20 000 × 6:

| Line | alone (pb) | χ²/dof | as a line (pb) | χ²/dof | pull |
|---|---|---|---|---|---|
| `g u > z u` | 204.38 ± 0.10 | 0.42 | 204.40 ± 0.12 | 0.53 | +0.12 |
| `g c > z c` | 22.02 ± 0.01 | 0.48 | 22.01 ± 0.01 | 0.32 | −0.68 |

### Tests, what each cannot see, and the mutation that fails it

All 26 mutations were applied one at a time; each fails at least one test. On the first
pass **three survived**: dropping an ordering's cut, its pairing weight, or the members'
reweighting factors from the split of a mixed flavour group. The code was right and the
test weak: an exchanged ordering carries the direct one's luminosity, so the factors
cancelled. The test now also compares lines of one beam ordering against two, under a
density whose evolution depends on the flavour.

| Test | Compares | Cannot see | Mutation → output |
|---|---|---|---|
| `the_result_does_not_grow_with_the_artifacts_rows` | the record of a many-row artifact with 8 KiB | growth with lines or iterations, which is allowed | channel rows back → `96007 bytes`; configuration rows back → `684353 bytes` |
| `the_run_record_does_not_grow_with_the_channels` | records of a small card and one with ≥10× the channels | a constant overhead | channel rows back → `1942 bytes and 2875` |
| `the_debug_log_carries_each_iterations_points_per_channel` | the logged vectors with the run's | the vectors' own correctness | `channel_accepted` logs the points → `assertion failed: channel_accepted` |
| `the_ranking_carries_every_row_the_artifact_banks` | each `inspect --ranking` channel row with the artifact | a wrong value already banked | σ for its error → fails |
| `a_line_the_cuts_reject_whole_is_named_with_its_cut` | the item's card: σ, reason, both warnings | whether another cut would reject the line too | search for the unmet minimum one rank too high → fails |
| `a_phase_space_the_cuts_reject_whole_is_named_within_its_line` | the warning for a part of a passing line | – | warning off → `[]` |
| `a_single_particle_line_its_pt_minimum_cuts_stays_in_the_record` | a line the decomposition dropped | the decomposition's own text | slots reordered → fails |
| `a_vanishing_line_has_no_share_to_miss` | the scan's INFO and WARN on a vanishing group | a channel with a tiny nonzero σ | every empty channel warned of → fails; vanishing reason off → fails |
| `a_line_zeroed_by_no_provable_cut_names_the_cuts` | the generic reason | – | slots reordered → fails |
| `lines_sharing_a_phase_space_each_carry_their_own_cross_section` | each line with its own run | a bias both share | lines swapped → `22.19 together, 205.32 alone` |
| `a_diagram_artifact_tells_lines_apart_by_their_process_number` | the ambiguous case's reason and joint σ | – | ambiguity ignored → fails; number match off → fails |
| `fixed_energy_lines_each_carry_their_own_cross_section` | two polarizations with their own runs | – | lines swapped → `15.17 against 4.38 alone` |
| `a_line_s_share_of_a_mixed_group_is_the_value_of_the_line_alone` | point by point to 1e-9, and lanes 1 with 4 | a fault the one-line integrand shares | even split, no cut, no pairing weight, no reweighting: each fails |
| `a_fault_in_the_survey_ends_the_run_before_the_integration` | proton and fixed energy | – | either survey check deleted → `the integration was entered` |
| `a_fault_in_the_integration_ends_it_at_that_iteration` | iterations run, and the refusal's text | how soon within the iteration | either check after VEGAS deleted → wrong refusal; either stop request deleted → `40 iterations were run` |
| `a_fault_in_a_generation_leaves_no_event_file` | the output folder and the refusal | a crash of the machine itself | scan check or emission refusal deleted → wrong refusal |
| `an_empty_channel_misses_a_share_only_where_one_was_banked` | the split of empty channels | – | every channel called empty of σ → fails |

The injection is `VIBEGRAPH_FAULT_SAMPLED_POINT=N`, compiled only under
`debug_assertions`; a release build holds neither the variable nor the check.

### A failure seen once, and not from this change

`cli_batch_stop::a_second_signal_takes_the_default_action` failed in one workspace run
(on `620efaa`, two suites at once): exit 1 in place of death by SIGTERM. It then passed
80 of 80, on `f543d96` and the branch, idle and with 8 busy loops. Cause, shown on
`f543d96`: with the process paused while both signals arrive 100 ms apart, they merge into
one, the run stops gracefully and refuses with exit 1. The test assumes that the signal
thread is scheduled within its 100 ms.

## The backlog items, clause by clause

- **result-record-embeds-every-configuration: met.** Bounded independently of the
  configuration count (and of the channel count); tested under a fixed 8 KiB with σ,
  error and the multiplicity breakdown in place. The rows are in
  `inspect --ranking`, whose channel rows carry every field of the removed ones
  (`index`, `key`, `alpha`, `neval`, `sigma`, `sigma_err`, `chi2_per_dof`).
- **process-zeroed-by-cuts-not-flagged: met.** σ per line is in the record;
  `integrate` warns with the process and the cut for a whole line, and for a
  multiplicity or mass part inside a line that passes elsewhere; the scan warning no
  longer calls a zeroed channel's share missing;
  `a_line_the_cuts_reject_whole_is_named_with_its_cut` pins both on the item's card.
- **weight-scan-warning-counts-vanishing-channels-as-lost: met.** Such channels are
  an `INFO` line of their own; `a_vanishing_line_has_no_share_to_miss` runs a card
  with a vanishing group.
- **sampled-point-fault-refused-only-at-end: met.** A fault ends the integration at its
  iteration through `StopSignal`, and the survey at its own; `generate` leaves no file
  under any name; `cli_sampled_fault` drives a fault and checks both.

## Deviations, and where the brief was wrong

- The scan warning is in `vibegraph-lib/src/generate.rs`, not `unweight.rs`, which is
  not edited.
- "Deleting either `refuse_sampled_fault` call" counts two. There are four now: the
  fixed-energy path had none after its survey. Each one's deletion fails a test.
- `refuse_emitted_fault`, which removed a finished file, is gone with its unit test: the
  refusal now comes before the rename, so there is no such file. The end-to-end test
  replaces it.
- A cut is named only when a rank minimum (`ptj2min`, `ptl3min`, …) asks for more legs
  than the final state has. Every other cause says "the cuts".

- The schema 4 notes of `SCHEMA_VERSION` describe the `chi2_per_dof` of decision P5, in
  the orchestrator's words. The code is M3's: **until M3 merges, the note is ahead of
  the code**, which still computes version 3's value.

## Concepts corrected

- [CLI output modes](../../../tooling/cli-output-modes.md): what bounds the result's size.
- [Mixed-multiplicity integrand](../../../phase-space/mixed-multiplicity-integrand.md):
  a section on σ per process line.

## Found

- **A diagram artifact does not record the line of a set**, only its `@N`. A run started
  from one cannot separate neighbouring lines that share a number. The record says so
  (`sigma_missing`, type `lines_share_process_number`, with the lines and their joint σ).
  Storing the line would need an artifact field.
- **`inspect` has no `process_lines`**, because the grid artifact's format was not to
  move. If format 31 comes for another reason, one σ and error per line would fill it.
- **A zeroed part prints its σ as some 140 decimal zeros** (`σ = 0.000…0 ± 0.000…082 zb`),
  since its error is about 1e-146. Cosmetic, in `integrate::measurement`.
- **The maxima scan decomposes the card again**, so `integrate` prints the decomposition's
  warnings twice (`… single-particle final states … contribute nothing`). `f543d96` does
  the same.
- **`a_second_signal_takes_the_default_action` can fail on a loaded machine**, before this
  change too (see Evidence).
- **valdb's `gpdb/parse.py`** accepts schemas 1 to 3 and reads `len(result["channels"])`.
  It needs schema 4 and `channel_count` before a campaign uses this version.
