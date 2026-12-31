---
type: Session Report
title: "A1 report: the dipole cut parameter α"
description: "Dipoles restricted per configuration with their integrated terms; the two sides cancel to 0.05–0.8% for all 14 family and splitting combinations, jets in the Born included."
status: draft
tags: [nlo, subtraction, dipoles, report, sprint-nlo-fixed-order]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: brief, resource: "A1.md", title: "A1 brief"}
  - {id: design, resource: "../../../pipeline/nlo-subtraction-design.md", title: "Fixed-order NLO QCD by Catani–Seymour dipole subtraction"}
  - {id: commit, resource: "https://github.com/nsmith-/vibegraph/tree/claude/nlo-A1", title: "branch claude/nlo-A1: 56ab26d, 14843b8 (merge of c3a62ca)"}
---
Each dipole can be kept only where its splitting variable is at most `α`, and the
integrated dipoles gain the matching finite terms. The two changes cancel for
every emitter–spectator configuration and every splitting. That includes the
final–initial and initial–final terms, which no other hermetic cross section in the
sprint reaches. No defect was found in the code of K1, I1, S1, X1 or X2.

New files under `vibegraph-lib/src/nlo/`: `dipole/cut.rs`,
`insertion/restriction.rs`, `dipole_cut_tests.rs`. Additive changes in
`subtraction.rs`, `insertion/{mod,kernels,distribution}.rs`,
`integrand/{mod,process,proton}.rs` and `integrand/proton/tests.rs`.

## Public interface

```rust
// nlo::dipole::cut
pub enum Configuration { FinalFinal, FinalInitial, InitialFinal, InitialInitial }
DipoleCut::uniform(alpha) -> Result<DipoleCut, InvalidDipoleCut>;      // (0, 1]
DipoleCut::with(self, Configuration, alpha) -> Result<..>;             // one family only
DipoleCut::{default() /* 1 */, alpha(Configuration), keeps(Configuration, variable)}

// how a caller sets α: one call reaches both sides
FixedBeamNlo::set_dipole_cut(&mut self, DipoleCut);
ProtonNlo::set_dipole_cut(&mut self, DipoleCut);
BoundProcess::set_dipole_cut(&mut self, DipoleCut);

// underneath
Dipole::configuration();   BoundSubtraction::set_cut(DipoleCut);
BornPoint::i_restriction(&cut, n_f) -> f64;                            // adds to i_operator().finite
BornPoint::k_restriction(leg, splitting, &cut, n_f) -> KRestriction;   // .at(x) adds to k_operator().above(x)
BoundBorn::collinear_restriction(&point, leg, splitting) -> KRestriction;  // αs/2π inside
nlo::insertion::restriction::{final_final, final_initial, initial_final, initial_initial}
```

A removed dipole stays in the list of `eval_dipoles` with its mapped momenta and value
0, as X1 asked, and its Born is not evaluated.

## The terms

The removed region has no singularity, so each change is minus the four-dimensional
dipole integrated over it. Per `αs/2π`, with `⟨P̂⟩ = P_reg + 2T_a² δ^{ab}/(1−x)`:

| dipole | kept for | integral over the removed region |
|---|---|---|
| FF | `y ≤ α` | `T² ln²α − γ(α − 1 − ln α)` |
| FI | `1−x ≤ α` | `Θ(1−x>α)/(1−x) [2T² ln((2−x)/(1−x)) − γ]` |
| IF | `u ≤ α` | `δ^{ab} 2T²/(1−x) ln[(1+α−x)/(α(2−x))] − P_reg ln α` |
| II | `ṽ ≤ α` | `Θ(1−x>α) ln((1−x)/α) ⟨P̂⟩` |

Each is multiplied by `+B_ik/T²_emitter`, and by the colour-average ratio for an incoming
emitter.

## Deviations

1. **The terms are not placed as the paper places them.** Nagy puts `K_i(α)` on every leg
   of `I` and compensates in `K` at `x = 1`. Here `I` changes only by the final–final
   dipoles, and everything with an incoming parton is a function of `x < 1` in `K`. With one
   `α` the sums agree by colour conservation, which
   `one_parameter_gives_the_printed_operators` checks to 1e-9 against the printed
   formulae. This form allows one `α` per family, which is what lets the table below
   test the families separately.
