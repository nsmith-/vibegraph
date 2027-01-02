---
type: Design
title: The toy UFO models as validation instruments
description: "vibegraph_toy_UFO and vibegraph_toy_color_UFO put one Lorentz or colour structure in one vertex, so conventions no SM or SMEFT process isolates are gated against MadGraph; vibegraph_toy_majorana_UFO and vibegraph_toy_fnv_UFO hold the fermion flows no SM process has, compared with MadGraph per diagram."
status: draft
tags: [validation, ufo, toy-model, colour, lorentz]
generated: {by: claude-code/claude-opus-5-5, at: 2026-10-09}
verified: [{by: claude-code/claude-opus-5-5, at: 2026-10-09}]
sources:
  - {id: n35-t1, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/35-ufo-lorentz-sprint-plan.md#L905-L991", title: "Note 35 T1 (authoring the toy UFOs and banking their oracle)"}
  - {id: n35-d, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/35-ufo-lorentz-sprint-plan.md#L1191-L1218", title: "Note 35 §7 (decisions D1–D5)"}
  - {id: n35-gated, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/35-ufo-lorentz-sprint-plan.md#L1281-L1358", title: "Note 35 §10.1 (what the sprint leaves gated; pinned conventions)"}
  - {id: n35-census, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/35-ufo-lorentz-sprint-plan.md#L1416-L1434", title: "Note 35 §10.4 (the toy models' op census)"}
  - {id: fact-sign, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/facts/fermion-line-sign-ignores-vertex-content.md", title: "Phase B fact: the fermion-line reversal sign ignores vertex content"}
  - {id: toy-rs, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/vibegraph-lib/tests/toy_models.rs#L1-L200", title: "vibegraph-lib/tests/toy_models.rs"}
  - {id: manifest, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/validation/manifest.toml", title: "validation/manifest.toml toy rows"}
  - {id: diagram-rs, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/vibegraph-lib/src/diagrams/diagram.rs#L570", title: "Diagram::fermion_line_sign"}
---

Four small UFO models live under `validation/ufo/` (MIT, written here):
`vibegraph_toy_UFO` and `vibegraph_toy_color_UFO`, the MadGraph-gated
instruments this page is mostly about, and the two fermion-flow models
`vibegraph_toy_majorana_UFO` and `vibegraph_toy_fnv_UFO` ([below](#the-fermion-flow-models)).
None is physics anyone
would simulate. Each vertex holds one structure that no model in reach isolates,
with couplings chosen so the structure is visible in `|M|²`. The rows of the first
two are gated against MadGraph at every level, those of the fermion-flow models per
diagram. MadGraph imports any UFO directory, so
they use the same oracle machinery as the SM and
[SMEFTsim rows](non-sm-rows.md).[^n35-t1][^toy-rs]

More toy models are read by per-diagram rows only, not by this page's gates:

| model | what it isolates | rows |
|---|---|---|
| `vibegraph_toy_chain_UFO` | Majorana fermions and particle-pairing vertices in decay chains | `vibegraph-lib/src/chain_jamps_tests.rs` |
| `vibegraph_toy_diquark_UFO` | colour-triplet fermions meeting in pairs at epsilon and sextet vertices | the same |
| `vibegraph_toy_contact_UFO` | charged and neutral contacts of four fermions with complex coefficients | `*_toy_contact` of `vibegraph-lib/tests/standalone_jamps.rs` |
| `vibegraph_toy_charged_UFO` | charged scalar, tensor and momentum couplings with complex coefficients | `*_toy_charged*` of `vibegraph-lib/tests/standalone_jamps.rs` |
| `vibegraph_toy_bilinear_UFO` | fifteen bilinears on a neutral and on a charged vertex | `*_toy_bilinear` |
| `vibegraph_toy_split_UFO` | a charge state written as one term, its conjugate as two terms or two vertices | `*_toy_split*` |
| `vibegraph_toy_fnchiral_UFO` | two particles joined by chiral factors with four complex couplings | `*_toy_fnchiral` |
| `vibegraph_toy_boson_UFO` | boson vertices with a coupling per charge state | `*_toy_boson` |

`validation/ufo/README.md` describes every toy model.

## Why hand-written rather than adopted

The public candidates each bury one wanted structure in hundreds of vertices
(`RS` for spin-2, `sextet_diquarks` for `K6`, RPV models for baryonic `ε`), and
none was in the pinned MadGraph checkout (its `models/` holds `sm`, `loop_sm`,
`MSSM_SLHA2`, `hgg_plugin`, `taudecay_UFO`). A hand-written model isolates each
primitive in one vertex with couplings we choose (a user decision: generate, not
adopt).[^n35-t1][^n35-d] Size such a model from a measured probe of the loader,
not from reading it.[^n35-gated]

## Contents

| model | fields | structures |
|---|---|---|
| `vibegraph_toy_UFO` | Dirac lepton `lt`, Dirac quark `qt`, singlet scalar, singlet vector, octet scalar `o8` (5 fields, 7 vertices) | literal-`Sigma` dipole `FFVD = Sigma(3,-1,2,-2)*P(-1,3)*ProjM(-2,1)`; tensor contact `FFFFT = Sigma(-1,-2,2,1)*Sigma(-1,-2,4,3)` and its γγ expansion `FFFFG` as a separate coupling on the same vertex; `Identity`; `Gamma5`; `FFV1`; colour `d(1,2,3)` on `o8 o8 o8` |
| `vibegraph_toy_color_UFO` | all scalars: two distinct colour triplets `p3`, `r3` (distinct because `Epsilon(1,2,3)` is antisymmetric), a triplet and a sextet diquark | `Epsilon`/`EpsilonBar`; `K6`/`K6Bar` (sextet leg first, per `color_algebra.py`); every Lorentz structure the scalar `1` |

The colour model is all-scalar because two fermions reach a diquark only
through a fermion-number-violating vertex, i.e. charge conjugation, which would
test two things at once.[^n35-t1] Restrict cards select one structure family at a time
(`restrict_{dipole,tensor,yukawa,dcolor,all}`, `restrict_{eps,k6,all}`).

The six rows, all gated in `diagrams`, `amplitudes`, `integrals` and
`samples`:[^manifest][^toy-rs]

| row | process | isolates |
|---|---|---|
| `ll_to_qqx_toy_dipole` | `lt~ lt > qt qt~ NP<=1` | literal `Sigma` in a dipole beside a plain gauge diagram (pins `Sigma`'s sign per diagram; the two are relatively imaginary, so `\|M\|²` cannot) |
| `ll_to_qqx_toy_tensor` | `lt~ lt > qt qt~ NP<=1 NPGG<=1` | `Sigma⊗Sigma` and its γγ spelling in one process |
| `ll_to_qqx_toy_yukawa` | `lt~ lt > qt qt~ NP<=2 NPCP<=2` | bare `Identity` and `Gamma5` bilinears |
| `qqx_to_o8o8_toy_dcolor` | `qt qt~ > o8 o8 NP<=2` | the symmetric structure constant `d` in a colour basis |
| `p3r3_to_p3r3_toy_epsilon` | `p3 r3 > p3 r3 NP<=2` (`restrict_eps`) | baryonic `Epsilon`/`EpsilonBar` |
| `p3r3_to_p3r3_toy_sextet` | `p3 r3 > p3 r3 NP<=2` (`restrict_k6`) | sextet Clebsch–Gordan `K6`/`K6Bar` |

Order bounds in the process strings are load-bearing: each structure family has
its own coupling order, which makes MadGraph split a two-structure vertex into
two interactions (two diagrams, an `AMP()` each), and MadGraph's WEIGHTED
default would otherwise drop the higher-order half of the interference these
rows are built around.[^toy-rs]

## What they pinned

Conventions the toy rows fixed, each by a test that fails if it is false:[^n35-gated][^n35-t1]

- **ALOHA's `Sigma` is half the textbook `(i/2)[γ^μ, γ^ν]`** (`L_Sigma.sigma`
  carries ±½), measured as `AMP(FFFFG)/AMP(FFFFT) = 4 × ggam/gtens` to 4.7e-14;
  a kernel at textbook normalisation is 4× too large on the tensor row and 2× on
  the dipole row. The square is blind to `Sigma`'s global sign, and so is the
  dipole row's `|M|²`: the dipole amplitude is relatively imaginary to the
  gauge one, so their interference vanishes identically. The row pins the sign
  through the per-diagram comparison and the fitted `G` (negating `SigmaVout`
  leaves `|M|²` at 5.56e-14 but moves per-diagram to 3.0e-1 and `G` from `+i`
  to `−i`).
- **A chiral projector beside a literal `Sigma` keeps its chirality**: `σ^{μν}`
  commutes with `γ⁵`; it is `γ^μ P_χ = P_χ̄ γ^μ` that conjugates.
- **`Sigma⊗Sigma` equals its γγ expansion** per diagram and per helicity in one
  process.
- **The all-incoming crossing exchanges `Epsilon ↔ EpsilonBar` and
  `K6 ↔ K6Bar`**; without the swap the colour matrix stops reducing to a
  scalar. See
  [colour crossing, ε and sextets](../amplitudes/colour-crossing-epsilon-and-sextets.md).
- **MadGraph's `AMP2` grouping is `IdentifyConfigTag`**: the Yukawa row's four
  scalar exchanges on one s-channel propagator get one `AMP2` accumulator from
  MadGraph, which first exposed a grouping gap here. See
  [per-diagram AMP2](../amplitudes/per-diagram-amp2.md).
- **A restrict card's non-zero values are the model's defaults.** A card-less
  run of a restricted model had silently been its SM limit; pinned by
  `restricted_defaults_are_madgraphs_generated_param_card` (421 external
  parameters over 13 rows against MadGraph's generated cards). See
  [restriction semantics](../model/restriction-semantics.md).
- **`SCALUP` is `μF`, not `μR`, where the clustering reads them off different
  vertices**: the two diquark rows are the first banked 2→2 with
  `q2fact(1) ≠ q2fact(2)` (two distinct massive triplet beams); see
  [scale replay](scale-replay-gate.md).

**The fermion-line sign: a lesson in two parts.** The `d`-colour row exposed a
sign no SM process isolates: every SM fermion line reaches a gauge vertex, so
`qt qt~ > o8 o8`, a line built only of Yukawa-type bilinears, was the first place
the per-propagator fermion-line sign could be wrong without every other row
noticing.[^n35-gated] But the rule first adopted from it, that the reversal sign
depends on the line's Dirac-matrix content, was wrong: on that row it cancelled
a second bug (the operator-free scalar vertices `SSS1`/`SSSS1` missing their
scalar-sink −1). Real Yukawa-line processes overturned it: after both fixes,
`ta+ ta- > t t~ h h` went from 24 wrong per-diagram signs of 96 to 0, and the
toy row still agrees per flow. The current rule, in
`Diagram::fermion_line_sign` (`vibegraph-lib/src/diagrams/diagram.rs`), gives
every uncrossed line one −1 per internal fermion propagator whatever its
vertices, and a crossed line a single −1; standalone JAMP rows
(`tata_to_ttxh`, `tata_to_ttxhh`, `bbx_to_hh`) gate it per
helicity.[^fact-sign][^diagram-rs] See
[fermion-line sign](../amplitudes/fermion-line-sign.md).

So a toy model is a strong instrument and a weak oracle on its own: it isolates
a structure no real model isolates, and for the same reason it can pin a rule
that only looks right because two errors cancel there. Pair it with a real
process carrying the same structure before believing a convention it fixes. This
is the general point of
[oracle blind spots](oracle-blind-spots-and-non-vacuity.md).

## The fermion-flow models

`vibegraph_toy_majorana_UFO` and `vibegraph_toy_fnv_UFO` each put one fermion
flow no Standard Model process has beside a Dirac process. Neither has restrict
cards: every parameter runs at its default. Their rows are not in the manifest.
`validation/madgraph/gen_standalone_jamps.py` banks MadGraph's `AMP()` per
diagram and helicity, and `vibegraph-lib/tests/standalone_jamps.rs` compares
them. `vibegraph-cli/tests/cli_fermion_flow.rs` runs `vibegraph integrate
--ufo-dir` on both models and asserts that each process integrates.

| model | fields | what it holds | rows |
|---|---|---|---|
| `vibegraph_toy_majorana_UFO` | Dirac lepton `lt`, Majorana fermion `nt` (`name == antiname`), neutral vector `vt`, charged scalar `sc` (4 fields, 4 vertices) | `V_ltltvt` and `V_ntntvt` (`FFV1`) and the pair `V_ltntsc`/`V_ntltsc` (`FFS1`) that puts `nt` on a line with `lt` | `lt~ lt > nt nt`, `lt~ lt > sc sc~`, `sc sc~ > nt nt`, `nt lt > nt lt`, `nt nt > lt lt~`, `lt~ lt > nt nt vt` |
| `vibegraph_toy_fnv_UFO` | Dirac fermions `at` and `bt`, neutral vector `vt`, diquark-like scalar `dq` (4 fields, 4 vertices) | `V_atbtdq` = [`at`, `bt`, `dq~`] and its conjugate `V_atbtdqc`: two particles (or two antiparticles) on one fermion line, with no `C` in the `FFS1` structure | `at bt > at bt`, `at bt > dq vt`, `dq~ vt > at~ bt~` |

## Blind spots of the colour oracles

Both colour oracles normalise a column by its leading fourth root of unity, so
they are blind to a sign between a diagram's amplitude and its flow assembly by
construction: the `d` row once matched MadGraph's `AMP()` to 4e-16 and its CF
matrix exactly while `JAMP(1)` had the opposite sign. Only `|M|²` with a `d` in
an interference saw it.[^n35-t1] See [colour oracles](colour-oracles.md).

## The op census

`vibegraph-lib/tests/toy_models.rs` reads the gated toy rows back from the
manifest, checks each row's process string against the one its amplitude table
was generated for, asserts the diagram counts against `diagrams.json`, and runs
a two-way op census against an allowlist that must shrink as coverage
grows.[^n35-census][^toy-rs] The toy family is the only model family that reaches
`SigmaVout`, `SigmaOut` and the bare `Gamma5Amp` at process level, and it also
reaches `FierzOut`/`FierzOutRev`/`FierzPair` and `IdentityAmp`. Ops it cannot
reach (no `ProjP`, no `Epsilon` or `Metric` in a Lorentz structure, every
`Gamma` rooted at its vector leg in these 2→2 rows) are listed with the reason,
and some rest on hermetic kernel identities instead. See
[evaluator kernel coverage](evaluator-kernel-coverage.md).

## Authoring notes for MadGraph

Recorded while writing them (details in
[UFO authoring for MadGraph](../model/ufo-authoring-for-madgraph.md)):[^n35-t1]

- A vertex whose particle multiset is not self-conjugate needs its h.c. listed
  too: MadGraph looks vertices up by sorted PDG tuple with initial legs
  conjugated.
- A model with no `T(a,i,j)` vertex leaves `find_color_anti_color_rep` guessing
  the 3/3̄ labelling from the particle's colour sign: invisible without an `ε`
  (a uniform transpose), fatal with one.
- A model must declare `QCD`, or the unbounded WEIGHTED search fails.
- In the toy models MadGraph's `aS` is injected, not declared; see
  [sigma-row gating exceptions](sigma-row-gating-exceptions.md) for the
  `AQCDUP` consequence. The Lorentz structures themselves are typed per
  [the UFO/ALOHA type matrix](../model/ufo-aloha-type-matrix.md).

[^n35-t1]: Note 35 T1, brief and "Landed".
[^n35-d]: Note 35 §7, decision D3.
[^n35-gated]: Note 35 §10.1, the pinned conventions and the bugs the toy rows found.
[^n35-census]: Note 35 §10.4.
[^fact-sign]: The Phase B fact on the fermion-line sign (the reversal of note 35's rule 5).
[^toy-rs]: `vibegraph-lib/tests/toy_models.rs`.
[^manifest]: `validation/manifest.toml`, the six toy rows.
[^diagram-rs]: `vibegraph-lib/src/diagrams/diagram.rs`, `fermion_line_sign`.
