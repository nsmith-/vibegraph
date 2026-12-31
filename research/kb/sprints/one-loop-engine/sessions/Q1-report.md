---
type: Session Report
title: "Q1 report: colour of loop and counterterm diagrams against the Born basis"
description: "Exact overlaps of every loop and counterterm colour structure with the Born flows, equal to explicit SU(3) contractions, and the counterterm attachments, equal to MadLoop's on nine processes."
status: draft
tags: [nlo, one-loop, colour, counterterms, report, sprint-one-loop-engine]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: code, resource: "https://github.com/nsmith-/vibegraph/commit/64a25617107a030343fb48607d072409005358d9", title: "feat(oneloop): colour of loop and counterterm diagrams against the Born basis"}
  - {id: madloop, resource: "https://arxiv.org/abs/1103.0621", title: "Hirschi et al.: Automation of one-loop QCD corrections (MadLoop)"}
---
Brief: [Q1](Q1.md). Files:

- `vibegraph-lib/src/oneloop/color/{mod.rs,tests.rs}`: the module.
- `vibegraph-lib/src/oneloop/mod.rs`: the one line `pub mod color;`.
- `vibegraph-lib/src/helas/color/colorize.rs`: the walk takes vertices and
  propagators instead of a tree `Diagram` (see Deviations).
- `validation/madgraph/bank_loop_counterterms.py` and `loop_counterterms.json`:
  the counterterms MadLoop attaches, from its own generation code.

The audit's inference holds: the string of a cyclic diagram, one summed index per
propagator, reduces with the existing algebra. No rule was added or changed.

## Public interface

```rust
// vibegraph::oneloop::color
BornColor::from(&ColorBasis)                       // flows in colorize_process order
BornColor::new(flows: Vec<ImmutableString>)
BornColor::loop_diagram(&mut self, &UFOModel, &LoopDiagram) -> Result<ColorProjection, LoopColorError>
BornColor::counterterm(&mut self, &LoopModel, &LoopDiagram, &CountertermAttachment)
    -> Result<ColorProjection, LoopColorError>

ColorProjection { chains() -> &[Vec<u8>], choice(&[u8]) -> Option<usize>, n_flows(),
                  flows(choice) -> &[Complex<Ratio<i64>>], bind::<F>() -> BoundColorProjection<F> }
BoundColorProjection { n_flows(), flows(choice) -> &[C<F>],
                       against_born(choice, jamp: impl Fn(usize) -> C<F>) -> C<F> }

external_trees(&UFOModel, &LoopDiagram) -> Vec<(ParticleId, &AttachedTree)>
attach_counterterms(&[LoopDiagram], &LoopModel, &LoopParticles)
    -> Result<Vec<CountertermAttachment>, LoopColorError>
CountertermAttachment { pub diagram: usize, pub roots: Vec<Ray>, pub terms: Vec<CtTerm>,
                        pub species: Option<BTreeSet<i64>>, .. }
CountertermAttachment::vertex(&self, &LoopModel) -> (&str, &CtVertex)

LoopColorError { Algebra(..), Uncontracted { flow, rest }, UnknownCounterterm { vertex, kind } }
```

`flows(choice)[f]` is `⟨C_f|C_choice⟩ = Σ_colours C_choice C_f*`, and
`against_born` is `Σ_f J_f* ⟨C_f|C_choice⟩`: the colour-summed `M₁M₀*` is
`Σ_choice K_choice · against_born(choice, J)`.

## Conventions

- **Overlaps are complex.** Each `f` in a diagram brings one factor `i` relative to
  the traces and chains the flows are written in, so a choice's overlaps are all
  real or all imaginary. They are `Complex<Ratio<i64>>`; the brief said rationals.
- **What is in an overlap.** The colour strings and their integers (the 2 of an
  octet `Identity`). Not `symmetry_factor`, `closed_line_sign`,
  `fermion_pairing_sign`, nor `CtTerm::multiplicity`.
- **Chain of a loop diagram**: the structure's index in the UFO vertex's `color`
  list, one entry per vertex in `LoopDiagram::vertices()` order, loop vertices
  first. Zero overlaps are kept, so every combination is present.
- **Chain of a counterterm**: `[CtTerm::color, trees…]`, the trees' entries in the
  order of `vertices()[n_loop..]` of the diagram `attachment.diagram`.
- **The leg order of a counterterm vertex.** The trees are taken by ascending lowest
  external leg. Slots are filled in order, each with the first unused tree whose
  slot *in the loop's own vertex* has the same particle. The result is
  `attachment.roots`: `roots[s]` stands in slot `s`. The session evaluating the
  Lorentz structure must use the same assignment: `f(1,2,3)` changes sign under
  another one, and only the product with `VVV1` does not. The assignment does not
  depend on which loop diagram carries the trees.
