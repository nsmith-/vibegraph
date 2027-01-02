---
type: Session Report
title: "G2 report: hermetic tests for five untested rules"
description: "Hermetic tests for the signed coupling-order arms, the split JAMP2 and signed helicity filter, the pairing transfer bound, the chirality exchange and the report collator, each with the mutation it fails on; three places where this crate and MadGraph differ, pinned and not fixed."
status: draft
tags: [validation, tests, mutation, coupling-orders, squared-orders, chirality, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Branch `sprint-p/G2` off f543d96, merged with the integration branch at db70d5f.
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

Hermetic checkout of f543d96 (no submodule), mutations applied to production code.

| mutation | site | on f543d96 |
|---|---|---|
| `==` arm to `<=` | `diagrams/selector.rs:76` | survives |
| `>` arm to `>=` | `selector.rs:77` | survives |
| `<=` arm always true | `selector.rs:75` | survives |
| `<=` arm to `<` | `selector.rs:75` | **already caught** by `a_bound_is_spent_vertex_by_vertex_in_madgraph_order` |
| M9 `let swap = false` | `helas/eval/diagram_eval.rs:435` | survives |
| M10 `.abs()` off the split `JAMP2` | `helas/eval/run.rs:464` | survives |
| M11 signed draw on the raw weights | `helas/eval/compile.rs:350` | survives |
| M12 `.abs()` off `T_c` in the filter | `helas/eval/run.rs:776` | survives |
| `products` dropped (0 passed) | `phasespace/maps.rs:403` | survives |
| the two arguments swapped | `phasespace/maps.rs:403` | **already caught** by `a_built_channel_carries_the_transfer_bounds_the_cuts_prove` |

`==`, `>`, M9, M10, M11, M12 and dropped `products` were applied together:
`cargo test --locked --workspace --no-fail-fast`, exit 0, 2618 passed, 0 failed. `<=`
always true alone: `cargo test --locked -p vibegraph-lib --no-fail-fast`, 2211 passed,
0 failed. `<=` to `<` with the swap: the same command, 2209 passed, the 2 named failed.

The collator's mutations were run against the old tests alone (`-- --skip
collate_tests`): 39 of 40 survive, both named by the item (sort flipped, fail bump
dropped) among them. "Missing cell not a problem" was already caught.

## Each item

Mutations of items 1 to 4 were run one at a time in the hermetic checkout.

### 1. Selector arms: met

`each_signed_arm_keeps_madgraphs_count` (selector alone) and
`signed_order_comparisons_keep_madgraphs_counts` (whole enumeration) compare diagram
counts with MadGraph 3.7.1's; the command is in each file's header. They cannot see
*which* diagrams are kept.

- "Each arm (`==`, `>`, `<=`) has a test asserting counts on a toy row checked against
  MadGraph": 12 rows of the selector test, counts 3 to 31.
- "a mutation of each arm fails a test": `==` to `<=`, `==` to `>=`, `>` to `>=` and
  `<=` to `<` each fail both tests; `<=` always true fails the selector test only (Found 4).

### 2. Split amplitude: met

- "A JAMP2 check against MadGraph's own split JAMP2": `split_jamp2_is_madevents`, four
  tables, per flow to 1e-12. Summed over helicities, as the evaluator returns it. M10
  fails it: `ee_to_ttx_np1: point 0, flow 0: -1.475e-1 against 1.475e-1`.
- "a pruning case with a combination whose `T_c` is negative at every probe point":
  `the_helicity_filter_keeps_negative_combinations`. `ee_to_ttx_np1` has all eight
  negative, `ee_to_mumu_np1` two negative and two positive at every angle. M12 fails it:
  nothing is marked on the first, so all 16 survive against MadGraph's 8. It cannot see
  the threshold's value, as no combination of these two rows lies near it.
- M11: `a_signed_helicity_is_drawn_by_modulus` compares the draw's probabilities over an
  even grid of variates with MadGraph's `|RES|` shares. M11 fails it at
  "the moduli carry a probability". It cannot see the order of the combinations.
- `ee_to_mumu_np1` is also in `squared_orders.rs`: classes, `RES` and JAMPs agree at 1e-12.

### 3. Transfer bound: met

`a_channel_reads_its_own_pairings_transfer_bounds` builds every channel of
`g b > b g z, z > b b~` through `MapChoices::channel` under `F = cut_decays` and compares
its map with one built from bounds written out by hand. Dropped: "the products the channel
names", 0 against 12. Swapped: the same assertion, 1 against 12. It cannot see which lines
a decay chain forces, which both sides read from `forced_lines`.

### 4. Chirality exchange: met

- "A committed toy model with a chiral scalar vertex": `vibegraph_toy_chiral_UFO`, `P_L`
  0.53 and `P_R` 0.19, documented in `validation/ufo/README.md`.
- "a banked `AMP()` table": `ffx_to_hchc_toy_chiral` and `vb_to_fhc_toy_chiral`, MadGraph
  3.7.1, per diagram and helicity; worst graph 4.4e-16 and 1.3e-15.
- "make CI's test job fail on M9": both fail in the hermetic checkout, worst graph 9.0e-1
  and 7.7e-1. A process-wide phase is invisible, as on every row of that gate.

### 5. Collator: met

21 tests drive `load_all`, `resolve`, `number_notes` and `render` on a scratch manifest
and row files, against texts written out in the test. They cannot see whether the gates
write these fields, nor `main`'s exit code. All 40 mutations fail at least one:

| clause | mutations, each one line |
|---|---|
| cell rendering | worst deviation by `min`; no-points test by `or`; underflowed p as 0; χ² never scientific; beam and scale modes inverted; info cell or failed cell marked green; green, covered-by and measurement notes; notes not shared; row order by class, by multiplicity; JSON `ok`; tally |
| severity ordering | sort flipped; fail bump dropped; pull without `abs`; samples sign; samples ignoring χ²; diagram difference signed |
| mode and tier checks | mode mismatch; pass under info; info under gate; failed status; unexpected cell; long always waits; missing cell; no mode; unnamed blocker, rows, gap and discrepancy; hermetic not measured; oracle task; factorized; schema; misfiled; unknown row |

## Gate

On 11c64bd, pushed, after merging the integration branch at db70d5f. Only this report
changed afterwards.

| command | result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| the same with `--features vibegraph/extended-validation,vibegraph-lib/extended-validation` | exit 0 |
| `cargo test --workspace --no-fail-fast` | exit 0: 2649 passed, 0 failed, 30 ignored |
| `cargo test --locked --workspace --no-fail-fast`, checkout without the submodule | exit 0: 2649 passed, 0 failed, 30 ignored |
| `pixi run --skip-deps -e helas-validation validate-helas` | exit 0: 1 passed |
| `pixi run --skip-deps -e madgraph validate-amplitudes` | exit 0: 51 passed |
| `pixi run --skip-deps -e madgraph validate-diagrams` | exit 0: 63 passed |
| `pixi run kb-lint` | 0 errors, 11 warnings, none on this report |

Not run: `pixi run --skip-deps validate`. The session changes no production code and the
brief asks for the amplitude lines only. The reference data was the pinned bundle, not
regenerated.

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

- `transfer-bound-products-not-hermetically-tested` was half met already: an existing
  hermetic test fails on the swapped arguments. Only the dropped one survived.

No decision was taken or is wanted, and no concept was corrected.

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
