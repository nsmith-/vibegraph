---
type: Session Report
title: "H1 report: hygiene of the one-loop engine"
description: "The hermetic layer green again, NaN-blind tests made to fail, the public surface narrowed, and each oracle row of the design mapped to its tests with a mutation."
status: draft
tags: [nlo, one-loop, hygiene, testing, mutation-testing]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: brief, resource: "H1.md", title: "H1 brief"}
  - {id: design, resource: "../../../pipeline/one-loop-engine-design.md", title: "one-loop engine design"}
  - {id: hermetic, resource: "https://github.com/nsmith-/vibegraph/commit/43408ed", title: "test(oneloop): keep the library tests that read loop_sm out of the hermetic layer"}
  - {id: refactor, resource: "https://github.com/nsmith-/vibegraph/commit/60f59d7", title: "refactor(oneloop): narrow the engine's surface and share its tests' helpers"}
  - {id: slots, resource: "https://github.com/nsmith-/vibegraph/commit/461081c", title: "test(oneloop): a counterterm vertex takes exactly the trees of the loop"}
---

Branch `claude/one-loop-H1`, forked at `c78eff6`. Brief: [H1](H1.md). No production value
changes. Paths are under `vibegraph-lib/src/oneloop/` unless they say otherwise.

# Findings

H0 to H14 were written before any edit but the hermetic fix; the last column is what became of each. H15 and H16 were found during the work.

| id | where | finding and evidence | disposition |
|---|---|---|---|
| H0 | five modules | 62 library tests read `loop_sm` with no feature gate; bare worktree at `c78eff6`: 2837 passed, 62 failed | fixed, `43408ed` |
| H1 | all test files of the engine, `tests/nlo_loop_provider.rs`, `tests/common/loop_provider.rs` | `worst = worst.max(x)` then `assert!(worst < tol)`: `f64::max` drops a `NaN`, so a `NaN` can pass | fixed: `testing::worst_of`, and `worse` for the integration tests |
| H2 | `tensor/mod.rs`, `magnitude` | the same in production: a `NaN` finite part beside finite poles has a finite `Estimate::error` | fixed, with a test |
| H3 | two box tests of `scalar/tests.rs`, `the_opened_loop_is_the_tree_evaluators_amplitude` | 10 to 11 s each | **left**: that was under load. Alone they take 2.4, 1.8 and 2.1 s. See Method |
| H4 | all modules | items `pub` with no user outside the crate | fixed: `color`, `counterterm`, `diagrams`, `numerator` are `pub(crate)`; their error types and `LoopContent` are re-exported |
| H5 | `amplitude/{mod,renormalised}.rs` | the per-flow, per-helicity and per-diagram entry points do not say what they cost | documented. They already share `interference`'s machinery |
| H6 | `color::fill_slots`, `counterterm/graph.rs` `matched` | one algorithm twice | merged |
| H7 | `numerator/tests.rs` | restates `C_A`, `C_F`, `T_R` of `nlo::dipole::kernels` | merged |
| H8 | tests of `color`, `numerator`, `diagrams` | the nine census processes and their Born loader three times | merged into `testing` |
| H9 | `ufo::loop_model::LoopContent`, `diagrams::LoopContent` | two types of one name | the first is `LoopSpecies` |
| H10 | `mod.rs:13` | `cargo doc` warning | fixed |
| H11 | `amplitude/renormalised.rs` | `interference_and_born` and `LoopAmplitude::interference` each evaluate the Born flows | left: performance. In Found |
| H12 | `Laurent`, `nlo`'s `LaurentCoefficients` | complex and real series, with one conversion, `LoopAmplitude::normalised` | left |
| H13 | `LoopWalk::compile`, `CountertermDiagram::new`, `StepTable::new` | about 100 lines each, one pass over the vertices | left |
| H14 | comments | no session, sprint, plan or history reference (`grep`) | none |
| H15 | tests of `scalar`, `tensor` | `permutations` and `gauss_legendre` twice, by two algorithms | merged into `testing` |
| H16 | `fill_slots` | no test noticed that a vertex with fewer legs than the loop has trees was accepted; the coupling orders hide it in `loop_sm` | test added, `461081c` |

