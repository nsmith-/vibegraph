---
type: Session Report
title: "D1 report: decay chains with Majorana fermions and fermion-number-violating vertices"
description: "The refusal is lifted for boson and fermion stitches: a glued diagram's fermion lines are oriented from the whole graph, checked per diagram and helicity against MadGraph, and one proton cross section per stitch kind agrees with MadEvent over five seeds. The HNL model and the 38 CMS cards were not run."
status: draft
tags: [decay-chain, majorana, fnv, madgraph-oracle, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Branch `sprint-p/D1` off 8dbd601, integration branch 322e047 merged.

## What changed

- **Boson stitches** (5739bfb), then **fermion stitches** (85e2255). `chain.rs` no
  longer refuses a glued diagram that violates fermion flow. After gluing, and after
  each relabelling of identical particles, `relabelled` resets every leg's charge to
  its particle's PDG sign and orients each line once from the whole graph. Momenta and
  the sign were already rebuilt there.
- **A second defect, hidden behind the refusal.** Where a vertex holds one Majorana
  twice (`n n Z`) and both decay, the two relabellings gave the same diagram with its
  ends swapped, and both were kept: 4 diagrams where MadGraph has 3, 8 where the
  undecayed enumeration has 6. `slot_symmetric_key` now orders the two slots that one
  fermion line joins when they hold the same particle.
- **Generator** (a1196e2, 77ff9c7): `pixi run generate-chain-jamps`, called by
  `validation/generate_references.sh`. Six new rows, all stitching a fermion.
  It reproduces all 30 tables that need no external model byte for byte.

For V1, in `chain.rs`: the refusal block in `stitch_set` is gone, and
`relabelled(diagram, permutation, n_in, model)` has the same signature.
`Diagram::orient_fermion_lines(&mut self, &UFOModel)` is now `pub(super)` and can be
called twice.

**Edited outside the brief's list:** test cases in the `#[cfg(test)]` module
`helas/eval/stitching.rs`, which H1 owns. They use helpers private to that module. No
production code under `helas/eval/` changed. Also the rationale text of
`validation/manifest.toml` beside the chain rows.

## The defect on the starting commit

On 8dbd601 every boson and fermion row of R1's tables is refused ("orienting a line
across the stitched propagator is not validated"). With the refusal lifted and no
re-orientation, three of R1's rows and three of the new ones panic in
`helas/eval/layout.rs` (mutation M1 below).

## Amplitudes against MadGraph

`chains_and_vetoes_against_madgraph_per_diagram`, tolerance 1e-11 of the largest entry:

| rows | graphs | worst graph |
|---|---|---|
| 9 boson (one a control) | | 5.1e-14 |
| 12 fermion | five rows have several | 1.7e-14, `ud_to_ub_b_uxud` |
| fermion rows with identical fermions, over every pairing | | 7.4e-15 |
| `uux_to_nn_n_lw`: a Majorana exchanged between two identical Majoranas, both decaying | 3 | 9.1e-16 |

**The two HNL rows were not run.** The orchestrator allowed the model's download, but
this session's permission mode blocked it, and it was not fetched another way. R1
measured both rows as agreeing with the refusal lifted, before this code existed.
They are marked `Today::Enforced` in `EXTERNAL_ROWS` because `Today::Refused` would be
false: the refusal's message no longer exists. The test stays `#[ignore]`, so nothing
in CI asserts them. **Expected, not measured**, until someone runs it.

## Cross sections against MadEvent

13 TeV, `decay_chain_pp13_run_card.dat`, `MSSM_SLHA2` from the pinned MadGraph
submodule, five seeds a side, unweighted means:

| chain | stitched | vibegraph | MadEvent | difference |
|---|---|---|---|---|
| `p p > ur ur~, ur > u n1, ur~ > u~ n1` | squark, boson; Majorana `n1` in the decays | 493.01 fb (sd 0.60, χ²/dof 0.87) | 492.98 fb (sd 0.69, 1.07) | +0.006 ± 0.085 % |
| `p p > x1+ n2, x1+ > w+ n1, n2 > ta1+ ta-` | chargino and Majorana `n2`, fermions | 18.436 fb (sd 0.020, 0.99) | 18.423 fb (sd 0.024, 1.23) | +0.067 ± 0.075 % |

With `identical_decay_pairing = single` the first gives 493.41 fb (sd 0.49, 0.60),
+0.088 ± 0.084 %. Budget convergence, AGENTS.md's second axis, was not tested: one
target precision (1e-3) was used. These runs are a measurement, not a committed gate.

## Consumers of a glued diagram

| consumer | checked with a Majorana or FNV chain by | not checked |
|---|---|---|
| identical particles across decays | rows compared over every pairing; the σ above in both pairing modes | |
| symmetry factor | the two σ; the amplitude rows cannot see it | on an FNV chain |
| `<mothup>`, status 2 | 50k events a side: the same resonance tree as MadEvent, mothers' momenta sum; two toy tests in `cli_fermion_flow.rs` | |
| written spins | the same events, joint outgoing helicities χ²/dof 16.1/11, and for the squark chain 0.3/2 (`single`: 2.0/2); the toy tests compare shares to the amplitude's | |
| colour flow | the squark chain's two flows, by σ and by closure of the colour lines | **epsilon and sextet flows with an FNV chain (suu, VLQ), and octet Majoranas** (a diagram with a `g go go` vertex stays refused by name) |

## Tests: what each guards

| test | mutation | result |
|---|---|---|
| chain rows; `stitched_arrowless_lines_are_the_filtered_final_state`; `majorana_flow` | M1: no `orient_fermion_lines` in `relabelled` | 3 tests fail; `ud_to_ub_b_dz`, `ud_to_ub_b_uxud`, `udx_to_kmz_k_lz_m_lxw`, `udx_to_lm_m_lxw`, `udx_to_lmz_m_lxw`, `uux_to_nn_n_lw` panic |
| the same, and `identical_dirac_fermions_on_one_line_are_stitched_once` | M2: no fermion pairs in `slot_symmetric_key` | 4 tests fail: 8 diagrams against 6, 4 against 3 |
| `stitched_arrowless_lines_are_the_filtered_final_state` | M3: charges not reset before orienting | fails alone: 5 of 40 and 2 of 4 stitched diagrams differ from the enumerated ones |

**M3 is not seen by the MadGraph rows.** Reading a line from its other end leaves the
amplitude unchanged, so M3 breaks the equality with the undecayed enumeration, not
the physics that was compared.

Blind spots: the amplitude rows cannot see a phase common to a subprocess, a symmetry
factor, cuts or phase space, and the seven fermion rows with one graph cannot see a
relative sign. The container test compares vibegraph with itself, so it inherits any
error of the undecayed enumeration.

Digest of unchanged cards on the final code: **pending**, still running.

## `majorana-in-decay-chain-refused`, clause by clause

| clause | state |
|---|---|
| a chain that stitches bosons enumerates with a Majorana in core or decays | met |
| checked per diagram and helicity against MadGraph on one **HNL** chain card | **open**: met on toy rows of the same shape (`udx_to_wz_w_ln`); the HNL rows need the model |
| chains that stitch a fermion stay refused unless validated | validated, so lifted |
| the 38 cards run through gpdb, with a 5-seed σ on one card per family | **open**: private cards, for the validator |

For the HNL clause, with `SM_HeavyN_Gen3Mass_NLO` staged as `HNL_SOURCE` in
`gen_chain_jamps.py` describes (without the archive's `.pkl` files):

```bash
cargo test -p vibegraph-lib --lib -- --ignored --nocapture heavy_neutral_lepton
```

For the 38 cards (84, 85, 100, 101, 112–115, 438–442, 478–482, 498–507, 539–543,
551–555), per card and for seeds 1 to 5 on one card per family:

```bash
vibegraph integrate <card>/proc_card.dat --ufo-dir <models> \
  --run-card <card>/run_card.dat --param-card <card>/param_card.dat \
  --out <out>/<seed> --target-rel 1e-3     # iseed = <seed> in the run card
```

The suu and VLQ cards should be read first: their colour is the part no check here
covers.

## Concepts corrected

`research/kb/process/decay-chains.md`: what is rebuilt after gluing, lines without an
arrow, and which slots are interchangeable.

## Decisions wanted

- Who runs the HNL test. It needs a session, or a person, permitted to download the
  model. If the rows should not read `Enforced` until then, they would have to be
  taken out of `EXTERNAL_ROWS`, since neither state of `Today` says "not measured".

## Found

- No committed gate holds a cross section of a chain with a Majorana. The two cards
  above would serve, and their model comes with the pinned submodule.
- No row covers per-flow colour of a chain through an epsilon or sextet vertex. A toy
  with a diquark decaying to a coloured FNV pair, compared per JAMP, would.
- A vertex joining two identical **Dirac** fermions through a C-odd structure, whose
  rule should vanish, is not rejected by the model check. Seen while writing the
  diquark test; not pursued.
- `toy-ufo-models.md` still calls the Majorana and FNV toys refusal fixtures (R1 too).

## Gate

**Pending**: the gate is still running on 77ff9c7; no result is claimed here yet.
