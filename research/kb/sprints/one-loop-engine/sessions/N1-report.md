---
type: Session Report
title: "N1 report: loop numerators as polynomials in the loop momentum"
description: "Attached currents and polynomial numerators from the evaluator's own kernels: the exact identity with its prefactor, how the open-line sign was settled, oracles and their blind spots, mutations."
status: draft
tags: [nlo, one-loop, virtual, numerator, helas, report, sprint-one-loop-engine]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: commit, resource: "https://github.com/nsmith-/vibegraph/commit/1acddfcd09763832c19c75e3a2a4b83da47413c5", title: "feat(oneloop): loop numerators as polynomials in the loop momentum"}
---
Branch `claude/one-loop-N1`, forked at `b25f86e`. Brief: [N1](N1.md). Code:
`vibegraph-lib/src/oneloop/numerator/` (`mod.rs`, `vertex.rs`, `walk.rs`,
`affine.rs`, `tests.rs`). The whole deliverable is there; nothing is left out.

## The identity

```text
A(diagram, λ) = Σ_chain colour(chain) · ∫ d^D q/(2π)^D  N_chain(q) / (D_0 ⋯ D_{N−1})
              = i/(16π²) · (4π)^ε/Γ(1−ε) · Σ_chain colour(chain) · Σ_r N_{μ1…μr} T^{μ1…μr}
```

up to `O(ε)`, `D_k = (q + p_k)² + i0`, `μ^{2ε}` inside `T`. `A` is in the tree
evaluator's convention, so it adds to and interferes with the Born diagrams'
`eval_single_diagram` values directly. `LOOP_PREFACTOR` is `1/(16π²)`; the `i`
is the caller's.

In `N`: every coupling, every propagator's `−i` and numerator, the attached
trees' denominators, `1/symmetry_factor`, `closed_line_sign`,
`fermion_pairing_sign`, the evaluator's per-line and per-vertex signs. Not in
`N`: colour, the loop denominators, the measure, the rational terms.

## Public interface

`oneloop::numerator`:

```rust
pub const LOOP_PREFACTOR: f64;                                        // 1/(16π²)
LoopWalk::compile(&LoopDiagram, &EvaluatedModel) -> Result<LoopWalk, NumeratorError>;
LoopWalk::evaluate(&self, &EvaluatedModel, momenta: &[LorentzVector<f64>], helicities: &[i32]) -> LoopIntegrand;
pub struct LoopIntegrand { pub propagators: Propagators, pub offsets: Vec<LorentzVector<f64>>, pub numerators: Vec<ChainNumerator> }
pub struct ChainNumerator { pub chain: Vec<u8>, pub numerator: Numerator }
enum NumeratorError { MassiveLine, UnsupportedLine, TooManyPropagators, MomentumPower, UnsupportedStructure, Rooting(RootLorentzError) }
```

`offsets` is `p_1 … p_{N−1}`, what `contract` takes. `chain[v]` is the colour
structure at `LoopDiagram::vertices()[v]`.

## The sign of an open fermion line through the loop

It takes nothing extra. The evaluator's signs are products over the graph: `−1`
per fermion, scalar or ghost propagator, `−1` per open line with both ends in the
final state, and the per-vertex signs. A line through the loop takes the same
product, its loop propagators included.

This was derived from the definitions of `convention_sign` and
`Diagram::fermion_line_sign`, then tested, not fitted. The opened loop is
compared under **one rule for all diagrams**: the walk between wavefunctions is
`−1` times the tree when the cut line is walked as a ket and `+1` when walked as
a bra or a gluon, which follows from `Σ v v̄ = p̸`, `Σ u ū = p̸` and the direction
of the cut momentum. The opened diagram is matched to an enumerated one, sign
included. The rule is relative to the cut; the absolute sign is fixed by the
quark self-energy and by the vertex correction against its own Born.

## Changes outside the module

No evaluation path changed.

- `helas/eval/mod.rs`: `kernel` is `pub(crate)`; a `pub(crate) mod vertex_layer`
  re-exports what a walk needs.
