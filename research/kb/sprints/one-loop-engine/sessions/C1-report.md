---
type: Session Report
title: "C1 report: counterterm and rational-term amplitudes"
description: "R2 and UV counterterm amplitudes per colour chain and helicity, in the tree evaluator's convention with factor 1; the UV poles cancel; every value agrees with MadLoop's per helicity; oracles and mutations."
status: draft
tags: [nlo, one-loop, virtual, counterterm, r2, renormalisation, report, sprint-one-loop-engine]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: feat, resource: "https://github.com/nsmith-/vibegraph/commit/de59e500f9b34272b8f2fb8a183fdcf0fd4ea815", title: "feat(oneloop): counterterm and rational-term amplitudes"}
  - {id: form-factor, resource: "https://github.com/nsmith-/vibegraph/commit/5df1615dd4cec2ab86fdc7fad044973f1e845efd", title: "test(oneloop): the quark form factor with its rational term"}
  - {id: charged, resource: "https://github.com/nsmith-/vibegraph/commit/6aed2212dd8e1c16ee298e80bb929cfaac13593e", title: "test(oneloop): the coupling a charged counterterm vertex carries"}
  - {id: madloop, resource: "https://github.com/nsmith-/vibegraph/commit/7a47b79a4a35275e5b055a6b7284baa205495581", title: "test(oneloop): counterterm amplitudes against MadLoop's rational and UV parts"}
---
Branch `claude/one-loop-C1`, forked at `82215d5`, with the sprint
branch at `3830592` merged in for MadLoop's reference. Brief: [C1](C1.md). Code:
`vibegraph-lib/src/oneloop/counterterm/` (`mod.rs`, `site.rs`, `graph.rs`,
`tests.rs`). The whole deliverable is there.

**Against MadLoop** (`validation/oneloop/madloop_reference.json`, [R2](R2-report.md)):
the rational part and the UV pole of the interference agree per helicity at every
banked point of all 11 configurations, `g g > g g` included, with four and with five
massless flavours. The largest deviations are 9.9e-12 (rational) and 1.5e-11 (UV),
absolute on ratios of order 1 to 10, and 4.9e-15 of the summed Born on the Borns.

## The factor

`K` multiplies `(4π)^ε/Γ(1−ε)` with factor **1**. The loop part's integrated
numerator multiplies `i/(16π²) · (4π)^ε/Γ(1−ε)`. So, with that common factor out,

```text
A_1 = i/(16π²) · Σ_loops Σ_chain colour · Σ_r N T
    + Σ_counterterms Σ_chain colour · K
    + (Σ_legs ½δZ) · A_Born
```

The counterterm couplings hold their own `g²/(16π²)` and `i`. This is U1's claim,
and it held at finite and pole level.

**The UV pole test passes.** On the three-gluon vertex with arbitrary off-shell
currents, the poles in units of `g²/(16π²ε)` times the tree vertex are
(`n_f = 4`):

| Part | Closed form | Value |
|---|---|---|
| loops | `−(2/3 C_A − 4/3 T_R n_f)` | `+2/3` |
| counterterm vertex | `−(11/6 C_A − 2/3 T_R n_f)` | `−25/6` |
| `3 · ½δZ_3`, from the measured self-energy | `3/2 (5/3 C_A − 4/3 T_R n_f)` | `+7/2` |
| sum | | `0` |

The **self-energies have no counterterm vertex** in `loop_sm`, so their UV poles
do not cancel by themselves: `(5/3 C_A − 4/3 T_R n_f)` for the gluon and `C_F` for
the quark, times the kinetic tensor. They are the fields' wavefunction constants.
In a full amplitude the ones on internal lines cancel against the vertices, and the
ones on external legs against the infrared poles of the scaleless self-energies.

## Public interface

`oneloop::counterterm`:

