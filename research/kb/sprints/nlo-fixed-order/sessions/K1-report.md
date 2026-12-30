---
type: Session Report
title: "K1 report: dipole momentum maps and splitting kernels"
description: "The four Catani–Seymour maps, their inverses and weights, and the massless kernels at ε = 0, with the public signatures, 17 hermetic tests, 15 mutations and the colour factor S1 must add."
status: draft
tags: [nlo, dipoles, kinematics, splitting-kernels, report, sprint-nlo-fixed-order]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-30}
sources:
  - {id: commit, resource: "https://github.com/nsmith-/vibegraph/commit/42150a148fffe30486ddd2cb84b699bc6f276338", title: "feat(nlo): dipole momentum maps and massless splitting kernels"}
---
Worktree `/home/user/wt/nlo-K1`, branch `nlo/K1`, forked at `49c8b44`. Brief:
[K1](K1.md). Files: `vibegraph-lib/src/nlo/dipole/kinematics.rs` and
`kernels.rs`; nothing else in the code changed. Equation names are the
`\label`s of `research/refs/papers/src_hep-ph_9605323/nlo.tex`.

## Public interface

All `f64`; `Momentum` below is `LorentzVector<f64>`, incoming momenta physical
(positive energy). Every type is `Copy`; nothing allocates.

`nlo::dipole::kinematics`:

```rust
pub fn massless_dot(p: &Momentum, q: &Momentum) -> f64;   // accurate when nearly parallel

FinalFinal::map(p_i, p_j, p_k)      -> { emitter, spectator, y, z_i, z_j, pair_invariant, q }
FinalInitial::map(p_i, p_j, p_a)    -> { emitter, spectator, x, one_minus_x, z_i, z_j, pair_invariant, q }
InitialFinal::map(p_a, p_i, p_k)    -> { emitter, spectator, x, one_minus_x, u_i, pair_invariant, q }
InitialInitial::map(p_a, p_i, p_b)  -> { emitter, spectator, x, one_minus_x, v_i, pair_invariant, q, recoil }

Recoil::apply(&self, k: &Momentum) -> Momentum;           // any mass
Recoil::inverse(&self) -> Recoil;

FinalFinalEmission     { y, z_j, phi }.emit(&emitter, &spectator)            -> FinalFinalReal     { p_i, p_j, p_k, weight }
FinalInitialEmission   { one_minus_x, z_j, phi }.emit(&emitter, &spectator)  -> FinalInitialReal   { p_i, p_j, p_a, weight }
InitialFinalEmission   { one_minus_x, u_i, phi }.emit(&emitter, &spectator)  -> InitialFinalReal   { p_a, p_i, p_k, weight }
InitialInitialEmission { one_minus_x, v_i, phi }.emit(&emitter, &spectator)  -> InitialInitialReal { p_a, p_i, p_b, recoil, weight }

TransverseBasis::new(&p, &n) -> { e1, e2 };  .direction(phi) -> Momentum;  .azimuth(&k) -> f64;
```

`emitter` and `spectator` are always the **mapped** (Born) momenta: `p̃_ij`,
`p̃_k`, `x p_a`, … `pair_invariant` is `p_i·p_j` or `p_a·p_i`.

`nlo::dipole::kernels`:

```rust
pub const C_F: f64; pub const C_A: f64; pub const T_R: f64;
pub struct Kernel { pub diagonal: f64, pub correlation: Option<SpinCorrelation> }
pub struct SpinCorrelation { pub coefficient: f64, pub q: LorentzVector<f64> }
Kernel::spin_average(&self) -> f64;                       // diagonal + coefficient/2

pub enum FinalSplitting   { QuarkGluon, QuarkAntiquark, GluonGluon }       // ordered pair (i, j)
FinalSplitting::final_final(self, &FinalFinal) -> Kernel;
FinalSplitting::final_initial(self, &FinalInitial) -> Kernel;

pub enum InitialSplitting { QuarkToQuark, GluonToQuark, QuarkToGluon, GluonToGluon }  // a → emitter
InitialSplitting::initial_final(self, &InitialFinal) -> Kernel;
InitialSplitting::initial_initial(self, &InitialInitial) -> Kernel;
```

## For downstream sessions

1. **Spin structure and normalisation of `q`.** A quark emitter has
   `correlation: None` and the kernel is `diagonal·δ_ss'`. A gluon emitter's
   kernel is `diagonal·(−g^{μν}) + coefficient·q^μ q^ν` with `q` real,
   dimensionless and **unit spacelike, `q² = −1`**, orthogonal to the mapped
   emitter momentum. `coefficient` is dimensionless and bounded in every
   singular limit. In the notation of C2's brief the dipole needs
   `diagonal·B_ik + coefficient·B_ik(q)`, with `coefficient < 0` for `g → q q̄`.
   `q` has a component along the emitter momentum that grows like `1/k_T`; it
   drops out by gauge invariance and must not be cut off or tested for size.
   `q` is the zero vector where the splitting has no azimuth (`k_T = 0`).
