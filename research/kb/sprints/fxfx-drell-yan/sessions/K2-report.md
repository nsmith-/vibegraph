---
type: Session Report
title: "K2 report: FKS counterterms, n-body part and collinear remnants"
description: "The local limits, the integrated n-body terms and the collinear remnants, agreeing with aMC@NLO's 319 banked points and with closed-form NLO coefficients."
status: draft
tags: [nlo, fks, subtraction, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: code, resource: "https://github.com/nsmith-/vibegraph/commit/cb711eb8", title: "Counterterms, n-body part and collinear remnants"}
  - {id: engine, resource: "https://github.com/nsmith-/vibegraph/commit/098453aa", title: "The n-body part with engine virtuals; absent configurations"}
  - {id: integral, resource: "https://github.com/nsmith-/vibegraph/commit/70b5469e", title: "The collinear constants against their integral"}
  - {id: reference, resource: "https://github.com/nsmith-/vibegraph/commit/212d0c66", title: "The comparisons with aMC@NLO's points"}
---
`vibegraph-lib/src/nlo/fks/` holds `limits`, `nbody` and `remnant`, with 22
tests that run by default and 2 behind `extended-validation`. Every formula of
S1's sections 4 and 5 holds as printed except where the remnants exist
([errors](#errors-found)). One thing is not pinned to the bank: the *constant* of
the virtual with a jet, because the bank has bottom and top loops there and the
engine does not ([below](#the-virtual-with-a-jet)).

# Signatures

```rust
// limits.rs: σ̂ = (1 − y) ξ² |M|² in each limit, as the coefficient of g_s²
pub enum Splitting { Final(FinalSplitting), Initial(InitialSplitting) }
impl Splitting { mother(), emits_a_gluon(), is_initial(), reduced_kernel(z), azimuthal_kernel(z) }
pub struct LinkedBorn<'a> { momenta, n_in, partons, born, linked }
pub fn partons(pairs: &ColoredLegPairs, n_legs: usize) -> Vec<Option<Parton>>;
pub fn collinear(splitting, z: f64, s: f64, born: f64, born_along_q: Option<f64>) -> f64;
pub fn soft(born: &LinkedBorn, sister: usize, direction: &Momentum, one_minus_y: f64) -> f64;
pub fn soft_collinear(splitting, s: f64, born: f64) -> f64;

pub struct Subtraction { xi_cut, delta_initial, delta_final, soft_range, collinear_range }
impl Default for Subtraction                    // aMC@NLO's: 0.5, 1, 1, 0.5, 1
impl Subtraction { is_soft(&p), is_collinear(&p), is_soft_collinear(&p), prefactors(splitting, &p) -> Prefactors }
pub struct Measure { xi, xi_max, range, jacobian, s }          // Measure::ABSENT
pub struct PointMeasures { one_minus_y, event, soft, collinear, soft_collinear }
pub struct Prefactors { real, soft, collinear, soft_collinear }   // f_R, f_S, f_C, f_SC

// nbody.rs
pub struct ScaleCoefficients { constant, mu_r, mu_f }          // at(mu_r2, mu_f2, q2), +, * f64
pub fn gamma_prime(parton: Parton, n_f: u32) -> f64;
pub fn eikonal_integral(r: f64, log: f64) -> f64;
pub fn integrated(born: &LinkedBorn, parameters: &Subtraction, q2: f64, n_f: u32, born_power: u32) -> ScaleCoefficients;
pub fn one_loop(amplitude: &dyn VirtualAmplitude, momenta, born: f64, q2: f64) -> f64;
pub fn born_prefactor(soft: &Measure) -> f64;                  // f_n

// remnant.rs
pub fn dimensional_kernel(splitting: InitialSplitting, z: f64) -> f64;   // P̂'
pub struct RemnantPrefactors { collinear, subtraction, remainder, log_remainder }
pub fn collinear(parameters, splitting: InitialSplitting, point: &PointMeasures, q2: f64, born: f64) -> ScaleCoefficients;
pub fn soft_collinear(/* the same */) -> ScaleCoefficients;
```

# For downstream sessions

- **From K1's map to `Measure`**, for each `Kinematics` `k`: `xi =
  k.emission.xi`, `xi_max = k.xi_max`, `range = k.width`, `jacobian =
  k.measure ×` the Born's measure, `s = k.real.s_hat`. A `None` is
  `Measure::ABSENT`, whose weight is zero. `soft` takes `real.direction`; `q̂`
  is `real.transverse`. This is read from K1's branch; the two have not been
  compiled together.
- **Signs.** `soft`, `collinear` and `soft_collinear` return positive limits:
  subtract the first two and add the third. The remnants and the n-body terms
  are added.
- **`B(q̂)`** is `eval_spin_correlated_m2` with `q̂` as the polarisation, in every
  crossing, unmodified. Pass `None` only for a quark mother. The leg handle is
  `born.evaluator().spin_correlated_leg(leg)`.
- **Everything is a coefficient of `g_s²`**, on top of the Born's own couplings.
  `α_s/2π` is `g_s²/8π²` and is inside `one_loop`, `integrated` and the remnants.
- **`q2` is the Ellis–Sexton scale squared**, one value for `integrated`,
  `one_loop` and the remnants. The virtual needs no conversion constant.
- **Identical particles are the caller's.** `eval_m2` has no such factor. Event,
  counterterms and remnants take `ς/N(real)`, the n-body terms `1/N(Born)`.
  aMC@NLO's `σ̂` has `N(Born)/N(real)` in it and its `f` has `ς`.
- **The n-body terms are per Born**, not per sector. `born_prefactor` is for an
  integrand that evaluates them inside a sector and has no Born measure at hand;
  its `Measure::jacobian` must not contain `ς`.
- `born_power` is the power of `α_s` in the Born, for the `β0` logarithm.
- `fks/mod.rs` conflicts with K1's branch on merging; the union of the module
  lines is right, and `nlo/mod.rs` needs its one line once.

# Decisions where the brief was silent

- `1 − y` is the argument, not `y`, and `soft` takes it so that it cancels
  analytically where the sister is in the pair.
- Colour partons are given as `Option<Parton>` per leg, from the Born's
  `ColoredLegPairs`; no PDG number enters.
- `eikonal_integral` is `½(L + ln r)² + Li₂(1 − r) − π²/6` in the invariant `r`,
  which is regular for back-to-back legs, so that case has no branch of its own.
- The technical ranges `soft_range` and `collinear_range` are fields apart from
  `ξ_cut` and `δ`.
- The reference tests take `(ξ, y, φ)`, measures and Borns from the bank. They
  build the flavours' amplitudes with `Subprocesses`, not from the bank.

# Oracles

Tests without a prefix are hermetic; all paths are under `fks/`.

| test | compares against | cannot see |
|---|---|---|
| `limits`: `the_real_matrix_element_has_the_collinear_limit` | the real matrix element at `1 − y → 0`, every splitting, gluon mothers with azimuth | prefactors; terms that vanish in the limit |
| `limits`: `the_real_matrix_element_has_the_soft_limit` | the same at `ξ → 0`, Borns with up to four coloured legs | prefactors |
| `limits`: `the_limits_meet` | soft and collinear limits against the soft-collinear one | an error common to them |
| `limits`: `prefactors_reproduce_a_point_of_the_reference` | S1's point of its section 9 | other regions of `(ξ, y)` |
| `nbody`: `eikonal_integral_is_an_angular_integral`, `…is_the_printed_one` | a numerical angular integral; the printed form | how the integrals are summed |
| `nbody`: `the_collinear_terms_are_the_integral_over_the_splittings` | the collinear integral done numerically, legs away from `√ŝ/2` | the soft terms |
| `nbody`: `quark_pair_production…`, `a_scalar_decaying_to_gluons…` | total rates (2 for `q q̄`), three settings of `(ξ_cut, δ)` | energy logarithms: every leg has `√ŝ/2` |
| `nbody`: `the_ellis_sexton_scale_drops_out`, `…boost_invariant`, `the_born_prefactor…` | independence of `Q`, of the frame; the emission volume | constants |
| `nbody::loop_tests` (extended) | independence of `Q` with the engine's virtuals | constants |
| `remnant`: four `…has_its_coefficient_function` | `q q̄`, `g q̄`, `g g`, `q g` coefficients on test luminosities, 5 settings of the parameters, 2 of the scales | the azimuthal term, which integrates to zero |
| `remnant`: `kernels_are_the_splitting_functions` | the four-dimensional kernels | `P̂'` |
| `reference_tests` (four, and one extended) | aMC@NLO's points, below | `δ ≠ δ_S`, `ξ_cut ≠ ξ_Scut`: the bank has one setting |

# Against aMC@NLO

319 points of 16 directories, in `validation/nlo/fks/`. The bank has 14 digits;
deviations are divided by `1 + 10⁻³/(1 − y)`, the loss from reading `y`.

| quantity | worst deviation | tolerance |
|---|---|---|
| `f_R, f_S, f_C, f_SC`, `f_dc, f_1 … f_4`, `f_n` | 3.7e-12 | 1e-11 |
| Born, colour links, `σ̂` at soft, collinear and soft-collinear points | 4.3e-12 | 1e-9 (soft: 1e-11) |
| `σ̂` of the event, 314 points | 3.1e-10 | 1e-9 |
| weights of types 1 to 6, each with its coefficients of 1, `ln μR²`, `ln μF²` | 3.7e-12 | 1e-11 |
| the virtual of a lepton pair, 40 points | 3.4e-12 | 1e-9 |
| the virtual with a jet: scale dependence, 36 points | 9.2e-10 | 1e-8 |

A counter-event is active here exactly where the bank has its weight.

## The virtual with a jet

aMC@NLO's differs from the engine's by up to `12 × (α_s/2π) B`. The bank's notes
say its loops include bottom and top, which the engine leaves out. To check that
this is all of it, I ran MadLoop (pinned MadGraph, `gen_madloop_poles.py`'s driver)
at the bank's own momenta, outside the repository. In units of `(α_s/2π) B`:

| MadLoop | against | points | largest deviation |
|---|---|---|---|
| with `b` and `t` | the bank, `u ū → e⁺e⁻ g` and `u g → e⁺e⁻ u` | 175 | 7.7e-10 |
| without | the engine, all four Borns with a jet | 211 | 7.9e-11 |

So the engine and the bank are both right, for different loop content. This was
run by hand and is not a test. The committed test uses that the heavy part is
finite and hence the same at every scale.

# Mutations

Made by a runtime switch in a scratch build whose unmutated run passes. The
first set, 30, ran before the bank's tests existed:

- *Kernels and signs:* `P̂'` sign, the remnant's `ln` factor, its `1/z`, its `μF`
  sign, `γ'_q` off by `C_F/2`, `γ'_g`'s `N_f` term, eikonal `π²` and `Li₂` sign,
  the soft sum's sign in `𝒬` and in `soft`, the sister's energy, swapped links,
  the energy logarithm of `𝒬`, the azimuthal term dropped or flipped, the
  spacelike `gg` and `qg` azimuthal kernels, the `gg` kernel, the soft-collinear
  factor, the `β0` power.
- *Prefactors and gates:* `f_3`, `f_n`, no `δ` logarithm, no soft remainder, its
  end point, the soft gate open, the remnant ungated, `ξ_cut`'s squared
  logarithm, `μF` in the n-body part. *Virtual:* its scale.

All are caught, one only after a test was added. The second set, 9, ran with the
bank's tests in place; all are caught, and all but one of them by the bank too:

| mutation | caught by the bank's test of |
|---|---|
| `Q²` of the virtual off by 1 % | the virtual |
| a constant of `0.01 (α_s/2π) B` in the virtual | the virtual (lepton pair) |
| `f_n` doubled | the prefactors |
| `f_3` doubled | the prefactors |
| the remnant ungated | none; by the four coefficient functions |
| the remnant's `μF` sign | the weights |
| no soft remainder in `f_S` | the prefactors, the weights |
| the soft gate open | the prefactors |
| the soft remainder's end at `ξ_max` | the prefactors, the weights |

What they taught:

- The sign of `−2γ ln(2E/√ŝ)` in `𝒬` **survived** the first set of tests, since in
  every total rate `E = √ŝ/2`. `the_collinear_terms_are_the_integral…` was written
  for it and catches it.
- A dropped or flipped azimuthal term was seen by the collinear-limit test alone.
  The bank's `σ̂` at gluon mothers holds it too; that was not tried by mutation.
- An ungated remnant is not seen by the bank's prefactors, which aMC@NLO prints
  whether active or not and the test compares only where active.

# Gate

On `212d0c66`, the last commit with code.

| command | result |
|---|---|
| `cargo fmt --all --check` | clean |
| `cargo clippy --workspace --all-targets -- -D warnings` | `Finished`, no warning |
| `cargo clippy -p vibegraph-lib --all-targets --features extended-validation -- -D warnings` | `Finished`, no warning |
| `cargo test --workspace --no-fail-fast` | 89 test binaries: 2884 passed, 0 failed, 37 ignored |
| `cargo test --locked --workspace --no-fail-fast`, a checkout without the submodule | 89 test binaries: 2884 passed, 0 failed, 37 ignored |
| `cargo test -p vibegraph-lib --lib --features extended-validation nlo::fks` at `opt-level = 0` | `test result: ok. 24 passed; 0 failed` |
| `python3 scripts/kb.py lint` (`pixi` is absent here) | 0 errors, 11 warnings, none on this file |

The other tests behind `extended-validation` were not run, nor `pixi run validate`.

# Errors found

- **S1, section 5a: the remnants do not exist "whatever `y` is".** They have a
  weight only where the collinear counter-event does, `y > 1 − δ_S`; the
  soft-collinear ones also need `ξ < ξ_Scut`. The `1/δ_S` in `f_dc` makes up for
  it. The bank and the coefficient functions both show it.
- **The bank's `fks_parameters`** say that the collinear subtraction "covers the
  whole range of y". With `δ_S = 1` it covers `y > 0`.
- **`points.json` is not JSON:** 24 entries of `born.poles` are `-Infinity`.
  Python reads it, `serde_json` does not. The test replaces them before parsing.
- **Five events of the bank have another process's `σ̂`:** `llj P0_ug_uemep` n =
  692 and 1312; `llj_ptj100 P0_ug_uemep` n = 435 and 116; `llj_ptj100
  P0_uux_emepg` n = 106. There the event fails the cuts, `y < 0` and `i` is a
  quark, so that the sector contributes nothing and aMC@NLO leaves in place the
  matrix element of its `nbody_sector`. The values equal that process's to 12
  digits. The test skips these five and asserts the count.

S1's open questions 2 (soft limit with four coloured legs) and 3 (`B(q̂)` from
`eval_spin_correlated_m2`) are answered: both hold.

# Found

- The bank's `llj` variants need runs without `b` and `t` loops, as F2 decides,
  before the virtual's constant with a jet can be a committed test.
- `CorrelatedBorn` has no accessor for its spin-correlated legs; a caller goes
  through `evaluator()`.
- `gen_madloop_poles.py` cannot run two generations at once on a fresh pinned
  tree: both compile CutTools in it and one fails, while MadGraph exits 0.
