---
type: Session Report
title: "Y2 report: hygiene review of models, diagrams, event records and the validation tools"
description: "Findings of the review of the sprint's diff in the model, diagram and event-record half and in the validation scripts, what was fixed and what was left."
status: draft
tags: [hygiene, review, ufo, diagrams, validation-scripts, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Branch `sprint-p/Y2`, diff read: `776b77f4...d1961772` over the files of the
[brief](Y2.md).

## Findings

Disposition: **fix** (nobody could object, done without waiting), **ask** (needs the
orchestrator's word), **leave**, **Found** (not hygiene, or not mine).

| id | place | what is wrong | proposed change | risk | disposition |
|---|---|---|---|---|---|
| F1 | `validation/madgraph/build.sh` with `scripts/ee_to_ttx_np1.mg5` | The run check added this sprint refuses a signed cross section and stops the build. `ee_to_ttx_np1` (`NP^2==1`, about −2 pb) has a `launch`, so a `build-diagrams` from nothing stops there, and every script after it in the alphabet is not built | (a) drop the `launch` from that script, whose amplitudes alone are used; or (b) list it beside `NO_RUN_ROWS`; or (c) teach the check signed rows | (a) none for the committed references | **fixed** (a), 15a553e8 |
| F2 | `validation/madgraph/extract_sigma.py` | Reads `results.dat`'s first column, the integral of the modulus. Exposed through one path: a fixed-energy directory that `build.sh` skips because it exists, left by a build older than the check. `ee_to_ttx_np1` is the one such row. No committed value is affected: none of the 46 entries has a squared order | Read column 10 as `mes_check_sigma` does and refuse a signed run | none if the 46 values stay; to be checked on the reference bundle | **fixed**, 15a553e8 |
| F3 | `gen_hadronic_sigma.sh`, `gen_pta_windows.sh`, `gen_kt_cluster_dumps.sh` | Three byte-identical copies of `silence_madgraph_ui`; all three already source `madevent_seeds.sh` | One copy there, called by `mes_configure_dir` too | low; `test-madevent-checks.sh` runs all three generators | **fixed**, `madevent_seeds.sh` `mes_silence_ui` |
| F4 | `gen_hadronic_sigma.sh` `run_one` | One comment says that field 1 is the cross section (it is read from column 10 now); another was inserted into the middle of a paragraph about `LDFLAGS` | Correct and move | none | **fixed**, d9592719 |
| F5 | `gen_mssm_sigma.sh`, `gen_smeft_contact_sigma.sh` | `run_seed`, `wait_below` and the JSON writer written twice (and the slot wait a third time in `gen_refused_card_sigma.sh`) | `mes_run_fresh_seed` and `mes_wait_below` in `madevent_seeds.sh` | low, but only a stub run can check it here | **fixed**, 105b0665; the JSON writers stay, their fields differ |
| F6 | `gen_mssm_sigma.sh`, `gen_smeft_contact_sigma.sh`, `gen_refused_card_sigma.sh` | The seed cache compares the run card alone. A changed parameter value, `smin` cap, neutrino list or scalar coefficient under an unchanged run card is read back from the old run | Add those inputs to the compared file | changes what re-runs, no number | **fixed**, 105b0665 |
| F7 | `scripts/test-madevent-checks.sh` | Covers 12 generators and not the five new ones | Add `mssm_sigma`, `smeft_contact_sigma` and `refused_card_sigma`; the two record generators need more than the stub gives | none | **fixed**, 105b0665: three generators; the two record generators not |
| F8 | `validation/manifest.toml`, `cut-decisions` note | "The met and iso families are refused today": both are enforced in `tests/cut_decisions.rs` | Correct the note | none | **fixed**, d9592719 |
| F9 | `gen_refused_card_sigma.sh`, `cli_refused_card_sigma*.rs`, two manifest rows | Named and described as "cards this crate refuses": of its 24 rows only `ee_photon_nocut` is refused as written | Correct the script's header now; renaming the files is a wider change | header none | header **fixed**, d9592719; names left |
| F10 | `ufo/mod.rs` `vertex_binding`, `conjugate_couplings`, `partner_terms` | The docs say that a vertex of more than two fermions keeps its own couplings. It takes its partner's: no code there counts fermions, and the contact rows of `standalone_jamps` hold it to that | Correct three docs | none | **fixed**, d9592719 |
| F11 | `ufo/partner_census.rs` | 278 lines under `#[cfg(test)]`: two `#[ignore]` listings that assert nothing. `list_contact_operators_the_partner_changes` models what the code did before the contact change, to compare with it | Delete the contact listing and its helpers (about 160 lines); keep or delete `list_vertices_read_through_their_partners`, a tool for reading a model's exposure | none to the product | **fixed**, 28769e16 |
| F12 | `helas/eval/diagram_eval.rs` `split_chained_gamma5`, `ufo/bilinear.rs` `odd_chain_gamma5_split` | The same rewrite `γ⁵ → P_R − P_L` written by two sessions. Read again: the first runs before the line reading, and `as_written_if_same` can return its halves to the rooting, which never conjugates a `Gamma5` | See whether the first is still reached by a term with something to split; if not, delete it | touches amplitudes; identity oracle needed | **left** (from reading, not from a probe): not redundant, and the two differ on chains of three gammas |
| F13 | `helas/eval/root_lorentz.rs` `conjugate_rerooted_chain` | The `Gamma5` arm: to be settled by a panic in it over the whole suite | Delete if nothing reaches it, or a unit test of it | amplitudes | **kept**, with a unit test, 21676432: a panic in it fires in two unit tests and in at least twelve banked amplitude rows (`ttx_to_gg_ctg`, the two `ctwim` rows, nine of `toy_bilinear`) |
| F14 | `ufo/bilinear.rs` `spinor_chain`, `chain_between` and `ufo/lorentz.rs` `LorentzTerm::spinor_chain`; gammas and momenta counted inline beside `LorentzTerm::momenta` | One walk written twice, one count four times | `LorentzTerm::momenta()` and a `gammas()` beside it; the two walks differ in what they refuse, so they stay | none | momenta **fixed**, 6fa85f2f; gammas and walks left |
| F15 | `ufo/partner.rs` `on_slot`, `colour_form`, `image` | Index a slot list by an index read from the model's text | To be settled by a probe with malformed models | a refusal in place of a panic | **fixed**, fe1c892f, see below |
| F16 | nine test modules | The loop that copies a committed toy model into a scratch directory is written nine times more or less alike, three of them this sprint | One helper, `tests/common/model_copy.rs`, included by path where the library's own tests need it | none | **fixed**, a63fdb57 |
| F17 | `tests/signed_split.rs`, `tests/squared_orders.rs` | Both load a `squared_orders` table with its model and card | One loader in `tests/common` | none | **fixed**, a63fdb57 |
| F18 | `process_lines.rs` `split_part`, `slots_of` | The sorted distinct slots are taken twice | One private helper | none | **fixed**, 6fa85f2f |
| F19 | `diagrams/artifact.rs` `diagram_set_digest` | An `io::Write` wrapper around `Sha256`, which implements `io::Write` itself; the hexadecimal spelling is a third copy of `identity::digest_bytes`'s | Use the trait and one `hex` helper | the digest is stored in artifacts: known answer before and after | `hex` **fixed**, 6fa85f2f; the wrapper stays |
| F20 | `ufo/mod.rs` `a_self_conjugate_vertex_keeps_its_couplings_and_signs` | `let sign = 1;` twice, left from a version with two signs | Inline | none | **fixed**, 35faaf47 |
| F21 | `onshell.rs` `a_pairing_weighted_group_has_a_veto_per_pairing` | The doc names a second card that the body does not run | Cut the claim | none | **fixed**, d9592719 |
| F22 | `chain_jamps_tests.rs` `MODEL_ABSENT` | "the chains are no longer refused" tells history | "the model is not in the repository" | none | **fixed**, d9592719 |
| F23 | `diagrams/check.rs` `overall_orders` | A doc line of another function | Delete | none | **fixed**, d9592719 |
| F24 | `lhef/emit.rs`, `lhef/resonance.rs`, `lhef/resonance_color.rs`, `ufo/reader_version.rs`, `chain_jamps_tests.rs`, `tests/toy_models.rs`, `pixi.toml`, `madevent_seeds.sh` | Comment lines of 110 to 200 columns | Wrap | none | **fixed**, d9592719 |
| F25 | `tests/validate_kt_cluster.rs` `compare_run` | An unused parameter, kept quiet by an underscore | Remove | none | **fixed**, 35faaf47 |
| F26 | `diagrams/chain.rs` (two refusals of `$` lists), `OnShellVetoError::UnknownLine` | The message says what is wrong and not what to do | "give both decays the same `$` list"; "enumerate the card again" | message text only | **fixed**, b9c7a1a3 |
| F27 | `gen_resonance_records.sh` | The parameter values recorded in the table are written by hand a second time, whatever the row's `params` say | Build them from `params` | needs MadGraph to re-run | leave |
| F28 | `diagrams/mod.rs` `DuplicateSubprocess` | Boxed: the type is over clippy's 128-byte limit for an error | None, if clippy says so without the box | none | leave |
| F29 | `chain_jamps_tests.rs` `EXTERNAL_ROWS` | An ignored test that cannot pass: its model has no licence, and its state is `Unmeasured` | None: it says so, and it is the only reader of two committed tables | none | leave |
| F30 | `chain_jamps_tests.rs` `forced_lines` | Same rule as `onshell::final_side_legs` | None: the test should not read the code under test | none | leave |

`pairing.rs` was added to my list by the orchestrator: its diff (the weights of the vetoed
amplitudes, and one test) gives no finding. `support.rs` went to Y1.

The orchestrator answered the **ask** rows with yes, F12 and F13 on the condition that the
branches are silent in the whole suite and in the banked amplitude tables.

### F15: a panic where there was a refusal

A probe test (not committed) loaded edited copies of `vibegraph_toy_fnchiral_UFO` at
776b77f4 and at d1961772:

| edit | at 776b77f4 | at d1961772 | now |
|---|---|---|---|
| `Gamma(4,2,1)` on three legs | refused, "names no leg of a 3-leg vertex" | **panic**, `ufo/partner.rs:305` | refused, same words |
| `P(-1,5)` on three legs | refused, same | **panic**, same place | refused, same words |
| `ProjM(5,1)` | panic, `ufo/lorentz.rs:403` | panic | refused at load |
| colour `f(0,1,2)` on singlets | panic, `colorize.rs:610` | panic | refused at compile |
| `P(1003,1)`, index 0, colour `T(7,1,2)` | refused | refused | refused |

The first two are a regression of this sprint: a charged vertex is matched with its
Hermitian partner before the evaluator checks its indices. `vertex_binding` makes that check
first, on the vertex and its partners, with the one function the evaluator uses. The message
now starts with the vertex's name.

## Evidence

**Generators** (F1, F2, F3, F5 to F7).

- `bash scripts/test-madevent-checks.sh`: "all MadEvent results cases passed", three
  generators, `mes_run_fresh_seed` and `extract_sigma.py` among them.
- Real MadGraph 3.7.1 runs with the edited generators, one committed seed of each row, in a
  copy of the tree. All seven give the committed value and error to the last digit:
  `gen_mssm_sigma.sh` seed 20270111 (0.006821, 0.017417, 0.017433 pb),
  `gen_smeft_contact_sigma.sh` seed 20270121 (120.98, 111.94, 131.27 pb),
  `gen_refused_card_sigma.sh` row `ttx_dropped_w`, seed 20270101 (0.52656 pb; the whole run
  record is equal). A second call of the first reads its three seeds back.
- The seed key holds the run card, the param card of the directory the seed is copied from and
  the settings applied to the copy. A work area made before reads no seed back: each seed
  runs once more.
- **Could a committed value come from a stale seed?** No sign of one. The contact rows differ
  only in a param-card value: all three reproduce. The two rows with a `smin` cap record
  `smin` = CAP² beside the stock run's, and `hbb_pdg_three`'s stock value
  (12588 GeV²) is that of its edited Higgs mass. The `n1n1j` pair differ in the run card too.
- F1: nothing reads a cross section or events of `ee_to_ttx_np1`. `grep -rn ttx_np1` over the
  sources finds its script, `gen_squared_order_jamps.py`, which generates a directory of its
  own, and the two tests of the banked amplitudes.
- F2: over the reference bundle (`refdata-15`, fetched) the edited `extract_sigma.py` gives all 46
  committed entries unchanged. It also finds three rows the committed file does not hold
  (`ee_to_tth_ymt250`, `bbx_to_tapta_ckm_no_b_mass`, `ubx_to_epve_ckm_no_b_mass`): see Found.

**Mutations** (each fails the test named):

| line | mutation | caught by |
|---|---|---|
| `mes_seed_key`, param card | deleted | "mes_run_fresh_seed read a seed back under another param card" |
| `gen_refused_card_sigma.sh`, `mes_check_run` | deleted | `refused_card_sigma` on `noevents` |
| `results_dat.py`, column 10 | the modulus | four messages, the first "not the cross section column" |
| `vertex_binding`, `check_leg_indices` | deleted | `a_lorentz_index_naming_no_leg_of_a_charged_vertex_is_refused` (panic, `partner.rs:305`) |
| `compute_spin_map`, index check | moved out of reach | `a_spinor_index_naming_no_leg_is_refused_at_load` (panic) |
| `check_slot_reps`, `f` and `d` on octets | deleted | `an_adjoint_index_off_an_octet_is_refused` (panic, `colorize.rs`) |
| `partner_terms`, the rows given to `partner::image` | none given | `partner_terms_evaluate_to_the_vertexs_own_reading`, refused there as unreadable: that test is not vacuous |
| `identity::hex` | no leading zeros | the two pinned-version tests and two known digests |
| `conjugate_rerooted_chain`, `Gamma5` arm | does nothing | `a_rerooted_gamma5_is_conjugated_as_its_projectors_are` **alone**, see Found |
| the same, the two projector arms | deleted | 24 banked amplitude rows, `bg_to_twm_ctw` and `udx_to_wpz_toy_bilinear` among them |

Not caught: `distinct_slots` in decreasing order. No library test depends on the order, which
the function's own doc states; the change kept it.

## Gate

Not run yet on the final commit; the results follow here.

## Method

Read the diff file by file with its tests; wrote the table before editing. Refactors rest on
unchanged values: known digests, banked amplitude tables, and MadEvent's own numbers.

## Found

- The `Gamma5` arm of `conjugate_rerooted_chain` is reached by at least twelve banked amplitude
  rows, and they pass with its sign lost (`standalone_jamps`, 31 rows of the `toy_bilinear`,
  `ctwim` and `ctg` families run). I did not find out why. The unit test added here ties the arm
  to the projector arms, which the tables do hold. No row against MadGraph holds it directly.

- `sigma_reference.json` lacks three fixed-energy rows that `extract_sigma.py` would write from
  `refdata-15` (named under F2). Other gates read those runs; the file is simply older.
- `vibegraph-cli/tests/common/refused_cards.rs` carries an `#[allow(dead_code)]` and the name
  "refused" for rows that mostly are not (Y1's half).
- A process directory that exists is never regenerated, by the generators' stated rule: a
  changed process line under an unchanged row name runs the old process.
- The backlog item `ufo-tempdir-copy-loop-repeated` describes F16.
- `test-madevent-checks.sh` does not cover `gen_resonance_records.sh`: it needs more than the
  stub gives.

## Brief corrections

- F19 of my own table was wrong in one half: the pinned `sha2` does not implement
  `io::Write`, so the wrapper around it stays.
- `pairing.rs` and `support.rs` were in neither half's list.

## Topic concepts corrected

`validation/madgraph-oracle-pinning.md` and `tooling/madgraph-toolchain.md`: the function that
silences a process directory is `mes_silence_ui` in `madevent_seeds.sh`.