```rust
Counterterms::compile(born: &DiagramSet, diagrams: &[LoopDiagram], loops: &LoopModel,
    allowed: &LoopParticles, colour: &mut BornColor) -> Result<Counterterms, CountertermError>;
Counterterms::diagrams(&self) -> &[CountertermDiagram];
Counterterms::bind<'a>(&'a self, tree: &'a EvaluatedModel, inputs: LoopInputs)
    -> Result<BoundCounterterms<'a>, CountertermError>;
BoundCounterterms::evaluate(&self, momenta: &[LorentzVector<f64>], helicities: &[i32]) -> Vec<Vec<Laurent>>;
BoundCounterterms::wavefunction_constant(&self) -> Laurent;      // Σ_legs ½δZ
pub struct CountertermDiagram { pub vertex: String, pub place: Place, pub projection: ColorProjection, .. }
pub enum Place { Loop(CountertermAttachment), Born { diagram: usize, vertex: usize } }
enum CountertermError { Color, UnsupportedStructure, Rooting, Tree, ChargedVertex, UnplacedInsertion, Scheme, Evaluation }
```

`evaluate` returns `K` as `[diagram][chain]`, in the order of `diagrams()` and of
`projection.chains()`. `projection` holds the colour of each chain against the
Born flows, as Q1 defines it.

## How it works

- A counterterm diagram is a **tree**: the counterterm vertex, joined to the trees
  attached to the loop or put in the place of a Born vertex. It is evaluated by the
  tree evaluator's vertex layer, with the counterterm vertex as the root.
- The counterterm vertices are added to a copy of the UFO model, one per colour and
  Lorentz structure, so rooting, signs and the conjugate of a charged vertex are the
  tree code's.
- **Which factors apply.** The pairing sign of the external fermions, the open
  lines' signs, the trees' propagators and the per-vertex signs apply. The loop's
  `1/symmetry_factor` and `closed_line_sign` do **not**: they are inside the
  coupling. The multiplicity applies once, on the coupling. Each is pinned by a
  mutation below.
- **One sign no tree vertex needs.** The quark's two-point vertex names the momentum
  of a fermion leg. A fermion current stores its momentum along its line, which is
  the momentum leaving the vertex for a bra and minus it for a ket, so the structure
  takes `−1` when that leg holds a ket (lines with both ends in the final state).

## Wavefunction constants

Zero for massless quarks, and zero for the gluon when only massless particles are in
its loops: the on-shell self-energy is scaleless, and its UV and IR poles cancel in
one `ε`. `loop_sm` gives the gluon a constant from massive quarks only. With b and t
left out of the content, both their part of the gluon's `½δZ` and their part of
`δg/g` are absent, and `αs` is that of the light flavours. The two must be dropped or
kept together.

## Changes outside the module

Visibility only, plus the one `pub mod counterterm;` line.

- `oneloop/numerator`: `vertex` and `walk` are `pub(in crate::oneloop)`, with
  `RootedVertex` (its `new`, `current`, `sign`), `is_supported`, `node_value`, `Line`,
  `Line::wavefunction` and `components`.
- `oneloop/color`: `BornColor::project` is `pub(in crate::oneloop)`.
- `helas/eval/root_diagram.rs`: `mixed_line_final_legs`, `line_end` and
  `propagator_phase_sign` are `pub(crate)` and re-exported in `vertex_layer`.
- The `tests` modules of `numerator` and `color`, and helpers in them, are
  `pub(in crate::oneloop)`, so the two sets of tests share one implementation.

## Oracles

Tolerances are relative unless stated, and are what the tests assert; residuals were
recorded for the MadLoop comparison only.

