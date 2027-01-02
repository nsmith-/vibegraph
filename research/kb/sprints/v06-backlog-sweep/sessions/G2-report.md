---
type: Session Report
title: "G2 report: hermetic tests for five untested rules"
description: "Hermetic tests for the signed coupling-order arms, the split JAMP2 and signed helicity filter, the pairing transfer bound, the chirality exchange and the report collator, each with the mutation it fails on; three places where this crate and MadGraph differ, pinned and not fixed."
status: draft
tags: [validation, tests, mutation, coupling-orders, squared-orders, chirality, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Branch `sprint-p/G2` off f543d96, merged with the integration branch at a7b3494.
Brief: [G2](G2.md). Tests only: the production diff is three `#[cfg(test)] mod …;`
lines in `vibegraph-lib` and one in `validation-report`. No public signature changed.

Three of the comparisons found this crate disagreeing with MadGraph. Each is pinned
as it is, localised, and left for a fix session ([Found](#found) 1 to 3).

## What changed

| file | change |
|---|---|
| `vibegraph-lib/src/diagrams/selector_tests.rs` (new) | the signed arms of `build_selector` alone |
| `vibegraph-lib/tests/signed_order_constraints.rs` (new) | the same comparisons through the whole enumeration, and the rows that differ |
| `validation/madgraph/gen_squared_order_jamps.py` | banks `JAMP2` per point, helicity and flow; new row `ee_to_mumu_np1`; the authored `cards/smeft/` cards and param-card edits |
| `validation/madgraph/squared_orders/*.json` | `jamp2` added to the three tables, no existing number moved (the diff has additions only); new `ee_to_mumu_np1.json` |
| `vibegraph-lib/tests/signed_split.rs` (new) | `JAMP2` and the helicity filter |
| `vibegraph-lib/src/helas/eval/signed_selection.rs` (new) | the signed helicity draw |
| `vibegraph-lib/tests/squared_orders.rs` | the new table added to `TABLES` |
| `vibegraph-lib/src/phasespace/pairing_transfer_tests.rs` (new) | the pairing a channel reads its transfer bounds from |
| `validation/ufo/vibegraph_toy_chiral_UFO/` (new), `validation/ufo/README.md` | the chiral toy |
| `validation/madgraph/gen_standalone_jamps.py`, `standalone/{ffx_to_hchc,vb_to_fhc}_toy_chiral.json`, `vibegraph-lib/tests/standalone_jamps.rs` | its two rows, beside the `toy_majorana` ones |
| `validation-report/src/collate_tests.rs` (new) | the collator's fixture harness |

`JAMP2` is MadEvent's: the generator extracts the generated `MATRIX1` of
`matrix1_orig.f` unmodified, calls it on one helicity at a time with `JAMP2` zeroed, and
requires its return value to equal the sum of the standalone output's chosen `RES(I)`.

## The mutations on the starting commit

@@BASE@@

## Each item

@@ITEMS@@

## Gate

@@GATE@@

## Deviations and brief errors

- `vibegraph-lib/tests/squared_orders.rs` is an existing test file the brief does not
  name. One line is added to its table list, so that the new table's classes, `RES` and
  JAMPs are checked as the other three are.
- The brief allows one added row in `gen_standalone_jamps.py`. There are two: one process
  has the chiral vertex at both ends of an internal line, the other has the vector
  attached on either side of it with the line running the other way.
- The item asks for "`QED==0`" as an example row. On this toy it is a row where the crate
  and MadGraph differ (Found 1), so the passing rows use other values and it is pinned.
- `split-signed-m2-sites-untested` names three sites. The signed draw (M11) is tested at
  unit level, as the brief says: `generate` refuses a signed selection before any draw.

## Found

1. **`ORDER==v` keeps diagrams MadGraph drops, on an order with a negative power.**
   `vibegraph_toy_negorder_UFO`, MadGraph 3.7.1 (`mg5_pinned.sh`):

   | process | here | MadGraph |
   |---|---|---|
   | `fw~ fw > xw xw QED==0` | 1 | refused, no diagrams |
   | `fw~ fw > xw xw xw QED==1` | 12 | 9 |
   | `xw xw > xw xw QED==0` | 6 | 3 |
   | `fw~ fw > vw vw xw xw QED==2` | 28 | 21 |

   MadGraph's `==` also records `v` in `orders`, so `reduce_orders` spends it vertex by
   vertex. Here the budgets of `walk_assignments` (`vibegraph-lib/src/diagrams/mod.rs:1575`)
   take `Le | Eq` only. Adding `| CouplingOp::ExactEq` there reproduced MadGraph on all 25
   `==` rows surveyed over five processes; the change was reverted. Reaches a user through
   any model with a negative order (`SMEFT_alpha_UFO`'s vev insertions are one) and changes σ.
2. **`ORDER>v` with `v < 0` keeps more than MadGraph**, same toy: `fw~ fw > xw xw QED>-1`
   4 against 3, `fw~ fw > xw xw xw QED>-1` 28 against 16, `QED>-2` 31 against 16. MadGraph
   also squares the constraint (`QED^2>2v`), and reads a negative squared value as counted
   from the lowest order present (`apply_negative_sq_order`). MadGraph refuses `==` with a
   negative value outright; this crate counts it (`fw~ fw > xw xw xw QED==-1` gives 3).
3. **The helicity filter keeps combinations whose interference vanishes.** In
   `u u~ > u u~ QCD^2==2` the signed `T_c` of four combinations is about `1e-17` of the
   sum. MadGraph drops them (`LIMHEL = 1e-8`) and so leaves them out of `JAMP2`, since
   `SMATRIX1` calls `MATRIX1` on the good helicities only. `HEL_PRUNE_REL = 1e-24`
   (`helas/eval/compile.rs:1329`) was chosen for `T_c = |M_c|²`, whose cancellation residue
   is the *square* of a rounding error; an interference's is linear. Six combinations
   survive against MadGraph's two, and the second flow's share of `JAMP2` at the first
   banked point is 0.682 against 0.637. |M|² and σ are unaffected. No event carries the
   wrong flow today, because `generate` refuses a signed selection; lifting that refusal
   would expose it. Pinned in `vanishing_interference_known_to_survive_the_filter`.
4. The `<=` arm of `apply_signed_constraint` is redundant in the full enumeration: the
   running budget already drops everything it drops. Only the selector's own test sees it.
5. The collator reports a *failed* gate cell that carries no note, in the manifest or the
   row, with a second problem reading "is informational and names no discrepancy"
   (`validation-report/src/main.rs`, the `mode == Mode::Info || worst.status ==
   Status::Fail` branch). The cell is not informational. Cosmetic: the run fails either way.
6. `research/kb/validation/toy-ufo-models.md` and the `vibegraph_toy_majorana_UFO` section
   of `validation/ufo/README.md` still call the Majorana and number-violating toys refusal
   fixtures gated by no MadGraph row. Both have had `AMP()` rows in
   `gen_standalone_jamps.py` since those flows were implemented. Not made false by this
   session, so not touched.
