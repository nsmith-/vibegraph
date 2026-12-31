---
type: Session Report
title: "G1 report: one-loop diagram enumeration"
description: "One-loop QCD diagrams of a Born subprocess as an ordered, canonically cut cycle with attached trees; equal diagram by diagram to a second enumeration and in count to MadLoop on nine processes."
status: draft
tags: [nlo, one-loop, diagrams, report, sprint-one-loop-engine]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: code, resource: "https://github.com/nsmith-/vibegraph/commit/9349c6d5b20ce7a7f6828bcbfb497e78b5e678b3", title: "feat(oneloop): one-loop diagram enumeration"}
  - {id: madloop, resource: "https://arxiv.org/abs/1103.0621", title: "Hirschi et al.: Automation of one-loop QCD corrections (MadLoop)"}
---
Brief: [G1](G1.md). Files:

- `vibegraph-lib/src/oneloop/diagrams/{mod.rs,tests.rs}`: the module.
- `vibegraph-lib/src/oneloop/mod.rs`: the one line `pub mod diagrams;`.
- `vibegraph-lib/src/ufo/topo.rs`: one new function, `build_loop_feyngraph_model`,
  the tree builder with the coloured ghosts kept.
- `validation/madgraph/count_loop_diagrams.py` and `loop_diagram_counts.json`:
  MadLoop's counts, from its own generation code, and the script that banks them.

No existing function changed; the tree enumeration is untouched.

## Public interface

```rust
pub fn enumerate_loops(born: &DiagramSet, model: &EvaluatedModel, content: &LoopContent)
    -> Result<LoopDiagramSet, LoopRefusal>;

LoopContent::new(&UFOModel, allowed)            // antiparticles added
LoopContent::massless_coloured(&EvaluatedModel) // gluon, ghost, massless quarks
    .forbidding(&UFOModel, particles)           // the Born's `/ X`

pub struct LoopDiagramSet { pub diagrams: Vec<LoopDiagram>, pub omitted: Omitted }
pub struct Omitted { external_self_energies, colour_forbidden, electroweak, not_allowed }

impl LoopDiagram {
    n_loop(), n_in(), legs(), props(), prop(PropIdx), loop_props(), vertices(), vertex(VtxIdx),
    cycle() -> &[LoopVertex],
    closed_line() -> Option<ClosedLine::{Fermion, Ghost}>, closed_line_sign(),
    symmetry_factor(), fermion_pairing_sign(), open_fermion_lines(), coupling_orders()
}
pub struct LoopVertex   { pub slot_in: RaySlot, pub slot_out: RaySlot, pub trees: Vec<AttachedTree> }
pub struct AttachedTree { pub slot: RaySlot, pub root: Ray, pub legs: Vec<LegIdx> }
```

`LoopRefusal`: `NoBornDiagrams`, `MixedBornOrders`, `DecayChain`,
`MassiveColouredLeg`, `MassiveLoopLine`, `OpenLineNotAllowed`,
`TooManyPropagators`, `NegativeOrder`, and the wrapped library errors.

## Conventions

- **Cycle.** Propagator `k` enters loop vertex `k`; propagator `k+1` leaves it.
  `D_k` carries `q + p_k`, `p_0 = 0`, `p_{k+1} = p_k +` the momentum entering `V_k`.
- **Numbering.** `props()[0..N]` are `D_0 … D_{N−1}` and `vertices()[0..N]` are
  `V_0 … V_{N−1}`; tree propagators and vertices follow.
- **Momenta.** `Prop::momentum` is the offset `p_k` on a loop propagator (`q` is not
  in the vector) and the full momentum on a tree one: incoming `+1`, outgoing `−1`,
  last leg eliminated, as in the tree code. Tree propagators point at the loop.
- **Cut.** `D_0` enters the vertex whose trees hold external leg 0.
- **Direction.** A closed fermion or ghost loop runs along the particle. Any other
  loop runs so that `V_1` holds a lower leg than `V_{N−1}`; for `N = 2`, `D_0` is the
  line of larger `|PDG|` (the gluon of a quark–gluon bubble).
- **Counting of directions.** Gluon and mixed loops once. Quark and ghost triangles
  and boxes twice, one diagram per direction. Every bubble once.
- **Factors.** Multiply by `1/symmetry_factor` (2 for a two-gluon loop, else 1), by
  `closed_line_sign`, and by `fermion_pairing_sign`. None contains another.

## Counts and the mapping to MadLoop