- `pub(crate)` instead of private or `pub(super)`: `vertex_flow_group`,
  `VertexInfo::tensor`, `VertexInfo::reversed_sign` (`diagram_eval.rs`);
  `external_leg`, `momentum_parity_sign`, `structure_constant_vertex_sign`,
  `compile_single_diagram` (`root_diagram.rs`); `build_external_core`,
  `eval_single_diagram` (test only) (`run.rs`); `used_color_indices`
  (`colorize.rs`).
- `oneloop/diagrams/mod.rs`: `LoopDiagram::with_loop_particle`, compiled for tests
  only, puts a particle the enumeration leaves out on `D_0`.

## Oracles

| Test | Compares against | Measured | Tolerance | Cannot see |
|---|---|---|---|---|
| `the_opened_loop_is_the_tree_evaluators_amplitude` | `eval_single_diagram` of the `(n+2)`-leg tree diagram, complex, per diagram, cut, colour chain and helicity; 844 gluon and quark cuts of the census's nine processes | 7.5e-13 of the diagram's largest amplitude | 1e-11 | ghosts; the numerator of the cut line; the trace; the symmetry factor; anything shared with the evaluator |
| `the_polynomial_is_the_walk_at_numerical_loop_momenta` | the product of the steps at numerical real and complex `q` of three sizes, all 319 census diagrams | 2.2e-13 of the product of the steps' largest entries | 1e-11 | vertices, slots, every constant |
| `the_gluon_self_energy_is_transverse_with_the_known_pole` | `5/3 C_A` and `−4/3 T_R` per flavour times `p² J₁·J₂ − p·J₁ p·J₂`, arbitrary currents; the longitudinal finite part against minus that of `R2` | 1.4e-15 | 1e-12 | the sign of the ghost and three-gluon vertices, which enter twice |
| `the_three_gluon_vertex_has_the_pole_of_its_renormalisation_constant` | `2/3 C_A` and `−4/3 T_R n_f` times the tree vertex, three off-shell currents, 14 diagrams | 3.3e-15 | 1e-11 | a factor common to every three-gluon, ghost and quark vertex |
| `the_quark_self_energy_pole_is_a_multiple_of_the_kinetic_term` | `C_F ψ̄ p̸ ψ`, ket and bra walks | 8.8e-16 | 1e-12 | the line's sign relative to a diagram it does not enter |
| `the_vertex_correction_has_the_form_factors_poles` | `QuarkLineProvider`'s Laurent coefficients, per diagram and helicity; the imaginary single pole; the finite part with `−2 C_F` added | poles 2.3e-15, finite 3.4e-14 | 1e-11 | closed loops, the three-gluon vertex |
| `a_single_legs_invariant_is_its_mass_squared` | `0.0` or `m_Z²` to the last bit; the offsets' squares otherwise | 3e-13 `E²` | exact; 1e-11 `E²` | — |
| `other_loop_lines_are_refused`, `other_structures_are_refused` | the named refusal | — | — | see below |

**Ghosts** have no external wavefunction, so the opened loop does not cover them.
The self-energy fixes the ghost bubble; the three-gluon vertex, with its three
ghost–gluon vertices, fixes the sign of the ghost vertex. The ghost **box** has no
oracle of its own: it is built of the same vertices and factors, and its four
vertices make it blind to their sign.

**Not tested:** the refusals `TooManyPropagators`, `MomentumPower` and `Rooting`.
The enumeration refuses five propagators itself, and no loop it returns has a
vertex with two powers; the test checks only that such a vertex is counted as two.

## Mutations

17 mutants, all killed; the unmutated build of the same binary passes all 9 tests.
Tests are abbreviated: *opened*, *polynomial*, *gluon SE*, *3-gluon*, *quark SE*,
*form factor*, *invariants*, *lines*, *structures*.

