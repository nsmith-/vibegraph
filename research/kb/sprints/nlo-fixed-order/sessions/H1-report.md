---
type: Session Report
title: "H1 report: hygiene review of the NLO sprint"
description: "Shared quantities said once, interface narrowed, 44 s of single-test cost removed; every oracle row 1–10 has a test that a mutation breaks. No physics fault found."
status: draft
tags: [nlo, hygiene, testing, report, sprint-nlo-fixed-order]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: brief, resource: "H1.md", title: "H1 brief"}
  - {id: design, resource: "../../../pipeline/nlo-subtraction-design.md", title: "Fixed-order NLO QCD by Catani–Seymour dipole subtraction"}
  - {id: commit, resource: "https://github.com/nsmith-/vibegraph/tree/claude/nlo-H1", title: "branch claude/nlo-H1: 5e0f6975, ecbf9ce3, 23d496a7, ce0918a8"}
---
Reviewed at `7646d5cf`. The findings F1–F13 were written down before the first
edit; F14–F17 came up while fixing them. No physics fault was found, no file was
moved or renamed, and nothing under `oneloop/` was touched.

## Findings

Points: 1 maintainability, 2 non-vacuity, 3 visibility, 4 abstraction. Paths are
under `vibegraph-lib/src/` unless they say otherwise. "Checked" means a run or a
reading of both places; "suspected" would be marked, and none is.

| id | point | where | finding | disposition |
|---|---|---|---|---|
| F1 | 4 | `nlo/subtraction.rs`, `nlo/insertion/kernels.rs` | the Casimir of an initial-state emitter and the ratio of colour averages were written in both | fixed; mutants 8, 9, 10 |
| F2 | 1 | `nlo/integrand/{mod,proton}.rs` | `(2π)^{4−3n}` twice | fixed; mutant 13 |
| F3 | 1 | `nlo/subtraction.rs`, `nlo/integrand/{process,observable,proton}.rs` | a parton's mass and "is it coloured" looked up in five places, some taking an unknown particle as massless | fixed; mutants 20, 21. `proton.rs::mass_of` still falls back to zero, after the expansion has refused such a particle |
| F4 | 1 | `nlo/subtraction.rs`, `nlo/integrand/process.rs` | the gluon's code twice | fixed |
| F5 | 1 | `nlo/integrand/process.rs::massless_quarks` | `n_f` is counted once in production | nothing to do |
| F6 | 1 | several | unreflowed doc comments | fixed |
| F7 | 1 | `vibegraph-cli/src/main.rs:144`, `nlo/integrand/proton.rs` | two broken doc links: `[QCD]` in the help text, `BornSubprocess::collinear` | fixed; `docs/src/cli/reference.md` follows the help |
| F8 | 3 | `nlo/` | kernels, kinematics, distributions and bound evaluators were public with no user outside the crate | narrowed to `pub(crate)`; what only tests use is `#[cfg(test)]`; two unused accessors removed |
| F9 | 1 | `nlo/integrand/proton.rs` | `usize::MAX` stood for "no Born" in a real channel | fixed: it holds the Born its dipoles reduce to |
| F10 | 1 | `nlo/integrand/run_card.rs`, `vibegraph-cli/src/integrate/nlo.rs` | run-card conditions have one list, which the CLI calls; its own refusals are about beams and options | nothing to do |
| F11 | 4 | correlation tests, `nlo/dipole_cut_tests.rs` | a boost copied three times; the seed mean and scatter written by hand | fixed: `tests/common`, `LorentzVector::boost`, `Sweep`. `tests/polarization_frame.rs` and `pairing.rs` have older copies: left |
| F12 | 1 | `vibegraph-cli/src/integrate/nlo.rs::run`, `ProtonNlo::with_observables` | long functions | left: each is one linear sequence, and splitting it would only pass its locals around |
| F13 | 2 | `nlo/integrand/tests.rs`, `nlo/dipole_cut_tests.rs` | `the_technical_cut_is_immaterial` gave no measurement for its bounds | fixed: the measured shifts are stated (`+1.0e-3`, `+5e-5`, `−4.4e-2` of the real part at cuts `1e-11`, `1e-7`, `1e-2`) |
| F14 | 2 | `nlo/integrand/emission_map.rs`, `nlo/dipole/kinematics.rs` | the phase-space weight that `weights_factorise_the_phase_space` tests was not the one the final-state channel used, which had its own expression | fixed: one `FinalFinalEmission::volume`; mutant 1 now breaks both layers |
| F15 | 2 | `nlo/integrand/tests.rs::by_hand` | compiled the amplitude again at every point, about 2,400 times | fixed: `ByHand` compiles once for each channel |
| F16 | 2 | `nlo/dipole_cut_tests.rs::restricting_the_dipoles_moves_nothing` | 35 s | budget cut, see below |
| F17 | 2 | `nlo/integrand/proton.rs` | which Born map samples a real channel is seen by no test (mutant 24) | left: the map's density is divided out, so it changes the variance and not the value; every Drell–Yan Born has the same resonance |

