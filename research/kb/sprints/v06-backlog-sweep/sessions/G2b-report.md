---
type: Session Report
title: "G2b report: amplitude == and > on an order with a negative power"
description: "ORDER==v now spends its value vertex by vertex and has MadGraph's diagram counts on every surveyed row, with one row's nine diagrams compared with MadGraph's AMP() one by one; == and > with a negative value are refused by name; the collator and the text on two toy models are corrected."
status: draft
tags: [diagrams, coupling-orders, madgraph, validation, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Branch `sprint-p/G2`, continued after [G2](G2-report.md) was merged. Three parts:
`order-equality-keeps-diagrams-madgraph-drops` (A),
`order-above-negative-value-keeps-too-many` (B), and G2's Found 5 and 6 (C).

## A. `ORDER==v`: met

`walk_assignments` adds the value of `==` to the budgets `reduction` spends vertex by
vertex. That is the whole production change.

Counts on `vibegraph_toy_negorder_UFO`; "none" is MadGraph's `NoDiagramException` and
`DiagramError::NoDiagrams` here. Before is this branch with the change taken out.

| process | before | now | MadGraph 3.7.1 |
|---|---|---|---|
| `fw~ fw > xw xw QED==0` | 1 | none | none |
| `xw xw > xw xw QED==0` | 6 | 3 | 3 |
| `fw~ fw > xw xw xw QED==1` | 12 | 9 | 9 |
| `fw~ fw > vw vw xw xw QED==0` | 3 | none | none |
| `fw~ fw > vw vw xw xw QED==2` | 28 | 21 | 21 |
| `xw xw > xw xw xw QED==1` | 55 | 34 | 34 |
| `vw vw > xw xw xw QED==1` | 12 | 9 | 9 |
| `fw~ fw > xw xw xw QED==1 QED^2==2` | 12 | 9 | 9 |

`signed_order_constraints.rs` enforces these, `QED==0` to `QED==4` on all five surveyed
processes (25 rows), and three `WEIGHTED==n` rows. The rows not in the table had
MadGraph's count before and have it now.

- **Which diagrams are kept.** `ffx_to_xwxwxw_qed1_toy_negorder` in
  `standalone_jamps.rs`: the nine diagrams of `fw~ fw > xw xw xw QED==1` match MadGraph's
  nine `AMP()` one to one, per helicity at three points. Without the change the row fails
  on its diagram count. It is blind to a process-wide phase, like its neighbours.
  `gen_standalone_jamps.py` had to learn the split-order `matrix.f` that `==` makes
  MadGraph write; an existing row regenerated with it is byte-identical.
- **An `==` that leaves nothing** ends in `NoDiagrams` naming the process, as MadGraph's
  does: `an_equality_that_leaves_no_diagram_is_refused`.
- **A squared `==` is not touched.** It reaches the enumeration as a `<=` bound.
  `QED^2==2` keeps 12 diagrams and `QED^2==4` keeps 28, MadGraph's counts, with and
  without the change.
- **`=` and `<=` rows and every banked process** keep their counts: `negative_orders.rs`
  and `validate-diagrams` pass unmodified.

### Who is affected

- **Releases:** v0.2.2 to v0.5.1, every release since negative orders are read. v0.2.1
  and earlier store a power as unsigned and have no budgets, so they never reached the case.
- **Models in this repository:** of the `couplings.py` under `validation/ufo` and the
  pinned MadGraph's `models/`, only `vibegraph_toy_negorder_UFO` has a coupling with a
  negative order. No banked number can have been wrong. `SMEFT_alpha_UFO`, which has
  one, is not vendored. A user's own model with such a vertex, and a card with `==` on
  that order, gets a wrong cross section from those releases.

## B. A negative value under `==` or `>`: refused, decision wanted on record

`Unsupported::NegativeAmplitudeOrder`, raised where the card is checked, so it names the
constraint and applies to every model.

- `ORDER==v`, `v < 0`: MadGraph refuses it. It counts the value and the squared constraint
  derived from it as two negative constraints.
- `ORDER>v`, `v < 0`: refused rather than reproduced. MadGraph's reading is the squared
  constraint `ORDER^2>2v` counted from the lowest order present. It drops diagrams the
  written comparison keeps (16 of 28 left for `QED>-1`), and where three or more
  powers are present it can also drop pair products between those left, so matching the
  count alone could still give a wrong |M|². (Read from the source; no toy row shows it.) This crate
  already refuses exactly that squared constraint (`NegativeSquaredOrder`), because its
  target cannot be derived again from the recorded diagrams. Reproducing the amplitude
  form means lifting that refusal first.

The refusal is wider than MadGraph's differing reading in two cases: `ORDER>v` in a
decay-chain line, and `ORDER>v` beside an explicit squared constraint on the same order.
MadGraph derives no squared constraint there, and the plain comparison would be right. I
kept one rule, since with no negative vertex `ORDER>v` with `v < 0` says nothing and can
be left out of the card.

## C. Small corrections

- The collator reports a failed gate cell without a note once. New test
  `a_failed_gate_without_a_note_is_reported_once`.
- `toy-ufo-models.md` and `validation/ufo/README.md`: the Majorana and number-violating
  toys have nine `AMP()` rows and are no refusal fixtures. Two sentences that called
  charge conjugation unsupported went with it, and the README's negative-order section
  names the new table and `==`.

## Mutations

| mutation | fails |
|---|---|
| `ExactEq` out of the budgets | `signed_order_comparisons_keep_madgraphs_counts` (8 rows), `an_equality_that_leaves_no_diagram_is_refused`, `ffx_to_xwxwxw_qed1_toy_negorder` |
| vertices spent in the reverse order | the same three, and `a_bound_is_spent_vertex_by_vertex_in_madgraph_order` |
| two of the nine graphs exchanged in the pairing | `ffx_to_xwxwxw_qed1_toy_negorder` |
| amplitude refusal removed | `a_negative_amplitude_order_is_supported_under_le_only`, `a_negative_value_under_a_strict_comparison_is_refused` |
| the collator's second problem restored | `a_failed_gate_without_a_note_is_reported_once` |

## Found

1. `validation/ufo/vibegraph_toy_negorder_UFO/py3_model.pkl` is committed on the
   integration branch. It came in with the merge commit 05a6c7e4 and is in neither
   parent. It is MadGraph's model cache, written beside a UFO imported in place, and holds
   an absolute path. It should be removed; I left it, as I did not add it. `*.pkl` under
   `validation/ufo` is not ignored, so it can happen again.
2. `smeft-alpha-negative-order-oracles-not-banked` says the toy's standalone table needs a
   `restrict_full.dat` first. It did not: the model is imported whole. The toy's half of
   that item is now done; `SMEFT_alpha` and its σ row are open.

## Gate

On b4ac1d7d, pushed, with the integration branch merged at 14b73259. Only this report
changed afterwards.

| command | result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| the same with `--features vibegraph/extended-validation,vibegraph-lib/extended-validation` | exit 0 |
| `cargo test --workspace --no-fail-fast` | 2694 passed, 0 failed, 32 ignored |
| `cargo test --locked --workspace --no-fail-fast`, checkout without the submodule | 2694 passed, 0 failed, 32 ignored |
| `pixi run --skip-deps -e helas-validation validate-helas` | 1 passed |
| `pixi run --skip-deps -e madgraph validate-amplitudes` | 51 passed |
| `pixi run --skip-deps -e madgraph validate-diagrams` | 63 passed |
| `pixi run kb-lint` | 0 errors, 11 warnings, none on this report |

Not run: the full `pixi run --skip-deps validate` (cross sections and samples). No model it
reads has a negative order, so the budgets change nothing there.