2. **What is inside a kernel:** `C_F`, `C_A` or `T_R` with the paper's leading 2
   for `g → gg`, `ε = 0`. **Outside, the caller's:** `8π αs`, the
   `−1/(2·pair_invariant)`, the `1/x` (every configuration but final–final),
   and the `1/T²_emitter` that goes with `T_spectator·T_emitter`.
3. **A colour factor the design does not mention.** The paper's states carry
   `1/√n_c(a)` per incoming parton (`ketin`). The design's `R` and `B` are
   colour-summed, not averaged, so a dipole that changes the incoming parton's
   representation needs an extra `n_c(a)/n_c(ãi)`: **8/3 for `GluonToQuark`,
   3/8 for `QuarkToGluon`**, 1 otherwise. The spin factor is 1 at `ε = 0`
   (`calvtav` with `n_s = 2`). The same factor applies wherever `I1` or `X2`
   puts a `K` or `P` operator in front of a summed Born of another flavour. No
   test here can see it (no amplitude is involved): S1's initial-state
   collinear limits on `g u > e+ e- u` are the first that can. It is in the
   module rustdoc of `kernels.rs`.
4. **Initial–initial recoil.** `InitialInitial::map` takes the three momenta and
   returns a `Recoil`; the caller must pass every other outgoing leg,
   colourless ones too, through `recoil.apply`.
5. **Walking into limits.** The emission structs take the variable that
   vanishes (`z_j`, `one_minus_x`, `u_i`, `v_i`), so soft points keep their
   relative precision. `j` is the leg that can be soft in a final-state pair;
   for a soft `i`, swap the arguments. `y`, `u`, `v` scale as `k_T²`, so a
   collinear cancellation of relative order `k_T` falls as the square root of
   the variable. The Born momenta passed to `emit` for an initial leg are the
   mapped ones (`x p_a`); the real `p_a` is in the result.
6. **Precision.** `massless_dot` loses `ε/θ` rather than `ε/θ²` of its relative
   precision at opening angle `θ`. An evaluator that forms `s_ij` from summed
   momenta still loses `ε/θ²`, so `R`, not `ΣD`, will set the depth S1 can
   reach.
7. **Weights** are densities per unit `y z̃ φ`, `x z̃ φ`, `x u φ`, `x ṽ φ` with
   the `(2π)` factors included. With an incoming leg they are at fixed real
   `p_a`, with the Born phase space taken at `x p_a` (`psconv`, `psconva`,
   `psconvab`).

## Deviations

- The initial–initial map does not take the whole event. It returns the
  transformation instead (item 4), so that the caller keeps its own leg order
  and nothing allocates. The tests apply it to whole events.
- `q` is normalised, where the paper's vectors are dimensionful. The rewriting
  is exact, not only in the limit, and
  `gluon_kernels_match_the_printed_tensors` compares it with the printed
  equations at generic points.
- Oracles beyond the brief: the weights against numerical Jacobian determinants
  of the full map, and the kernels against the paper's integrated closed forms.
  The limit tests cannot see an error that vanishes in every limit; these can
  (see the last mutations below).

## Tests

17, all hermetic, 0.01 s in total. Kinematics: events with 3 to 6 outgoing legs
of masses 0, 0, 0, 91.2, 0, 125 GeV at √s = 1 TeV, boosted so that the beams
are not back to back.

The round trip `map(emit(born, vars))` draws half of the variables
logarithmically down to 1e-10. Its errors were measured against
`√s·1e-13/k_T` on 23 580 comparisons: median 2e-5, 99.9th percentile 0.14, maximum
4.8. The tolerance is set at 50 on that scale. Born pairs with
`1 − cos θ < 0.01` are skipped, because they amplify rounding on their own (one
gave 25).

The final–final closed forms are taken at `ε = −1`, where `intvij` converges and
`vqgep`, `vqqep`, `vggep` are exact. The initial-state spin correlations have no
collinear formula in the paper; they are pinned by crossing `hpgqep` and `hpggep`
(`z → 1/x`).

## Gate results

At the workspace profile, commit `42150a1`, with `CARGO_INCREMENTAL=0
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`.