2. **Wired into X2's `ProtonNlo`** after merging the sprint branch, beyond the brief: a cut
   that proton beams ignored on one side would be a trap. It has its own test.
3. **`p p > e+ e-` was not run.** The initial–initial rows are `u u~ > e+ e- (g)` and
   `g u > e+ e- (u)` at fixed partonic energy, and `p p > z` with toy densities against the
   closed form. The banked PDF rows were not run at `α < 1`.

## Results: change of the two parts, by family

`Δ(R − ΣD)` and `Δ(integrated)` in pb, each `σ(α) − σ(1)`: unweighted mean over 20 seeds
(101–120), quoted error, seed χ²/dof in brackets. The sum is relative to the integrated
side. 200 000 points per seed and subprocess. `αs = 0.118`, `n_f = 4`.

- `e+ e- > u u~ g` at 200 GeV, every `s_ij > 0.1 s` on the mapped Born momenta.
- `u u~` and `g u` to `e+ e-` at 130 GeV, `60 < m(ll) < 120` GeV.
- The jet rows at 300 GeV, the same window and `p_T(ll) > 60` GeV on the mapped momenta. Each
  row sums **all** Borns its beams radiate into: `u g > e+ e- u` and `u u~ > e+ e- g` for
  beams `u g`; also `g u~ > e+ e- u~` for beams `u u~`.

