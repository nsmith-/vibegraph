---
type: Sprint Record
title: "one-loop-engine: one-loop QCD amplitudes behind the virtual provider"
description: "An in-tree one-loop engine for massless QCD: renormalised four-leg amplitudes agree with MadLoop per helicity to 1.2e-10 or better. Library only; no command uses it; no massive loops, no pentagons."
closed: 2026-12-31
status: draft
tags: [nlo, one-loop, virtual, madloop, collier, sprint-one-loop-engine, sprint-record]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: l1, resource: "sessions/L1-report.md", title: "L1 report: scalar integrals"}
  - {id: l2, resource: "sessions/L2-report.md", title: "L2 report: tensor reduction"}
  - {id: r1, resource: "sessions/R1-report.md", title: "R1 report: COLLIER tables"}
  - {id: u1, resource: "sessions/U1-report.md", title: "U1 report: loop UFO content"}
  - {id: g1, resource: "sessions/G1-report.md", title: "G1 report: loop diagrams"}
  - {id: l3, resource: "sessions/L3-report.md", title: "L3 report: the integral library against COLLIER"}
  - {id: l4, resource: "sessions/L4-report.md", title: "L4 report: choice of first propagator"}
  - {id: n1, resource: "sessions/N1-report.md", title: "N1 report: numerators"}
  - {id: q1, resource: "sessions/Q1-report.md", title: "Q1 report: colour"}
  - {id: r2, resource: "sessions/R2-report.md", title: "R2 report: MadLoop reference points"}
  - {id: c1, resource: "sessions/C1-report.md", title: "C1 report: counterterm amplitudes"}
  - {id: p1, resource: "sessions/P1-report.md", title: "P1 report: the assembled amplitude and the provider"}
  - {id: f1, resource: "sessions/F1-report.md", title: "F1 report: cost of the numerator walk"}
  - {id: w1, resource: "sessions/W1-report.md", title: "W1 report: the engine in the NLO integrand"}
  - {id: h1, resource: "sessions/H1-report.md", title: "H1 report: hygiene"}
  - {id: design, resource: "../../pipeline/one-loop-engine-design.md", title: "A general one-loop provider"}
---
Work on branch `claude/keen-lovelace-k3ytoj`, not merged; no pull request exists. Fifteen
sessions (Opus), planned in [sprint.md](sprint.md); the manager's running record is
[log.md](log.md). Facts marked *Manager-verified* were re-run or recomputed by the
manager; the rest are the sessions' claims.

## What was built

A library, `vibegraph-lib/src/oneloop/` with `ufo/loop_model/`, that computes the
renormalised one-loop QCD amplitude of a Born subprocess and offers it as a
`VirtualProvider`. How it works is in [the design](../../pipeline/one-loop-engine-design.md).

- **`scalar`**: closed-form scalar integrals as Laurent series, massless inside for
  triangles and boxes ([L1](sessions/L1-report.md)).
- **`tensor`**: Passarino–Veltman reduction to rank four with a running error bound
  ([L2](sessions/L2-report.md), [L3](sessions/L3-report.md)), and the choice of the first
  propagator that gives the smallest bound ([L4](sessions/L4-report.md)).
- **`ufo::loop_model`**: a loop UFO's `R2` and ultraviolet vertices, keyed by loop
  content ([U1](sessions/U1-report.md)).
- **`diagrams`**: one-loop diagrams in Feynman gauge with ghosts, as ordered cycles with
  attached trees ([G1](sessions/G1-report.md)).
- **`numerator`**: each diagram's numerator as a polynomial in the loop momentum, by the
  tree evaluator's kernels ([N1](sessions/N1-report.md)); summed over helicities, chains
  and like diagrams inside the walk ([F1](sessions/F1-report.md)).
- **`color`**: exact overlaps of loop and counterterm colour with the Born's flows
  ([Q1](sessions/Q1-report.md)).
- **`counterterm`**: tree amplitudes with one counterterm vertex
  ([C1](sessions/C1-report.md)).
- **`amplitude`**: the bare and the renormalised amplitude, and `OneLoopProvider`
  ([P1](sessions/P1-report.md)).

**Scope.** QCD corrections, massless coloured legs, loops of gluons, ghosts and massless
quarks, at most four loop propagators. Massive loops are left out of diagrams and
counterterms together. The engine is reachable from the library only: `integrate` still
uses the analytic virtual.

