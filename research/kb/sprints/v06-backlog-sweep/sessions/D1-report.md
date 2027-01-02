---
type: Session Report
title: "D1 report: decay chains with Majorana fermions and fermion-number-violating vertices"
description: "The refusal is lifted for boson and fermion stitches: a glued diagram's fermion lines are oriented from the whole graph, checked per diagram and helicity against MadGraph, and one proton cross section per stitch kind agrees with MadEvent over five seeds and is gated. Chains through epsilon and sextet vertices agree per colour flow. The 38 CMS cards enumerate; none has a like-for-like MadGraph cross section, and the HNL amplitude rows were not run."
status: draft
tags: [decay-chain, majorana, fnv, madgraph-oracle, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Branch `sprint-p/D1` off 8dbd601, integration branch 322e047, 8b87ceb, fd0bc32,
94380a9 and 44b2c02 merged. The sections down to "Found" are the first part, merged at cbbf99f;
where the last part changed what they say, they point to
"Last part: colour, and a committed σ gate".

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

| class | rows enforced | worst graph | over every pairing | mutation that fails it |
|---|---|---|---|---|
| boson stitched | 9, one of them the control | 5.1e-14, `uux_to_nnz_z_ll` | 4.1e-15 | M5, momenta not rebuilt, fails all 9; M4, sign not rebuilt, 6 |
| Dirac fermion stitched | 4 | 1.7e-14, `ud_to_ub_b_uxud` | 4.8e-15 | M1, lines not re-oriented |
| Majorana stitched | 8 | 8.0e-15, `udx_to_lm_m_lw` | 7.4e-15 | M1, lines not re-oriented |

The Majorana class is on the committed toy `vibegraph_toy_chain_UFO`, so it needs no
model from outside. It includes `uux_to_nn_n_lw`, a Majorana exchanged between two
identical Majoranas that both decay (3 graphs, 9.1e-16).

**The two HNL rows were not run.** The orchestrator allowed the model's download, but
this session's permission mode blocked it, and it was not fetched another way. R1
measured both rows as agreeing with the refusal lifted, before this code existed.
They have a state of their own, `Today::Unmeasured`, which prints its reason and
never passes: with the model absent the test fails saying so, and with the model
staged it prints the measurement and fails until the row is given another state. The
test stays `#[ignore]`. Only R1's scratch run covers these rows, on branch
`sprint-p/R1` off f543d96, reported at 77af018. Running the command under the clauses
below, with the model staged, closes them.

## Cross sections against MadEvent

13 TeV, `decay_chain_pp13_run_card.dat`, `MSSM_SLHA2` from the pinned MadGraph
submodule, five seeds a side, unweighted means:

| chain | stitched | vibegraph | MadEvent | difference |
|---|---|---|---|---|
| `p p > ur ur~, ur > u n1, ur~ > u~ n1` | squark, boson; Majorana `n1` in the decays | 493.01 fb (sd 0.60, χ²/dof 0.87) | 492.98 fb (sd 0.69, 1.07) | +0.006 ± 0.085 % |
| `p p > x1+ n2, x1+ > w+ n1, n2 > ta1+ ta-` | chargino and Majorana `n2`, fermions | 18.436 fb (sd 0.020, 0.99) | 18.423 fb (sd 0.024, 1.23) | +0.067 ± 0.075 % |

With `identical_decay_pairing = single` the first gives 493.41 fb (sd 0.49, 0.60),
+0.088 ± 0.084 %. Budget convergence, AGENTS.md's second axis, was not tested: one
target precision (1e-3) was used. The last part gates both and adds a second target.

## Consumers of a glued diagram

| consumer | checked with a Majorana or FNV chain by | not checked |
|---|---|---|
| identical particles across decays | rows compared over every pairing; the σ above in both pairing modes | |
| symmetry factor | the two σ; the amplitude rows cannot see it | on an FNV chain |
| `<mothup>`, status 2 | 50k events a side: the same resonance tree as MadEvent, mothers' momenta sum; two toy tests in `cli_fermion_flow.rs` | |
| written spins | the same events, joint outgoing helicities χ²/dof 16.1/11, and for the squark chain 0.3/2 (`single`: 2.0/2); the toy tests compare shares to the amplitude's | |
| colour flow | the squark chain's two flows, by σ and by closure of the colour lines | epsilon and sextet flows: the last part. **Octet Majoranas** (a diagram with a `g go go` vertex stays refused by name) |

## Tests: what each guards

| test | mutation | result |
|---|---|---|
| chain rows; `stitched_arrowless_lines_are_the_filtered_final_state`; `majorana_flow` | M1: no `orient_fermion_lines` in `relabelled` | 3 tests fail; `ud_to_ub_b_dz`, `ud_to_ub_b_uxud`, `udx_to_kmz_k_lz_m_lxw`, `udx_to_lm_m_lxw`, `udx_to_lmz_m_lxw`, `uux_to_nn_n_lw` panic |
| the same, and `identical_dirac_fermions_on_one_line_are_stitched_once` | M2: no fermion pairs in `slot_symmetric_key` | 4 tests fail: 8 diagrams against 6, 4 against 3 |
| chain rows, `stitched_chains_are_the_filtered_final_state`, `stitched_arrowless_lines_are_the_filtered_final_state` | M4: the sign kept from the glued parts | 3 tests fail, boson and fermion rows alike (`udx_to_wz_w_ln`: graphs off by 1.6 to 3.5) |
| the same three | M5: momenta kept from the glued parts | 3 tests fail, all 21 chain rows |
| `stitched_arrowless_lines_are_the_filtered_final_state` | M3: charges not reset before orienting | fails alone: 5 of 40 and 2 of 4 stitched diagrams differ from the enumerated ones |

**M3 is not seen by the MadGraph rows.** Reading a line from its other end leaves the
amplitude unchanged, so M3 breaks the equality with the undecayed enumeration, not
the physics that was compared.

Blind spots: the amplitude rows cannot see a phase common to a subprocess, a symmetry
factor, cuts or phase space, and the seven fermion rows with one graph cannot see a
relative sign. The container test compares vibegraph with itself, so it inherits any
error of the undecayed enumeration.

## Unchanged cards

A digest of the serialized diagram sets, on 8dbd601 and on the final `chain.rs` and
`diagram.rs`, over 61 cards: the 33 of the decay-chain census, the 24 of R1's rows
that need no external model, and 4 undecayed processes with Majorana or FNV vertices.
47 are identical, 7 of them refused on both sides. The other 14 are exactly the chains
refused before (8 boson, 6 fermion).

## `majorana-in-decay-chain-refused`, clause by clause

| clause | state |
|---|---|
| a chain that stitches bosons enumerates with a Majorana in core or decays | met |
| checked per diagram and helicity against MadGraph on one **HNL** chain card | **open**: met on toy rows of the same shape (`udx_to_wz_w_ln`); the HNL rows need the model |
| chains that stitch a fermion stay refused unless validated | validated, so lifted |
| the 38 cards run through gpdb, with a 5-seed σ on one card per family | **open**: all 38 enumerate; one card per family read against the survey on record with one seed, not five against MadGraph; suu reads low (last part) |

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

For the suu cards (and any chain with identical particles across its decays) compare
with `single = identical_decay_pairing` in the run card: the last part says why.

## Concepts corrected

`research/kb/process/decay-chains.md`: what is rebuilt after gluing, lines without an
arrow, and which slots are interchangeable.

## Decisions wanted

- The HNL rows wait for the owner's answer on running downloaded models.
- Whether a generated card whose diquark resonance cannot be written keeps going with a
  warning, as today, or is refused until the record is right (last part, "Found").

## Found

- A vertex joining two identical **Dirac** fermions through a C-odd structure, whose
  rule should vanish, is not rejected by the model check. Seen while writing the
  diquark test; not pursued.

## Last part: colour, and a committed σ gate

### Colour: validated, so nothing new is refused

Nine rows on a new toy, `vibegraph_toy_diquark_UFO` (colour triplets meeting in pairs at
`Epsilon` and `K6` vertices), in the same test and at the same tolerance. MadGraph's
`JAMP`s are matched to this side's flows by the legs the colour lines connect, every
`AMP` is compared in every flow, and |M|² goes through the colour matrix.

| row | shape | graphs, flows | worst graph | over every pairing |
|---|---|---|---|---|
| `uu_to_xx_x_uz_color`, and its conjugate | suu: two identical fermions through a sextet, both decaying | 3, 2 | 9.5e-16 | 9.4e-16 |
| `ud_to_d3z_d3_ud_color`, and its conjugate | triplet diquark stitched at an epsilon vertex | 2, 2 | 3.6e-16 | |
| `ud_to_d6z_d6_ud_color` | sextet diquark stitched | 2, 2 | 2.7e-15 | |
| `ud_to_ub_b_dz_color` | fermion stitched next to an epsilon or a sextet | 3, 2 | 7.3e-15 | |
| `ud_to_ub_b_uxud_color` | the decay itself through an epsilon or a sextet | 9, 4 | 2.7e-15 | 2.3e-16 |
| `uux_to_bbx_b_dz_bx_dxz_color` | VLQ: a pair made by t-channel diquarks, both decaying | 3, 2 | 5.0e-16 | 3.1e-16 |
| `uux_to_bbx_b_lld_bx_dxz_color` | VLQ: one decay through a leptoquark, `bp > ta+ ta- b` | 3, 2 | 3.4e-16 | |

Mutations, each in a scratch checkout, and how many of the nine rows fail:

| mutation | coloured rows that fail | that do not |
|---|---|---|
| sign of `Epsilon` exchanged, `EpsilonBar` kept (`colorize.rs`) | 4: both `ud_to_ub_*`, both `uux_to_bbx_*` | the sextet rows have no epsilon; in the two `d3` rows every graph carries it, so it is the free phase |
| colour flows returned in reverse order (`run_flows`) | 6 | the two `d3` and the `d6` row, whose two flows differ by a sign at most: the exchange is the free phase |
| lines not re-oriented (`relabelled`) | 6 panic | the three rows that stitch a boson |
| sign not rebuilt (`relabelled`) | 4 | the rows where it is uniform |

So the two `d3` rows and the `d6` row see neither requested mutation; the other six see
at least one.

**CMS cards stopped: none by this.** The suu and VLQ shapes are covered. What a card can
still meet is an older refusal by name: an octet Majorana in a chain, an external sextet,
an epsilon or sextet tensor surviving in the colour basis, a sextet generator with
adjoint indices. No row has a gluon beside an epsilon or a sextet, because the toy has
none. None of the 38 cards meets one of these (below).

### The committed σ gate

`majorana_decay_chain_cross_sections_match_madevent_over_seeds` in `cli_decay_chain.rs`
(banked layer), five seeds a side, MadEvent's in `decay_chain_sigma_reference.json`:

| row | target | vibegraph | MadEvent | difference |
|---|---|---|---|---|
| `squarks_mssm` | 1e-3 | 493.01 ± 0.28 fb, χ²/dof 0.87 | 492.98 ± 0.31, 1.07 | +0.007 ± 0.085 %, pull +0.08 |
| the same, `single` | 1e-3 | 493.41 ± 0.28, 0.60 | | +0.088 ± 0.084 %, +1.04 |
| the same | 3e-4 | 493.06 ± 0.06, 0.76 | | +0.016 ± 0.064 %, +0.25 |
| `x1pn2_mssm` | 1e-3 | 18.436 ± 0.009, 1.02 | 18.423 ± 0.011, 1.23 | +0.068 ± 0.076 %, +0.91 |

Budget convergence: 3e-4 against 1e-3 is +0.009 %, pull +0.15, and is gated. Five seeds
detect a missed region; they do not calibrate the difference between the two targets.

Mutations, one seed each: the sign not rebuilt gives 445.9 fb (−9.5 %) and 34.97 fb
(+90 %); lines not re-oriented leaves the squark row alone and makes the chargino row
panic.

### Measured on the way, not gated

The toy's suu shape at a fixed 1 TeV, `ut ut > xt xt, xt > ut zt`:

| | σ (fb) | against MadEvent |
|---|---|---|
| MadEvent, 25 seeds | 888.43 ± 0.34, χ²/dof 0.90 | |
| vibegraph, `single` pairing, 10 seeds | 889.17 ± 0.38, 0.85 | +0.08 %, pull +1.45 |
| vibegraph, default (both pairings), 8 seeds | 892.40 ± 0.33, 1.91 | **+0.45 %, pull +8.3** |

MadGraph's own pairing removes the difference, so it belongs to keeping both pairings
and not to the colour. It is larger than the 0.25 % known for `z z > 4 e`; the likely
reason is the wide window (45 GeV either side of 350 GeV), which I did not test. The two stitched diquarks, one seed a side: `d3`
3.9517 ± 0.0038 pb against 3.9534 ± 0.0041, `d6` 1.2119 ± 0.0012 against
1.2124 ± 0.0011.

### Found in the last part

- **Events lose their resonance lines where a diquark is on shell.** MadEvent writes a
  status-2 line for it: a triplet at an epsilon vertex gets a new colour line
  (`0 503` over daughters `501 0` and `502 0`), a sextet two (`502 -501`).
  `lhef/resonance.rs` finds that the daughters' lines do not fit, writes the event with
  **no** intermediate at all, and warns with the count. On the toy that is all 2000 `d3`
  and `d6` events, and 243 of 2000 suu events, in which the two `xt` lines are lost with
  the sextet's (MadEvent writes a sextet in 1303 of 10 000). On CMS suu card 555, 1237 of
  2000 events have no intermediate line, so both `W`s are lost with the diquark. The cross section and the final state are not affected.
- **The event scale of `p p > s6 > f V f V` with free heavy fermions differs from
  MadEvent's** (`coupling/cluster`), and the two CMS suu cards tried read low. A replay
  of MadEvent's own events would show which clusterings differ. Not pursued.
- With identical particles across the decays the default differs from MadGraph by 0.45 %
  on the suu shape (above). A comparison of the CMS suu cards at the default would read
  that as a disagreement.

### The 38 CMS cards

Inputs from `nsmith-/vibegraph-valdb`, `steering/sprint-p-inputs` at 030510f, read
only; nothing of them is committed. Binary built from 0f94167, before V1's item 3 was
merged. Run with PDF 325300. That is
the LQ cards' own set; the others name 325500, its four-flavour variant.

| family | cards | `integrate --check` | σ of one seed at 1e-2, against the survey on record |
|---|---|---|---|
| HNL | 84, 85, 438–442 | 7 of 7 pass | 84: 1.017 ± 0.009 |
| TypeIII | 112, 113, 539–543 | 1 of 7 as supplied, 7 of 7 with the inputs below | 112: 0.992 ± 0.007, 37 process lines, target 3e-2, 1764 s |
| LQ S3 | 100, 101, 478–482 | 7 of 7 pass | 100: 1.000 ± 0.006; 478: 0.987 ± 0.007 |
| suu | 114, 115, 551–555 | 7 of 7 pass | **114: 0.872 ± 0.017; 555: 0.935 ± 0.011** |
| VLQ | 498–507 | 10 of 10 pass | 498: 1.040 ± 0.014; 503: 1.048 ± 0.007 |

The surveys are MadGraph 2.9.18 without refine. A MadGraph 3.7.1 run of these models was
refused by the session's permission check and not attempted another way, so what separates
the generator version, the PDF variant and this code is not measured. The excess of the
HNL and VLQ cards is of the size a PDF variant could give; I did not test that.

**The suu cards read low, by 13 % and 6.5 %, and it is not the chain.** Their heavy
fermions are not stitched: the cards are `p p > suu > H t H t, (t > ...)`, the shape
`p p > s6 > u zt u zt` of the toy, and not the chain that was compared above. Two facts
point to the event scale:

- card 114 moves by +24 % when the scale is halved, since x is near 0.66;
- the toy on protons, in a scratch copy whose `ut` is the up quark and whose `s6` is at
  6.5 TeV, both generators with PDF 247000:

| process | σ here (ab) | MadEvent 3.7.1, 2 seeds | mean scale / √ŝ here | MadEvent |
|---|---|---|---|---|
| `p p > s6 > xt xt` | 433.5 ± 0.4 | 433.3 ± 0.4 | 0.386 | 0.387 |
| `p p > s6 > xt xt, xt > u zt` | 162.69 ± 0.21 | 162.39 ± 0.30 | 0.387 | 0.386 |
| `p p > s6 > u zt u zt` | 969.9 ± 2.9 | 977.0 ± 2.5 | **0.550** | **0.523** |

With the decays stitched, σ and the scale agree. Without, the scale chosen by the
clustering is 5 % higher on average. That it explains the whole 6.5 % and 13 % on the
cards is not shown: the toy's σ moves by 0.7 % only.

The TypeIII refusals are about the parameter card, not the chain:

- 113, 539 and 542 name a muon restriction that the inputs do not hold. The stand-in, a copy
  of `restrict_default.dat`, keeps `Ve` and drops `Vm`. With the two exchanged in the
  copy, that refusal goes.
- All six set `mtr`, which the restriction merges with `mtrm`. MadGraph writes only the
  first of a merged pair into its `param_card.dat`. Here the missing `mtrm` keeps the
  restriction's 300 GeV and the card is refused as splitting the pair
  (`CardError::SplitsMerged`), with a message that says the card sets `mtrm`. With the
  `mtrm` line added the card passes. A card MadGraph wrote should be read as MadGraph
  reads it: **found, in `ufo/bind.rs`, not changed.**

### Gate of the last part

All on 75737434, which has the integration branch at 44b2c02 merged; later commits touch
only this report.

| command | result |
|---|---|
| `cargo fmt --all --check`, both `clippy` lines of the first part | clean |
| `cargo test --workspace --no-fail-fast` | 2735 passed, 0 failed, 32 ignored |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule, its own target directory | 2734 passed, **1 failed**, 32 ignored |
| `cargo test -p vibegraph --profile release-debug --features extended-validation --test cli_decay_chain -- --nocapture` | 2 passed, 0 failed, 1637 s on a loaded machine |
| `pixi run --skip-deps -e madgraph validate-amplitudes` | 51 passed, 0 failed |
| `pixi run --skip-deps -e madgraph validate-diagrams` | 63 passed, 0 failed |
| `cargo test -p vibegraph-lib --features extended-validation --no-fail-fast --test standalone_jamps --test decay_chain_amplitudes` | 124 passed, 0 failed, 1 ignored |
| `python3 scripts/kb.py lint` | 0 errors, 11 warnings, none in this session's files |

The failure is `a_second_signal_takes_the_default_action` in `cli_batch_stop.rs`: the
run ended before the second signal. It is the race of the item
`hygiene/second-signal-test-races-under-load`; a TypeIII card was being integrated on the
same four cores. The same binary passed 20 of 20 on an idle machine and the main checkout
passed it in the full run. The suite was not repeated whole.

**Not run:** MadGraph on any private card (refused); five seeds on those cards; the HNL
amplitude rows; the other extended cross-section gates.

## Gate of the first part

All on 020a86b, which has the integration branch at 8b87ceb merged; later commits touch
only this report.

| command | result |
|---|---|
| `cargo fmt --all --check` | clean |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| the same with `--features vibegraph/extended-validation,vibegraph-lib/extended-validation` | clean |
| `cargo test --workspace --no-fail-fast` | 2695 passed, 0 failed, 32 ignored; `cli_fermion_flow` 6 passed among them |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule, its own target directory | 2695 passed, 0 failed, 32 ignored |
| `pixi run --skip-deps -e madgraph validate-amplitudes` | 51 passed, 0 failed |
| `pixi run --skip-deps -e madgraph validate-diagrams` | 63 passed, 0 failed |
| `cargo test -p vibegraph-lib --features extended-validation --no-fail-fast --test standalone_jamps --test decay_chain_amplitudes` | 123 passed, 0 failed, 1 ignored |
| `python3 scripts/kb.py lint` | 0 errors, 10 warnings, none in this session's files |

The two pixi tasks read the fetched reference bundle (`--skip-deps`); MadGraph did not
regenerate it. **Not run:** the HNL test, the 38 cards, and the other extended gates,
the cross-section ones among them. The digests above and the σ comparison are what
stands in for those.