Four massless flavours; bottom and top forbidden in MadLoop, not allowed here.
"Diagrams" is this module's count and equals MadLoop's after
`filter_loop_for_perturbative_orders`.

| Process | Diagrams | By content and number of loop propagators | After Furry | MadLoop prints |
|---|---|---|---|---|
| `e+ e- > u u~` | 2 | mixed 3: 2 | 2 | 2 |
| `u u~ > e+ e-` | 2 | mixed 3: 2 | 2 | 2 |
| `e+ e- > u u~ g` | 38 | mixed 2: 4, 3: 12, 4: 6; quark 3: 16 | 30 | 26 |
| `u u~ > z g` | 19 | mixed 2: 2, 3: 6, 4: 3; quark 3: 8 | 19 | 15 |
| `u u~ > g g` | 39 | ghost 2: 1, 3: 2; gluon 2: 4, 3: 1; mixed 2: 2, 3: 11, 4: 6; quark 2: 4, 3: 8 | 39 | 30 |
| `u g > u g` | 39 | as `u u~ > g g` | 39 | 30 |
| `g g > g g` | 144 | ghost 2: 3, 3: 12, 4: 6; gluon 2: 24, 3: 12, 4: 3; quark 2: 12, 3: 48, 4: 24 | 144 | 81 |
| `u u~ > d d~` | 12 | ghost 2: 1; gluon 2: 1; mixed 3: 4, 4: 2; quark 2: 4 | 12 | 9 |
| `u u~ > u u~` | 24 | ghost 2: 2; gluon 2: 2; mixed 3: 8, 4: 4; quark 2: 8 | 24 | 18 |

The MadLoop columns are measured: its generation is pure Python and ran here in
about 2 s, without Fortran. The manager need not have MadGraph print them again.
From MadLoop's rules as read in `loop_diagram_generation.py` and
`loop_base_objects.py`:

- The canonical tag merges the two directions of a loop but keeps the two
  fermion-flow (and ghost-flow) orders apart: the same counting as here.
- `is_wf_correction` is a two-propagator loop with one tree on each side, one of
  them an external leg: the same rule as here.
- `filter_loop_for_perturbative_orders` drops loops with one coloured attachment,
  or with a colourless line: `colour_forbidden` and `electroweak` here.
- **Kept here, dropped there:** the photon–gluon–gluon quark triangles
  (`remove_Furry_loops`). They cancel between directions; keeping them is harmless.
- **Merged there, not here:** closed loops of quarks with equal couplings
  (`identify_loop_diagrams`, the `(+N)` of its log line). `R2` and `UV` vertices are
  counted per flavour in the UFO, so merging is left to the evaluator.
- A four-gluon vertex is one diagram on both sides.

## Oracles

| Test | Compares against | Blind to |
|---|---|---|
| `the_census_of_*` (3 tests, 9 processes), `electroweak_loops_are_left_out_and_counted` | A second enumeration in the tests that joins off-shell trees into rings from the vertex table; diagram by diagram, with symmetry factors from orbit sizes and the omitted counts | cut and direction; the slot of like particles; a vertex both misread |
| `the_counts_are_madloops` | MadLoop's own counts by content, on `sm` and `loop_sm`; after Furry and after flavour merging | which diagrams they are |
| `every_diagram_closes` | Momentum conservation, slot particles, leg partition, orders, the documented cut and direction | a consistent redefinition of `q` |
| `the_gluon_self_energy_has_its_known_factors` | `1/2`, `−1`, `−1` per flavour | larger loops |
| `a_triangle_of_a_directed_line_comes_in_both_directions` | The two vertex orders of quark and ghost triangles | the overall direction |
| `the_pairing_sign_is_that_of_the_born_with_the_same_lines` | The Born diagrams' `fermion_pairing_sign` | a factor common to all diagrams |
| `excluding_two_quarks_…`, `the_top_and_bottom_loops_…`, `a_forbidden_particle_…` | The full set filtered by content | — |
| `a_quark_loop_without_a_qcd_vertex_is_electroweak`, three refusal tests | The named verdict or refusal | — |

## Mutations

24 mutants of `mod.rs`, all killed. One per oracle:

