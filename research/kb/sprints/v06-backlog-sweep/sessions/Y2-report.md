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
| F1 | `validation/madgraph/build.sh` with `scripts/ee_to_ttx_np1.mg5` | The run check added this sprint refuses a signed cross section and stops the build. `ee_to_ttx_np1` (`NP^2==1`, about −2 pb) has a `launch`, so a `build-diagrams` from nothing stops there, and every script after it in the alphabet is not built | (a) drop the `launch` from that script, whose amplitudes alone are used; or (b) list it beside `NO_RUN_ROWS`; or (c) teach the check signed rows | (a) none for the committed references | ask |
| F2 | `validation/madgraph/extract_sigma.py` | Reads `results.dat`'s first column, the integral of the modulus. Exposed through one path: a fixed-energy directory that `build.sh` skips because it exists, left by a build older than the check. `ee_to_ttx_np1` is the one such row. No committed value is affected: none of the 46 entries has a squared order | Read column 10 as `mes_check_sigma` does and refuse a signed run | none if the 46 values stay; to be checked on the reference bundle | ask |
| F3 | `gen_hadronic_sigma.sh`, `gen_pta_windows.sh`, `gen_kt_cluster_dumps.sh` | Three byte-identical copies of `silence_madgraph_ui`; all three already source `madevent_seeds.sh` | One copy there, called by `mes_configure_dir` too | low; `test-madevent-checks.sh` runs all three generators | fix |
| F4 | `gen_hadronic_sigma.sh` `run_one` | One comment says that field 1 is the cross section (it is read from column 10 now); another was inserted into the middle of a paragraph about `LDFLAGS` | Correct and move | none | fix |
| F5 | `gen_mssm_sigma.sh`, `gen_smeft_contact_sigma.sh` | `run_seed`, `wait_below` and the JSON writer written twice (and the slot wait a third time in `gen_refused_card_sigma.sh`) | `mes_run_fresh_seed` and `mes_wait_below` in `madevent_seeds.sh` | low, but only a stub run can check it here | ask |
| F6 | `gen_mssm_sigma.sh`, `gen_smeft_contact_sigma.sh`, `gen_refused_card_sigma.sh` | The seed cache compares the run card alone. A changed parameter value, `smin` cap, neutrino list or scalar coefficient under an unchanged run card is read back from the old run | Add those inputs to the compared file | changes what re-runs, no number | ask |
| F7 | `scripts/test-madevent-checks.sh` | Covers 12 generators and not the five new ones | Add `mssm_sigma`, `smeft_contact_sigma` and `refused_card_sigma`; the two record generators need more than the stub gives | none | ask, with F5 |
| F8 | `validation/manifest.toml`, `cut-decisions` note | "The met and iso families are refused today": both are enforced in `tests/cut_decisions.rs` | Correct the note | none | fix |
| F9 | `gen_refused_card_sigma.sh`, `cli_refused_card_sigma*.rs`, two manifest rows | Named and described as "cards this crate refuses": of its 24 rows only `ee_photon_nocut` is refused as written | Correct the script's header now; renaming the files is a wider change | header none | header: fix; rename: leave |
| F10 | `ufo/mod.rs` `vertex_binding`, `conjugate_couplings`, `partner_terms` | The docs say that a vertex of more than two fermions keeps its own couplings. It takes its partner's: no code there counts fermions, and the contact rows of `standalone_jamps` hold it to that | Correct three docs | none | fix |
| F11 | `ufo/partner_census.rs` | 278 lines under `#[cfg(test)]`: two `#[ignore]` listings that assert nothing. `list_contact_operators_the_partner_changes` models what the code did before the contact change, to compare with it | Delete the contact listing and its helpers (about 160 lines); keep or delete `list_vertices_read_through_their_partners`, a tool for reading a model's exposure | none to the product | ask |
| F12 | `helas/eval/diagram_eval.rs` `split_chained_gamma5`, `ufo/bilinear.rs` `odd_chain_gamma5_split` | The same rewrite `γ⁵ → P_R − P_L` written by two sessions. A term read for a line goes through the second and then the first, which finds nothing left | See whether the first is still reached by a term with something to split; if not, delete it | touches amplitudes; identity oracle needed | ask |
| F13 | `helas/eval/root_lorentz.rs` `conjugate_rerooted_chain` | The `Gamma5` arm: to be settled by a panic in it over the whole suite | Delete if nothing reaches it, or a unit test of it | amplitudes | ask |
| F14 | `ufo/bilinear.rs` `spinor_chain`, `chain_between` and `ufo/lorentz.rs` `LorentzTerm::spinor_chain`; gammas and momenta counted inline beside `LorentzTerm::momenta` | One walk written twice, one count four times | `LorentzTerm::momenta()` and a `gammas()` beside it; the two walks differ in what they refuse, so they stay | none | counts: fix; walks: leave |
| F15 | `ufo/partner.rs` `on_slot`, `colour_form`, `image` | Index a slot list by an index read from the model's text | To be settled by a probe with malformed models | a refusal in place of a panic | see below |
| F16 | nine test modules | The loop that copies a committed toy model into a scratch directory is written nine times more or less alike, three of them this sprint | One helper, `tests/common/model_copy.rs`, included by path where the library's own tests need it | none | fix |
| F17 | `tests/signed_split.rs`, `tests/squared_orders.rs` | Both load a `squared_orders` table with its model and card | One loader in `tests/common` | none | fix |
| F18 | `process_lines.rs` `split_part`, `slots_of` | The sorted distinct slots are taken twice | One private helper | none | fix |
| F19 | `diagrams/artifact.rs` `diagram_set_digest` | An `io::Write` wrapper around `Sha256`, which implements `io::Write` itself; the hexadecimal spelling is a third copy of `identity::digest_bytes`'s | Use the trait and one `hex` helper | the digest is stored in artifacts: known answer before and after | fix |
| F20 | `ufo/mod.rs` `a_self_conjugate_vertex_keeps_its_couplings_and_signs` | `let sign = 1;` twice, left from a version with two signs | Inline | none | fix |
| F21 | `onshell.rs` `a_pairing_weighted_group_has_a_veto_per_pairing` | The doc names a second card that the body does not run | Cut the claim | none | fix |
| F22 | `chain_jamps_tests.rs` `MODEL_ABSENT` | "the chains are no longer refused" tells history | "the model is not in the repository" | none | fix |
| F23 | `diagrams/check.rs` `overall_orders` | A doc line of another function | Delete | none | fix |
| F24 | `lhef/emit.rs`, `lhef/resonance.rs`, `lhef/resonance_color.rs`, `ufo/reader_version.rs`, `chain_jamps_tests.rs`, `tests/toy_models.rs`, `pixi.toml`, `madevent_seeds.sh` | Comment lines of 110 to 200 columns | Wrap | none | fix |
| F25 | `tests/validate_kt_cluster.rs` `compare_run` | An unused parameter, kept quiet by an underscore | Remove | none | fix |
| F26 | `diagrams/chain.rs` (two refusals of `$` lists), `OnShellVetoError::UnknownLine` | The message says what is wrong and not what to do | "give both decays the same `$` list"; "enumerate the card again" | message text only | ask |
| F27 | `gen_resonance_records.sh` | The parameter values recorded in the table are written by hand a second time, whatever the row's `params` say | Build them from `params` | needs MadGraph to re-run | leave |
| F28 | `diagrams/mod.rs` `DuplicateSubprocess` | Boxed: the type is over clippy's 128-byte limit for an error | None, if clippy says so without the box | none | leave |
| F29 | `chain_jamps_tests.rs` `EXTERNAL_ROWS` | An ignored test that cannot pass: its model has no licence, and its state is `Unmeasured` | None: it says so, and it is the only reader of two committed tables | none | leave |
| F30 | `chain_jamps_tests.rs` `forced_lines` | Same rule as `onshell::final_side_legs` | None: the test should not read the code under test | none | leave |

`support.rs` and `pairing.rs` are in neither half's list; I did not review them.
