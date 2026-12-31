---
type: Sprint Record
title: "nlo-fixed-order: a fixed-order NLO QCD cross section by dipole subtraction"
description: "A [QCD] line gives σ_NLO for e+ e- > j j and colour singlets at proton beams; it agrees with closed forms, five aMC@NLO rows and MadLoop's poles. No events, massless partons, fixed scales, no parton cuts."
closed: 2026-12-31
status: draft
tags: [nlo, subtraction, dipoles, amcatnlo, madloop, drell-yan, sprint-nlo-fixed-order, sprint-record]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: k1, resource: "sessions/K1-report.md", title: "K1 report"}
  - {id: c1, resource: "sessions/C1-report.md", title: "C1 report"}
  - {id: c2, resource: "sessions/C2-report.md", title: "C2 report"}
  - {id: i1, resource: "sessions/I1-report.md", title: "I1 report"}
  - {id: s1, resource: "sessions/S1-report.md", title: "S1 report"}
  - {id: v1, resource: "sessions/V1-report.md", title: "V1 report"}
  - {id: x1, resource: "sessions/X1-report.md", title: "X1 report"}
  - {id: o1, resource: "sessions/O1-report.md", title: "O1 report"}
  - {id: x2, resource: "sessions/X2-report.md", title: "X2 report"}
  - {id: m1, resource: "sessions/M1-report.md", title: "M1 report"}
  - {id: a1, resource: "sessions/A1-report.md", title: "A1 report"}
  - {id: p1, resource: "sessions/P1-report.md", title: "P1 report"}
  - {id: m2, resource: "sessions/M2-report.md", title: "M2 report"}
  - {id: h1, resource: "sessions/H1-report.md", title: "H1 report"}
  - {id: design, resource: "../../pipeline/nlo-subtraction-design.md", title: "Fixed-order NLO QCD by Catani–Seymour dipole subtraction"}
---
Work on branch `claude/keen-lovelace-k3ytoj`, not merged; no pull request exists. It
closes `nlo-generation-missing`. Fourteen sessions (Opus), planned in
[sprint.md](sprint.md); the manager's running record is [log.md](log.md). Facts
marked *Manager-verified* were re-run or recomputed by the manager; the rest are the
sessions' claims.

## What was established

**Capability.** `vibegraph integrate` on a `[QCD]` process card prints σ_LO, σ_NLO,
the parts `B`, `V + I`, `R − ΣD`, `K + P`, and K, and writes `nlo.json`. Supported:
a massless quark pair from colourless beams (`e+ e- > j j`), and a colour-singlet
final state from one quark line at proton beams (`p p > e+ e-`, `p p > e+ ve`), at
fixed scales, with cuts on colourless particles. How it works and what it refuses is
in [the design](../../pipeline/nlo-subtraction-design.md).

**The chain of oracles**, each piece tested before the next used it:

- `R − ΣD` cancels in every soft and collinear limit of sixteen real subprocesses,
  the limits generated independently of the dipole list ([S1](sessions/S1-report.md)).
- `I`, `K`, `P` reproduce the deep-inelastic and Drell–Yan coefficient functions
  ([I1](sessions/I1-report.md)); the virtual's poles cancel `I`
  ([V1](sessions/V1-report.md)).
- **Two jets.** `(K − 1)/(αs/π)` is 0.9997(3), 0.9996(4), 0.9994(6) at √s = 35,
  91.188, 500 GeV over 100 seeds, and `V + I` and `R − ΣD` each meet their own closed
  form ([measurement](../../validation/nlo-two-jet-rate.md)).
- **Drell–Yan.** Z window at `μ = M_Z`, 1.6M × 6 points, five seeds, pb: `q q̄`
  473.77(11) against 473.781, `q g` −277.43(18) against −277.345, σ_NLO 1651.85(30)
  against 1652.045. A 200–400 GeV window and two more scales agree, the largest pull
  −2.3 ([measurement](../../validation/nlo-drell-yan-closed-form.md)).
  *Manager-verified:* `dy_closed_form.py --check`; `validate_nlo_drell_yan`, 4 passed,
  1 ignored, on the merged branch.
- **aMC@NLO.** K pulls over 20 seeds at 400k × 6: `ee91_jj` +0.70, `ee500_jj` −1.26,
  Z window +0.27, 200–400 GeV −0.80, W +0.10; the largest of the fifteen LO, NLO and
  K pulls is −1.82 (Z-window LO), which reads −1.00 over 40 seeds at 1.6M × 6
  ([measurement](../../validation/nlo-amcatnlo-comparison.md)).
  *Manager-verified:* the seed means of the aMC@NLO references.
- **MadLoop.** Seven processes at four points: Born to 9e-15, poles of `−I` to
  2.6e-13, the finite part to 2.8e-13 on the three processes in the provider's class
  ([M2](sessions/M2-report.md)).