Also removed: accessors only tests called (`ColorProjection::n_flows`, `LoopDiagram::coupling_orders`,
`evaluate_altered` beside `evaluate`, and others), and the second numerator path. The numerator of
one diagram by itself (`LoopWalk::evaluate`) was `pub` but no part of the amplitude; it is the
reference `sum` is compared with, and is now test code in `numerator/single.rs`.

The prefactor `1/(16π²)` has one definition, `numerator::LOOP_PREFACTOR`.

# What the hermetic layer covers

| Module | Hermetic | Behind `extended-validation` |
|---|---|---|
| `scalar`, `tensor` | everything, and the COLLIER tables | nothing |
| `diagrams` | everything over the built-in model, MadLoop's counts included | the same counts over `loop_sm` |
| `numerator` | everything | nothing |
| `color` | loop colour, 8 tests | counterterm colour, 6 |
| `amplitude`, bare | 10, and one ignored | nothing |
| `amplitude`, renormalised, and the provider | **nothing** | 8, and two ignored |
| `counterterm` | **nothing** | 13 |
| `ufo::loop_model` | refusal of a tree-level model, series expansion, and, new, reading, selecting and refusing counterterms written in the test | 17 on `loop_sm` |

Of the 62 failing tests 18 are hermetic now (10 of the bare amplitude, 7 of colour, 1 of the loader)
and 44 are behind the feature (13 counterterm, 5 colour, 8 amplitude, 1 diagrams, 17 loop model). The
ghost loop's colour runs in both: the two models list the ghosts of their vertex in opposite order.

# Mutations

Each mutant was built in a separate worktree and run against the engine's library tests and
`oneloop_scalar_reference`, `oneloop_tensor_reference`, `nlo_loop_provider`, all with the feature.

| Mutant | Tests that fail |
|---|---|
| `π²` of the massless box × 0.999 | 9: `boxes_match_the_six_dimensional_box`, `closed_forms_match_collier`, `every_helicity_is_madloops`, … |
| a weight `−2` of the tensor recursion → `−2.001` | 38 |
| `magnitude` with `f64::max` | 1: `a_value_that_is_no_number_has_no_error_bound` |
| finite part of `C_0` → `NaN` | 37. **At `43408ed`: 36** |
| a counterterm group counts once, not per content | 5, one of them hermetic: `counterterms_are_read_from_their_text` |
| `λ_HV = 0` for 't Hooft–Veltman | 16 |
| ghost loops dropped | 24 |
| ghost loops without their `−1` | 14 |
| fermion pairing sign dropped | 20 |
| symmetry factor dropped | 14 |
| Born not conjugated in the projection | 11 |
| counterterms × 1.001 | 6 |
| provider ignores the Born it is given | 2 |
| provider ignores its accuracy cut | 2 |
| `fill_slots` accepts too few slots | **0**; with the new test 1 (H16) |

The `NaN` row measures H1: for this mutant the old tests were blind in one place,
`divergent_triangles_are_the_integral_above_four_dimensions`. The rest of the change is a guard, not
a repair of tests that were passing wrongly.

**Tests the table above left standing.** The engine and the loop model have 145 library tests, and 70 of
them failed under none of these mutants. Further ones were built several at a time, each aimed at a test
of its own (the library tests only):

