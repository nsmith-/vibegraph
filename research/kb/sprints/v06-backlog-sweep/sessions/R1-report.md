---
type: Session Report
title: "R1 report: MadGraph oracles for decay chains, `$` lists and charged couplings"
description: "Per-diagram, per-helicity tables for Majorana and fermion-number-violating decay chains, `$` lists on decays and per process line, and charged scalar, tensor and momentum vertices at complex coefficients: what each holds, what vibegraph gives on it today, and the line that enforces it."
status: draft
tags: [madgraph-oracle, decay-chain, majorana, onshell-veto, cp-violation, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Branch `sprint-p/R1` off f543d96, integration branch 0e4fc9b merged. Every table
is from the pinned MadGraph 3.7.1 checkout through `mg5_pinned.sh`. No production
code changed: outside tests, `vibegraph-lib/src/lib.rs` gains
`#[cfg(test)] mod chain_jamps_tests;`.

## What is banked

| group | tables | generator | read by | informational → enforced |
|---|---|---|---|---|
| D1, V1 | `validation/madgraph/chain_jamps/<key>.json` (26) | `gen_chain_jamps.py` | `vibegraph-lib/src/chain_jamps_tests.rs`, `chains_and_vetoes_against_madgraph_per_diagram` | the row's entry in `ROWS`: `Today::Refused(..)` → `Today::Enforced` |
| D1, HNL model | `hnl_*.json` (2 of the 26) | the same | the same file, `heavy_neutral_lepton_chains_against_madgraph_per_diagram` (`#[ignore]`) | the same, in `EXTERNAL_ROWS` |
| A1 | `validation/madgraph/standalone/<key>.json` (14) | `gen_standalone_jamps.py`, last rows | `vibegraph-lib/tests/standalone_jamps.rs`, one test per key | remove the row's line from `KNOWN_DISAGREEMENT` |

Both lists work in both directions: a refused row fails once its card is accepted
or refused for another reason, and a listed disagreement fails once it agrees.

Fields of a `chain_jamps` table: `key`, `lines` (the process lines), `ufo` (`null`
for the SM), `external_ufo` (name, URL, SHA-256 of a model not committed),
`bwcutoff`, `param_card` (the card MadGraph evaluated, which this side binds too),
`subprocesses`. Of a subprocess: `process`, `directory`, `iden`, `pdgs_in`,
`pdgs_out`, `graphs`, `helicities`, `exchanges`, `points`.

- A graph: `routine`, `jamp_coefficient`, and its `propagators`, each with `legs`
  (0-based external legs on the side away from beam 1), `spin`, `mass`, `width`,
  `stitched` and `vetoed` (MadGraph gave it a `P1D` routine, its
  `onshell = False`). They are read from the calls in `matrix.f`.
- An exchange: the `permutation` of outgoing legs and the fermion `sign` of
  another pairing of identical particles. Points come in groups, a point and then
  its twin under each exchange.
- A point: `momenta`, and per helicity `m2`, `jamp` and `amps`.

A1's tables have the fields `gen_standalone_jamps.py` already wrote.

## D1: which line each refused family stitches

Cards from cms-sw/genproductions at a7fbf78a; models from the CMS model store. The
campaign's own cards were not available, so every row is a public card of the
family, to be confirmed by the validator.

| family | public card | stitched | fermion line across the stitch | where the Majorana or FNV vertex sits |
|---|---|---|---|---|
| HNL | `SingleLepton_TypeIHeavyN` templates name the model `SM_HeavyN_Gen3Mass_NLO`, with the process left blank; the process `p p > w, (w > l hnl)` is the backlog item's | W, boson | no | `N` external in the decay |
| HNL, trilepton LO (not in the refused list) | `p p > l n1, (n1 > ldecay ldecay v)` | the Majorana `n1` | **yes** | the stitched line itself |
| TypeIII | `p p > tr+ tr0, tr+ > boson lep, tr0 > boson lep` and the `tr-` and `tr+ tr-` lines | `tr±` Dirac and `tr0` Majorana | **yes** | the stitched `tr0`, and the light neutrinos |
| VLQ → ττ | `p p > bp bp~, bp > ta+ ta- b, ...`, and `tp` with `t` | `bp`, `tp`, Dirac | **yes** | `bp` decays through `ta- bp Xiprime~`, which pairs two particles. The `tp` decay through `Xi1` keeps fermion number; its core does not, where a diquark is exchanged from `c c~` or `b b~` (`tp c ZetaDQ6p~`, `tp b ZetaDQ`). Read from the vertex list, not generated |
| suu, `SuuToChiChi_*_WbWb` | `p p > suu > W+ b W+ b, W+ > j5 j5` | W, boson | no | core: `chi chi Suu~` |
| suu, every variant with a `t` (`WbZt`, `Wbht`, `ZtZt`, `htZt`, `htht`, inclusive) | `p p > suu > W+ b Z t, ..., (t > W+ b, W+ > j5 j5)` | W, Z, H and the top, Dirac | **yes**, the top's | core, and the top's line ends in it |
| suu, `Suu_Diquark` | `p p > suu > chi chi` | nothing | no chain | core |
| LQ S3 | **not found** for S3 pair production at `m43`. Nearest: `p p > s3_-13 vt~, s3_-13 > ta- t` (model `LQ_LO`, not obtained) | scalar leptoquark, boson | no | a leptoquark vertex pairing two particles; not checked in a model |

So the boson case should cover HNL, suu WbWb and, if its cards look like the public
one, LQ S3. TypeIII, VLQ → ττ and the other suu variants need a fermion stitch.
Of suu cards 114, 115 and 551–555, which variant each is needs the validator.

## D1: what vibegraph gives

Today every row but the control is refused, with the message about "orienting a
line across the stitched propagator". To see what is behind it, the refusal in
`diagrams/chain.rs` was lifted in a scratch edit, since reverted:

| row | stitched | refusal lifted, worst graph |
|---|---|---|
| `udx_to_wz_w_udx` (control, enforced) | boson | 1.2e-15, today |
| `udx_to_wz_w_ln`, `dux_to_wz_w_ln` (HNL shape) | boson | 8.1e-15, 3.5e-15 |
| `udx_to_w_w_lnz` (Majorana also a propagator of the decay) | boson | 1.1e-14 |
| `uux_to_nnz_z_ll` (Majoranas in the core) | boson | 5.1e-14 |
| `ud_to_dqz_dq_ud`, `uxdx_to_dqz_dq_uxdx` (FNV in core and decay) | boson | 2.5e-16, 3.7e-16 |
| `uux_to_ww_w_ln_w_ln`, `uux_to_zz_z_nn` (identical Majoranas) | boson | 1.8e-15, 3.3e-15; over every pairing 2.0e-15, 4.1e-15 |
| `hnl_udx_to_w_w_tan`, `hnl_udx_to_wg_w_tan` (real HNL model) | boson | both agree; 1.2e-14 for the second |
| `udx_to_lm_m_lw`, `udx_to_lmz_m_lw`, `udx_to_kn_k_lz` | fermion | 8.0e-15, 1.0e-15, 5.8e-15 |
| `udx_to_lm_m_lxw`, `udx_to_lmz_m_lxw`, `ud_to_ub_b_dz` | fermion | **panics**, `helas/eval/layout.rs:767`, two same-sense fermion ends |

Narrowing the refusal to fermion stitches is supported by every boson row. A
fermion stitch agrees where core and decay already orient the line the same way and
panics where one of them must be reversed, so the refusal must stay there until the
glued line is oriented as a whole. `udx_to_lmz_m_lw` and `udx_to_lmz_m_lxw` have
four graphs each; the other fermion rows have one and cannot see a relative sign.

**The HNL model is not vendored.** `SM_HeavyN_Gen3Mass_NLO` has no licence or
readme file, and its sources name an author but no terms. The tables name the
archive and its SHA-256; the recipe is beside `HNL_SOURCE` in the generator. Leave
out the archive's `.pkl` files, which MadGraph would unpickle. `N3` is set to
30 GeV and zero width.

## V1

| row | today |
|---|---|
| `ee_to_zh_h_eetata` (control) | agrees, 4.4e-13 |
| `ee_to_zh_h_eemumu_vetoz`, `ee_to_zh_h_eetata_vetoz`, `ee_to_mumuh_h_eetata_vetoz` (`$ z` on the decay) | refused: "the veto marks the core process's propagators only" |
| `ee_to_mumuh_vetoz_h_eetata` (`$ z` on the core) | agrees, 1.0e-12 |
| `ee_to_llz_vetoes_per_line` (`$ z` and `$ h` on two lines) | refused: "a card whose process lines differ in their '$' list" |
| `mpvm_to_zepve_vetow_z_ee` (`$ w+`, a positron in core and decay) | **agrees**, 8.1e-15; over both pairings 3.4e-15 |
| `ee_to_ztata_vetoz_z_mumu` | agrees, 1.3e-14 |
| `ee_to_zmumu_vetoz_z_mumu` (`$ z`, identical muons) | refused, for another reason: "which of them is on shell is ambiguous" |

Points sit inside, outside and, on three of the cards, just either side of a window's
edge. No vetoed line is a fermion.

## A1

| rows | today |
|---|---|
| `bg_to_twma_ctwim`, `bxg_to_txwpa_ctwim` (SMEFTsim, `ctWIm` alone, 21 graphs each) | **agree**, 7.2e-16 and 4.9e-16: enforced |
| `udx_to_hpz_toy_charged_real` (control) | agrees, 2.8e-14: enforced |
| `udx_to_hpz_`, `dux_to_hmz_`, `zu_to_hpd_toy_charged` | worst graph 0.70, 0.71, 0.51. Only the chiral Yukawas: each is off by exactly `conj(c)/c`. The derivative current on the same vertex agrees |
| `udx_to_wpz_`, `dux_to_wmz_`, `zu_to_wpd_toy_chargedtensor`, and `udx_to_wpz_toy_chargedtensor_real` | 0.26, 0.26, 0.27; 0.14 at a real coefficient |
| `udx_to_wpz_`, `dux_to_wmz_`, `zu_to_wpd_toy_chargedderiv`, and `udx_to_wpz_toy_chargedderiv_real` | 0.33, 0.34, 0.87; 0.48 at a real coefficient |

These deviations are against the largest graph under a fitted `G`, which the wrong
graphs pull off unit modulus; `probe_graph_ratios` gives each graph's own ratio.

The tensor and momentum families are wrong at **real** coefficients too, which the
backlog item does not say. Scratch variants of the model located it:

- `sigma^{mu nu} p_mu` with no projector agrees; with `P_R` it does not overlap
  MadGraph's graph. The evaluated chirality is the bound vertex's, not its Hermitian
  partner's. The `[gamma^mu, pslash] P` spelling does not have this defect.
- `p2^mu` or `p1^mu` alone agrees in modulus, with opposite signs in the two graphs
  that exchange one fermion or the other. Their difference is then a sum
  in one graph and vanishes on the transverse `wt`.

The toy model is Hermitian as written: MadGraph's summed |M|² of
`ut dt~ > hp+ zt` and `ut dt~ > wt+ zt` equals that of the reversed processes at the
same momenta to 1.5e-14.

## Blind spots and mutations

| test | mutation | result |
|---|---|---|
| chain rows, per graph | `jamp_coefficient` of one graph negated | diagram 3 off by 2.0, ratio −1 |
| chain rows, forced lines | one `stitched` cleared | "forces [[2, 3]], AMP(1) stitches []" |
| chain rows, pairings | exchange sign negated | off by 1.0e-1 |
| chain rows, \|M\|² | one point scaled by 1 + 1e-9 | off by 9.98e-10 |
| chain rows, veto | this side's veto ignored | all three enforced `$` rows fail |
| `every_chain_table_has_a_row` | an extra table | fails |
| A1 enforced rows | `bound_coupling` always the vertex's own | both SMEFTsim rows and the real control fail |

The chain rows cannot see a phase common to a subprocess, a relative sign where it
has one graph, symmetry factors, cuts or phase space. A1 cannot see the common
phase; the graph with real couplings only is what makes a coefficient's phase
visible. MadGraph's vetoed-fermion defect is outside every row.

## Concepts corrected

`research/kb/validation/toy-ufo-models.md`: names the two new models.

## Found

- `e+ e- > z mu+ mu- $ z, z > mu+ mu-` is refused as an ambiguous resonance, `$` or
  not; the `$`-with-identical-particles item meets this on its own example shape.
- A charged literal-`Sigma` dipole with a projector, and a charged vertex reading a
  fermion's momentum, are wrong at real coefficients (above). Whether a neutral
  vertex reading a fermion's momentum is right was not tested.
- `toy-ufo-models.md` still says the Majorana and FNV toys are refusal fixtures
  gated by no MadGraph row; `standalone_jamps.rs` has compared them since PR 2.
- `gen_chain_jamps.py` is not in `validation/generate_references.sh` or `pixi.toml`,
  which are outside this session's files.

## Gate

| command | commit | result |
|---|---|---|
| `cargo fmt --all --check` | 77af018 | clean |
| `cargo clippy --workspace --all-targets -- -D warnings` | 77af018 | clean |
| the same with `--features vibegraph/extended-validation,vibegraph-lib/extended-validation` | 77af018 | clean |
| `cargo test --workspace --no-fail-fast` | 77af018 | 2634 passed, 0 failed, 31 ignored |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | 05ef801 | 2634 passed, 0 failed, 31 ignored |
| `cargo test -p vibegraph-lib --features extended-validation --no-fail-fast --test standalone_jamps --test decay_chain_amplitudes` | 05ef801 | 121 passed, 0 failed, 1 ignored |
| `python3 scripts/kb.py lint` | 05ef801 | 0 errors |

05ef801 adds only this report to 77af018, which has the integration branch at
0e4fc9b merged. The ignored HNL test was run separately, with the model staged, and
passed. No other extended gate was run: no production code changed.