| Test | Compared against | Tolerance | Cannot see |
|---|---|---|---|
| `rational_terms_are_the_known_multiples_of_the_born` | Born per helicity and flow, complex, times `−2C_F` per quark vertex, `+C_F` per quark insertion, `(3/2 C_A + 2T_R n_f)/3` per gluon insertion, in `g²/16π²`; 7 processes | 1e-11 | the longitudinal gluon insertion; gluonic vertices |
| `the_quark_form_factor_is_complete_with_its_rational_term` | N1's loops plus `K` against `QuarkLineProvider`, all three orders | 1e-11 | everything but one vertex; the imaginary part |
| `the_gluon_self_energy_is_transverse_with_its_rational_terms` | full finite part: `C_A(5/3 L + 31/9)`, `−4/3 T_R n_f (L + 5/3)` times the transverse tensor; arbitrary and longitudinal currents, `k²` of both signs | 1e-11 | vertices |
| `the_quark_self_energy_has_its_finite_part_with_its_rational_term` | finite part `C_F(L + 1)`, crossed and uncrossed lines | 1e-11 | the kinetic term's own sign, which N1 pins |
| `the_ultraviolet_counterterm_shifts_the_coupling` | `n · δg/g` times the Born, per helicity and flow | 1e-11 | an error common to all insertions |
| `a_coupling_counterterm_is_inserted_at_every_vertex_of_the_born` | the same, with the vertices retyped `UVtree`; the list of places | 1e-11 | a two-point `UVtree` (refused) |
| `the_ultraviolet_poles_of_the_three_gluon_vertex_cancel` | zero, all terms measured | 1e-10 | finite parts |
| `the_quark_loops_obey_the_ward_identity_with_their_rational_terms` | the difference of two self-energies, finite and pole | 1e-10 | the gluons' rational terms |
| `exchanging_like_gluons_flips_colour_and_structure_together` | minus itself, colour and `K` separately | 1e-12 | a permutation of both alike |
| `every_banked_counterterm_is_evaluated` | MadLoop's list, 9 processes: legs, type, coupling, count; each non-zero for some helicity | exact | values |
| `a_charged_vertex_carries_its_conjugates_coupling` | which of the two W couplings moves the amplitude | 1e-12 | a conjugate mismatched among several structures |
| `rational_and_ultraviolet_parts_are_madloops` | MadLoop's R2 and UV interference and Born per helicity, 11 configurations, 8 points each | 1e-9 absolute; Born 1e-12 | an imaginary part; a phase shared with the Born; colour outside the Born's |
| `other_schemes_and_structures_are_refused` | the named refusal | — | see below |

`n`, the Born's power of `g`: 2 for `u u~ > g g`, `u g > u g`, `g g > g g`,
`u u~ > d d~`, `u u~ > u u~`; 1 for `u u~ > z g`, `e+ e- > u u~ g`.

The gluons' own rational couplings, `R2_3Gg` and the four-gluon `V_R2RGA`, are seen by
the MadLoop comparison alone.

**Not tested:** the refusals `ChargedVertex`, `Rooting` and `Tree`, and
`Evaluation`, which is U1's.

## Mutations

The unmutated build of the same binary passes. Tests are abbreviated: *multiples*,
*form factor*, *gluon SE*, *quark SE*, *shift*, *inserted*, *poles*, *Ward*,
*exchange*, *banked*, *charged*, *refusals*.

| Change | Tests that failed |
|---|---|
| Multiplicity dropped | shift, inserted, poles |
| `i` of the couplings dropped | multiples, form factor, both SE, shift, inserted, poles, Ward |
| Sign of `R2_GGg_2` | gluon SE **only** |
| Sign of `R2_3Gq` | Ward |
| Sign of the `UV_3G` couplings | shift, inserted, poles |
| Sign of the `UV_4G` couplings | shift, inserted |
| Slots of two like gluons exchanged for the structure only | shift, inserted |
| Structure's slots filled by leg number, not from `roots` | exchange, shift |
| `UVtree` insertion dropped at one vertex | inserted **only** |
| Ket's momentum sign dropped | multiples, quark SE |
| Momentum parity sign of the three-gluon vertex dropped | shift, inserted, poles, Ward |
| Loop's symmetry factor applied | multiples, shift, exchange¹ |
| Closed-line sign applied | multiples, exchange¹ |
| Pairing sign dropped | multiples, form factor, shift, inserted |
| Propagator phase sign dropped | multiples, shift, inserted |
| First attachment dropped | banked, multiples, form factor, gluon SE, charged |
| Matched coupling instead of the conjugate's | charged **only** |
| Heavy quarks let into `½δZ` | shift (its assertion that `½δZ` is zero) |
| Scheme check dropped | refusals **only** |
| Sign of `R2_3Gg` | MadLoop **only** |
| Sign of the four-gluon `R2` couplings | MadLoop **only** |