- **Which vertices attach** (MadLoop's `set_LoopCT_vertices`): the particles match,
  the coupling's orders are those of the loop's own vertices together, and
  - `R2`, `UVmass`: the set of species in the loop is a content of the group. One
    attachment per distinct set of trees *and* species, so one per quark flavour
    (`species: Some`). An empty content goes with any loop, once (`None`).
  - `UVloop`: whatever is in the loop, once per distinct set of trees, times the
    number of contents `LoopParticles` admits (`species: None`).
  - A bare `UV` is `UVmass` for two like legs, else `UVloop`.
  - `UVtree` is skipped: an insertion in a Born diagram. `loop_sm` has none.
  - A ghost loop matches no content. Its `R2` is with the gluon loop.
- **Same tree**: branches of like particles are compared as a set, so two slot
  assignments of like gluons are one tree.
- **The ghost loop.** A ghost enters by slot 2 (`gh`) and leaves by slot 1 (`gh~`), so
  its `f(2,3,1) = f(1,2,3)` is `f(out, in, gluon)`. Written with the same
  `f(out, in, tree)` at every vertex, the ghost loop's and the gluon loop's colours
  are equal; reversing one direction gives `(−1)^N`. The gluon vertices' own slots
  are arbitrary, so each contributes the parity of `(slot_in, slot_out, tree)`.

## Closed forms

Ratios to the diagram with the loop shrunk to a tree vertex or line, with
`P` = parity of `(slot_in, slot_out, tree)` at a cubic adjoint vertex:

| Loop | Factor |
|---|---|
| quark–gluon bubble; quark–antiquark–photon or `Z` triangle | `C_F` |
| gluon or ghost bubble | `−C_A P₀P₁` (`+C_A` when `P₀P₁ = −1`) |
| quark bubble | `T_R` |
| gluon across the quark line | `C_F − C_A/2` |
| three-gluon vertex in the quark–gluon correction | `±(i/2) C_A`, sign = `P` × (quark along the cycle) |
| gluon or ghost triangle | `(C_A/2) P₀P₁P₂` × parity of the trees' slots |

The brief's `C_A/2` for the fifth row is the modulus: with one `f` against none the
factor is imaginary, and the vertices' couplings carry the other `i`.

## Oracles

| Test | Compares against | Blind to |
|---|---|---|
| `loop_overlaps_are_those_of_explicit_matrices` | Gell-Mann matrices, every index summed, on all 319 loop diagrams of nine processes (all 144 of `g g > g g`) and every choice | a colour string, or the crossing of a `T`'s ends, misread by both sides; a wrong diagram |
| `counterterm_overlaps_are_those_of_explicit_matrices` | The same for every `R2` and `UV` attachment, all twelve structures of `V_R2RGA` included | which vertices attach |
| `self_energies_and_vertex_corrections_have_their_closed_forms` | The table above, signs included | boxes, four-gluon vertices, quark triangles |
| `the_drell_yan_vertex_correction_is_c_f_times_the_born` | The numbers 4 and 3 | everything else |
| `a_ghost_loop_has_the_colour_of_the_gluon_loop` | The gluon loop on the same trees (8 bubbles, 16 triangles, 6 boxes) | the ghost vertex's Lorentz structure, which must go with the same slots; an error common to every `f` |
| `the_born_projects_to_its_own_colour_matrix` | `cf_matrix`, entry by entry, and each Born diagram's contributions | cyclic strings |
| `cubic_counterterms_have_the_colour_of_a_born_diagram` | A Born diagram's row | the sign from the slots of like gluons |
| `the_counterterms_attached_are_madloops` | MadLoop's own list: trees by their legs, type, count per coupling | the slot of a tree; Lorentz structures of one coupling, which MadGraph merges; two trees on the same legs, whose counts are summed |
| `like_legs_fill_the_slots_in_ascending_order` | Slots written by hand, for every order of the diagram list | the Lorentz structure using the same slots |
| `every_type_of_counterterm_follows_its_rule` | The rules by hand, on an altered `loop_sm` | — |
| `the_bound_projection_conjugates_the_born`, `colour_outside_the_algebra_is_refused` | Hand arithmetic; the named refusals | — |

No test here sees whether a chain is paired with the right kinematics. The first
gauge check of the assembled amplitude does.

## Mutations

24 mutants, each switched on alone under the unit tests of `oneloop::color`, and all
but two (the within-chain Fierz term, the ghost lines) under those of `helas::color`
as well. All were killed. Run at `opt-level = 1`.

| Change | Tests that failed |
|---|---|
| imaginary coefficients added to the real part | both matrix tests, closed forms, Born matrix, cubic counterterms |
| overlaps conjugated | both matrix tests, closed forms, Born matrix |
| a vertex's own summed indices collide with a propagator's | loop matrix test only |
| trees in cycle order | leg order, MadLoop's list |
| last like tree first | leg order only |
| a group of flavours counted once | rules, MadLoop's list |
| the same trees attached again for every loop | MadLoop's list only |
| a content matched by a subset of the species | rules only |
| `UVloop` tied to species; bare two-point `UV` untied; `UVtree` attached; orders ignored; empty content ignored (five mutants) | rules only, each |
| `allowed` ignored | rules, MadLoop's list |
| trees compared by legs alone (photon = `Z`) | MadLoop's list only |
| `T` not crossed | both matrix tests, closed forms, five tree tests |
| every `f` reversed | both matrix tests, closed forms |
| the integer of a structure dropped | counterterm matrix test, closed forms |
| Fierz `1/N_c` term dropped within a trace; within a chain | matrix tests and five tree tests; loop matrix test and closed forms |
| Born flows in reverse order | both matrix tests, Born matrix, cubic counterterms |
| the Born not conjugated in `against_born` | bound projection only |
| an uncontracted product read as zero | refusals only |
| ghost lines exchanged at the ghost vertex | ghost loop, loop matrix test, closed forms |

No mutant was made that only the Drell–Yan number kills; it is an anchor to a value
written out by hand.

## Cost

`g g > g g`: 216 choices over 144 diagrams, nine distinct reduced structures, 0.10 s
for all overlaps at `opt-level = 1`; `u u~ > g g`: 47 choices, 6 ms. Once per
subprocess.

## Deviations

- **`colorize.rs` is refactored, not only added to.** `colorize_diagram` read a tree
  `Diagram`; it is now `colorize_graph(model, vertices, props)` over
  `colorize_network`, whose vertices need not be the model's. A second copy of the
  walk would have been the alternative. `cf_entry` is a wrapper of `try_cf_entry`,
  which returns what it cannot contract instead of panicking. The tree colour tests
  are unmodified.
- **Attachments are chosen for ultraviolet vertices too**, not `R2` only: the rule and
  the slots are the same.
- **MadLoop's list is an oracle beyond the brief**, with two files under
  `validation/madgraph/`. It runs in seconds, without Fortran.
- `u u~ > z g` and the two Drell–Yan processes are tested besides the brief's list.

## Gate

```
$ cargo fmt --all --check                                   # rc 0
$ cargo clippy --workspace --all-targets -- -D warnings     # rc 0
$ cargo test --workspace --no-fail-fast                     # rc 0
  sum of the "test result" lines: 86 suites, 2796 passed, 0 failed, 31 ignored
  oneloop::color: 12 passed
```

Run on the tree of the code commit at the workspace profile, debug info and
incremental builds off. `pixi` is absent here; `python3 scripts/kb.py lint`: 0 errors, 11 warnings.
Not run: `pixi run validate` and the feature-gated MadGraph comparisons.

## For downstream sessions

- **C1.** Per attachment: evaluate `Σ terms` with `EvaluatedLoopModel::term` (it has the
  multiplicity) and the currents of `roots` of `loops[attachment.diagram]` in slot
  order, grouped by `CtTerm::color`; `[color, trees…]` is the chain to look up.
  A loop's symmetry factor and closed-line sign do not apply to a counterterm.
  `fermion_pairing_sign` is about the open lines, so it should; nothing here tests
  that.
- **C1, P1.** Enumerate with `loops.model()`, and give `attach_counterterms` the
  species given to `enumerate_loops`. The two take different types (`LoopContent` and
  `LoopParticles`), and nothing checks that they agree. Too wide a `LoopParticles`
  adds heavy-flavour `UV` terms.
- **P1.** `BornColor` needs the flows in the evaluator's order, which is that of
  `colorize_process`. The evaluator keeps them (`flow_structures`, private); an
  accessor would save colourising the Born again.
- **N1.** A numerator's colour choice must be keyed by the same chain.

## Errors in the brief or the conventions

- "Exact rationals": the overlaps can be imaginary, above.
- U1's attachment rules leave out MadLoop's condition on the coupling orders of the
  loop. It changes nothing in the nine processes.

## Found

- **Contact vertices of like fermions inside an attached tree.** Two trees that differ
  only in which of two identical fermions is paired with which at a four-fermion
  vertex would be taken for one, and their counterterm attached once. MadLoop's
  comparison was not checked for this case. No Standard-Model process reaches it.
  Closed by adding the pairing to `TreeShape` when a model with such vertices is
  admitted.
