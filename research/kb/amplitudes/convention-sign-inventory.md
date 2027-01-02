---
type: Physics Convention
title: Convention signs in a diagram's sign and what pins each
description: "fermi_sign = Diagram::sign × convention_sign × the live tree's reversed parity: the Wick and line signs, the propagator phases, each vertex's reversed-bilinear parity as the amplitude root, the tensor-path sign and the all-boson momentum sign (−1 per self-conjugate all-boson vertex with odd n_P, the triple-gluon vertex among them); what each reads and which oracle pins it."
status: draft
tags: [sign-convention, fermi-sign, rooting, amplitudes, madgraph-oracle]
generated: {by: claude-code/claude-opus-5-5, at: 2026-10-15}
verified: [{by: claude-code/claude-opus-5-5, at: 2026-10-16}]
sources:
  - {id: b-report, resource: "../sprints/amplitude-signs/sessions/B-report.md", title: "B′ report: the derivation, the census comparison and the per-factor mutations"}
  - {id: t1-report, resource: "../sprints/amplitude-signs/sessions/T1-report.md", title: "T1 report: the triple-gluon −1 is the slot exchange every other triple-vector vertex gets from the crossing"}
  - {id: r1-report, resource: "../sprints/amplitude-signs/sessions/R1-report.md", title: "R1 report: the per-factor mutations re-measured on 0ec027a"}
  - {id: code-compile, resource: "vibegraph-lib/src/helas/eval/root_diagram.rs", title: "root_diagram.rs: convention_sign, propagator_phase_sign, vertex_root_signs, boson_momentum_sign, momentum_parity_sign, compile_single_diagram"}
  - {id: ha2-report, resource: "../sprints/cms-gridpack-coverage/sessions/H-A2-report.md", title: "H-A2 report: every all-boson vertex of self-conjugate legs takes (−1)^{n_P} against MadGraph"}
  - {id: mg-vxxxxx, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/b7687064b9a013317ca164aa1395bc9c0e39ae1e/aloha/template_files/aloha_functions.f#L798-L873", title: "HELAS vxxxxx: the stored momentum is nsv·p, nsv = −1 on an initial leg"}
  - {id: code-rootl, resource: "vibegraph-lib/src/helas/eval/root_lorentz.rs", title: "root_lorentz.rs: term_reversed_parity, RootedTerm::build_sign (the tensor path)"}
  - {id: code-kernel, resource: "vibegraph-lib/src/helas/eval/kernel.rs", title: "kernel.rs: propagate_core (every propagator −i)"}
  - {id: n24-p1, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/24-user-distribution-and-proton-events-plan.md#L665-L755", title: "Note 24 P1: rows enforced per channel; c_i·AMP(i) is the comparable object"}
  - {id: n28-s5s6, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/28-kt-spine-feature-sprint-plan.md#L2346-L2756", title: "Note 28 S5–S6: falsified candidates and the crossing sign rule"}
  - {id: n29-f, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/29-v01-validation-sprint-plan.md#L353-L1152", title: "Note 29 chain F: what the per-diagram dumps pin"}
---

# Convention signs in a diagram's sign

The evaluator's currents are built "honestly": no kernel applies a convention
sign, and each rooted current is the same whatever vertex the diagram is rooted
at. What separates a diagram's value from MadGraph's `AMP()` is one per-diagram
scalar, `fermi_sign`, assembled in `compile_single_diagram`
(`helas/eval/root_diagram.rs`)[^code-compile]:

```rust
let fermi_sign = diagram.sign                       // Wick parity × fermion-line sign
    * convention_sign(diagram, model, chain)?       // propagator phases × vertex signs × triple gluon
    * tree.live_reversed_parity()?;                 // cancels the runtime reversed parity
```

Every factor but the last reads the graph alone, so `fermi_sign` is the same at
every rooting, numbering and leg labelling
([rooting-invariance-and-canonical-form](rooting-invariance-and-canonical-form.md)).

## Why the convention is a product of local constants

MadGraph's `AMP()` is rooting-invariant: ALOHA evaluates every vertex as
`COUP · L`, closes the amplitude with `−i` whichever vertex that is, and gives
each propagator a fixed phase (`+i` for spin 0 and ½, `−i(g − qq/m²)` for spin
1). The kernels are rooting-invariant too. So the ratio between a diagram here
and its MadGraph graph is one constant per internal line times one per vertex,
and `convention_sign` is that product[^b-report].

## The arms

| arm | read from | value | pinned by |
|---|---|---|---|
| Wick parity | `Diagram::fermion_pairing_sign` | parity of the external fermions paired by line | every multi-line MadGraph row |
| fermion-line sign | `Diagram::fermion_line_sign` | a line with an initial-state end: `(−1)^P`, the fermion propagators' phase; a crossed line: `−1`, the reordering of the conjugated pair | [fermion-line-sign](fermion-line-sign.md) |
| propagator phase | `propagator_phase_sign` | `−1` per internal scalar line, and per internal fermion line of a crossed line | 25 standalone rows fail without the scalar term, 22 without the crossed-line term |
| vertex reading | `vertex_root_signs`, from `VertexInfo::reversed_sign` | each vertex's reversed-bilinear parity, read with the vertex as the amplitude root: `−1` per `γ^μ` or `σ^{μν}` bilinear whose row slot is bound to a ket | 17 standalone rows fail without it, and 13 amplitude-oracle rows per diagram or per flow (15 more only on the `CONFIG_AMP_SIGNS` tripwire) |
| tensor-path sign | `vertex_root_signs`, from `VertexInfo::build_sign` on a cyclic four-fermion term | the sign the tensor path gives its amplitude root: `−1` per crossed line of the cyclic structure | `tata_to_ttxa_tensor4f`, `ll_to_qqx_toy_tensor`, `tata_to_ttx_tensor4f` |
| all-boson momentum sign | `boson_momentum_sign`, from `momentum_parity_sign` | `−1` per all-boson vertex whose legs are all self-conjugate and whose Lorentz terms carry an odd number of momenta (the triple-gluon vertex; the Higgs–three-gluon contacts; `O_G`'s five-gluon contact); a vertex mixing parities is refused | `uux_to_ggg`, `ug_to_ug`, `gg_to_uux`, `ttx_to_gg_chg`, the five `t t~ + jet` rows, `uux_to_ttxg_4f`, `gg_to_hg_chg`, `gg_to_hg_chgtil`, `gg_to_hgg_chg`, `gg_to_ggg_cg`; oracle `gg_to_ttx` and its two SM-limit rows; which factor carries the triple-gluon sign, by `helas::eval::triple_gluon`; the rule per vertex class, by `root_diagram::tests` |
| live reversed parity | `DiagramEvalTree::live_reversed_parity` | the runtime parity of the live tree, applied again so that it cancels | `rooting_soundness` (`literal_sigma_currents_are_rooting_invariant`, 3 of the sweep's 270 re-rootings), and 6 standalone and 7 amplitude-oracle rows |

The "pinned by" column is the per-factor mutation of the B′ session, re-measured
in the R1 review: each factor dropped on its own, against `standalone_jamps` and
`amplitude_oracle`. Every listed `standalone_jamps` failure is a per-flow or
per-graph disagreement with MadGraph; of the `amplitude_oracle` failures, those
the table counts apart fail only on `CONFIG_AMP_SIGNS`, a sign shared by every
diagram of the row[^b-report][^r1-report].
[validation/convention-channel-coverage](../validation/convention-channel-coverage.md)
has the full table.

**The propagator phase.** ALOHA's off-shell currents carry `+i` on a fermion or
scalar propagator (`i(q̸ + m)/D`, `i/D`) and `−i` on a vector one; every
propagator here carries `−i` (`kernel::propagate_core`)[^code-kernel]. So every
internal fermion and scalar line takes `−1` against MadGraph and a vector line
none. The fermion lines of a line with an initial-state end take theirs inside
`Diagram::fermion_line_sign`, which leaves a crossed line's to this arm.

**The vertex reading.** A vertex reads each fermion bilinear with the spinors
its lines bind to its slots: each fermion slot is bound to the external leg its
line reaches through that slot (`external_bindings`, `line_end`). Where a
bilinear's row slot is bound to a ket, the bilinear is read against its UFO
order, `ψ̄₁Γψ₂ = ψ̄₂(CΓᵀC⁻¹)ψ₁`, and `CΓᵀC⁻¹ = −Γ` for `γ^μ` and `σ^{μν}` while
`1`, `γ⁵` and `P_χ` keep their sign. That is `term_reversed_parity` with every
leg an input, a function of which external leg each slot leads to, and so of
the graph[^code-rootl]. A vertex whose terms disagree on the parity is refused
(`uniform_sign`): it has no single sign.

**The tensor path.** A cyclic four-fermion structure
(`VertexInfo::tensor`) cuts its index cycle at one line and reads the reversals
inside the kernel, so its terms carry no reversed parity of their own. They
carry instead the sign that path gives its amplitude root
(`RootedTerm::build_sign`, `+1` on every tree-rooted term). See
[four-fermion-vertices](four-fermion-vertices.md).

**The all-boson momentum sign.** HELAS stores every external momentum
outgoing (`nsv·p`, `nsv = −1` on an initial leg)[^mg-vxxxxx] and the kernels
read every momentum incoming, so each `P` of a Lorentz term is minus
MadGraph's. feyngraph's incoming reading also puts each leg in its
antiparticle's slot, which multiplies a structure by its parity `ε_slot` under
the exchange of each conjugate pair. A vertex therefore reads
`(−1)^{n_P}·ε_slot` against MadGraph's `COUP · L`[^ha2-report]. At a charged
VVV (γW⁺W⁻, ZW⁺W⁻) `VVV1` is odd under the W-slot exchange, the two signs
cancel inside the kernel, and `convention_sign` has no factor for it. An
all-boson vertex whose legs are all self-conjugate has no exchange, and
`boson_momentum_sign` supplies `−1` where its terms carry an odd number of
momenta: the triple-gluon vertex, the Higgs–three-gluon contacts of `O_HG` and
`O_HGtil`, `O_G`'s five-gluon contact. Only the parity is uniform within a
vertex, not the count; a vertex whose terms disagree is refused
(`RootLorentzError::UnsupportedVertex`). The triple-gluon vertex's colour
coefficients and its coupling `GC_10` are MadGraph's, per diagram and per flow,
so its sign is not in the colour factor[^t1-report]. Where every other vertex
carries an even number of gluons, as in the SM, only its ratio to the
quark–gluon vertex is observable: a process's external gluons fix the parity of
the two counts together, so `−1` per quark–gluon vertex is the same convention
up to a sign common to the process. The odd-gluon contacts break that identity,
and the rows `gg_to_hg_chg`, `gg_to_hg_chgtil` and `gg_to_ggg_cg` show MadGraph
agreeing with the momentum rule. The derivation in full, and why the
even-parity contacts and VVS vertices carry no sign, are
[vector-vertex-signs](vector-vertex-signs.md).

The colour side has one more convention, the `3`/`3̄` transpose of every `T`
under feyngraph's crossing; see
[colour-crossing-epsilon-and-sextets](colour-crossing-epsilon-and-sextets.md).

## How the factors were fixed

The factors are the minimal solution of a linear system over GF(2)[^b-report]:

- The targets were the MadGraph-verified per-diagram signs of every
  amplitude-oracle row, every standalone table and W1's 40 probes: 3495
  diagrams.
- The unknowns were a constant per vertex class and per line class, up to one
  sign per process, with the root-invariance equations added.
- The system is consistent once the vertex class carries its reversal parity.
  With the line constants fixed from the propagator phases, the unique minimal
  solution is one more constant: `−1` on the triple-gluon vertex. The next
  smallest has weight 9. The crossing's slot exchange (above) is why that
  constant is `−1`.

The convention was then compared, per (diagram, colour chain), with the one it
replaced, corrected by W1's and F1's MadGraph-measured fixes, on 506
subprocesses (7347 signs: the renumbering census and every MadGraph-verified
row), and differed on none. Most of those subprocesses carry no MadGraph
measurement, so the comparison shows agreement with the previous convention
there, not with MadGraph.

## MadGraph puts the same sign elsewhere

MadGraph places the annihilation/exchange relative sign in the JAMP colour
coefficient `c_i`; vibegraph places it in `fermi_sign` and keeps colour
coefficients uniformly `+1`. Neither is observable alone. The comparable object
is `c_i · AMP(i)`, never the bare `AMP(i)`[^n24-p1]: `e+ e- > e+ e-` carries
`c = (−1, −1, +1, +1)`, and `g u~ > e+ e- u~` flips MadGraph's colour structure
`T(1,5,2) → T(1,2,5)` and its coefficients `+1 → −1`. The same split forces the
per-configuration amplitude fit in `amplitude_oracle` to be per diagram, not
global (see [validation/amplitude-oracle](../validation/amplitude-oracle.md)).

## What the oracles can see

Write vibegraph's diagram amplitude as `A_d = φ_d · H_d`, with `φ_d = fermi_sign`
and `H_d` the sign-free evaluation. The per-diagram gate pins
`A_d = G · c_d · AMP_d`, so it sees only the *pattern* of `φ_d` up to one sign per
process, and never the split between `φ` and `H`: a sign moved from one to the
other is invisible to every banked oracle[^n29-f]. In `e+ e- > e+ e-` and
`u u~ > u u~` the Wick and line signs cancel exactly and the relative sign
MadGraph pins sits inside `H`. A uniform `φ` is still evidence: in
`g g > t t~` it is uniform although the crossed top line carries 0, 1 and 1
propagators, because the triple-gluon `−1` on the s-channel offsets the
propagator phases of the t- and u-channels; the gate sees that product, not
either factor.

**The per-process sign is free.** `|M|²`, every σ and the relabelling test are
blind to a sign shared by every diagram of a process, and the fitted `G`
absorbs it. No labelling-free rule reproduces one particular choice of it, so
the per-process sign the convention gives is its own; `CONFIG_AMP_SIGNS` banks
it as a tripwire, not as physics[^b-report].

## How a new sign gets found

The mixed-line arm of the line sign is the worked case[^n28-s5s6].
`u d > e+ e- u d QCD=0`, the first row with two mixed quark lines, disagreed on a
subset of diagrams. Three candidate factors each fitted it and each was
falsified by an independent bit-exact row: a `−1` per propagator on a crossed
line and a `−1` per spacelike boson propagator (both in
[fermion-line-sign](fermion-line-sign.md)), and exempting the WWγ/WWZ vertex
from the Yang–Mills vertex sign the convention then carried. The fix came from asking which slot
binding disagrees with the reference, and the account made a prediction that was
not the thing being fixed. The method in general is
[bit-exact-amplitude-debugging](../validation/bit-exact-amplitude-debugging.md):
per-diagram × per-helicity complex dumps against `AMP()`, then a GF(2) solve for
the sign pattern over graph features, as above.

## Which structure a vertex evaluates

MadGraph binds a vertex `V` by its legs read outgoing, this crate by the same
legs read incoming. So at a diagram vertex where this crate has matched `V`,
MadGraph evaluates:

- `V` itself with each leg in its antiparticle's slot, where `V`'s particles are
  their own conjugate set;
- otherwise the vertex of the antiparticles, `V`'s Hermitian partner, with the
  partner's coupling. Its structure is `γ⁰L†γ⁰` of `V`'s with every momentum
  reversed: the chain reversed, `P_L ↔ P_R`, `γ⁵ → −γ⁵`, and `−1` per momentum.
  The colour structure is conjugated: each `T` chain reversed, `ε ↔ ε̄`,
  `K6 ↔ K̄6`.

The direction of the fermion line and the choice of root change only how that
structure is written. Everything follows from that one statement, with no sign
fitted per structure: `ufo::bilinear` holds the two-fermion reading,
`ufo::partner` the matching of a vertex with its partner, and
`UFOModel::vertex_binding` what a diagram vertex evaluates. Where the two sets of
vertices pair term by term, each term binds its partner's coupling (`Own`). Where
the model writes the two sides differently, the vertex evaluates the partners'
terms (`Partners`), shared equally among the vertices that carry them. A vertex
with no partner, with one that cannot be compared, or joining two particles
through a gamma matrix is refused by name when the process is compiled.

Two consequences explain what looked like exceptions:

- An imaginary coupling hides the error. `conj(ig) = −ig`, and the image's `−1`
  per momentum leaves a sign common to every graph. A real or complex coupling
  beside imaginary ones shows it: `W⁻ A⁰ H⁺` in the MSSM.
- A one-momentum fermion dipole needed no sign on the rows that existed. The
  outgoing momentum gives `−1`, and the two-gamma chain read along its arrow gives
  another. With one gamma, or with a fermion's momentum, they do not cancel, and
  those vertices were wrong.

Pinned per graph and helicity by the `*_toy_bilinear`, `*_toy_charged*`,
`*_toy_split`, `*_toy_fnchiral`, `*_toy_boson` and `*_toy_contact` rows of
`vibegraph-lib/tests/standalone_jamps.rs`, and in σ by the three MSSM rows of
`vibegraph-cli/tests/cli_mssm_sigma.rs` and the three SMEFTsim ones of
`cli_smeft_contact_sigma.rs`.

Contacts of four fermions follow the same rule, chain by chain. Three things are theirs
alone:

- On a neutral vertex the exchange of slots can move a chain to another fermion line,
  where the structure joins one pair's fermion to the other's.
- Two chains of two gammas contracted with each other are evaluated as a tensor, which keeps
  a projector's chirality where a dipole's chain exchanges it. A chain of two gammas
  contracted with anything else is refused.
- On a neutral vertex the product of two such chains is **minus** the one with the
  other relative order of the gammas. A tensor operator, which is a commutator, changes sign
  under that exchange too, so nothing of it shows. That is why SMEFTsim's neutral
  `O_lequ3` was right while its charged one was not.

## Open

- **The colourless odd-`n_P` case is derived, not measured.** The rule counts
  all-boson vertices whose legs are all self-conjugate, with no colour
  condition: that is the derivation's "no conjugate pair among the legs",
  stated directly, so the coloured-VVV proxy is gone. It parts from the earlier
  coloured count only on a colourless vertex of self-conjugate bosons with odd
  `n_P` (a 2HDM `A Z h`), which no model in reach has
  ([colourless-self-conjugate-vvv-sign-unoracled](../backlog/validation/colourless-self-conjugate-vvv-sign-unoracled.md)).
- **Fermion bilinears that read a momentum (resolved).** They carry no factor in
  `convention_sign`: the sign is in the terms the vertex is rooted from, by the
  rule of [which structure a vertex evaluates](#which-structure-a-vertex-evaluates).
- **`ε_slot = (−1)^{n_P}` on conjugate-pair boson vertices is no longer assumed
  for a charged one.** A charged vertex without fermions takes its Hermitian
  partner's coupling with `−1` per momentum, matched on the partner's own
  structure and slots. On a neutral vertex with a conjugate pair (γW⁺W⁻) the
  exchange is still inside the kernel, as above.
- **Unmeasured classes.** No committed row reaches a scalar⊗scalar four-fermion
  contact rooted in a tree (`O_ledq`-type: the convention gives it no vertex
  sign), a cyclic tensor structure on two mixed lines (the tensor-path sign is
  pinned on (initial, crossed) line pairs only), a VSS vertex (no vertex
  sign with a charged pair, `−1` with every leg self-conjugate, and `−1` for the
  scalar lines beside it), or `g g g H H` and `q q̄ g H`, the odd-gluon vertices
  no row reaches.
- [config-amp-signs-blind-to-multiflow-rows](../backlog/validation/config-amp-signs-blind-to-multiflow-rows.md):
  per-configuration phases and sign patterns are asserted on the rows with a
  per-diagram comparison (`CONFIG_AMP_SIGNS`), not yet on the multi-flow rows.
- [mixed-dirac-and-matrix-free-vertex-terms](../backlog/feature/mixed-dirac-and-matrix-free-vertex-terms.md):
  a vertex mixing a `Gamma` term with an `Identity` term has a sign only where none
  of its bilinears is read reversed. That is derived (B′ report, H11), not run, and
  no oracle checks it.

Related: [global-phase-i-counting](global-phase-i-counting.md) (the `G = ±i`
constant), [charge-flow-phase-study](charge-flow-phase-study.md) (why these signs
do not reduce to one principle).

[^b-report]: B′ report: the derivation table, the GF(2) solve, the (diagram, chain) comparison and the per-factor mutations.
[^t1-report]: T1 report: "The derivation" and "The convention, stated".
[^r1-report]: R1 report, "Mutations".
[^ha2-report]: H-A2 report: §1 (the rule), §2 (unit tests and mutations), §3 (the four rows), §6 (the dipole).
[^mg-vxxxxx]: `aloha/template_files/aloha_functions.f`, `vxxxxx`, at mg5amcnlo `b7687064`.
[^code-compile]: `vibegraph-lib/src/helas/eval/root_diagram.rs`.
[^code-rootl]: `vibegraph-lib/src/helas/eval/root_lorentz.rs`, `term_reversed_parity` and `RootedTerm::build_sign`.
[^code-kernel]: `vibegraph-lib/src/helas/eval/kernel.rs`, `propagate_core`.
[^n24-p1]: Note 24 §P1 outcome.
[^n28-s5s6]: Note 28 §S5–S6.
[^n29-f]: Note 29 §F.1, §F.8, §F.10, §F.13.