| row | family | splitting | α | Δ(R − ΣD) | Δ(integrated) | relative sum | pull |
|---|---|---|---|---|---|---|---|
| `e+ e- > u u~ g` | FF | q → q g | 0.5 | 4.42364e-3 ± 1.1e-5 [0.98] | -4.41344e-3 ± 5.4e-6 [1.06] | +0.0023 ± 0.0027 | +0.9 |
| `e+ e- > u u~ g` | FF | q → q g | 0.1 | 7.40688e-2 ± 1.7e-4 [1.33] | -7.40005e-2 ± 9.0e-5 [1.06] | +0.0009 ± 0.0026 | +0.4 |
| `e+ e- > u u~ g` | FF | g → g g | 0.5 | 3.27877e-3 ± 9.8e-6 [0.91] | -3.28912e-3 ± 4.0e-6 [1.06] | -0.0031 ± 0.0032 | -1.0 |
| `e+ e- > u u~ g` | FF | g → g g | 0.1 | 7.14076e-2 ± 1.8e-4 [0.88] | -7.10799e-2 ± 8.7e-5 [1.06] | +0.0046 ± 0.0028 | +1.7 |
| `e+ e- > u u~ g` | FF | g → q q̄ | 0.5 | 2.22881e-3 ± 3.0e-6 [1.10] | -2.23466e-3 ± 2.7e-6 [1.06] | -0.0026 ± 0.0018 | -1.5 |
| `e+ e- > u u~ g` | FF | g → q q̄ | 0.1 | 1.62313e-2 ± 1.4e-5 [1.63] | -1.62275e-2 ± 2.0e-5 [1.06] | +0.0002 ± 0.0015 | +0.2 |
| `u u~ > e+ e-` | II | q → q (g) | 0.5 | 1.14993e-1 ± 2.4e-4 [0.65] | -1.15161e-1 ± 1.2e-4 [0.97] | -0.0015 ± 0.0024 | -0.6 |
| `u u~ > e+ e-` | II | q → q (g) | 0.1 | 6.74730e0 ± 2.7e-3 [1.07] | -6.74732e0 ± 1.6e-3 [0.94] | -0.0000 ± 0.0005 | -0.0 |
| `g u > (u~ u >) e+ e-` | II | g → q (q̄) | 0.5 | 5.46369e-3 ± 1.9e-5 [0.71] | -5.50708e-3 ± 8.2e-6 [0.51] | -0.0079 ± 0.0037 | -2.1 |
| `g u > (u~ u >) e+ e-` | II | g → q (q̄) | 0.1 | 2.55620e-1 ± 1.2e-4 [1.01] | -2.55642e-1 ± 5.3e-5 [0.89] | -0.0001 ± 0.0005 | -0.2 |
| `u g > e+ e- + jet` | FI | q → q g | 0.5 | 6.75712e-4 ± 2.0e-6 [0.58] | -6.80686e-4 ± 1.1e-6 [1.00] | -0.0073 ± 0.0034 | -2.1 |
| `u g > e+ e- + jet` | FI | q → q g | 0.1 | 1.54133e-2 ± 5.8e-5 [0.97] | -1.55383e-2 ± 2.0e-5 [1.10] | -0.0080 ± 0.0040 | -2.0 |
| `u g > e+ e- + jet` | IF | q → q (g) | 0.5 | -9.23767e-5 ± 1.5e-7 [0.32] | 9.24632e-5 ± 7.5e-8 [0.84] | +0.0009 ± 0.0018 | +0.5 |
| `u g > e+ e- + jet` | IF | q → q (g) | 0.1 | -1.68811e-3 ± 2.9e-6 [0.79] | 1.68905e-3 ± 1.4e-6 [0.81] | +0.0006 ± 0.0019 | +0.3 |
| `u g > e+ e- + jet` | IF | g → q (q̄) | 0.5 | 2.84844e-3 ± 4.6e-6 [0.53] | -2.84743e-3 ± 1.8e-6 [0.42] | +0.0004 ± 0.0017 | +0.2 |
| `u g > e+ e- + jet` | IF | g → q (q̄) | 0.1 | 9.45375e-3 ± 1.4e-5 [0.82] | -9.45897e-3 ± 6.1e-6 [0.42] | -0.0006 ± 0.0016 | -0.4 |
| `u g > e+ e- + jet` | IF | g → g (g) | 0.5 | 4.08866e-3 ± 8.1e-6 [0.97] | -4.11388e-3 ± 3.1e-6 [0.78] | -0.0061 ± 0.0021 | -2.9 |
| `u g > e+ e- + jet` | IF | g → g (g) | 0.1 | 2.60870e-2 ± 7.0e-5 [0.65] | -2.61031e-2 ± 1.7e-5 [0.86] | -0.0006 ± 0.0028 | -0.2 |
| `u g > e+ e- + jet` | II | q → q (g) | 0.5 | 2.34603e-4 ± 9.0e-7 [0.80] | -2.35981e-4 ± 4.3e-7 [0.69] | -0.0058 ± 0.0042 | -1.4 |
| `u g > e+ e- + jet` | II | q → q (g) | 0.1 | 1.37413e-2 ± 2.0e-5 [1.32] | -1.37295e-2 ± 1.0e-5 [0.69] | +0.0009 ± 0.0016 | +0.5 |
| `u g > e+ e- + jet` | II | g → q (q̄) | 0.5 | -1.61230e-5 ± 6.0e-8 [1.04] | 1.61526e-5 ± 3.2e-8 [1.06] | +0.0018 ± 0.0042 | +0.4 |
| `u g > e+ e- + jet` | II | g → q (q̄) | 0.1 | -4.47493e-4 ± 4.7e-7 [0.83] | 4.47643e-4 ± 3.6e-7 [0.71] | +0.0003 ± 0.0013 | +0.3 |
| `u g > e+ e- + jet` | II | g → g (g) | 0.5 | 6.13132e-4 ± 2.4e-6 [1.63] | -6.14818e-4 ± 1.2e-6 [0.75] | -0.0027 ± 0.0043 | -0.6 |
| `u g > e+ e- + jet` | II | g → g (g) | 0.1 | 2.06923e-2 ± 2.5e-5 [1.00] | -2.06859e-2 ± 1.6e-5 [0.68] | +0.0003 ± 0.0014 | +0.2 |
| `u u~ > e+ e- + jet` | FI | g → g g | 0.5 | 3.05665e-3 ± 5.7e-6 [0.70] | -3.06160e-3 ± 5.9e-6 [1.17] | -0.0016 ± 0.0027 | -0.6 |
| `u u~ > e+ e- + jet` | FI | g → g g | 0.1 | 1.30042e-1 ± 2.2e-4 [1.04] | -1.30340e-1 ± 1.7e-4 [0.98] | -0.0023 ± 0.0021 | -1.1 |
| `u u~ > e+ e- + jet` | FI | g → q q̄ | 0.5 | 7.52846e-3 ± 5.3e-6 [0.81] | -7.54633e-3 ± 1.2e-5 [0.78] | -0.0024 ± 0.0017 | -1.4 |
| `u u~ > e+ e- + jet` | FI | g → q q̄ | 0.1 | 4.42974e-2 ± 2.2e-5 [1.05] | -4.43437e-2 ± 3.7e-5 [0.93] | -0.0010 ± 0.0010 | -1.1 |
| `u u~ > e+ e- + jet` | IF | q → q (g) | 0.5 | 7.87467e-3 ± 1.2e-5 [1.12] | -7.88743e-3 ± 6.0e-6 [1.20] | -0.0016 ± 0.0016 | -1.0 |
| `u u~ > e+ e- + jet` | IF | q → q (g) | 0.1 | 1.43789e-1 ± 2.4e-4 [0.64] | -1.44023e-1 ± 1.1e-4 [1.20] | -0.0016 ± 0.0018 | -0.9 |
| `u u~ > e+ e- + jet` | IF | q → g (q) | 0.5 | 4.29330e-3 ± 5.6e-6 [0.61] | -4.28552e-3 ± 2.3e-6 [0.73] | +0.0018 ± 0.0014 | +1.3 |
| `u u~ > e+ e- + jet` | IF | q → g (q) | 0.1 | 1.42508e-2 ± 1.7e-5 [1.14] | -1.42362e-2 ± 7.5e-6 [0.73] | +0.0010 ± 0.0013 | +0.8 |
| `u u~ > e+ e- + jet` | II | q → q (g) | 0.5 | -3.09386e-4 ± 5.6e-7 [1.13] | 3.10330e-4 ± 5.7e-7 [0.76] | +0.0030 ± 0.0026 | +1.2 |
| `u u~ > e+ e- + jet` | II | q → q (g) | 0.1 | -1.52929e-2 ± 1.1e-5 [1.04] | 1.53103e-2 ± 1.1e-5 [0.64] | +0.0011 ± 0.0010 | +1.1 |
| `u u~ > e+ e- + jet` | II | q → g (q) | 0.5 | 3.92581e-4 ± 1.1e-6 [0.87] | -3.93827e-4 ± 5.9e-7 [1.28] | -0.0032 ± 0.0032 | -1.0 |
| `u u~ > e+ e- + jet` | II | q → g (q) | 0.1 | 7.99460e-3 ± 6.9e-6 [1.37] | -7.99986e-3 ± 5.5e-6 [1.03] | -0.0007 ± 0.0011 | -0.6 |

