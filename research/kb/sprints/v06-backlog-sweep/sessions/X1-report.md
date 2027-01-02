---
type: Session Report
title: "X1 report: a fixed-beam event was labelled at another coupling than it was weighted at"
description: "The reweighter was right. select_event read the scale of the channel a point was sampled in, where its weight and its AQCDUP use the configuration drawn for it. Fixed; all events agree exactly. Labels of mixed-order cards move on 0.5% of events, nothing else moves. The audit no longer names a subprocess that matches."
status: draft
tags: [sprint-p, reweighting, fixed-beam, clustering-scale, event-labels, error-messages]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: brief, resource: "X1.md", title: "X1 brief"}
  - {id: jw1, resource: "../../v021-fixes/sessions/J-W1-report.md", title: "J-W1 report, Found 6"}
---
Branch `sprint-p/X1`, off f543d963. Code commits: 94f48e50 (the coupling) and
a1c52605 (the message).

## 1. The cause

The reweighter was right and the integrand's own reference was wrong.

Under the clustering scale (`dynamical_scale_choice = -1`) a point's scale is
clustered in an integration configuration **drawn** from the point's trailing
uniform. Three readers need it:

| reader | configuration used before |
|---|---|
| the integrand's value, so the weight and σ | drawn |
| `record_scales`, so `SCALUP` and `AQCDUP` | drawn |
| `FixedBeamIntegrand::select_event`: helicity, flow, subprocess, and the `\|M\|²` the audit compares | the channel the point was **sampled** in |

The reweighter evaluates at the recorded `AQCDUP`, so it agreed with the weight
and not with `select_event`.

**Per event** (a throwaway probe on the starting commit, not committed; 20 000
requested events a card, seed 7). "Beyond" counts events whose two `|M|²` differ
by more than 1e-9:

| card | events | sampled = drawn | beyond | worst | exponent of αs(drawn)/αs(sampled) |
|---|---|---|---|---|---|
| `g g > z u u~, z > e+ e-` | 19 947 | 10 984 | 8 169 | 27% | 2.0000000 on every one |
| `g g > z u u~` | 19 912 | 9 195 | 9 489 | 33% | 2.0000000 on every one |
| `g g > z u u~, z > u u~`, `cut_decays = T` (200 events) | 198 | 91 | 98 | 21% | 2.0000000 on every one |
| `u u~ > u u~ g QED=2 QCD=3` | 19 832 | 5 383 | 3 447 | 40% | 2.50 to 3.12 (mixed orders) |
| `u u~ > d d~ g QED=2 QCD=3` | 19 824 | 3 374 | 4 637 | 118% | 0.65 to 3.16 (mixed orders) |

On every event of all five cards:
- no event differs without the two couplings differing, nor the reverse;
- `AQCDUP` equals the coupling the trial was evaluated at, bit for bit;
- the reweighter's `|M|²` equals the integrand's at the drawn configuration, bit
  for bit. That is what explains the mixed-order rows, where no single power can;
- the reweighter's legs are the record's, in one assignment for every event of a card.

So neither the decay nor the identical particles matter: `g g > z u u~` alone
failed too.

**Reproduction on f543d963** (200 events, no-op card, helicity-summed): 76 events
beyond 1e-9 at up to 20% on `z > e+ e-`, and 98 of 198 at up to 21% on
`z > u u~`. At `cut_decays = T` the first card gives the 73 of 200 the brief quotes.

## 2. Which runs were affected

| scale | starting commit |
|---|---|
| fixed | clean |
| `dynamical_scale_choice = 3`, `4` | clean: no configuration is drawn |
| `1`, `2` | refused at `integrate` ("no reference run selects 1, 2 or 5") |
| clustering, `sde_strategy = 1` or `2` | affected |
| clustering, configurations at one scale (`g g > u u~ g`, `u u~ > e+ e- g`) | clean |

**Proton beams are not affected.** `ProtonIntegrand::select_event` does not look
up a scale. It reads `event.group_scales`, the scales stored with the point when it
was weighted, and applies their `mu_r` to the drawn group and beam ordering.
Checked on the starting commit with `g g > z u u~, z > e+ e-` at 13 TeV,
NNPDF23, clustering scale: 997 events, 997 different couplings, largest
deviation 0.