| Change | Tests that failed |
|---|---|
| Two components of a step's slope exchanged when multiplied in | polynomial, both SE, 3-gluon, form factor; **not** opened |
| Three-gluon vertex's momentum sign dropped | opened, 3-gluon; **not** gluon SE |
| Ghost vertex's sign dropped | 3-gluon **only** |
| Symmetry factor dropped | opened¹, gluon SE, 3-gluon |
| Closed-line sign dropped | opened, gluon SE, 3-gluon |
| Closed-line sign dropped for ghosts only | gluon SE, 3-gluon |
| Pairing sign dropped | opened, quark SE¹, 3-gluon¹, form factor |
| Loop propagators left out of an open line's sign | opened, quark SE |
| Final–final line's sign dropped | opened, gluon SE¹, quark SE¹, form factor |
| `+i` instead of `−i` for a gluon in the loop | opened, quark SE, 3-gluon, form factor |
| Ket line's momentum reversed | opened, quark SE, 3-gluon |
| Trace over a gluon's index misses the time component | polynomial, both SE, 3-gluon; **not** opened |
| Single-leg invariants computed from the momenta | invariants, form factor |
| Mass check dropped | lines only |
| Structure check dropped | structures only |
| Prefactor doubled (in the test's use of `LOOP_PREFACTOR`) | form factor only |
| Tree vertices' signs reversed | opened, quark SE¹, 3-gluon¹, form factor |

¹ Seen because the test divides the diagram's own value of that factor out again, not
because its physics depends on it.

## Gate

At the workspace profile, on the committed code:

| Command | Result |
|---|---|
| `cargo fmt --all --check` | exit 0, no output |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0, ``Finished `dev` profile [optimized + debuginfo] target(s)`` |
| `cargo test --workspace --no-fail-fast` | exit 0; summed over its `test result: ok` lines: 86 result lines, 2764 passed, 0 failed, 31 ignored |

9 of the tests are this module's. The MadGraph-dependent gates were not run: no
evaluation path changed, only visibility.

`pixi` is not installed here; `python3 scripts/kb.py lint`: 0 errors.

## Deviations and decisions

- **Beyond the brief:** the three-gluon vertex test. The brief's self-energies
  cannot see the ghost vertex's sign, and the ghost triangles need it.
- **The finite parts are checked too**, where the missing `R2` is known in closed
  form: the self-energy's longitudinal part, and the vertex correction, whose finite
  part exceeds the provider's by exactly `2 C_F` (in `α_s/2π` times the Born).
- **`compile` takes an `EvaluatedModel`**, since massless is `mass == 0.0`.
- **The polynomial's comparison uses 10 GeV, not 0.01 GeV, as the smallest `q` for
  ghosts.** `ε·(q + p)` with `ε·p = 0` by cancellation has no digits left there;
  the deviation was 3e-10, in ghost loops at that size only.
- Every helicity assignment is walked anew. Nothing is shared between helicities
  or between diagrams.

## For downstream sessions

- **C1: a `T`'s fundamental pair is read exchanged.** With the walk's slots,
  `T(a,i,j)` is `T^a[j][i]` and `f` is unchanged, as the tree code's colour reads
  them. `loop_colour` in the tests is a small numerical evaluation to compare with.
- **P1.** Per helicity: `reduce(scalars, precision, &integrand.propagators,
  numerator.rank())`, `contract(&coefficients, &integrand.offsets, &numerator)`,
  times `i · LOOP_PREFACTOR · colour(chain)`. The propagators do not depend on
  helicity or chain, so reduce once per point and diagram. The numerators of one
  diagram have one rank.
- **P1, expected without `R2`:** for `e+ e- > u u~` the finite part of
  `2 Re⟨M₀|M₁⟩` is too large by `2 C_F` (in `α_s/2π` times the Born); `R2` must add
  `−2 C_F`.
- **R1.** The self-energy's longitudinal finite part here is minus
  `(C_A/2 + 2 T_R n_f)/3 · p² g^{μν}`, which the `R2` two-point vertex must cancel.
- Helicity assignments that a chirality forbids give exactly zero attached
  currents; skipping them is safe and saves most of the work.

## Errors in the brief

- The brief names `run_config_amps` for the per-diagram tree value. Those amplitudes
  leave out the Fermi sign, which is part of what test 2 must see;
  `eval_single_diagram` includes it and is what the test uses.

## Found

- Nothing outside the assignment.