The largest of the 36 pulls is −2.9. A repeat of the `u g` row with 40
other seeds (201–240) reads −0.7 there, and no pull above 1.4 in its 14 entries: a fluctuation.

A five-seed run of the `u g` row had read +2.2 for FI `q → q g` at `α = 0.1`; the fresh
seeds above read −2.0 with an error four times smaller, so that was a fluctuation.

**`e+ e- > j j`** through `FixedBeamNlo` at the `Z`, seeds 1–5, 40 000 × 6, in units of
`C_F αs/2π σ_LO`, against closed forms:

| α | V + I | R − ΣD | K − 1 |
|---|---|---|---|
| 1 | 2.0005(28) / 2 | −0.4933(39) / −0.5 | 1.5072(48) / 1.5 |
| 0.5 | 1.6188(23) / 1.6185 | −0.1149(36) / −0.1185 | 1.5039(42) / 1.5 |
| 0.1 | −4.3967(56) / −4.3960 | 5.9082(91) / 5.8960 | 1.5115(107) / 1.5 |

The error of `K − 1` doubles at `α = 0.1`: a small `α` leaves more of `R` uncancelled.

**`p p > z`** at `α = 0.1`, seeds 1–5: all 12 readings within 2.7σ of the closed form. The
`q q̄` corrections agree to 0.02–0.2%.

## Which row exercises which family

| | quark emitter | gluon emitter |
|---|---|---|
| FF | `e+ e- > j j`, `e+ e- > u u~ g` | `e+ e- > u u~ g` (`g g` and `q q̄`) |
| FI | `u g` + jet | `u u~` + jet (`g g` and `q q̄`) |
| IF | `u g` + jet (`q → q`, `g → q`), `u u~` + jet (`q → q`) | `u g` + jet (`g → g`), `u u~` + jet (`q → g`) |
| II | every row with a coloured beam pair (`q → q`, `g → q`) | `u g` + jet (`g → g`), `u u~` + jet (`q → g`) |