| Mutant | Test aimed at, which fails |
|---|---|
| `times_analytic`: `ε²` term × 1.5 | `an_analytic_factor_moves_poles_into_the_constant` |
| `forbidding` does nothing | `a_forbidden_particle_is_on_no_line` |
| a subtracted series is added | `a_linear_value_expands_order_by_order` |
| `worst_of` with `f64::max` | `the_worst_of_some_numbers_is_nan_if_one_is` |
| an unknown vertex type loses its name | `an_unknown_vertex_type_is_kept_by_name` |
| tensor expansion in `ε` × 1.01 | `light_like_bubbles_match_feynman_parameter_integration` |
| a product of two counterterm parameters is expanded | `a_value_not_linear_in_the_counterterm_parameters_is_refused` |
| an empty `loop_particles` has no group content | `a_counterterm_tied_to_no_species_is_always_present` |
| a scale below zero is taken | `evaluation_refuses_inputs_it_has_no_value_for` |
| quadrature weights × 1.001 | `quadrature_integrates_polynomials` |
| five propagators are let through | `what_the_integrals_do_not_cover_is_refused_by_name` |
| a triangle dropped for a leptonic Born | `the_census_of_colourless_borns_is_a_second_enumerations` |
| a massive open line named as not allowed | `a_massive_quark_on_an_open_line_through_the_loop_is_refused` |
| the tree's running coupling ignored | `counterterms_follow_the_running_coupling` |
| an undefined parameter name accepted | `content_without_a_reading_is_refused` |
| a closed strange loop kept | `excluding_two_quarks_removes_exactly_their_closed_loops` |
| a Born without diagrams accepted | `a_subprocess_without_born_diagrams_is_refused` |
| a tree-level model fails on the missing file | `a_tree_level_model_is_refused_as_such` |
| bubble: logarithms and pole × 1.001 | `bubble_matches_its_feynman_integral`, `bubble_on_its_threshold`, `imaginary_parts_follow_the_feynman_prescription` |
| dilogarithm: `½ ln²` × 1.001 | `the_continuation_is_the_integral_along_the_path`, `boxes_are_smooth_where_the_prefactor_vanishes` |
| pairing sign always `+1` in the diagram | `the_pairing_sign_is_that_of_the_born_with_the_same_lines` |
| a quark loop without a QCD vertex kept | `a_quark_loop_without_a_qcd_vertex_is_electroweak` |
| a singular first propagator ends the search | `a_singular_choice_is_passed_over` |
| refusals with another variant or text | `other_loop_lines_are_refused`, `unsupported_configurations_are_refused`, `a_counterterm_of_an_unknown_name_is_refused` |

One mutant was too coarse: refusing the gluon's PDG code stops `loop_sm` from loading, so every test on that
model failed, which shows little. I count none of those.

**Finding: 28 tests have no mutant from this session**, besides three ignored measurements. Most are named
in the report of the session that wrote them, several with a mutant there; I did not repeat those. No row of
the oracle table rests on one of them alone. They are: `amplitude::other_subprocesses_are_refused`, `amplitude::renormalised::the_provider_refuses_with_the_reason`, `color::colour_outside_the_algebra_is_refused`, `color::counterterms::every_type_of_counterterm_follows_its_rule`, `color::counterterms::like_legs_fill_the_slots_in_ascending_order`, `counterterm::exchanging_like_gluons_flips_colour_and_structure_together`, `counterterm::other_schemes_and_structures_are_refused`, `diagrams::electroweak_loops_are_left_out_and_counted`, `diagrams::every_diagram_closes`, `numerator::a_single_legs_invariant_is_its_mass_squared`, `numerator::other_structures_are_refused`, `numerator::sum::equal_steps_are_taken_once`, `scalar::dilog::the_dependency_has_the_known_values`, `scalar::poles_have_their_closed_forms`, `scalar::segment_mean_is_a_divided_difference`, `scalar::tadpole_follows_from_the_bubble`, `tensor::double_poles_are_soft_limits_of_the_numerator`, `tensor::integrals_without_a_reduction_are_errors`, `tensor::rotation::errors_name_the_propagators_as_given`, `tensor::rotation::every_choice_keeps_the_invariants_exact`, `tensor::rotation::the_error_bound_covers_the_rounding_of_the_shift`, `tensor::rotation::the_shifted_numerator_is_the_same_function`, `tensor::scaleless_integrals_vanish`, `loop_sm::a_loop_content_names_particles_by_code_or_variable`, `loop_sm::counterterm_structures_fit_their_legs`, `loop_sm::massive_quark_constants_run_with_the_renormalisation_scale`, `loop_sm::the_census_of_loop_sm_matches_its_text`, `loop_sm::the_four_gluon_counterterm_is_twice_the_couplings`.