The MadLoop comparison was written last. It also fails for: multiplicity, the `i`,
`R2_3Gq`, `UV_3G`, `UV_4G`, exchanged slots, the momentum parity sign, the symmetry
factor, the closed-line sign and the pairing sign. It passes for `R2_GGg_2`, the ket's
momentum sign, the propagator phase, the conjugate coupling, the dropped `UVtree`
insertion, `½δZ` and the scheme check. "First attachment dropped" and "slots by leg
number" were not run against it.

¹ Because the test builds its comparison diagram without the mutated line.

## Gate

At the workspace profile with debug info and incremental compilation off, on the
committed code:

| Command | Result |
|---|---|
| `cargo fmt --all --check` | exit 0, no output |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0, ``Finished `dev` profile [optimized]`` |
| `cargo test --workspace --no-fail-fast` | exit 0; summed over its `test result: ok` lines: 87 result lines, 2855 passed, 0 failed, 34 ignored |
| `python3 scripts/kb.py lint` | 0 errors, 11 warnings, none on this file |

13 of the tests are this module's. The MadGraph-dependent gates were not run: no
evaluation path changed, only visibility.

## Deviations and decisions

- **`loop_sm` has no `UVtree` vertex.** Its coupling renormalisation is of type `UV`
  and attaches to loops. The insertions in Born diagrams are implemented and tested
  by retyping those vertices, which must give the same amplitude.
- **A two-point `UVtree` is refused** (`UnplacedInsertion`): the first scope has none.
- **A momentum of a fermion leg is refused beyond two-point vertices**, where nothing
  pins its reading.
- **The four-dimensional helicity scheme is refused**, as briefed; `V_R2RGA` does not
  follow the model's switch.
- **Beyond the brief:** the full finite self-energies, the quark loops' Ward
  identity, the closed forms for insertions, the charged vertex, and the comparison
  with MadLoop, which the manager offered after the first version.

## For downstream sessions

- **P1.** Compile with the same `LoopDiagram` list and `BornColor` as the loops. For
  every diagram and chain, `projection` is used exactly as for a loop diagram, without
  the `i/(16π²)`. Add `wavefunction_constant()` times the Born; it is zero in the
  first scope.
- **P1: `allowed` must match the loop enumeration.** `LoopParticles` and
  `diagrams::LoopContent` are separate types and nothing checks that they agree. The
  tests use `LoopParticles::all_but(model, [5, 6])` with
  `LoopContent::massless_coloured`.
- **P1: bind again when `αs` or `μ_R` moves.** `bind` evaluates every counterterm
  coupling of the model, not only those used. Its cost was not measured.
- **P1 and V1:** with the counterterm part matching MadLoop, a finite-part mismatch
  points at the loop part or the sum.

## Errors in the brief

- "`−2 C_F` (in `αs/2π`) times the Born amplitude" is the ratio of the
  *interference* `2 Re⟨M_0|M_1⟩`. The amplitude ratio is `−C_F αs/2π`.
- Deliverable 3 and test 3 assume `UVtree` vertices in the loop UFO; there are none.
- Test 4 names the self-energies among the poles that counterterm vertices cancel;
  they have no such vertex (see [The factor](#the-factor)).

- The manager's note said that only `kb` and `validation` files had changed on the
  sprint branch since the fork; the merge also brought `nlo/integrand` source and
  tests. The gate above was therefore run on the merged code.

## Found

- `diagrams::LoopContent` cannot be turned into the `LoopParticles` that the
  counterterms need, so a caller states the loop content twice.