## Tests

| test | compares with | cannot see |
|---|---|---|
| `integrated_terms_are_the_kernels_over_the_removed_region` | quadrature of K1's kernels, 1e-8 | which variable the dipoles are cut on; an error of a kernel away from its limits |
| `one_parameter_gives_the_printed_operators` | the printed `I(α)`, `K(x, α)` on real `B_ik`, five Borns | a term moved between `I` and `K` |
| `restricting_the_dipoles_moves_nothing` | `ΣD` over the real phase space, sampled without the dipoles' variables, against the integrated terms, five seeds | anything independent of `α`; the integrand's own wiring |
| `…_at_high_statistics` (ignored) | the same, the table above | the same |
| `two_jet_rate_does_not_depend_on_the_cut` | closed forms of `V + I`, `R − ΣD` and the sum | incoming partons |
| `z_production_does_not_depend_on_the_dipole_cut` | inclusive coefficient functions at `α = 0.1` | outgoing emitters or spectators |
| `the_parameter_is_in_the_unit_interval` | — | — |

What this closes of design row 9's blind spot is the `α`-dependent part. A constant in a FI or
IF integrated term that does not depend on `α` passes everything here.

**`α = 1`.** The added terms are exactly `0.0` there and no dipole is dropped. The 77 result
lines the existing `nlo::` tests print with `--nocapture` are identical at `c3a62ca` and here.
That compares printed digits, not bits.

## Mutations

Names shortened to their first words.

| change | tests that failed |
|---|---|
| sign of `T² ln²α` (FF) | `integrated_terms`, `one_parameter`, `restricting`, `two_jet_rate` |
| sign of `γ` (FI) | `integrated_terms`, `one_parameter`, `restricting` |
| sign of `P_reg ln α` (IF) | `integrated_terms`, `one_parameter`, `restricting` |
| FI term dropped | `one_parameter`, `restricting` |
| IF term dropped | `one_parameter`, `restricting` |
| II term dropped | `one_parameter`, `restricting`, `z_production` |
| colour-average ratio dropped | `one_parameter`, `restricting`, `z_production` |
| FF cut on `z̃_j` | `restricting`, `two_jet_rate` |
| FI cut on `z̃_j` | `restricting` |
| IF cut on `1 − x` | `restricting` |
| II cut on `1 − x` | `restricting`, `z_production` |
| `α` in the real part only, final–final | `two_jet_rate` |
| `α` in the integrated part only | `two_jet_rate`, `z_production` |
| `α` in the real part only, proton beams | `z_production` |

## Gate

At `14843b8` (sprint tip `c3a62ca` merged), with `CARGO_INCREMENTAL=0
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`:

| command | result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo test --workspace --no-fail-fast` | exit 0; 87 result lines, 2848 passed, 0 failed, 35 ignored |
| `python3 scripts/kb.py lint` (`pixi` is absent) | 0 errors |

The MadGraph net and the banked `nlo-drell-yan` target were not run: no amplitude or
colour code changed, and the PDF set was not fetched. The high-statistics table takes
17 minutes on 4 cores shared with other builds.

## Errors in the inputs

- The brief's `p p > e+ e- j` reading is superseded by S1's condition, as it says itself; the
  measurements bear S1 out in one respect: at `p_T(ll) > 40` GeV the relative error of the FI row was
  about twice that at 60 GeV for equal points.
- No misprint was found in the formulae used from hep-ph/0307268 or hep-ph/9806317.

## For downstream sessions

- **P1**: `α` is not exposed on any card or option. If wanted, it is one `set_dipole_cut`
  call after construction.
- Anyone who evaluates `k_operator` directly at `α < 1` must add `k_restriction`.
  `BoundBorn::collinear` does **not** include it, because a `PlusDistribution` has no term
  with a threshold in `x`; call `collinear_restriction` beside it.
- A Born with a jet at proton beams still needs sampling maps for the FI and IF dipoles. The
  integrated and subtraction sides are tested here for that class; the virtual is not.

## Found

Nothing to file.