```text
$ cargo fmt --all --check
(no output) rc=0

$ cargo clippy --workspace --all-targets -- -D warnings
    Finished `dev` profile [optimized] target(s) in 2m 11s
rc=0

$ cargo test -p vibegraph-lib --lib nlo::
running 17 tests
test nlo::dipole::kernels::tests::dipole_pairs_have_the_eikonal_limit ... ok
test nlo::dipole::kernels::tests::gluon_kernels_match_the_printed_tensors ... ok
test nlo::dipole::kernels::tests::final_state_kernels_have_the_altarelli_parisi_limit ... ok
test nlo::dipole::kernels::tests::kernels_with_an_incoming_leg_integrate_to_the_closed_forms ... ok
test nlo::dipole::kinematics::tests::collinear_limits_return_the_parent ... ok
test nlo::dipole::kernels::tests::final_final_kernels_integrate_to_the_closed_forms ... ok
test nlo::dipole::kinematics::tests::dipole_variables_match_their_definitions ... ok
test nlo::dipole::kinematics::tests::initial_initial_recoil_is_a_proper_lorentz_transformation ... ok
test nlo::dipole::kernels::tests::initial_initial_averages_are_altarelli_parisi_functions ... ok
test nlo::dipole::kernels::tests::initial_state_kernels_have_the_altarelli_parisi_limit ... ok
test nlo::dipole::kinematics::tests::mapped_points_are_on_shell_and_conserve_momentum ... ok
test nlo::dipole::kinematics::tests::massless_dot_is_accurate_at_small_angles ... ok
test nlo::dipole::kinematics::tests::inverse_undoes_the_map ... ok
test nlo::dipole::kinematics::tests::map_undoes_the_inverse_up_to_the_limits ... ok
test nlo::dipole::kinematics::tests::soft_limits_return_the_point_without_the_soft_leg ... ok
test nlo::dipole::kinematics::tests::transverse_axes_are_orthonormal_and_invert ... ok
test nlo::dipole::kinematics::tests::weights_factorise_the_phase_space ... ok
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 1722 filtered out; finished in 0.01s

$ cargo test --workspace --no-fail-fast
test result: ok. 1722 passed; 0 failed; 17 ignored; 0 measured; 0 filtered out; finished in 86.16s   (vibegraph-lib unit tests)
(83 test binaries: 2635 passed, 0 failed, 30 ignored, summed from the log)
rc=0
```

The MadGraph net was not run: no amplitude or evaluator code changed.

## Mutations

Each was applied to the tree, `cargo test -p vibegraph-lib --lib nlo::` run at
`opt-level = 0`, and reverted. The unmutated baseline passed 17 of 17.

| change | tests that failed |
|---|---|
| final–final emitter recoil `y` instead of `y/(1−y)` | `mapped_points_…`, `map_undoes_…`, `inverse_undoes_…` |
| final–initial `z̃_i`, `z̃_j` exchanged | `dipole_variables_…` and 5 others |
| final–final emitter and spectator exchanged | `soft_limits_…`, `collinear_limits_…` and 5 others |
| `Λ` replaced by a shift that still takes `K` to `K̃` | `…_proper_lorentz_transformation`, `mapped_points_…`, both round trips |
| azimuth orientation reversed | `transverse_axes_…`, both round trips |
| `massless_dot` as `E E' − p⃗·p⃗'` | `massless_dot_is_accurate_…`, `map_undoes_…`, `initial_state_kernels_…` |
| initial–final inverse `k_T` without `1−u` | `map_undoes_…`, `inverse_undoes_…`, `weights_…`, `gluon_kernels_…` |
| final–final weight without `(1−y)` | `weights_factorise_the_phase_space` only |
| sign of the `g → q q̄` spin correlation | `final_state_kernels_…` and 3 others |
| `q → g` initial spin correlation halved | `initial_state_kernels_…`, `gluon_kernels_…`, `initial_initial_averages_…` |
| final–final soft denominator `z̃_j + 2 z̃_i y` | `dipole_pairs_have_the_eikonal_limit`, `final_final_kernels_integrate_…`, `gluon_kernels_…` |
| final–final soft denominator `z̃_j + y` (right in every limit) | `final_final_kernels_integrate_…`, `gluon_kernels_…` |
| final–initial soft denominator `z̃_j + z̃_i(1−x)` (right in every limit) | `kernels_with_an_incoming_leg_…` only |
| initial–final soft denominator `1−x + x u` (right in every limit) | `kernels_with_an_incoming_leg_…`, `gluon_kernels_…` |
| initial–initial soft denominator `1−x + ṽ` | `initial_initial_averages_…`, `dipole_pairs_…`, `gluon_kernels_…` |

## Errors and ambiguities

- **The paper:** no misprint affects a formula used here. `Vqagib` has a stray
  closing parenthesis. The gluon–gluon final–initial kernel, both `q_a q_i`
  kernels and the initial–initial `g_a q̄_i` one carry no label; they sit beside
  `Vqigja`, `Vqagik1`, `Vqagib`.
- **The design:** the conventions table lacks the `n_c(a)/n_c(ãi)` factor (item
  3 above). Its spin-correlation row can now state `q² = −1`.
- **The brief** asks for the inverses' weights from `dpi`, `dpix` and `dpiabx`;
  the final–initial sibling is `px`/`expx`.

## Found

Nothing to file in the assigned area. One observation outside it:
`RUSTDOCFLAGS="-D warnings" cargo doc -p vibegraph-lib --no-deps
--document-private-items` fails on `49c8b44`'s own files (20 errors, for example
`lhef/mod.rs:58`, `vegas.rs:35`, `budget.rs:377`), none under `nlo/`. It is not
a gate named in `AGENTS.md`; fixing the links, or deciding that they do not
matter, would close it.