**Did a wrong number get past the audit?** No reweighting weight did. Each ratio
is taken at the recorded coupling, which is the right one, and any event whose
two `|M|²` differed refused the file. What was silent is the **labels**, with or
without a reweight card (§3).

**Did a released file carry a wrong `SCALUP` or `AQCDUP`?** No. Both come from
`record_scales`, which reads the drawn configuration. Evidence: the bit-for-bit
equality above; identical scale fields before and after the fix (§3); and the new
library test, which recovers the weight of 1200 points from the recorded coupling.

## 3. What the fix changes in an unchanged card's files

`select_event` takes the point's own coordinates and applies the scale of the drawn
configuration. Same grid, same seed, f543d963 against the fix:

| card | events | `<init>` (σ), weights, momenta, `SCALUP`, `AQCDUP` | `SPINUP` moved | `ICOLUP` moved |
|---|---|---|---|---|
| `g g > z u u~, z > e+ e-` | 5 000 | file byte-identical | 0 | 0 |
| `g g > z u u~` | 20 000 | file byte-identical | 0 | 0 |
| `u u~ > u u~ g QED=2 QCD=3` | 20 000 | file byte-identical | 0 | 0 |
| **`u u~ > d d~ g QED=2 QCD=3`** | 20 000 | identical | **97** | **31** |
| fixed scale; choice 3 | 2 000 each | file byte-identical | 0 | 0 |

With one αs power in every diagram the coupling cancels in the shares. With mixed
orders it does not.

**Against the amplitude's own shares at the recorded scale.** Summed over the
19 824 drawn events of the `d d~ g` row, the largest shift of a helicity's share was
+0.32% of itself (share 9.8%), and the mean distance between an event's two
helicity distributions was 2.0e-3. For flows the distance was 3.0e-4, and the
largest shift was 1.7% of a flow that holds 0.03% of events. The labels drawn
after the fix follow the shares at the recorded scale, with a largest pull of 1.60
over 8 helicities and 0.67 over 4 flows.

The counts alone could not have shown the bias: before the fix the pulls
were 1.60 and 0.24. The shares above are computed, not sampled. Individual events
can be far off where one order nearly cancels.

One pull on `u u~ > u u~ g` read 3.18, the same before and after the fix. Six more
seeds (119 000 events) put that helicity at 0.94, so it was a fluctuation.

## 4. The message

Before: every `|M|²` difference was "another subprocess". Under MadGraph's default
ratio, in each event's own helicity, it was "another helicity" with advice to use
the summed ratio, which would not have helped. Now:
- flavours differ: "reweighting evaluated N of M events in another subprocess than
  the integrand drew them in", with the first such event;
- only `|M|²` differs: "the reweighter's card-point |M|^2 differs from the
  integrand's on N of M events, by up to X relative, in the flavours the events
  record (a coupling, leg order, beam ordering or pairing share the two take
  differently)". The first event's line gives the coupling;
- "another helicity" is kept for events whose summed `|M|²` agrees.

After the fix no known card reaches the second message.

## 5. Signatures

`FixedBeamIntegrand::select_event(&self, momenta, channel, point: &[f64], u)`:
`point` is the accepted point's own `u`. The five calls outside `hadronic.rs` and
`source.rs` (`validate_lhef`, `validate_samples`, `validate_sigma`) had the same
defect.

## 6. Tests

