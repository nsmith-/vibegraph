---
type: Session Report
title: "A1 report: couplings and chirality of charged scalar, dipole, momentum and boson vertices"
description: "Every vertex, contacts of four fermions included, now evaluates the structure and coupling MadGraph evaluates, or is refused by name; b b~ > w+ h- in the MSSM was 41 times too high in every release, and charged tensor contacts lost their interference with the scalar."
status: draft
tags: [couplings, chirality, charged-vertex, mssm, 2hdm, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Branch `sprint-p/A1`. Everything here was measured against MadGraph 3.7.1 of the
pinned checkout.

The work came in two pieces: vertices of two fermions or none, and then
[contacts of four fermions](#contacts-of-four-fermions).

## The rule

MadGraph binds a vertex by its legs read outgoing, this crate by the same legs read
incoming. So where this crate has matched a vertex `V`, MadGraph evaluates

- `V` with each leg in its antiparticle's slot, if `V`'s particles are their own
  conjugate set;
- otherwise `V`'s Hermitian partner with the partner's coupling. Its structure is
  `γ⁰L†γ⁰` of `V`'s with every momentum reversed.

Line direction and choice of root change only how that one structure is written. No
sign is fitted per structure. The full statement is in
[convention-sign-inventory](../../../amplitudes/convention-sign-inventory.md#which-structure-a-vertex-evaluates).

There were four separate errors:

| error | symptom |
|---|---|
| a charged scalar, literal-`Sigma` or boson-only vertex kept its own coupling (and, for `Sigma`, its own chirality) | wrong unless the coupling is imaginary |
| exchanging a chain's two spinor slots relabelled its momenta too | a structure reading one fermion's momentum took the other's |
| the momentum stored with a **ket** is the outgoing one | opposite signs in the two graphs that put one fermion or the other off shell. The bra was right |
| no term carried the sign of a momentum beside a single gamma on a neutral vertex | `pslash gamma5` on a neutral scalar had the opposite sign in every graph |

## How wrong, and since when

`MSSM_SLHA2` default card, 1500 GeV, no PDF, unweighted mean of 5 seeds a side, fb:

| process | before (8bf79330) | after | MadGraph |
|---|---|---|---|
| `b b~ > w+ h-` | 713.64(10) | 17.422(5) | 17.434(5) |
| `b b~ > w- h+` | 713.57(13) | 17.421(5) | 17.409(17) |
| `b b~ > x1+ x2-` | 9.363(3) | 6.817(2) | 6.814(2) |

The published Linux binaries, **one seed each**, so the release boundary is measured
and the size is not a precise number:

| vertex | process | wrong in | right in | value → correct |
|---|---|---|---|---|
| charged bosons | `b b~ > w+ h-` (MSSM) | v0.1.0–v0.5.1 | none | 530 fb up to v0.2.2, 714 from v0.2.3 → 17.4 |
| charged Yukawa | `b b~ > x1+ x2-` (MSSM) | v0.2.3–v0.5.1 | none; v0.2.0–v0.2.2 refuse, v0.1.0 gave no result | 9.36 → 6.81 fb |
| charged `Sigma` | toy, real coefficients | v0.2.0–v0.5.1 | none | 57.2 → 56.63 pb |
| charged, fermion momentum | toy, real | v0.2.0–v0.5.1 | none | 9.96 → 18.48 nb |
| neutral, fermion momentum | toy | v0.2.0–v0.5.1 | none | 7.56 → 21.30 nb |
| `pslash gamma5` on a neutral scalar | toy `ut dt~ > ht wt+` | v0.2.3–v0.5.1 | v0.2.0–v0.2.2 | 300.5 → 233.5 pb |

v0.1.0 cannot load or compile the toys. The last row was not bisected; #169 (631cdbca)
is the likely commit, from reading.

## Which public models

The vertices of 407 of 423 public model directories, versions of one model among them (the CMS model store and the
MadGraph checkout; 16 did not load; 42 archives above 12 MB were not downloaded), at
each model's default parameters. A model is counted if at least one such vertex is non-zero and not its
own coupling's value. Goldstone-only models are left out, graviton vertices too: the
evaluator refuses spin 2 on such a vertex, before and after.

| vertex | models | best known, with the number of vertices |
|---|---|---|
| charged bosons | 27 | `MSSM_SLHA2` 12, `2HDM_UFO`, `2HDM_NLO`, `g2HDM_UFO` 18 each, `Pseudoscalar_2HDM` 12, `2HDMtypeII` 6, Zp2HDM 20–22, `NMSSM` 24, `NMSSMHET` 68, TypeII seesaw 10, `HVT_UFO` and Vector_Triplet 4, `331_-1_Model_UFO` 114 |
| charged Yukawa (flavour-changing neutral ones included) | 23 | `2HDM_UFO`, `2HDM_NLO`, `g2HDM_UFO` 54 each, `MSSM_SLHA2` 2, `NMSSM` 4, Zp2HDM 4, `TopFCNC_model_ATLAS` 12, `ALP_chiral_UFO` 8, `tqAandG_UFO` 8, `331_-1_Model_UFO` 60 |
| charged `Sigma` with a projector | 1 | `Bprime_no_b_mass` 2 |
| charged, fermion momentum | 0 | only our toys |
| neutral, fermion momentum | 3 | `Branon_UFO` 6, `SM_Composite_Top_Ops_UFO` 2, `VBFDM_D6a` 1 |
| `pslash` beside a neutral scalar | 2 | `Branon_UFO` 18, `Higgs_xgxFhDh_UFO` 8. The second has photons and Z beside the scalar; whether its structure was wrong before was not measured |

The common linear ALP models do not write their coupling as `pslash gamma5`, so none of
them is in the last row.

"Not its own coupling's value" says that the vertex was wrong. Whether a cross section
moves also needs a graph that interferes with it: at an overall sign common to every
graph σ stays.

**Public CMS cards**: none validated so far uses a literal `Sigma` or a fermion
momentum on a charged vertex. The private cards on `Pseudoscalar_2HDM` and `g2HDM` use
models of the first row; the brief does not name the private store, so they were not
read. The command for them:

```
VG_MODEL_DIRS=<model dir>[:<model dir>...] VG_PARAM_CARD=<param_card.dat> \
  [VG_RESTRICT_CARD=<restrict card>] [VG_SUMMARY=1] \
  cargo test -p vibegraph-lib --lib list_vertices_read_through_their_partners -- --ignored --nocapture
```

`DIFFERS` is a non-zero vertex that evaluated to something else before, `zero` one whose couplings
vanish at the card, `REFUSED` one a process cannot use now.

## Whether an unchanged card's σ moves

| structure | σ of an unchanged card |
|---|---|
| vector currents, CKM, neutral Yukawas, neutral `Sigma` and `[gamma^mu, pslash]` dipoles as SMEFTsim and the SM write them | no; every banked number is unchanged (below) |
| charged bosons | **yes**, for the models above, where a pseudoscalar and a scalar graph interfere |
| charged Yukawas | **yes** at a real coupling beside imaginary ones (`x2- x1+ A0`) and at complex couplings |
| charged `Sigma` with a projector | **yes**, real coefficients too |
| a fermion's momentum, charged or neutral | **yes**, real coefficients too |
| `pslash gamma5`, neutral scalar | only through interference with a graph that has a different number of such vertices |
| charged vertices that join two particles through a gamma; vertices with no partner | refused now, where they gave a number |
| contacts of four fermions | **yes**, charged ones and products of two-gamma chains: see [below](#contacts-of-four-fermions) |

A grid written by v0.5.1 or earlier for an affected process is refused. Grids hold |M|² at
probe points from v0.2.1 on, and `generate` recomputes them to 1e-10; the formats of
v0.2.0 and before are not read at all. Tried with two v0.5.1 grids of
`b vt > t ta-`, with both contact operators (0.34 off at the first probe) and with the tensor alone
(2.9e-3): "this build computes a different matrix element". An old event sample
carries no such mark.
No artifact's format or schema moved (grid 30, ldjson 3), and for unaffected cards no
byte of a grid hash depends on this change. `ufo/report.rs` lists the parameters of the
couplings a vertex binds, so for an affected charged vertex the list can name the
partner's.

## What changed

| commit | change |
|---|---|
| 8bf79330, 62addf57, 031eb583, 2af137c2 | MadGraph rows |
| 6057ae74 | `swap_legs` keeps a momentum on its leg |
| 91754c66 | `ufo/bilinear.rs`, `ufo/partner.rs`: the rule for two fermions |
| 16d23720 | the chromo-dipole contact's sign comes from its gamma chain |
| 7901e1ff | a contact of more than two fermions that reads a momentum is refused |
| e35f221b | vertices whose partner is written differently evaluate the partners' terms |
| db02882d | charged boson vertices |
| 75652a73 | refusals by name, when a process is compiled |
| 1d0286b9 | warning for a model that writes a vertex in one direction only |
| 9922ef8c, dced4683 | three MSSM cross sections gated |
| 5961692a | the listing above |
| a9b9034a | reweighting reads the partner's coupling: a test that sees it |

**Signatures.** No `pub` item changed. Changed `pub(crate)` or private:

- `VertexTerm::from_ufo_read`: takes the structure in place of model and id, and a
  `TermReading`;
- `structure_constant_vertex_sign` → `check_fermion_structure_constants`, which returns
  `Result<(), _>`; `fermion_structure_constant_sign` is gone;
- `UFOModel::bound_coupling` is test-only. Production reads `vertex_binding` and
  `bound_coupling_ids`;
- removed: `self_conjugate_set`, `even_chain_chirality_flipped`, `form_sign`,
  `chain_normal_form`;
- new in `ufo/mod.rs`: `vertex_binding`, `bound_coupling_ids`, `partner_terms`,
  `antiparticle_slots`, `vertices_without_conjugate`, `VertexBinding`, `PartnerTerm`;
- `conjugate_couplings` keeps its signature.

`helas/eval/{mod,run,compile}.rs` are untouched. `helas/eval/stitching.rs` changed in
one test fixture: its one-flavour diquark lacked the conjugate vertex.

**Shared partners.** Where a model splits an interaction differently on its two sides,
`n` vertices share each partner term with weight `1/n`. They have the same particles and orders, so
the sum over graphs is right, per flow and helicity. A single graph there is this
crate's own split. What reads single graphs: the AMP2 channel weights, the draw of the
configuration written to an event, the colour-flow pick, and a comparison per graph. So
for those vertices the channel weights are not MadGraph's graph by graph; the cross
section does not depend on them.

## Contacts of four fermions

What was wrong up to this piece:

- a charged contact used its own coupling in place of its partner's;
- a charged tensor contact with a projector had the wrong chirality, at real
  coefficients too. This is SMEFTsim's charged `O_lequ3`;
- `1 ⊗ gamma5` had an extra `−1`;
- on a neutral vertex, the product of two two-gamma chains is minus the product with one
  chain's gammas in the other order, and that minus was missing. An operator written as
  commutators hides it, as SMEFTsim's neutral `O_lequ3` does; a Fierz-transformed or
  hand-written contact need not.

Each fermion chain now follows [the rule](#the-rule) on its own. Two chains of two gammas
contracted with each other are read as one tensor. A chain of two gammas that is not
summed with another is refused by name, since no row holds its reading.

**Size**, `b vt > t ta-` at 1 TeV without cuts, each operator at C/Lambda^2 = 1 TeV^-2,
means of 5 seeds in pb (`topU3l` with the coefficients divided by the tau's Yukawa
coupling; gated by `cli_smeft_contact_sigma`):

| scalar, tensor | v0.5.1 | new binding | MadGraph |
|---|---|---|---|
| 0, 1 | 120.67 | 120.91(4) | 120.96(3) |
| 1, 1 | 121.26 | 111.86(3) | 111.90(3) |
| -1, 1 | 121.31 | 131.20(4) | 131.22(4) |

The release misses the interference of the two. **v0.2.3 to v0.5.1 are wrong**; v0.2.0 to
v0.2.2 are right within 0.4% of the new binding and v0.1.0 refuses the model (one seed
each, on SMEFTsim `top` with the default lepton cuts, where 93.79 pb becomes 84.47). Other contact
structures were not tried on old releases. In
`g b > t ta- vt~` at 1 TeV, where the resonant W dominates, nothing moves beyond the
errors of 0.2%. In `topU3l` at C/Lambda^2 = 1 TeV^-2 the Yukawa coupling suppresses the contact and
σ does not move.

**Which operators**, each alone at 1, from the vertices (a census, not a cross section):

| SMEFTsim 3 variant | right at a real coefficient | changes at a real coefficient |
|---|---|---|
| `topU3l`, `top` | every scalar and vector operator | `cleju3`, `cleQt3` |
| `U35`, `MFV` | the vertices whose CKM elements are real | `clequ3` everywhere; every other charged operator but `cll1` on the vertices with a complex CKM element |
| `general` | 458 coefficients | 1222, real and imaginary parts together |

An imaginary coefficient of a scalar or vector operator has the wrong sign.

**dim6top's tensor operators were never wrong, they are refused.** The census compares how
a vertex binds and does not compile it. Compiled, `b vt > t ta-` with `ctlT3`, and
`u d~ > t b~` with `cQtqd1T` or `cQbqu8T`, each alone in a restrict card, stop in v0.5.1 and
now: dim6top writes part of them as `gamma^mu gamma_mu` on one chain, a "cyclic Lorentz
structure". v0.2.3 to v0.5.0 refuse the unrestricted process the same way, v0.2.0 to v0.2.2
do not load the model. `ctlS3` and `ctlSI3` work and their σ did not change. For the same
reason the census' count of models refused for a contact, none in 423 directories, holds
for the binding only.

### Tests of this piece

| test | what it cannot see |
|---|---|
| `*_toy_contact` (8 rows, 10 structures, per graph, flow and helicity) | structures not in the toy |
| `bvt_to_tta_*`, `tta_to_bvt_tensor4f` (4 rows, SMEFTsim `topU3l`) | single graphs: MadGraph draws the contact once per coupling order |
| `cli_smeft_contact_sigma` | an error of σ below about 0.1%; imaginary coefficients |
| `a_contact_chain_of_two_gammas_is_read_only_against_another_chain` | only the refusal and its exception |
| `a_contact_takes_its_partners_terms_on_its_own_fermion_pairs` | signs |
| `only_a_gamma_free_chain_has_no_direction` | nothing beyond the normal form |

Twelve mutations of the contact code, one run each of the library tests,
`hermitian_partners`, `majorana_flow` and `standalone_jamps`:

| mutation | failing tests |
|---|---|
| tensor read as an ordinary chain of two gammas | 13 |
| slots of a neutral contact not exchanged | 4 |
| contact read as written | 14 |
| two gammas accepted without a second chain | **0**, then 1 with the new test |
| contacts keep their own couplings | 0 as first written, on a branch no contact reaches; 6 when placed where contacts bind (`standalone_jamps` only) |
| fermion pairs left out when terms are matched | **0**, then 1 with the new test |
| rows of every pairing handed to the image | 0: it can only refuse more, by reading, and no model is refused |
| image turns no chain | 2 |
| a gamma-free chain keeps its direction | **0**, then 1 with the new test |
| the second chain loses its projector | 6 |
| a chain against the arrow not turned | 4 |
| same-sign check off | 2 |

The three survivors were gaps in the tests, not errors in the code. The new tests were
run against the three mutations together, and each failed.

## New tests of the first piece

Each row compares with MadGraph per flow and helicity, most also per graph, at three points.
None can see a phase common to every graph and helicity: it is fitted.

| test | what it cannot see | a mutation it fails on |
|---|---|---|
| `*_toy_bilinear` (27) | the couplings' values: each is one structure alone beside a vector graph | momentum sign of an input ket off: 20 fail; neutral slots not exchanged: 11 |
| `*_toy_charged*` (R1's 12, enforced) | a structure written in two ways | chirality not exchanged: 84 over all families |
| `*_toy_split*` (14) | which single graph carries what share | weight 1 in place of 1/n: 4; partner terms never used: 13 |
| `*_toy_fnchiral` (11) | vectors between two particles, which are refused | chirality not exchanged |
| `*_toy_boson` (10) | models with Hermitian couplings, by choice | boson vertices keep their own: 11 |
| `bbx_to_{wphm,wmhp,x1px2m,x1mx2p}_mssm`, `udx_to_hph3a_mssm` | anything beyond the default card | the starting commit |
| `cli_mssm_sigma` | an error below 0.1% | the starting commit: 714 against 17.4 fb |
| `hermitian_partners.rs` | what MadGraph makes of such a model | unmatched vertices keep their own: 3; same-sign gamma accepted: 1 |
| `cli_one_direction_vertex` | whether the named vertex matters to the process | the warning dropped: `left: 0, right: 1` |
| `a_charged_vertex_moves_with_its_partners_coupling` | the exact path, which does not use the polynomials | `poly.rs` reads the vertex's own couplings: `rwgt_1: 1 vs 1.10497` |

The counts are from one run each of the library tests, `standalone_jamps`,
`hermitian_partners` and `majorana_flow` at 2af137c2. Nineteen mutations were run. One,
in `poly.rs`, **passed every test**; the last row of the table was written for it and
fails. Flipping the chromo-dipole contact's sign alone fails exactly `ttx_to_gg_ctg`,
`gg_to_ttx_ctg` and `gg_to_ttxh_ctg`. Applying it twice and not at all are that same
flip. Dropping it for every chain of an even number of gammas, the dipole vertex
included, fails 48 tests, of these three only `ttx_to_gg_ctg`.

`udx_to_hwp_toy_bilinear` shows the `pslash gamma5` sign on a summed observable:
MadGraph's `|M|²` at its first point is 10.283, and 19.654 with the sign reversed. The
row before it, with a vector current, could not: that helicity sum drops the
interference. I had claimed otherwise in 031eb583; 2af137c2 corrects it.

**No banked number moved.** 8bf79330 against 2af137c2: `amplitude_oracle` 51 of 51 and
`toy_models` 19 of 19 on both, every printed deviation identical. Of the
`standalone_jamps` rows that passed before, 93 print identical deviations and three
`*_cpodd` rows move at 1e-16. 72 rows that were wrong agree, the worst at 3.4e-13.

**Compile time.** `enumerate` on `p p > t t~ j` (SMEFTsim) and `p p > x1+ x1- j j`
(MSSM) takes 1.5–2.3 s before and 1.6–1.7 s after, three runs each: no visible cost.

## Gate of the first piece

On the code of 1ddf7a79 (the integration branch at 04a70365 merged). Results are read from
the logs.

| command | result |
|---|---|
| `cargo fmt --all --check` | no output |
| `cargo clippy --workspace --all-targets -- -D warnings` | finished, no warning |
| the same with `--features vibegraph/extended-validation,vibegraph-lib/extended-validation` | finished, no warning |
| `cargo test --workspace --no-fail-fast` | 2821 passed, 0 failed, 33 ignored |
| `cargo test --locked --workspace --no-fail-fast`, clean worktree without the submodule | 2821 passed, 0 failed, 33 ignored, in `/home/user/hermetic`. A first run in a directory private to root had 2 failures: two `cli_pdf_cache` tests could not read it |
| `pixi run -e helas-validation validate-helas` | 1 passed; the regenerated reference differs from the committed one by at most 1.7e-15 and was not committed |
| `pixi run --skip-deps -e madgraph validate-amplitudes` | 51 passed, 0 failed. Without `--skip-deps` the f2py probe does not build in this container (`'nexternal' undeclared`) |
| `pixi run validate-reweight` | 1 and 3 passed |
| `pixi run --skip-deps validate` | 3395 passed, 11 failed in 127 targets (exit 101); all validation-report cells measured. Eleven tests in four files failed (`color_cf_oracle` 2, `color_flow_tags_oracle` 2, `validate_alphas` 1, `validate_scales` 6): all on `ee_to_ttx_np1` and `_np2`, two directories my failed `validate-amplitudes` run had generated and the reference bundle does not hold. With them removed, the same four binaries pass: 127, 272, 2 and 10, 0 failed |
| `python3 scripts/kb.py lint` | 0 errors, 12 warnings, none on a file of this session |

After merging the integration branch at dc667295 (0d2a33a7), only these were run again:
`cargo fmt --all --check`, no output; clippy with `extended-validation`, no warning;
`cargo test --workspace --no-fail-fast`, 2858 passed, 0 failed, 33 ignored.

## Gate of the contacts

On 0f49d0a5, before the three tests of the survivors and before D2 and E1 were merged:

| command | result |
|---|---|
| `cargo fmt --all --check` | no output |
| `cargo clippy --workspace --all-targets -- -D warnings`, and with `extended-validation` | finished, no warning |
| `cargo test --workspace --no-fail-fast` | 2886 passed, **5 failed**, all in `validation-report`: they looked for `validation/manifest.toml` in `/home/user/hermetic`, a deleted worktree that had shared this target directory. All 5 pass in the next row and after the merge |
| `cargo test --locked --workspace --no-fail-fast`, clean worktree without the submodule | 2891 passed, 0 failed, 34 ignored |
| `pixi run -e helas-validation validate-helas` | 1 passed; the regenerated reference differs by at most 1e-14 and was not committed |
| `pixi run --skip-deps -e madgraph validate-amplitudes` | 51 passed, 0 failed |
| `pixi run validate-reweight` | 1 and 3 passed |
| `pixi run --skip-deps validate` | 3473 passed, 0 failed (exit 0); the measured cells are the declared ones |

On 56f6c4a0, with the three tests, D2 and E1 merged: `cargo fmt --all --check`, no output;
clippy with `extended-validation`, no warning; `cargo test --workspace --no-fail-fast`, 2901 passed,
0 failed, 34 ignored.

On 31473ce8, with K1's second part merged too: format and clippy the same;
`validate-amplitudes`, 51 passed; `validate-reweight`, 1 and 3 passed; `cli_smeft_contact_sigma`
and `cli_mssm_sigma`, 1 passed each; the workspace, 2908 passed and the same 5 of `validation-report`
failed on the same stale binary. After `cargo clean -p vibegraph-validation-report` that
crate passes, 100 tests, 0 failed. `validate` was not run again on a merge.

## Items

`charged-non-vector-vertices-bind-own-coupling`: **met** for its text, fermion–fermion–boson
vertices: each structure maps to its image and takes the partner's coupling, at complex
coefficients. Charged contacts: [above](#contacts-of-four-fermions).

`vertex-momentum-signs-wrong-on-neutral-fermion-vertices`:

- the toy agrees per graph and helicity on neutral and charged vertices in every
  rooting: **met**;
- a public model with such a vertex has one agreeing row: **met** by
  `uux_to_ttx_composite`, `gg_to_ttx_composite` and `ga_to_ttx_composite` on
  `SM_Composite_Top_Ops_UFO`, the first with the quark on shell, the others with it off shell
  on either side of the vertex. So the item can be closed.

`conjugate-vector-current-fallback-silent`: looks **met** by 75652a73 (such a vertex is
refused by name). I did not claim it, so the orchestrator decides.

`fermion-vertex-momentum-parity-compensation-unexplained`: explained. The outgoing
momentum gives `−1`, and a two-gamma chain read along its arrow another `−1`. With one
gamma they do not cancel, which is the counterexample its `closes_when` asks for, and
it is fixed. The committed test over every momentum-bearing vertex of SMEFTsim is not
written as such.

R1's two `ctWIm` rows are green.

## Downloaded models

The owner allows MadGraph on models of the CMS store. This session's permission check
refused the import, so the orchestrator ran MadGraph 3.7.1; this side only parses the models.
**All nine rows agree, per flow and helicity**: eight to 3e-15 of the largest amplitude with
`|G|` = 1, `tg_to_tg_composite` to 2.4e-12, which is over the limit of 1e-12.

```
pixi run -e madgraph python validation/madgraph/gen_downloaded_model_jamps.py \
  --archives <dir of archives> --models <new dir> --work <new dir>
VG_DOWNLOADED_MODELS=<the --models dir> cargo test -p vibegraph-lib \
  --test standalone_jamps tables_on_downloaded_models -- --ignored --nocapture
```

The script holds the URLs' hashes and every process, order and parameter. What the fix changes on this
side, σ of one seed (the W, top and scalar widths are not zeroed here, as they are in the tables):

| rows | v0.5.1 | now |
|---|---|---|
| `dvt_to_tta_u35_clq3` | 3.522(2) fb | 3.315(3) fb |
| `dvt_to_tta_u35` | 8.460(6) fb | 7.576(5) fb |
| `tta_to_dvt_u35` | 8.746(6) fb | 7.811(5) fb |
| `uux_to_ttx_composite` | 3.200(2) pb | 4.356(3) pb |
| `gg_to_ttx_composite` | 7.239(5) pb | 7.282(5) pb |
| `tg_to_tg_composite` | 53.73(4) nb | 53.80(4) nb |
| `ga_to_ttx_composite` | 2.2405(14) pb | 2.2375(14) pb |
| `bbx_to_wphm_2hdm`, `bbx_to_wmhp_2hdm` | 40.84(3) pb | 1.359(1) pb |

**The limit was not loosened for `tg_to_tg_composite`.** Its points 1 and 2 agree to 3e-15. Point 0
does not conserve momentum by 5.7e-10 GeV, 6e-13 of the energy, the worst of the 589 points in
the tables by a factor of 6: the generator's RAMBO boost lost digits. Moving the imbalance from
one outgoing leg to the other changes our own flows by 2.6e-11 to 5.8e-11; the disagreement is 2.7e-11.
It is not a cancellation: the largest graph is 7.6 and the largest flow 9.2, and a last-digit
change of a momentum moves it by 4e-15. The generator now draws a point again above 2e-13,
which changes this table only. The row has to be generated once more.

The composite-top values have an oracle besides MadGraph. By the gluon's equation of motion
the operator vanishes with external gluons only, and multiplies `u u~ > t t~` by
`(1 + s Rt²/6)²`, 1.3611 at `Rt` = 1/TeV. Now `g g`, `t g` and `g a` give the σ of QCD alone to
every printed digit at the same seed, and the ratio for `u u~` is 1.3611. v0.5.1 gives 1.0000
for it and misses the cancellation.

## Errors in the brief

- It names charged fermion vertices. Boson-only vertices had the same error, and the
  largest effect.
- "derivative current: right" holds for the charged scalar only; on a neutral scalar
  `pslash gamma5` was wrong.
- The neutral question is answered: no, it was not right.
- The instruction to compare models at their own parameters needed the private store,
  which the brief does not name.

## Concepts corrected

`amplitudes/convention-sign-inventory.md` (the rule; the row of the fermion
structure-constant sign, which no longer exists; the dipole entry) and
`validation/toy-ufo-models.md` (the newer toys).

## The v0.5.1 commits

The fix applies to v0.5.1 as 6057ae74, 91754c66, 16d23720, 7901e1ff, e35f221b, db02882d,
75652a73; the library compiles there, and nothing was tested.

## For the v0.6 release notes

> **Wrong cross sections in some models beyond the Standard Model, in every release up
> to v0.5.1.** A charged vertex (one whose particles are not their own set of
> antiparticles, such as `W- A0 H+`) was evaluated with its own coupling in place of
> that of its Hermitian conjugate. The two agree for the purely imaginary couplings of
> most vertices, but not for real or complex ones. Such couplings are common for a
> pseudoscalar: models of the 2HDM, MSSM, NMSSM and 331 type are affected at their
> default parameters, in processes where a pseudoscalar graph interferes with others.
> The largest error we measured is `b b~ > w+ h-` in `MSSM_SLHA2` at 1500 GeV: 714 fb
> instead of 17.4 (530 fb up to v0.2.2); in `2HDM_UFO` at its default parameters it is 40.8 pb
> instead of 1.36 (v0.5.1). `b b~ > x1+ x2-` was 37% high from v0.2.3.
> Three rarer forms were wrong too: a charged dipole written with a literal `Sigma` and
> a chiral projector; a vertex that reads the momentum of a fermion, as in the Branon
> and composite-top models; and, from v0.2.3, the sign of a derivative pseudoscalar coupling
> (`pslash gamma5`) on a neutral scalar. Results in the Standard Model do not change,
> nor does any SMEFTsim result we compare with MadGraph. **You may be affected** if your process has a
> charged Higgs boson, charginos, a flavour-changing scalar or squarks beside a
> pseudoscalar, or another vertex above. Run the card again with this release
> and compare. Integrate again from the start: a saved grid of an affected
> process is refused, an old event sample carries no mark and keeps the old numbers. Some vertices that gave a number are now
> refused by name.

For the contacts of four fermions:

> **Wrong cross sections with effective operators of four fermions, in v0.2.3 to
> v0.5.1.** On a charged contact (one that joins, say, `b`, `t`, `tau` and its neutrino) the tensor
> operator was put on the wrong chirality, so its interference with the scalar
> operator was lost. With SMEFTsim's scalar and tensor operators (`cleQt1`, `cleQt3`) both of strength
> 1/TeV², `b vt > t ta-` at 1 TeV came out at 121.3 pb instead of 111.9, and with the sign of
> one reversed at 121.3 instead of 131.2. The
> affected operators at real coefficients are `cleQt3` and `cleju3` in SMEFTsim's `top`
> and `topU3l` models, and `clequ3` in `U35` and `MFV` (dim6top's tensor operators are refused, before and now). An **imaginary** coefficient of any charged scalar or
> vector contact entered with the wrong sign, and so did the complex phase of the CKM
> matrix in such a contact (the `U35`, `MFV` and `general` models). In SMEFTsim 3's `top`
> and `topU3l` models, scalar and vector operators with real coefficients were right.

What each statement rests on:

| statement | evidence |
|---|---|
| `cleQt3`, `cleQt1` with `cleQt3`, real and complex, in `topU3l` | MadGraph, amplitudes and (real) σ |
| charged contacts of every structure with complex coefficients | MadGraph, on the toy |
| `cleju3`, and the same operators in `top`, `U35`, `MFV` and `general`, beyond the next rows | the census of the models' vertices |
| the phase of the CKM matrix | MadGraph, amplitudes, on `U35` (`clq3`, `clequ1`, `clequ3` with V_td) |
| `clequ3` in `U35` | MadGraph, amplitudes |
| `2HDM_UFO`, composite top | MadGraph, amplitudes; the σ are this crate's, before and after |
| dim6top's tensors are refused | three operators, each alone, in v0.5.1 and now |
| the releases | the published binaries, on one process, one seed |

## Found

1. **dim6top's tensor operators cannot be evaluated** (above). A chain `gamma^mu gamma_mu`
   is 4, so reducing it before rooting would admit them. Until then a MadGraph row for
   `ctlT` has nothing to compare with.
2. **MadGraph's own amplitude depends on the order of the process line** for a vector
   that joins two particles (X53 and MonoTops models: `u u > x53`-type, `d d vc`). One toy,
   one phase-space point, `at` of helicity −1 and `bt` of +1, longitudinal `yq`: |M|² is
   1.1611 for `at bt > yq vt` and 0.99948 for `bt at > yq vt`; the two values trade
   places for the opposite helicities. The helicity sum is 5.18781 in both. So only
   polarised beams, or a chiral graph beside it, can see it. We refuse such a vertex.
   For the defect register.
3. **A model that writes a vertex in one direction only** has graphs in MadGraph in that
   direction, and here in the other. Enumeration now warns. To fix it, give feyngraph each
   vertex with its antiparticles in place of its particles. Its incoming reading would
   then match what MadGraph's outgoing reading matches, and a diagram vertex would be
   the vertex MadGraph evaluates, coupling included. That should give MadGraph's graphs
   for every model and make the matching of partners unnecessary, with `1/n` shares and
   two refusals. It would also change every vertex's slot order and so the evaluator's reading
   of each chain: a change of convention in one place with every row as its test. This
   is an argument, not a measurement.
4. `conjugate_rerooted_chain` negates a `gamma5` in a branch nothing reaches now.
5. Vertices that mix a gamma term with a gamma-free one are refused for mixed parities
   (`D5c_UFO`, `VLQ_Chromomagnetic`), as before.
6. The σ of the `charged_yukawa_cplx` toy is 27.285 pb before and after, though its
   graphs and flows were wrong: that σ cannot see the coupling's phase.
7. Refused now among public models: `X53` (two), `MonoTops_UFO`, `RPVMSSM_UFO`,
   `Vector_Triplet_free_Width` (three archives), each by name, when a process uses the
   vertex.

## Not done

- A second MadGraph run of `tg_to_tg_composite`, at the new point.
- Contact structures other than SMEFTsim's tensor and scalar on old releases; the releases
  were tried on one process with one seed.
- The private cards (the command is above).
- A bisection of the v0.2.3 change.
- The 42 archives above 12 MB.