No comment in the sprint's code, tests or generators names a session, the sprint
or the plan. `C_F`, `C_A` and `T_R` are defined once.

### Statistical tests with a weaker reading

Left as they are, and to be read with this in mind:

- `restricting_the_dipoles_moves_nothing` prints its seed χ² and does not assert it.
- `a_colourless_process_has_its_leading_order_rate` and
  `emission_channels_sample_the_whole_phase_space` use one seed.

## Test cost

Alone on this 4-core machine, workspace profile:

| test | before | after |
|---|---|---|
| `restricting_the_dipoles_moves_nothing` | 35.1 s | 9.8 s |
| `proton::tests::real_points_are_the_subtracted_matrix_element` | 11.6 s | 0.09 s |

No other NLO test took more than 3.4 s alone. The first is 11.4 s inside the
full parallel run.

`restricting_the_dipoles_moves_nothing` runs 10,000 points a seed, 40,000 before.
Its 36 readings then have a median error of 1.7% of the term and a worst of 4.3%
(2.1% before), under the unchanged assertion of 5%; the largest pull is 1.7. The
cost is sensitivity: a change of a term below about four errors passes. The five
`α` mutants (15–19) are all caught at the new budget; they were not run at the
old one. `restricting_the_dipoles_moves_nothing_at_high_statistics` keeps the finer reading,
ignored by default.

## Numbers that changed

Printed NLO numbers of the workspace run against `7646d5cf`: 12 tests print, 11
are identical, and `restricting_the_dipoles_moves_nothing` differs by its budget.
The comparison covers printed digits only.

## Mutations

All in one build in a scratch worktree, switched by an environment variable, over
the `nlo::` and colour/spin-correlation tests and `madloop_poles`. The unmutated
control passes. The edited tree only: the old tests were not run against them.

| # | change | caught by (tests failing, with an example) |
|---|---|---|
| 1 | final–final phase-space volume loses `1−y` | 6, `weights_factorise_the_phase_space` |
| 2 | mapped spectator recoil off by 0.1% | 6, `mapped_points_are_on_shell_and_conserve_momentum` |
| 3 | `g → gg` initial kernel, constant term | 8, `initial_state_kernels_have_the_altarelli_parisi_limit` |
| 4 | `g → q q̄` initial kernel, `x(1−x)` term | 9, `z_production_matches_the_coefficient_functions` |
| 5 | first colour-correlation matrix doubled | 35, `matrices_match_explicit_generators` |
| 6 | gluon helicity pair exchanged in `B(q)` | 6, `contracted_flows_are_the_amplitude_with_q_for_polarisation` |
| 7 | sign of the `g → gg` spin correlation | 8, `gluon_kernels_match_the_printed_tensors` |
| 8, 9 | colour-average ratio set to 1; inverted | 11 each, `collinear_limits_need_the_colour_average_ratio` |
| 10 | Casimir of the incoming parton, not the emitter | 7, `quark_emitters_cancel_every_limit` |
| 11 | quark `K` constant `7/2 → 3` | 13, `kernels_match_the_printed_forms` |
| 12 | virtual constant `−8 → −7` | 12, `poles_and_finite_parts_are_madloops` |
| 13 | power of `2π` | 10, `two_jet_rate_matches_each_closed_form` |
| 14 | `μF` of the two beams exchanged | 3, `real_points_are_the_subtracted_matrix_element` |
| 15 | `γ` term of `I(α)`, sign | 4, `one_parameter_gives_the_printed_operators` |
| 16 | regular term of the initial–final `K(α)` dropped | 3, `integrated_terms_are_the_kernels_over_the_removed_region` |
| 17 | `γ` term of the final–initial `K(α)` dropped | 3, the same |
| 18 | initial–final dipoles cut on twice their variable | 2, `restricting_the_dipoles_moves_nothing` |
| 19 | colour ratio missing from an initial–final `K(α)` | 2, the same |
| 20 | every parton massless | 5, `unsupported_subprocesses_are_refused` |
| 21 | quarks taken as colourless | 16, `proton_beams_expand_over_flavours_and_orderings` |
| 22 | boundary value of the restricted convolution dropped | 1, `z_production_does_not_depend_on_the_dipole_cut` |
| 23 | sign of the `P` operator | 7, `drell_yan_coefficient_functions_close` |
| 24 | real channels sampled with the first Born's map | none: equivalent for the value, F17 |