## The chain of oracles

Each piece was tested before the next used it.

- **Integrals.** 359 scalar integrals agree with COLLIER to 1.8e-14, but for one entry
  where COLLIER itself is off by 5.8e-12. Tensor coefficients agree to 2.5e-14 at rank
  zero and 1.3e-8 at rank four, and the error bound never understated the error
  ([measurement](../../validation/one-loop-integrals-against-collier.md)).
  *Manager-verified:* the tables' generator reproduces them; the scalar comparison.
- **Loop model.** All 184 values equal the executed UFO's to 7e-15 (U1).
- **Diagrams.** 319 diagrams over nine processes, the counts MadLoop's and each diagram
  that of a second enumeration (G1).
- **Numerators.** 844 opened loops equal the tree evaluator's amplitudes with two more
  legs to 7.5e-13 (N1).
- **Colour.** Every overlap of the 319 diagrams equals explicit SU(3) matrices (Q1).
- **Counterterms.** `R2` and ultraviolet parts equal MadLoop's per helicity to 9.9e-12
  and 1.5e-11 on eleven configurations of eight points (C1).
- **Poles.** `−⟨I⟩` per flow and helicity, to 6.5e-13 on ten processes at two scales (P1).
- **Finite parts.** Per helicity against MadLoop, at worst 1.2e-10 on `g g > g g`
  (MadLoop's own accuracy there) and 1e-11 elsewhere
  ([measurement](../../validation/one-loop-amplitudes-against-madloop.md)).
  *Manager-verified:* the bank's finite parts from its helicity rows; the test that
  enforces 1e-9, after P1 and after F1.
- **Scheme and gauge invariance.** The analytic provider's finite parts to 4.7e-14 on
  eight processes; the Ward identity's finite part to 1.8e-15 (P1).
- **In use.** The analytic virtual to 2.0e-15 at 9376 points of `e+ e- > j j` and
  Drell–Yan, with the same cross sections
  ([measurement](../../validation/one-loop-virtual-in-the-nlo-integrand.md)).
  *Manager-verified:* the two-jet half, 1.7e-15 at worst.
- **Cost.** 0.12 ms a point for `e+ e- > u u~`, 4.2 ms for `g g > g g` on one core, 50 to
  413 times less than the first version
  ([measurement](../../performance/one-loop-time-per-point.md)). *Manager-verified* on
  its own host: 3.3 ms for `g g > g g`.

Every physics test of the assembled amplitude passed the first time it ran, with no fix
in an earlier module (P1).

## Exit criteria

From [sprint.md](sprint.md). Stage B's were given in outline, to be "fixed when stage B is
planned"; no later text fixed them, so they are read as written.

1. **A1, scalar integrals with massless internal lines and any external virtualities:
   met but for one configuration.** `A_0` to `D_0`; the box with four off-shell legs is
   refused by name. No process of the first scope needs it.
2. **A2, tensor integrals to four propagators and rank four with rational terms: met.**
3. **A3, gated hermetically, then against COLLIER: met.** Both gates are hermetic tests.
4. **B1, the provider's poles cancel the insertion operator's on `u u~ > g g`,
   `u g > u g`, `g g > g g`, `u u~ > z g`: met**, on these and six more.
5. **B2, the finite part agrees with the MadLoop table: met, on another table.** The one
   the nlo-fixed-order sprint banks has `b` and `t` loops, which the engine leaves out, so
   [R2](sessions/R2-report.md) banked seven processes without them.
6. **Nothing the existing gates measure moves.** *Manager-verified:* the banked layer
   passed at `e491858`, after the colour refactor and the evaluator's additions, and at
   `40777b7`, which has everything up to P1 (3476 tests, 225 cells measured, 218 passing
   and the same 7 informational). F1, W1 and H1 came later. The final runs:

   Both ran on `e5757c0`, the last commit that changes code or tests (everything after
   it is the knowledge bundle and `research/refs/README.md`), each in its own worktree.

   - **CI's hermetic job** (`cargo test --locked --workspace`, a checkout without the
     submodule or any fetched data): exit 0, 2861 passed, 0 failed, 37 ignored. It was
     2836 passed and 62 failed at `deea508`.
   - **The banked layer** (`pixi run --skip-deps validate`): exit 0 after 90 minutes, 122
     test binaries, 3492 passed, 0 failed, 128 ignored. The report has 84 rows and 225
     measured cells, 218 passing and the same 7 informational on the same six rows as at
     `40777b7`; every gate cell passed. Inside it: `color_cf_oracle` 127 passed (the
     reference bundle that covers the colour code this sprint refactored);
     `nlo_loop_provider` 4 passed; 143 library tests under `oneloop::`,
     `ufo::loop_model` and `nlo::integrand::loop_accuracy_tests` passed (120, 22, 1), the
     only ones not run being the four measurements that print and assert nothing;
     `validate_nlo_amcatnlo` 5 passed and `validate_nlo_drell_yan` 6 passed.

   **Met.** What this shows is that the gates agree with their references as before; it
   does not show the engine right anywhere those gates do not look, which is what the
   sections on oracle coverage below are for.

