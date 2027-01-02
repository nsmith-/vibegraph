# UFO models

UFO model directories the validation layer reads that are not the interned
Standard Model. Two kinds live here.

**Vendored** directories are committed **byte for byte** as their upstream
shipped them — the loader must handle the real file, so nothing here is
pre-processed — together with the upstream licence and a `SHA256SUMS` manifest
so drift is detectable:

```bash
(cd validation/ufo/<model> && sha256sum -c SHA256SUMS)
```

Vendoring rather than a submodule (user decision, note 35 §7 D1): the one
directory a gate reads is under a megabyte, while its upstream repository is
~100 MB of FeynRules sources and notebooks that CI's banked job would have to
check out on every run.

**Authored** directories are this repository's own, under its own licence
(`MIT OR Apache-2.0`, the terms of `LICENSE-MIT` and `LICENSE-APACHE` at the
repository root). They carry no `SHA256SUMS`: there is no upstream to drift
from, and git is what records their history. Each one exists to put a Lorentz
or colour structure no published model in reach isolates into a single vertex
with a coupling we choose, so a gate that fails names the structure rather than
a corner of a 900-vertex model.

## `SMEFTsim_topU3l_MwScheme_UFO`

| | |
|---|---|
| Upstream | https://github.com/SMEFTsim/SMEFTsim, path `UFO_models/SMEFTsim_topU3l_MwScheme_UFO/` |
| Version | tag `v3.0.2`, commit `db7d4a80bdcff424eee27dde71f1eb09ac894039` (2021-01-24); `version.info` inside the directory says the same |
| Copied | 2026-09-05, every file of the upstream directory unchanged, plus the repository's `LICENSE` (MIT, © 2020 SMEFTsim) |
| Reference | I. Brivio, *SMEFTsim 3.0 — a practical guide*, JHEP 04 (2021) 073, arXiv:2012.11343; validated upstream per CERN-LPCC-2019-02 |
| Role | The non-SM test case of the `ufo-lorentz` sprint (note 35): `topU3l` flavour assumption, `{m_W, m_Z, G_F}` inputs; 21 particles, 260 Lorentz structures, 904 vertices. `restrict_SMlimit_massless.dat` is the SM-limit card (every Wilson coefficient zero); `restrict_massless.dat` sets every real coefficient to a fixed non-zero value |

Not compiled into any binary, so it is outside `THIRD-PARTY-NOTICES`; the
licence file travels with the copy as MIT requires.

The other nine SMEFTsim variants (the `general`, `U35`, `MFV`, `top` and
`topU3l` flavour assumptions, each in the `alphaScheme` and `MwScheme` input
schemes, less this one) are not vendored; fetch them from upstream at the same
tag if a gate ever needs one.

## `vibegraph_toy_UFO`

| | |
|---|---|
| Provenance | Authored in this repository, 2026-09-06 |
| Licence | `MIT OR Apache-2.0`, the repository's own |
| Role | The Lorentz structures SMEFTsim never emits, one per vertex. A literal `Sigma` in an FFV dipole and in a tensor-tensor four-fermion contact; the bare `Identity` and `Gamma5` scalar bilinears; a plain and a derivative cubic scalar self-coupling, on one vertex under two coupling orders; and the symmetric colour structure constant `d(1,2,3)`, which this crate's colour algebra can represent and no Standard-Model process reaches |

FeynRules expands `sigma^{mu nu}` into `gamma^mu gamma^nu` chains before it
writes a UFO, so a literal `Sigma` appears in ALOHA's object library and in no
model file anywhere — which is why it is here rather than in a published model.
The four-fermion contact is written twice, once with `Sigma` and once as the
gamma-gamma expansion of the same operator, under two coupling orders, so
MadGraph splits them into two diagrams and the two spellings can be compared
against each other per helicity inside one process.

Five fields: a Dirac lepton `lt`, a colour-triplet Dirac quark `qt`, a singlet
scalar `st`, a singlet vector `vt` and a real colour-octet scalar `o8`. Masses
and widths are free external parameters chosen to keep every banked row at
sqrt(s) = 500 GeV above threshold and off every pole. Restrict cards, inside the
model directory because the model is ours: `restrict_dipole`, `restrict_tensor`,
`restrict_yukawa`, `restrict_dcolor`, `restrict_dscalar` — one structure class
each — and `restrict_all` with everything switched on.