The banked `the_z_window_agrees` fails under both mutants tried on it, 8 and 23
(`q q̄` off by 9.0σ under 23; under 8 the error cap trips before a comparison).

## Oracle coverage

Every row has a test, and at least one mutation breaks it. "Passed" is this
session's gate run. Unit tests are named by module under `vibegraph-lib/src/`.

| row | tests | layer | result | cannot see |
|---|---|---|---|---|
| 1 momentum maps | `nlo/dipole/kinematics.rs`, 10 tests: `mapped_points_are_on_shell_and_conserve_momentum`, `map_undoes_the_inverse_up_to_the_limits`, `soft_limits_…`, `collinear_limits_…`, `weights_factorise_the_phase_space`, … | hermetic | passed | normalisation of the kernels |
| 2 kernels | `nlo/dipole/kernels.rs`, 7 tests: `final_state_kernels_…` and `initial_state_kernels_have_the_altarelli_parisi_limit`, `dipole_pairs_have_the_eikonal_limit`, `gluon_kernels_match_the_printed_tensors`, `…_integrate_to_the_closed_forms`, … | hermetic | passed | colour factors, ratio of colour averages |
| 3 `B_ik` | `helas/color/correlate_tests.rs`: `matrices_match_explicit_generators`, `matrices_conserve_colour_exactly`, …; `tests/color_correlations.rs`, 8 tests | hermetic | passed | an error common to `B` and `B_ik` |
| 4 `B(q)` | `helas/eval/spin_correlation_tests.rs`: `contracted_flows_are_the_amplitude_with_q_for_polarisation`, …; `tests/spin_correlations.rs`, 7 tests | hermetic | passed | an error common to `B` and `B(q)` |
| 5 `R − ΣD` | `nlo/subtraction/tests.rs`: `quark_emitters_…` and `gluon_emitters_cancel_every_limit`, `no_singular_limit_is_uncovered`, `every_dipole_is_needed`, `gluon_splittings_cancel_at_every_azimuth`, … | hermetic | passed | terms finite in every limit |
| 6 `I`, `K`, `P` | `nlo/insertion/tests.rs`: `kernels_match_the_printed_forms`, `kernels_follow_from_the_integrated_dipole`, `drell_yan_…` and `deep_inelastic_coefficient_functions_close`, `the_factorisation_scale_undoes_the_evolution`, … | hermetic | passed | finite constants of a gluon Born against a physical rate |
| 7 virtual | `nlo/virtuals/tests.rs`: `form_factor_is_the_printed_one`, `poles_cancel_the_insertion_operator`, `crossing_continues_the_form_factor`, `two_jet_rate_is_one_plus_alpha_s_over_pi`; `tests/madloop_poles.rs::poles_and_finite_parts_are_madloops` | hermetic | passed | processes outside the quark-line class |
| 8 no hadron | `nlo/integrand/tests.rs`: `two_jet_rate_matches_each_closed_form`, `two_jet_rate_does_not_move_with_the_budget`, `the_technical_cut_is_immaterial`, `real_emission_points_are_the_subtracted_matrix_element`; `vibegraph-cli/tests/cli_nlo.rs::two_jets_from_the_committed_cards_give_the_closed_form_ratio` | hermetic | passed | every initial-state term |
| 9 hadrons | `tests/validate_nlo_drell_yan.rs`: `the_z_window_agrees`, `the_z_window_agrees_at_a_larger_budget`, `a_window_above_the_z_agrees`, `the_scale_dependence_agrees` | banked | passed | `μR` and `μF` exchanged, lepton cuts, dipoles between incoming and outgoing partons |
| 9, companions | `nlo/integrand/proton/tests.rs`: `z_production_matches_the_coefficient_functions`, `real_points_are_the_subtracted_matrix_element`, `the_factorisation_scale_undoes_the_evolution_of_the_densities`, … | hermetic | passed | lepton cuts against another code |
| 10 `α` | `nlo/dipole_cut_tests.rs`: `integrated_terms_are_the_kernels_over_the_removed_region`, `one_parameter_gives_the_printed_operators`, `restricting_the_dipoles_moves_nothing`, `two_jet_rate_does_not_depend_on_the_cut`; `proton::tests::z_production_does_not_depend_on_the_dipole_cut` | hermetic | passed | everything without `α`; a term's error below about 7% (median) |