## The hermetic layer was red, and every gate had passed

At `deea508`, `cargo test --locked --workspace` in a checkout without the submodule gave
2836 passed and **62 failed** (*Manager-verified*). All 62 were library tests that read
`loop_sm` from the submodule with no feature gate. The dispatch notes told every session
to populate the submodule, and each session ran its gate there; nobody ran the job CI
runs. [W1](sessions/W1-report.md) found it. [H1](sessions/H1-report.md) made 18 of the
tests hermetic and put 44 behind `extended-validation`: 2861 passed, none failed, at
`461081c` (H1's run).

- **For dispatch:** a session's gate has two legs, one of them without the submodule
  ([agent dispatch](../../workflow/agent-dispatch-and-worktrees.md)).
- **What it costs today:** the counterterms, the renormalised amplitude and the provider
  have no hermetic test, until the loop model is
  [bundled](../../backlog/feature/loop-model-not-bundled.md).

The nlo-fixed-order review had handed over "five hermetic tests of 10–37 s". Alone they
are three of about 2 s; the rest was load on the machine (H1). They stay: a cheaper
quadrature loses three digits of the only hermetic check of the boxes' finite parts.

A second blindness: tests that fold deviations with `f64::max` drop a `NaN`. L2's table
test passed with `NaN` in the finite part of every `C_0` ([L3](sessions/L3-report.md)). H1
replaced the fold everywhere in the engine, in production's `magnitude` too.

## Oracle coverage

From [H1](sessions/H1-report.md), whose tables describe the mutants. "H" is the hermetic
layer, "B" the one behind `extended-validation`. Unit tests are under
`vibegraph-lib/src/oneloop/`. Every row has a test and a mutant that breaks it. Rows 7
and 8 and the finite part of row 6 have no hermetic test.

| Design row | Tests | Layer | Blind to | Mutant |
|---|---|---|---|---|
| 1 Scalar integrals | `scalar/tests.rs`: `boxes_match_the_six_dimensional_box` (and `…_beside_the_landau_singularity`), `three_leg_triangle_matches_its_feynman_integral_in_every_channel`, `divergent_triangles_are_the_integral_above_four_dimensions`, `bubble_matches_its_feynman_integral`, `poles_have_their_closed_forms`; `tests/oneloop_scalar_reference.rs`: `closed_forms_match_collier` | H | a normalisation common to the closed forms and COLLIER's convention as read | box `π²` |
| 2 Tensor reduction | `tensor/tests.rs`: `coefficients_match_feynman_parameter_integration`, `renaming_{massive,massless}_propagators_leaves_the_integral`, `the_error_bound_covers_*`; `tensor/tests/rotation.rs`; `tests/oneloop_tensor_reference.rs`: `coefficients_match_collier`, `tensor_components_match_collier*` | H | the same | tensor weight |
| 3 Loop UFO | `ufo/loop_model/tests.rs`: `counterterms_are_read_from_their_text`, H; `…/tests/loop_sm.rs`: `the_census_of_loop_sm_matches_its_text`, `quark_vector_r2_is_that_of_the_paper`, `{gluon,quark}_two_point_r2_…`, `three_gluon_r2_…`, `the_strong_coupling_counterterm_is_the_beta_function`, B; tree part: `tests/nlo_loop_provider.rs`: `loop_sm_has_the_parameters_of_the_interned_model`, `the_born_amplitudes_are_those_of_the_interned_model`, B | H, B | sign and factor of a vertex in use | group count; `λ_HV` |
| 4 Loop diagrams | `diagrams/tests.rs`: `the_census_of_*`, `the_counts_are_madloops`, `every_diagram_closes`, `the_gluon_self_energy_has_its_known_factors`, `the_pairing_sign_is_that_of_the_born_with_the_same_lines`, H; `the_counts_over_loop_sm_are_madloops`, B | H, B | a consistent change of the convention for `q`; the ghost sign beyond the bubble | ghosts dropped; ghost sign |
| 5 Numerators | `numerator/tests.rs`: `the_opened_loop_is_the_tree_evaluators_amplitude`, `the_polynomial_is_the_walk_at_numerical_loop_momenta`, `the_three_gluon_vertex_has_the_pole_of_its_renormalisation_constant`; `numerator/tests/sum.rs`: `the_sum_in_the_walk_is_the_sum_of_the_walks` | H | the opened loop: ghosts, the trace. **The ghost box is seen only by rows 6 and 8** | pairing sign; symmetry factor |
| 6 Bare amplitude, Ward identity | `amplitude/tests.rs`: `every_flow_has_the_poles_of_the_colour_charges`, `a_longitudinal_gluon_decouples_from_the_poles`, `the_poles_are_madloops`, H; `amplitude/tests/renormalised.rs`: `a_longitudinal_gluon_decouples` (finite part), B | H, B | an error proportional to the Born | ghost sign; counterterm size |
| 6a Colour | `color/tests.rs`: `loop_overlaps_are_those_of_explicit_matrices`, `the_bound_projection_conjugates_the_born`, H; `color/tests/counterterms.rs`, B | H, B | which flow is which (row 8 sees it) | Born not conjugated |
| 6b Counterterm diagrams | `counterterm/tests.rs`: `rational_and_ultraviolet_parts_are_madloops`, `every_banked_counterterm_is_evaluated`, `the_ultraviolet_poles_of_the_three_gluon_vertex_cancel` | B | `½δZ` of an external leg, which is zero for massless content | group count; `λ_HV` |
| 7 Provider | `amplitude/tests/renormalised.rs`: `the_provider_agrees_with_the_quark_form_factor`, `the_renormalised_poles_are_the_insertion_operators`, `an_inaccurate_answer_is_not_a_number`; `tests/nlo_loop_provider.rs`: `the_engine_gives_the_analytic_virtual_at_the_points_of_the_two_jet_rate` | B | a finite error outside the analytic class that respects the Ward identity | Born ratio; accuracy cut; counterterm size |
| 8 Provider against MadLoop | `amplitude/tests/renormalised.rs`: `every_helicity_is_madloops` | B | what MadLoop and the engine share: `loop_sm`'s counterterm files | nine of the 15 mutants |

## What the oracles cannot see

- **What the engine shares with MadLoop**: the counterterm files of `loop_sm`. The
  analytic provider and the Ward identity test them independently, in part.
- **An imaginary part, a phase shared with the Born, a configuration without a Born**, in
  the MadLoop comparison. The poles per flow and the Ward identity see those.
- **The ghost box** passes the summed poles when dropped. The poles per flow and the Ward
  identity catch it, and the finite parts against MadLoop.
- **Terms that massless content makes zero**: a second `½δZ`, and `μR²` for `μR` in the
  counterterms, are surviving mutants.
- **The number of flavours** cancels from the bare single pole except on `g g > g g` and
  the four-quark processes, the only ones that test the size of the quark loops.
- **An unpaired axial triangle**: a massless `b` without its `t`.
- **In the integrand**, any loop but a vertex correction on a quark line.
- **`D_0` with masses or four off-shell legs** in the tensor tables: taken from the tables
  themselves, and refused by the engine.

## Decisions

- **The licence of `polylog` is the one decision a person made**: the owner chose on
  2026-12-31 to keep the LGPL-3.0-only crate and carry its notice
  ([licensing](../../tooling/licensing.md)).
- [E1](decisions/E1-in-tree-tensor-integrals.md) (integrals in tree, existing libraries as
  oracles) held as written. It is the manager's, at `draft`, as is the design; no person
  has reviewed either. The unstable fraction does not trigger its reopening clause: no
  flat point of the eight processes is lost to the cut.

Sessions decided, equally unreviewed:

- **An unstable point** is a typed error on the engine's method and `NaN` through the
  trait (P1), which now states a rounding bound beside it (W1). The pole assertion of the
  NLO integrand accepts 1e-10 or that bound (W1).
- **An inaccurate integral stays in the sum with its bound**; the cut acts on the sum (P1,
  after L4).
- **The provider refuses any model but its own `LoopModel`'s** (P1, after U1).
- **No threads inside a point** (F1).
- **No CLI option.** W1 left a design and what it depends on.

## Corrections to the plan

- `loop_sm` has no `UVtree` vertex: its coupling renormalisation is of type `UV` and
  attaches to loops (C1).
- The bare poles differ from `−⟨I⟩` by `n γ_g/ε`, not `n β₀/ε`; `γ_g = β₀/2` (P1).
- `−2 C_F` is what the rational terms add to the interference; to the amplitude it is
  `−C_F` (C1).
- The interned Standard Model cannot carry the counterterms: they name Lorentz structures
  only `loop_sm` has (U1).
- Two- and three-parton processes cannot show whether heavy-quark loops are absent; their
  counterterms cancel. The ultraviolet part of `g g > g g` and four-quark processes can
  (R2).
- `r2_finite` and `loop_finite` are not gauge invariant one by one (R2).
- COLLIER's own error estimate does not bound its error (R1).
- A small Gram determinant is not the only place digits go: the worst tensor coefficient
  is at an ordinary one (L3).
- Of the numerator walk's first cost, 90% was allocation, not vertex evaluation (F1).
- The planned separate comparison session, V1, was dropped: P1 enforced the comparison.

## Backlog

The sprint claimed no items: [sprint.md](sprint.md) lists none and no brief closes one.
Kept and rewritten:
[loop-level-ufo-models-unsupported](../../backlog/feature/loop-level-ufo-models-unsupported.md); its
condition asks for a process card gated against aMC@NLO, and the loader is a library path.

Filed:

- **Features:**
  [the loop model is not bundled](../../backlog/feature/loop-model-not-bundled.md),
  [no command uses the engine](../../backlog/feature/cli-cannot-use-the-loop-engine.md),
  [massive quark loops](../../backlog/feature/one-loop-massive-quark-loops-missing.md),
  five propagators (closed since by the
  [fxfx-drell-yan](../fxfx-drell-yan/sprint.md) sprint).
- **Validation:**
  [axial anomaly of a massless b](../../backlog/validation/one-loop-massless-b-axial-anomaly-undetected.md),
  [no per-diagram MadLoop oracle](../../backlog/validation/one-loop-no-per-diagram-madloop-oracle.md),
  [finite parts without a reference](../../backlog/validation/one-loop-finite-parts-without-reference.md),
  [content beyond the Standard Model](../../backlog/validation/one-loop-code-unexercised-beyond-the-sm.md),
  [tests without a mutant](../../backlog/validation/one-loop-tests-without-a-mutant.md).
- **Performance:**
  [the loose error bound](../../backlog/performance/one-loop-error-bound-loose.md),
  [no higher-precision rescue](../../backlog/performance/one-loop-reduction-has-no-higher-precision-rescue.md),
  [repeated work per point](../../backlog/performance/one-loop-point-repeats-work.md).
- **Hygiene:**
  [the version in the polylog notice](../../backlog/hygiene/polylog-notice-version-unchecked.md),
  [duplicated test constants](../../backlog/hygiene/one-loop-test-duplicates.md).

Noted on existing items:
[points without a virtual](../../backlog/feature/virtual-trait-has-no-accuracy-channel.md),
[an external provider](../../backlog/feature/external-one-loop-provider-not-connected.md),
[electroweak corrections](../../backlog/feature/nlo-electroweak-corrections-missing.md),
[coloured final states at proton beams](../../backlog/feature/nlo-coloured-final-states-at-proton-beams-refused.md),
[jet definition](../../backlog/feature/nlo-jet-definition-missing.md),
[gluon Born constants](../../backlog/validation/nlo-gluon-born-constants-not-closed.md),
[gated test code in CI](../../backlog/hygiene/feature-gated-test-code-not-compiled-in-ci.md),
[rustdoc warnings](../../backlog/hygiene/rustdoc-warnings-ungated.md).

## Measurements

[Integrals](../../validation/one-loop-integrals-against-collier.md),
[amplitudes](../../validation/one-loop-amplitudes-against-madloop.md),
[the engine in the NLO integrand](../../validation/one-loop-virtual-in-the-nlo-integrand.md),
[time per point](../../performance/one-loop-time-per-point.md).