## `vibegraph_toy_color_UFO`

| | |
|---|---|
| Provenance | Authored in this repository, 2026-09-06 |
| Licence | `MIT OR Apache-2.0`, the repository's own |
| Role | The colour atoms no published model in reach isolates: the baryonic `Epsilon`/`EpsilonBar`, and the sextet Clebsch coefficients `K6`/`K6Bar`. Both are internal to a diagram here, so MadGraph reduces each pair to `T` products before it builds a colour matrix and the rows measure the reduction rules alone |

Separate from `vibegraph_toy_UFO` on purpose. When this model was authored the
colour grammar (`vibegraph-lib/src/ufo/color.rs`) parsed `Identity`, `T`, `f`
and `d` and nothing else, so a model containing an `Epsilon` or `K6` colour
string was refused at *load* — and putting these atoms beside the Lorentz
structures would have made every toy row red for a reason that had nothing to
do with the row. The grammar reads all five atoms now, and both of this model's
rows are enforced against MadGraph; the separation stays because it is what
keeps a failure attributable to one structure family.

Every field is a scalar — two distinct colour triplets `p3` and `r3`, a triplet
diquark `d3`, a sextet diquark `d6` and a singlet `st`. Scalars rather than
quarks: two same-representation fermions reach a diquark only through a
fermion-number-violating vertex, so a fermionic model would test that fermion
flow together with the colour atoms; `vibegraph_toy_fnv_UFO` tests it alone. Two distinct triplets rather than one repeated field because
`Epsilon(1,2,3)` is antisymmetric in its first two indices and would annihilate
the vertex. Restrict cards inside the model directory: `restrict_eps`,
`restrict_k6`, `restrict_all`.

Its two colour deltas are written as an explicit `T(2,1)` rather than as
`Identity(1,2)`, because a model with no `T(a,i,j)` vertex gives MadGraph
nothing to infer the 3/3bar labelling from and its fallback labels them the
other way round. That reversal is a uniform transpose of the colour basis, which
nothing can see — until an `Epsilon` pins the absolute assignment, and then
MadGraph's own colour matrix stops reducing. `vertices.py` records the exact
code path.

Both diquark vertices are listed twice, once conjugated. MadGraph keys its
vertex lookup on the sorted PDG tuple of an interaction's particles and flips a
process's initial-state legs to their antiparticles first, so an interaction
whose particle multiset is not self-conjugate is reachable from one side only
unless the h.c. term is in the model too. Every Standard-Model vertex happens to
be self-conjugate as a multiset, which is why nothing in this repository had met
the rule before.

## `vibegraph_toy_majorana_UFO` and `vibegraph_toy_fnv_UFO`

| | |
|---|---|
| Provenance | Authored in this repository, 2026-10-20 |
| Licence | `MIT OR Apache-2.0`, the repository's own |
| Role | Fermion flows no Standard Model process has: a Majorana fermion on external legs and on propagators, and a vertex that pairs two particles. Six processes of the first and three of the second are compared with MadGraph's `AMP()` per diagram and helicity (`gen_standalone_jamps.py`, `vibegraph-lib/tests/standalone_jamps.rs`), and `vibegraph-cli/tests/cli_fermion_flow.rs` integrates them from the command line |

`vibegraph_toy_majorana_UFO` has a Dirac lepton `lt`, a Majorana fermion `nt`
(`name == antiname`), a neutral vector `vt` and a charged scalar `sc`. `nt`
couples to itself through `vt` and to `lt` through `sc`, so `lt~ lt > nt nt`
carries it on external legs and `lt~ lt > sc sc~` on a t-channel propagator
only. `vibegraph_toy_fnv_UFO` has two Dirac fermions `at` and `bt`, a neutral
vector `vt`, and a diquark-like scalar `dq` whose vertex `V_atbtdq` (and its
conjugate) pairs two particles on one fermion line, with no `C` in its Lorentz
structure; `at bt > at bt` reaches it. In both models the Dirac fermions also
couple to `vt`, which gives each a process with neither flow
(`lt~ lt > lt~ lt`, `at~ at > at~ at`). No restrict cards: every parameter is used at its
default.