Beyond the rows: `vibegraph-cli/tests/validate_nlo_amcatnlo.rs`, five aMC@NLO
rows, and `cli_nlo_proton.rs`, a one-seed smoke, both banked, both passed.

## Public interface that only tests use

`NloProcess`, the two integrands, `NloCrossSection`, their errors and the run-card
readers are what the CLI uses. Still public with no user but tests:
`set_dipole_cut` with `DipoleCut`, `Configuration` and `InvalidDipoleCut`,
`set_technical_cut`, `with_observables` with `Observable`, `born_kinematics`,
`ColorCorrelations::n_flows`. The first three groups are the knobs a user of the
library would turn, with the types their signatures name; `born_kinematics` and
`n_flows` could go.

## Gate

Workspace profile, on the tree of `23d496a7`. `ce0918a8` changes one test's comment; format
and default clippy were run again on it.

| command | result |
|---|---|
| `cargo fmt --all --check` | clean |
| `cargo clippy --workspace --all-targets -- -D warnings`, also with `--all-features` | clean |
| `cargo test --workspace --no-fail-fast` | 2731 passed, 0 failed, 36 ignored; the same tests as at `7646d5cf` |
| the same, `amplitude_oracle`, `coupling_oracle`, `validate_madgraph_diagrams`, `--doc` | passed |
| `validate_nlo_drell_yan` (`extended-validation`) | 4 passed, 1 ignored, 150 s |
| `cli_nlo_proton` | 1 passed, 2.3 s |
| `validate_nlo_amcatnlo` | 5 passed, 87 s |
| `cargo doc --workspace --no-deps`, with and without private items | no warning left in the sprint's files; the remaining ones are older or in `oneloop/mod.rs` |
| `python3 scripts/kb.py lint` | 0 errors |

The workspace run carried `--report-time`, which three targets with their own
harness and the doctests refuse, so that command exited 101 without running them.
They were run without the flag, in the second line. They were not run at
`7646d5cf`. `pixi run validate` was not run.

## Method

Reading the whole diff found most of the list; a script listing public items with
no user outside their file gave F8; per-test timing gave F15 and F16; following
which function each phase-space test calls gave F14; mutation gave F17; `cargo
doc` gave F7.

## Found

- No reference has `μR ≠ μF`, or cuts on the leptons.
- No gluon Born is compared with a physical rate, so `K_g`, `K̄^{gg}` and `K̃^{gg}`
  rest on the printed forms and on their derivation from the dipoles.
- `.agents/skills/extended-validation/` does not name the NLO tests in its map
  from a change to its gates.
- The error quoted on `K` for the `W` row is about a quarter small at 400,000 × 6
  points, from the sprint's own measurement; not measured again here.
- One-loop tests over 10 s in the full parallel run, for the other sprint:
  `the_renormalised_poles_are_the_insertion_operators` 37 s,
  `every_helicity_is_madloops` 23 s, `every_flow_has_the_poles_of_the_colour_charges`
  18 s, `the_interference_has_the_poles_of_the_insertion_operator` 15 s,
  `the_poles_are_madloops` 10 s.

## Deviations

- One commit carries the production changes and the test changes: the tests name
  the narrowed interface.
- The brief's worktree and branch names were replaced by the dispatch's.

## For downstream sessions

- `nlo::dipole::{kernels, kinematics}` and `nlo::insertion::{kernels,
  distribution, restriction}` are `pub(crate)`. `oneloop/` compiles unchanged; an
  integration test under `vibegraph-lib/tests/` can no longer import them.
- `InitialInitialReal` has no `p_b` (it is the spectator passed in), and
  `FinalFinalReal` has no `weight` (use `FinalFinalEmission::volume`).
- `by_hand(…)` in the integrand tests is `ByHand::new(…)` and `.eval(momenta)`.