# Oracle coverage

"H" is the hermetic layer, "B" the one behind `extended-validation`. Every test passed in the gate
below. The mutant is one of the table above.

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

No row is without a test. Rows 7, 8 and the finite part of 6 have no hermetic test (see Found 1).

# Method

- **Slow tests (H3).** The cost of the box quadrature goes with the cube of its range and exponent.
  Measured alone on four cores:

  | Range, exponent | Worst error | Time |
  |---|---|---|
  | 28, 26 (as is; tolerance 1e-8) | 9.5e-10 | 2.4 s |
  | 28, 20 | 3.3e-7 | 1.1 s |
  | 20, 20 | 4.3e-7 | 0.4 s |
  | 16, 16 | 1.7e-5 | 0.2 s |

  Two seconds do not pay for three digits of the only hermetic finite check of every channel. Beside
  the Landau singularity a smaller range costs the result: 2.4e-5 becomes 1.8e-3, over its tolerance.
- **Deviations did not move.** The printed output of the library tests and the three reference
  binaries at `43408ed` and at the end was compared line by line. The COLLIER tables are identical and
  the MadLoop lines too. The tensor tests' errors against *quadrature* moved at rounding level, because
  they now use the scalar tests' nodes; the engine's bounds beside them did not. The provider's
  percentiles differ between two runs of one binary (the integration's threads).
- **The dead-code lint chose what to remove.** Narrowing `pub` made the compiler name every item only
  tests used. Nothing carries `allow(dead_code)`.

# Routed: numbers for the manager

- **The loose error bound (W1's Found 2).** From the existing near-beam test, which prints error, bound
  and their ratio: for heights 0.1 to 1e-4 of the vanishing Gram determinant, 14 points a rank, the bound exceeds the error by 7
  to 67 at rank 1, 37 to 3.6e3 at rank 2, 1e2 to 6.7e4 at rank 3 and 2e2 to 4.2e5 at rank 4. It grows with the
  rank, with no trend in the determinant that I can see. W1's 1e6, on the poles of a whole amplitude, is a
  little beyond the worst of these. The bound held everywhere: it costs points, not correctness.

# Gate

At `461081c`, rustc 1.100.0, four cores, the two test legs side by side with two threads each.

| Command | Result |
|---|---|
| `cargo fmt --all --check` | clean |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | clean |
| the same for `-p vibegraph-lib` and `-p vibegraph` with `--features extended-validation`, and `--workspace --all-features` | clean |
| bare worktree, submodule empty: `cargo test --locked --workspace --no-fail-fast` | **2861 passed, 0 failed, 37 ignored**, exit 0 (`c78eff6`: 2837 passed, 62 failed, 39 ignored) |
| submodule present: `cargo test --locked --workspace --no-fail-fast --features vibegraph-lib/extended-validation` | 2960 passed, **80 failed**, 119 ignored; the 80 are below |
| `python3 scripts/kb.py lint` | 0 errors, 11 warnings, none in this sprint |
| `cargo doc -p vibegraph-lib --no-deps --document-private-items` | 21 warnings, none from the engine or the loop model (they pre-exist: `vegas`, `budget`, `coupling`, `lhef`, `pdf`, `phasespace`) |

The second leg runs 259 tests by name that the first does not, 70 of them library tests; every
engine and loop-model test and all of `nlo_loop_provider` passed.

**The 80 failures** are 79 in `tests/validate_*.rs` and `reference-bundle` of `tests/color_cf_oracle.rs`; this session touched none
of these files, nor production code outside `oneloop/` and `ufo/loop_model/`. This checkout has
neither MadGraph's reference runs (`pixi run fetch-refdata`) nor the PDF sets, and `pixi` is not
installed here. All but two name a missing file or the
command that fetches it; `sigma_unequal_beams_vs_mg` says its reference is not banked, and
`a_row_the_bundle_does_not_carry_may_be_absent` wants the run directory `uux_to_mumu` to be there. I sorted the
messages, but did not run these tests with the data: that needs a machine that has it.
Of them `color_cf_oracle` matters most to the sprint: it covers `helas/color/colorize.rs`, which the sprint changed.

| File | Tests |
|---|---|
| `tests/color_cf_oracle.rs` (1) | `reference-bundle` |
| `tests/validate_alphas.rs` (2) | `banked_events_reproduce_aqcdup`, `banked_run_logs_pin_the_alpha_s_source_rule` |
| `tests/validate_hadronic.rs` (20) | `bb_fixed_shat_floor_matches_madgraphs_own`, `jj_subprocesses_are_madgraphs_own`, `madevents_scale_configuration_is_drawn_from_its_own_matrix_elements_amp2`, `pointwise_integrand_oracle`, `sigma_bb_fixed_scale_vs_mg`, `sigma_bb_iht_window_vs_mg`, `sigma_bb_qcd2_recarded_vs_mg`, `sigma_bb_recarded_vs_mg`, `sigma_default_cuts_vs_mg`, `sigma_jj_dynamical_scale_vs_mg`, `sigma_jj_ht_window_vs_mg`, `sigma_ll_scalefact2_recarded_vs_mg`, `sigma_llj_dynamical_scale_vs_mg`, `sigma_llj_fixed_scale_vs_mg`, `sigma_llj_recarded_vs_mg`, `sigma_mixed_outgoing_masses_vs_mg`, `sigma_mmll_window_vs_mg`, `sigma_ttx_half_sum_mt_vs_mg`, `sigma_unequal_beams_vs_mg`, `sigma_zj_half_sum_mt_vs_mg` |
| `tests/validate_lhef.rs` (3) | `banked_files_round_trip_byte_for_byte`, `generated_events_serialise_into_a_coherent_file`, `the_round_trip_is_sensitive_to_every_convention_sensitive_field` |
| `tests/validate_mlm_records.rs` (2) | `every_banked_mlm_event_passes_the_compiled_cuts_and_each_cut_is_named`, `the_mgrwt_record_is_madevents_on_every_banked_mlm_event` |
| `tests/validate_nlo_drell_yan.rs` (6) | `a_window_above_the_z_agrees`, `the_engine_gives_the_analytic_virtual_in_the_z_window`, `the_scale_dependence_agrees`, `the_z_window_agrees`, `the_z_window_agrees_at_a_larger_budget`, `the_z_window_agrees_with_the_engine` |
| `tests/validate_pdf_grid.rs` (20) | `above_the_alpha_s_table_lhapdf_freezes_rather_than_extrapolates`, `alpha_s_matches_lhapdf_across_the_table_and_past_both_ends`, `an_in_grid_value_lhapdf_floors_is_floored_here_too`, `edge_and_tail_interpolation_matches_lhapdf`, `extrapolation_matches_lhapdf_past_every_grid_boundary`, `info_flavors_cover_dat_flavors`, `multigrid_off_knot_interpolation_matches_lhapdf`, `multigrid_on_knot_values_match_oracle_exactly`, `multigrid_seam_interpolation_matches_lhapdf`, `multigrid_subgrid_structure_matches_oracle`, `multigrid_value_is_continuous_across_seams`, `off_knot_interpolation_matches_lhapdf`, `on_knot_interpolation_reproduces_node`, `on_knot_values_match_oracle_exactly`, `only_the_points_lhapdf_has_no_reading_for_are_refused`, `subgrid_structure_matches_oracle`, `the_branch_of_the_upper_continuation_is_the_one_the_endpoint_values_select`, `the_clamp_level_is_the_one_lhapdf_resolved`, `the_only_difference_from_madgraphs_own_value_is_the_positivity_clamp`, `the_upper_continuation_misses_lhapdf_by_one_ulp_of_its_own_conditioning` |
| `tests/validate_samples.rs` (6) | `the_gate_rejects_a_sample_from_a_different_process`, `the_higgs_pole_window_is_measured_against_madgraph`, `the_llj_parton_rows_take_a_per_event_cluster_scale`, `the_low_m_ll_region_is_binned_against_madgraph`, `the_polarized_legs_carry_only_their_restricted_helicities`, `unweighted_samples_agree_with_madgraphs_banked_ones` |
| `tests/validate_scales.rs` (10) | `banked_events_reproduce_aqcdup_from_the_computed_scale`, `banked_events_reproduce_every_printed_scale`, `banked_hadronic_runs_clear_the_factorisation_floor`, `banked_run_cards_are_accepted`, `declined_runs_decline_for_the_declared_reason`, `every_banked_run_uses_the_clustering_default`, `scalup_is_not_the_renormalisation_scale`, `scalup_is_the_factorisation_scale_on_the_diquark_rows`, `the_general_path_keeps_the_beam_crossing_population`, `the_grid_runs_need_the_grids_alpha_s_and_not_the_parameter_cards` |
| `tests/validate_sigma.rs` (5) | `a_row_the_bundle_does_not_carry_may_be_absent`, `every_bounded_channel_set_covers_its_own_fiducial_region`, `sigma_gate_matches_madgraph`, `the_configuration_draw_reaches_the_cluster_scale`, `the_grammar_rows_match_madevents_seeds` |
| `tests/validate_systematics.rs` (4) | `every_banked_weight_is_reproduced_and_the_controls_detect`, `madgraphs_default_arguments_on_the_banked_mlm_runs`, `the_cms_header_is_madgraphs_byte_for_byte`, `the_header_is_madgraphs_byte_for_byte_from_every_entry_point` |
| `tests/validate_unweighting.rs` (1) | `unweighted_sample_reproduces_the_integration_it_came_from` |

# Found

1. **Bundling the loop model** would make the 44 gated library tests hermetic, among them every finite-part oracle of the
   renormalised amplitude, and let the binary offer the engine. It takes: a serialisable `LoopModel`
   (its expressions are the tree model's `Expr`, which is; `LaurentExpr` and the types above it are not), an entry
   in `gen_sm_blob`, `MU_R` and `lhv` among the interned parameters or a second
   tree model with the ghost vertex in `loop_sm`'s order, a digest test against the submodule in the
   banked layer, and a line on `loop_sm`'s licence in `THIRD-PARTY-NOTICES`.
2. **`THIRD-PARTY-NOTICES` names polylog 2.6.0** in two places and nothing compares it with
   `Cargo.lock`; a dependency bump leaves it wrong silently.
3. **The Born flows are evaluated twice per point** by `RenormalisedAmplitude` (H11).
4. **Refusals without a test:** `CountertermError::Rooting` and `ChargedVertex` for a vertex without a
   conjugate, and `NumeratorError`'s momentum power. No vertex of the Standard Model reaches them.
5. **Duplicates outside this sprint's files:** `const N_F` in three test modules of `nlo/`, and the path
   of `loop_sm` in five places (a loader in `nlo/integrand/loop_accuracy_tests.rs` and in
   `tests/common/loop_provider.rs` cannot see a `cfg(test)` item of the engine).
6. **Nothing counts points without a value** in the NLO integrand (W1's Found 3, still so).

# Corrections to the brief

- The baseline is 2837 passed, not 2836.
- The slow hermetic tests are three, at about 2 s each, not five at 10 to 37 s; those were times under load.