| test | compares | cannot see | mutation |
|---|---|---|---|
| `hadronic::event_coupling_tests::a_fixed_beam_event_has_one_coupling` | on 600 points each of a pure and a mixed-order process: value, selected `\|M\|²`, helicity and its `\|M\|²`, against the amplitude bound afresh at the recorded coupling. The couplings of the two configurations differ on 358 and 169 points | whether the drawn configuration is MadGraph's; the compiled amplitude both sides share; the flow draw | M1 |
| `cli_reweight_fixed_beams` (3) | a whole run: the audit's count is zero, the no-op weight is the event's own; two decay chains helicity-summed, one process in its own helicity | a coupling the record and the integrand both take wrongly | M1 |
| `audit::tests::another_subprocess_is_refused_by_name` | real amplitudes: `u u~` reweighted as `d d~` (other `\|M\|²`) and as `c c~` (same `\|M\|²`) | an index error in the event source itself | M2 |
| `audit::tests::another_coupling_is_not_called_another_subprocess` | both ratios, αs 0.108 against 0.118 | which of the causes listed in the message it was | M3, M4 |

Mutations, each applied alone to a1c52605:
- **M1**, `select_event` applies the sampling channel's scale: the library test fails
  ("the selection's |M|^2: 4.0365e-3 against 4.5545e-3"), and the three CLI tests fail
  with 73 of 200, 98 of 198 and 95 of 199 events beyond 1e-9.
- **M2**, the flavour comparison dropped: `another_subprocess_is_refused_by_name` fails.
- **M3**, an `|M|²` difference called another subprocess:
  `another_coupling_is_not_called_another_subprocess` fails.
- **M4**, the `|M|²` comparison dropped: the same test fails, as nothing is refused.

## 7. Gate

On 14b9af80, with the integration branch at 73993bf0 merged:

| command | result |
|---|---|
| `cargo fmt --all --check` | clean |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| the same with `--features vibegraph/extended-validation,vibegraph-lib/extended-validation` | clean |
| `cargo test --workspace --no-fail-fast` | 2626 passed, 0 failed, 30 ignored |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | 2626 passed, 0 failed, 30 ignored |

Banked targets, `--profile release-debug --features extended-validation`, on
57769ea6. The later merge changed no library, binary or validation test source:

| target | result |
|---|---|
| `reweight_mg_oracle`, `cli_reweight_proton` (what `validate-reweight` runs) | 1 and 3 passed; the proton audits checked 4972 and 2976 events, 0 mismatches |
| `validate_lhef` | 3 passed |
| `validate_samples` | 7 passed, 4 ignored |
| `validate_unweighting` | 1 passed |
| `cli_generate_proton` | 13 passed, 2 ignored |
| `cli_reweight_fixed_beams` | 3 passed |

The targets were run with `cargo test` directly, because `pixi run validate-lhef`
and its like start MadGraph regenerations. The whole banked layer
(`pixi run validate`) was **not** run: no σ path changed, and the sprint's CI
rehearsal runs it. `validate_sigma`, whose two probes changed by one argument, was
compiled and linted only.

**The no-op card after the fix** (up to 2000 events a card): 0 beyond 1e-9 and a largest
deviation of exactly 0 on `g g > z u u~, z > e+ e-` (1992 events, and 1994 under
`sde_strategy = 2`), `g g > z u u~, z > u u~` (1985), `g g > z u u~` (1996),
`u u~ > d d~ g` (1991) and `u u~ > u u~ g` (1984), the last two at mixed orders.

## 8. The item's `closes_when`

`fixed-beam-reweight-audit-names-wrong-cause`:
- "Per-event dumps of both |M|²'s and the leg assignment locate the difference":
  **met**, §1.
- "fixed-beam reweighting of such a card either agrees with the integrand or is
  refused naming the real cause": **met**, it agrees exactly, §7.
- "and a test pins it": **met**, §6.

## 9. Brief, deviations, concepts

- The brief asks whether the reweighter reads a wrong αs. It does not: the
  integrand's label step did. The fix is therefore in `hadronic.rs`, `source.rs`
  and `audit.rs`, outside the brief's files. The orchestrator approved that before
  the edit.
- One `mod` line in `hadronic.rs` beyond `select_event`, for the new test file.
- Concepts corrected: none. The
  [configuration draw](../../../scales-pdf/clustering-configuration-draw.md) already
  says that its fallback is the only place the sampling channel reaches a scale.
  That was false for fixed-beam labels and is now true.
- Decision for the orchestrator to record: §3, labels of unchanged mixed-order
  fixed-beam cards.

## 10. Found

None.