- **α-independence.** Between α = 1 and 0.5 or 0.1 the change of `R − ΣD` cancels the
  change of the integrated terms for every dipole configuration and splitting, 36
  readings of 20 seeds, the largest pull −2.9 (IF `g → g`, α = 0.5), which reads −0.7
  on 40 other seeds ([A1](sessions/A1-report.md)) and −0.8 and +0.9 on 40 more at two
  budgets ([M2](sessions/M2-report.md)).

**The low leading-order Drell–Yan readings were fluctuations.** Five and then twenty
seeds read σ_LO low by up to 1.8σ. Fresh sweeps at 1.6M × 6 points give 1455.692(70)
(LO path) and 1455.659(59) (NLO path's Born) against 1455.609
([M2](sessions/M2-report.md)).

**The hygiene review found no physics fault.** 23 of 24 mutants were caught; the
last is equivalent, a change of a sampling map only ([H1](sessions/H1-report.md)).
*Manager-verified* on the merged branch: clippy with warnings denied, `fmt`, `nlo::`
(91 passed), the CLI's NLO tests.

## Exit criteria

1. **`integrate` prints an NLO cross section: met.** *Manager-verified:*
   `e+ e- > j j [QCD]` at 500 GeV gives σ_LO 2.1724 ± 0.0015 pb, σ_NLO
   2.2536 ± 0.0018 pb, K 1.03739 ± 0.00047 against `1 + αs/π` = 1.03756. The
   [P1](sessions/P1-report.md) transcript of `p p > e+ e- [QCD]` gives K
   1.1340 ± 0.0014 against 1.13495.
2. **Oracle rows 1–10 are tests and pass: met.** The table below.
3. **An aMC@NLO row is compared, recorded and gated: met.** Five rows are banked
   gates (`nlo_ee91_jj`, `nlo_ee500_jj`, `nlo_dy13_m60_120_mu_mz`,
   `nlo_dy13_m200_400_mu_mz`, `nlo_wp13_mlnu50`), with the standalone gates
   `nlo-drell-yan` (banked) and `nlo-madloop` (hermetic).
4. **No enforced cell of the existing layers moves: met at `40777b7`.**
   *Manager-verified:* `pixi run --skip-deps validate` on the sprint branch at
   `40777b7` (every session's code but the hygiene review's refactor) exited 0
   after 81 minutes: 122 test binaries, 3476 tests passed, none failed; 84
   rows × 4 categories, 225 cells measured, 218 passing and 7 informational,
   "every gate cell passed". A run at `e491858`, before the proton integrand,
   the dipole cut and the CLI landed, had 79 rows and 220 measured cells, 213
   passing and the same 7 informational; the five cells gained are the five
   NLO rows. The informational cells sit on six rows that predate the sprint
   (`ee_to_mumua`, `ee_to_wpwm`, `ee_to_wpwm_cw`, `ee_to_zh_smeft`, `gg_to_gg`,
   `gg_to_gg_cg`). The hygiene review's refactor is covered by its own gate
   and by the manager's re-run of the `nlo::` and CLI tests, not by this run;
   the layer is run once more on the branch's last commit when the
   [one-loop-engine](../one-loop-engine/sprint.md) sprint closes, and that
   result is recorded there.

## Oracle coverage

From [H1](sessions/H1-report.md): every row has a test, and at least one mutation
breaks it. Unit tests are named by module under `vibegraph-lib/src/`.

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

Beyond the rows: `validate_nlo_amcatnlo` (five rows) and `cli_nlo_proton` (a
one-seed smoke), both banked, both passed.

## What the oracles cannot see

- **`μR ≠ μF`, and the two beams' scales exchanged.** Every banked row has one scale.
  Hermetic tests with a toy density hold these.
- **Cuts on leptons.** Dipole cuts read on real instead of mapped momenta pass every
  cross section; point tests catch them. No process with colourless beams could show
  it, since final–final maps never move a colourless leg.
- **Finite constants of gluon Borns** (`K_g`, `K̄^gg`, `K̃^gg`). MadLoop's comparison
  sees poles only. No shipped cross section uses them.
- **α-independent constants** of the final–initial and initial–final integrated terms
  in a cross section, and `p p > e+ e-` with real densities at α < 1.
- **The Z peak at `μF = M_Z` hardly tests `P`**: dropping it moves K by 4.4σ there and
  by 146σ in the 200–400 GeV row, which has to stay.
- **The W row** has aMC@NLO as its only committed reference.

## Decisions

[D1](decisions/D1-catani-seymour-massless-dipoles.md) (dipoles, massless partons,
fixed order), [D2](decisions/D2-virtuals-behind-a-provider.md) (virtuals behind a
provider) and [D3](decisions/D3-fixed-scales-and-colourless-cuts.md) (fixed scales,
colourless cuts, the existing run card) held as written. They are the manager's, at
`draft`; no person has reviewed them. Sessions decided, equally unreviewed:

- **Result-only record.** `nlo.json` holds numbers and cards, no grids; `generate`
  and `inspect` refuse it ([P1](sessions/P1-report.md)).
- **Multiparticle final states at fixed-energy beams** are summed on the NLO path
  only; the leading-order refusal stays ([P1](sessions/P1-report.md)).
- **No user option for the dipole cut** ([P1](sessions/P1-report.md)).
- **Placement of the α terms**: only final–final dipoles change `I`, the others add
  to `K` at `x < 1`. The sum equals the printed `I(α) + K(x, α)` to 1e-9
  ([A1](sessions/A1-report.md)).
- **Colour singlets only at proton beams**, for want of sampling maps
  ([X2](sessions/X2-report.md)).
- **A Born with no coloured leg** is admitted with a zero virtual
  ([V1](sessions/V1-report.md)).

## Corrections to the plan

- The dipoles and the `K`, `P` terms that change the incoming parton's colour
  representation carry `n_c(a)/n_c(ãi)`, 8/3 or 3/8 (K1).
- The `1/ε` coefficient of `⟨I⟩` has its logarithm with a minus sign (I1).
- The subtraction needs a Born-level observable on each dipole to have a finite sum,
  and `u d > e+ e- u d` is the real that tests the 3/8 (S1).
- Flat phase space has infinite variance on `R − ΣD` (X1).
- A lepton `pT` cut gives no floor on the pair mass at NLO: the pair recoils (X2).
- `αs(M_Z)` is 0.118 exactly in vibegraph; 0.118000446 is aMC@NLO's grid
  interpolation (M2, correcting M1).
- aMC@NLO's quoted NLO error is about half its seed spread in the Z window; use the
  spread (M1).

## Backlog

Closed and deleted: `nlo-generation-missing`. Kept, wording corrected:
[loop-level-ufo-models-unsupported](../../backlog/feature/loop-level-ufo-models-unsupported.md).

Filed:

- **Scope left out:**
  [massive partons](../../backlog/feature/nlo-massive-coloured-partons-refused.md),
  [jet definition](../../backlog/feature/nlo-jet-definition-missing.md),
  [coloured final states at proton beams](../../backlog/feature/nlo-coloured-final-states-at-proton-beams-refused.md),
  [dynamical scales](../../backlog/feature/nlo-dynamical-scales-refused.md),
  [aMC@NLO run cards](../../backlog/feature/amcatnlo-run-cards-not-read.md),
  [events and matching](../../backlog/feature/nlo-events-and-shower-matching-missing.md),
  [electroweak corrections](../../backlog/feature/nlo-electroweak-corrections-missing.md),
  [other loop modes and selections](../../backlog/feature/nlo-loop-modes-and-selections-refused.md),
  [an external one-loop provider](../../backlog/feature/external-one-loop-provider-not-connected.md),
  [the virtual trait's accuracy](../../backlog/feature/virtual-trait-has-no-accuracy-channel.md).
- **Validation:**
  [unequal scales](../../backlog/validation/nlo-no-reference-with-unequal-scales.md),
  [lepton cuts](../../backlog/validation/nlo-no-reference-with-lepton-cuts.md),
  [gluon Born constants](../../backlog/validation/nlo-gluon-born-constants-not-closed.md),
  [uncommitted closed forms](../../backlog/validation/nlo-closed-forms-for-ee-and-w-not-committed.md),
  [the W row's K error](../../backlog/validation/nlo-w-row-k-error-understated.md),
  [dipole-cut coverage](../../backlog/validation/nlo-dipole-cut-coverage-gaps.md),
  [K in the report](../../backlog/validation/validation-report-omits-nlo-k.md).
- **Other:**
  [variance of K + P](../../backlog/performance/nlo-proton-correction-error-from-collinear-part.md),
  [PDF downloads by MadGraph generators](../../backlog/hygiene/madgraph-generators-may-download-pdf-set.md),
  [hygiene leftovers](../../backlog/hygiene/nlo-hygiene-leftovers.md).

Noted on existing items:
[fixed-energy flavour mixtures](../../backlog/feature/fixed-energy-path-refuses-multi-flavour-card.md),
[the ŝ floor and `mmnl`](../../backlog/feature/shat-floor-ignores-mmnl.md),
[rustdoc warnings](../../backlog/hygiene/rustdoc-warnings-ungated.md).

Handed to [one-loop-engine](../one-loop-engine/sprint.md), not filed: five
hermetic one-loop tests take 10–37 s each ([H1](sessions/H1-report.md)).