## `vibegraph_toy_names_UFO`

| | |
|---|---|
| Provenance | Authored in this repository, 2026-10-20 |
| Licence | `MIT OR Apache-2.0`, the repository's own |
| Role | Particle names that are not MadGraph's defaults for their PDG codes: the muon as `m-`/`m+` (what `loop_sm` calls it) and the up quark as `up`/`up~`, beside a photon `a` that already has its default name. `vibegraph-lib/tests/particle_names.rs` reads it to pin `import model`'s renaming by PDG code and `--modelname` switching it off |

Two massless fermions coupled to the photon, one vertex each, so `u u~ > mu+ mu-`
is a single s-channel diagram. `object_library.py` and `function_library.py`
are `vibegraph_toy_UFO`'s.

## `vibegraph_toy_weighted_UFO`

| | |
|---|---|
| Provenance | Authored in this repository, 2026-10-20 |
| Licence | `MIT OR Apache-2.0`, the repository's own |
| Role | MadGraph's automatic lowest-WEIGHTED search (`find_optimal_process_orders`) on a model whose hierarchies differ: a vertex carrying two orders weighs more than either hierarchy alone, a four-point vertex weighs less per equivalent cubic vertex than its orders say, and a contact term sits below where the search starts |

Hierarchies QED=2 and NP=1 (and an unused QCD=1, declared because MadGraph's
search reads it by name). Four fields: a Dirac fermion `fw`, a neutral massive
vector `vw` and two real singlet scalars `xw` and `yw`. Five vertices: `fw~ fw
vw` (QED), `fw~ fw xw` (QED and NP, WEIGHTED 3), `xw^4` (QED), `xw xw yw` (QED)
and `yw^4` (QED=2, NP=3: 7 over four legs, 3.5 per cubic vertex, truncated with
the `fw~ fw xw` vertex's 3 to a cap of 3 per vertex). No restrict card: the
model is used whole. Diagram counts only; no amplitude is banked from it, so
the couplings' values are arbitrary and distinct.

## `vibegraph_toy_negorder_UFO`

| | |
|---|---|
| Provenance | Authored in this repository, 2026-11-17 |
| Licence | `MIT OR Apache-2.0`, the repository's own |
| Role | A coupling order with a negative power, as SMEFTsim writes its vev insertions (`SMEFT_alpha_UFO`'s triple-Higgs `GC_5284`, `{'NP': 1, 'QED': -1}`): how MadGraph sums it into a diagram's orders and WEIGHTED, and spends the value of `<=` and `==` vertex by vertex while it builds a diagram |

Hierarchies QCD=1 (declared because MadGraph's search reads it by name), QED=2
and NP=1. Three fields: a Dirac fermion `fw`, a neutral massive vector `vw` and
a real singlet scalar `xw`. Six vertices: `fw~ fw vw`, `fw~ fw xw`, `vw vw xw`
and `xw^3` (`V_xw3`), each QED=1; `xw^3` again (`V_xw3np`) at NP=1, QED=-1,
WEIGHTED -1; and `xw^4` at QED=2. No restrict card: the model is used whole, and
every parameter is distinct and neither 0 nor 1, so a restriction would merge
nothing. Diagram counts, and one process's `AMP()` per diagram
(`ffx_to_xwxwxw_qed1_toy_negorder`); the couplings' values are arbitrary.

## `vibegraph_toy_cpodd_UFO`

| | |
|---|---|
| Provenance | Authored in this repository, 2026-11-26 |
| Licence | `MIT OR Apache-2.0`, the repository's own |
| Role | The two vertex classes where the coupling a diagram binds is not the one the vertex is written with, each with a complex Wilson coefficient: a charged two-fermion contact `[gamma^mu, gamma^nu] P_R` whose Hermitian partner carries the conjugate coupling on `P_L`, and a self-conjugate dipole whose CP-odd term `[gamma^mu, pslash](P_L - P_R)` is written with projectors and carries a real coupling |

The Lorentz structures and the shape of the couplings are the dim6top model's
(`FFV9`, `FFV11`, `FFVV1`, `FFVV3`; `c^I -/+ i c` on the contact pair, `i c`
and `c^I` on the dipole), which is where the two classes were found: that model
ships with no licence text, so this copy of its structures on four toy fields
is what the committed rows read instead. Four fields: Dirac fermions `ut` and
`dt`, a charged vector `wt+` and a neutral vector `zt`, every particle stable.
No restrict card: every parameter is live at its default.

## `vibegraph_toy_chain_UFO`

| | |
|---|---|
| Provenance | Authored in this repository, 2027-01-02 |
| Licence | `MIT OR Apache-2.0`, the repository's own |
| Role | Decay chains whose core or decays carry a Majorana fermion or a vertex that pairs two particles, stitched on a boson or on a fermion, in the shapes of the heavy-neutral-lepton, type-III seesaw, diquark and vector-like-quark cards |

Eleven colourless fields under one coupling order: Dirac fermions `ut`, `dt`, `bt`,
`lt`, `kt`, Majorana fermions `nt` and `mt`, a charged vector `wt`, a neutral
vector `zt`, a complex scalar `sq` and a diquark-like scalar `dq` are spread over
twenty-three vertices. `wt > lt nt` is a chiral charged current with one Majorana
end, `zt nt nt` the axial current of two, and `dq > ut dt` pairs two particles.
`bt` and `zt` decay and can be a
t-channel line, where MadGraph's standalone output keeps the width MadEvent drops,
so the rows that could exchange one forbid it with `/`. No restrict card.
`validation/madgraph/gen_chain_jamps.py` writes the rows and
`vibegraph-lib/src/chain_jamps_tests.rs` reads them.

## `vibegraph_toy_diquark_UFO`

| | |
|---|---|
| Provenance | Authored in this repository, 2027-01-02 |
| Licence | `MIT OR Apache-2.0`, the repository's own |
| Role | Decay chains with several colour flows whose fermion lines change direction at an epsilon or a sextet vertex, in the shapes of the diquark and vector-like-quark cards |

Ten fields and no gluon: Dirac colour triplets `ut`, `dt`, `xt` and `bt`, a Dirac
lepton `lt`, a stable neutral vector `zt`, the scalar diquarks `d3` (triplet, through
`Epsilon`), `d6` and `s6` (sextets, through `K6`), and a scalar leptoquark `q4`. `s6`
pairs two identical fermions. A model without a gluon writes its colour deltas `T(2,1)`,
which MadGraph reads as the fundamental delta. No restrict card.
`validation/madgraph/gen_chain_jamps.py` writes the rows and
`vibegraph-lib/src/chain_jamps_tests.rs` reads them.

## `vibegraph_toy_bilinear_UFO`

| | |
|---|---|
| Provenance | Authored in this repository, 2027-01-02 |
| Licence | `MIT OR Apache-2.0`, the repository's own |
| Role | One fermion bilinear per Lorentz structure, each with a complex coefficient and a coupling order of its own, on a neutral and on a charged vertex side by side: scalar, `Sigma`, and one-, two- and three-gamma chains, with a projector or `Gamma5`, reading the momentum of the boson or of a fermion |

Dirac fermions `ut` and `dt`, charged `wt+` and `hp+`, neutral vectors `zt` (plain
couplings only) and `xt`, a neutral scalar `ht`. The charged vertices `V_utdtwp` and
`V_utdthp` are listed beside their Hermitian partners. A coupling order per structure
makes MadGraph bank one `AMP()` per structure, so each is compared alone, and every
process also has a graph of plain vector couplings that fixes the row's phase. No
restrict card.

## `vibegraph_toy_split_UFO`

| | |
|---|---|
| Provenance | Authored in this repository, 2027-01-02 |
| Licence | `MIT OR Apache-2.0`, the repository's own |
| Role | Charged interactions whose two charge states are written with different numbers of terms: a dipole with one coupling on the commutator `[gamma^mu, pslash]` against one on each of its orders, and a Yukawa split over two vertices against one vertex |

Dirac fermions `ut` and `dt`, charged `wt+` and `st+`, a neutral vector `zt`. The
couplings are complex and tied by the Lagrangian's hermiticity. `restrict_zeroya.dat` and
`restrict_zeroyb.dat` zero the coupling of one of the two Yukawa vertices, which prunes it
and leaves its partner with the other's.

## `vibegraph_toy_fnchiral_UFO`

| | |
|---|---|
| Provenance | Authored in this repository, 2027-01-02 |
| Licence | `MIT OR Apache-2.0`, the repository's own |
| Role | A charged scalar on two particles, or two antiparticles, of one fermion line, with an independent complex coupling for each chirality and charge state |

The Dirac fermions `at` and `bt` and the neutral vector `vt` of `vibegraph_toy_fnv_UFO`, and
a charged scalar `dq` on `at bt` and on `at at`. The model is not Hermitian: with all four
couplings independent, one read in place of another shows.

## `vibegraph_toy_boson_UFO`

| | |
|---|---|
| Provenance | Authored in this repository, 2027-01-02 |
| Licence | `MIT OR Apache-2.0`, the repository's own |
| Role | Charged vertices with no fermion, one coupling order per structure: two momentum structures of a vector and two scalars, the metric, a two-momentum and a CP-odd structure of two vectors and a scalar, and a four-boson contact |

Dirac fermions `ut` and `dt`, charged `wt+` and `hp+`, neutral `zt` and `st`. The couplings
of the two charge states are independent complex numbers, so the model is not Hermitian and
one read in place of another shows; one partner lists its particles in another order.

## `vibegraph_toy_contact_UFO`

| | |
|---|---|
| Provenance | Authored in this repository, 2027-01-02 |
| Licence | `MIT OR Apache-2.0`, the repository's own |
| Role | Contacts of four fermions, charged and neutral, ten Lorentz structures each with a complex coefficient and a coupling order of its own: two products of chiral currents, two of chiral scalars, `1 ⊗ gamma5`, products of two-gamma chains in both relative orders, a product of two `Sigma`s, and a scalar and a current product that join one pair's fermions to the other's |

Dirac fermions `ut`, `dt`, `nt` and `et`, a neutral vector `zt` that couples to each, and a
charged one `wt+` on the two charged currents, whose exchange a contact's phase is seen
against. `ut dt~ > et~ nt zt` and its crossings radiate off every leg. Each charged contact sits
beside its Hermitian partner. No restrict card.

## `vibegraph_toy_charged_UFO`

| | |
|---|---|
| Provenance | Authored in this repository, 2027-01-02 |
| Licence | `MIT OR Apache-2.0`, the repository's own |
| Role | Charged vertices that are not vector currents, each term with a complex coefficient and a coupling order of its own: a charged scalar's two chiral Yukawas and derivative current, a charged vector's tensor dipole written with a literal `Sigma`, and its coupling to the difference of the fermion momenta |

Dirac fermions `ut` and `dt`, a charged vector `wt+`, a charged scalar `hp+` and a
neutral vector `zt`, every particle stable. Each charged vertex sits beside its
Hermitian partner, and every process also has a graph with real couplings only, which
a coefficient's phase is seen against. No restrict card.

## `vibegraph_toy_chiral_UFO`

| | |
|---|---|
| Provenance | Authored in this repository, 2027-01-02 |
| Licence | `MIT OR Apache-2.0`, the repository's own |
| Role | A charged scalar vertex carrying `P_L` and `P_R` at different couplings (`H+ t~ b` of a two-Higgs-doublet model), whose Hermitian partner exchanges the two. An evaluator that binds a chirality the wrong way round where the line runs against the vertex's arrow exchanges the couplings, which a vertex with equal ones, or one chirality beside its own conjugate, can hide |

Four fields: Dirac fermions `ft` and `bt` of different masses, a charged scalar
`hc+` and a neutral vector `vt` coupled to all three with different strengths.
Five vertices: `V_ftbthc` and `V_btfthc`, the chiral pair, and the three vector
ones. Two processes are banked per diagram and helicity
(`standalone_jamps.rs`, rows of `gen_standalone_jamps.py`), neither needing
anything outside the repository: `ft ft~ > hc+ hc-`, with the vertex at each end
of an internal `bt`, and `vt bt > ft hc-`, the shape of `b g > t H-`. No restrict
card: every parameter is distinct, live at its default, and neither 0 nor 1.
