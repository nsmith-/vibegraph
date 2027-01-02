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

Pending: the gate and mutation runs on `e3dba0a` have not finished. The claims below
that a mutation fails a test are not yet measured.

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
- **valdb's `gpdb/parse.py`** accepts schemas 1 to 3 and reads `len(result["channels"])`.
  It needs schema 4 and `channel_count` before a campaign uses this version.