| Change | Test that failed |
|---|---|
| Any bubble touching an external leg is a self-energy | census, MadLoop counts |
| Symmetry factor always 1 | census, gluon self-energy |
| Ghost loops not recognised as closed | gluon self-energy, triangles, MadLoop counts |
| Closed loops not turned along the particle | `every_diagram_closes`, triangles |
| Outgoing legs counted `+1`; offsets shifted by a vertex | `every_diagram_closes` only |
| Cut at the next vertex | `every_diagram_closes`, census |
| Pairing sign always `+1` | `the_pairing_sign_…` only |
| Ghosts dropped from the topology model | census, gluon self-energy, MadLoop counts |
| An open line that is not allowed dropped like a closed loop | the two open-line refusals |
| Colourless loop lines let through | `electroweak_loops_…` |
| Loops without a `QCD` vertex let through | `a_quark_loop_without_…` (added after this mutant survived) |
| Forbidden particles ignored | `a_forbidden_particle_…` |
| Each of the refusals switched off | the refusal tests |

One mutant, tree propagators directed away from the loop, dies by stack overflow
rather than by an assertion.

## Decisions and deviations

- **An open quark line of a particle that is not allowed is refused, not dropped.**
  `b b~ > w+ w-` has a gluon correction to a `t`-channel top: dropping it as if it
  were a closed top loop would break gauge invariance. Decision 5 speaks of closed
  loops only; this makes the other case explicit.
- **Loops with a colourless line are dropped and counted**, as MadLoop does, not
  refused: `u u~ > d d~ QED=2 QCD=0` has photon–gluon boxes at the same orders. A
  caller that must not miss them checks `omitted.electroweak`.
- **The Born must have one set of coupling orders.** A mixed set is refused.
- **Massless is `model.mass(p) == 0.0`**, so the entry point takes an
  `EvaluatedModel`.
- The vertex pieces are the tree code's `Leg`, `Prop`, `Vertex` and `Ray`. The tree
  `Diagram` itself does not fit: its canonical numbering, momenta and rooting assume a
  tree, so the pieces are held in a type the evaluator cannot be handed by mistake.
- The two files under `validation/madgraph/` are additions beyond the brief.

## For downstream sessions

- **N1.** Walk `cycle()` from `V_0`: the line entering is `loop_props()[k]`, in
  `slot_in`; the current of each `trees[i].root` fills `slot`; the line leaving is in
  `slot_out`. The trees are reached with `prop` and `vertex`; the far end of a tree
  propagator is `endpoints[0]`.
- **N1, signs.** `fermion_pairing_sign` leaves out `Diagram::fermion_line_sign`, the
  tree evaluator's compensation for its own propagator and crossing phases. How that
  applies to a line running through the loop is not settled here, and no test here
  sees it: the opened loop against the tree evaluator must.
- **N1, ghosts.** `UUV1` is not symmetric between ghost and antighost, so which slot
  the entering ghost fills matters: `slot_in` and `slot_out` say it. Nothing here
  tests the vertex value.
- **C1, P1.** Bubbles with an external leg alone at one vertex and a four-gluon vertex
  at the other are kept, as MadLoop keeps them (12 in `g g > g g`). Their integral is
  scaleless, so it vanishes for a massless leg; pass an exact `0.0` invariant.
- **P1.** A `DiagramSet` does not record the `/ X` of its card line. Repeat it with
  `forbidding`, or the loops contain what the Born excluded.

## Gate

Run at the workspace profile, with debug info and incremental builds off:

```
$ cargo fmt --all --check
(no output, exit 0)
$ cargo clippy --workspace --all-targets -- -D warnings
    Finished `dev` profile [optimized] target(s)          exit 0
$ cargo test --workspace --no-fail-fast
85 `test result: ok` lines, summed: 2719 passed; 0 failed; 31 ignored          exit 0
  vibegraph-lib unit tests: 1791 passed; 0 failed; 18 ignored; finished in 61.22s
$ cargo test -p vibegraph-lib --lib oneloop::diagrams
test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 1793 filtered out
```

The first clippy run failed on three style lints in `tests.rs`; a follow-up commit
fixes them (type aliases, `isolate_lowest_one`), and the lines above are from after it.
The mutations ran before that commit and at `opt-level = 0`.

Not run: `pixi run validate` and the feature-gated MadGraph comparisons.

`pixi` is absent on this machine; `python3 scripts/kb.py lint`, the command behind
`pixi run kb-lint`, was run directly: 0 errors, 11 warnings.

## Errors in the brief or the conventions

None found that changed the work. "Four external legs, `e+ e- > u u~ g` included":
the five-leg process also stays within four loop propagators, because the lepton pair
attaches through one line. `u u~ > g g g` is the first to be refused.

## Found

- `every_diagram_closes` and the census run on Standard-Model content only. A model
  with coloured scalars or Majorana octets reaches branches (closed scalar loops, whose
  two directions this module would merge) that nothing exercises. Closed by a census on
  such a model before one is admitted.
