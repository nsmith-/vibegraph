---
type: Session Report
title: "L2 report: tensor reduction"
description: "Passarino–Veltman reduction up to four propagators and rank four with rational terms and a rounding-error bound: signatures, oracles and their blind spots, 20 mutations, and where the plain reduction fails."
status: draft
tags: [nlo, one-loop, virtual, tensor-reduction, report, sprint-one-loop-engine]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: commit, resource: "https://github.com/nsmith-/vibegraph/commit/bc13f2a555bcff046ac03f9f1c1e1dcc382f9cc4", title: "feat(oneloop): tensor reduction up to four propagators and rank four"}
  - {id: collier, resource: "https://github.com/nsmith-/vibegraph/commit/5e3a14636938f570145ced8a9075a6f5351e79f3", title: "test(oneloop): the tensor reduction against COLLIER coefficients"}
---
Branch `claude/one-loop-L2`, forked at `bb38edb`. Brief: [L2](L2.md). Code:
`vibegraph-lib/src/oneloop/tensor/` (`mod.rs`, `reduction.rs`,
`contraction.rs`, `tests.rs`); no other source file changed. Equation names are
the `\label`s of Denner and Dittmaier, hep-ph/0509141.

## Public interface

`oneloop::tensor`:

```rust
pub struct Estimate { pub value: Laurent, pub error: f64 }   // error: absolute bound, on each of the three coefficients
Estimate::relative_error(&self) -> f64;                      // ≥ 1: no digit known
```

`oneloop::tensor::reduction`:

```rust
Propagators::tadpole(m0);  ::bubble(p10, [m0, m1]);  ::triangle([p10, p21, p20], [m; 3]);
Propagators::quadrangle([p10, p21, p32, p30, p20, p31], [m; 4]);     // ScalarIntegrals' argument order
pub fn reduce(scalars: &dyn ScalarIntegrals, scalar_precision: f64, propagators: &Propagators, rank: usize)
    -> Result<TensorCoefficients, TensorError>;                      // all ranks up to `rank` ≤ N
TensorCoefficients::get(&self, indices: &[usize]) -> Estimate;       // &[] scalar, &[0,0,1,2] = T_0012, any order
enum TensorError { Scalar(ScalarIntegralError), SingularGram { propagators }, RankTooHigh { rank, propagators } }
```

`oneloop::tensor::contraction`:

```rust
Numerator::zero(rank);  .coefficient(&[mu, nu, …]) -> Complex64;  .coefficient_mut(&[…]) -> &mut Complex64;
pub fn contract(coefficients: &TensorCoefficients, offsets: &[LorentzVector<f64>], numerator: &Numerator) -> Estimate;
```

**Storage of the numerator.** One number per monomial in the contravariant
components `[E, x, y, z]`, 70 for rank four: the coefficient of the monomial,
i.e. `n_{μ1…μP}` times the number of its index permutations. `N(q)` is then a
plain sum, products of numerators need no multiplicities, and no metric
appears: `a·q` has coefficients `[a⁰, −a¹, −a², −a³]`.

**No tensor components are built.** Each covariant meets the numerator through
`□^m Π(p_i·∂)^{e_i} N_P / (2^m m! Π e_i!)`.

## Method

- `T_00…` from eq. `PVrecursionD1` with the paper's `(D − 4)T_00…` resummed into
  the prefactor `1/(2(D + P − 1 − N))`, expanded with `times_analytic`. At
  `D = 4` its denominator is `2(3 + P − N) ≥ 2`; nothing divides by `D − 4`.
  Nothing is added by hand for the rational terms.
- `T_i…` from eq. `PVrecursionD2`. A mixed coefficient is reached from several
  right-hand sides; the one with the smallest bound is kept.
- Integrals with all masses and invariants zero are zero and are never asked of
  the supplier.
- **Conditioning** is a running error bound carried by every number, not a
  condition number. It starts from `scalar_precision` and includes the rounding
  of the invariants' sums and the measured residual of the inverse Gram matrix.

## Deviations from the brief

- **Numerator tensors have lower indices** (`n_{μ…} T^{μ…}`), so that the
  polynomial is in the components a numeric code holds.
- **`scalar_precision` is an argument of `reduce`.** The trait does not say how
  accurate its values are, and the bound is meaningless without it.
- **The bubble with `p² = 0` and a massive line is a closed form**
  (eqs. `eq:b1`, `eq:fn`), not a reduction: its Gram matrix is identically zero,
  and it occurs inside every triangle with a massless leg and a massive line.
  It is the only place that uses `ScalarIntegrals::mu2`.
- **Gauss–Legendre nodes** in the tests come from `nalgebra`'s eigenvalues of the
  Jacobi matrix (Golub–Welsch), pinned on monomials up to degree 47, to avoid a
  manifest edit that could collide with L1.

## Gate

At the workspace profile, on the committed code:

| Command | Result |
|---|---|
| `cargo fmt --all --check` | exit 0, no output |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0, ``Finished `dev` profile [optimized] target(s)`` |
| `cargo test --workspace --no-fail-fast` | exit 0; summed over its `test result: ok` lines: 85 result lines, 2720 passed, 0 failed, 31 ignored |

17 of the tests are this module's.

`pixi` is not installed here; `python3 scripts/kb.py lint` (what
`pixi run kb-lint` runs): 0 errors.

## Oracles

Deviations are relative to the largest of the three Laurent coefficients.

| Test | Compares against | Measured | Tolerance | Cannot see |
|---|---|---|---|---|
| `coefficients_match_feynman_parameter_integration` | 28-point-per-axis Feynman-parameter quadrature, three massive Euclidean points per `N`, every coefficient | table below | 1e-12, 1e-11, 1e-10, 1e-9 at ranks 1–4 | anything in the contraction; infrared poles; an error in the shared Feynman formula. Rank 0 is an identity |
| `ultraviolet_poles_match_the_closed_forms` | the paper's appendix `se:tendiv`, zero where it lists nothing | — | 1e-12 | finite parts |
| `light_like_bubbles_…` (two tests) | quadrature; closed forms for one massless line | 1.3e-15 | 1e-13; 1e-14 | — |
| `renaming_massive_…`, `renaming_massless_propagators_leaves_the_integral` | all `N!` orderings, random full-rank numerators | 5e-12; 1.3e-13 | 3e-11; 3e-12 | rational terms; **the metric's sign and the `{gg}` symmetry factor** |
| `cancelling_a_massive_…`, `cancelling_a_massless_propagator_…` | `(q² − m_0²)L`: a lower-point integral plus the `q̃²` integrals of arXiv:0903.0356, eqs. `2int`–`4int` | 2.7e-14 (massive) | 1e-12; box 1e-11 | an error shared with the lower-point integral |
| `contracting_with_an_offset_cancels_massless_propagators` | `2p_k·q + p_k²` as a difference of triangles, ranks 1–4 | 7e-13 | 1e-11 | an error in those triangles |
| `double_poles_are_soft_limits_of_the_numerator` | `Σ_k N(−p_k)/(st)` for the box, any rank; `D_i` has `−1/(st)` | 1.3e-13 | 1e-11 | the rest of the series |
| `massless_triangle_has_its_rational_term` | `C_00 = ¼(B_0 + 1)` | — | 1e-14 | — |
| `the_error_bound_covers_the_loss_near_a_vanishing_gram_determinant` | quadrature, third offset moved into the plane of the others | error/bound ≤ 0.23 | < 1 | errors below 1e-13 |
| `the_error_bound_covers_the_massless_box_near_the_beam` | spread of the 24 orderings, down to 1e-5 from either beam | ≤ 2.5e-4 | < 1 | an error common to all orderings |
| `the_error_bound_covers_inaccurate_scalar_integrals` | scalars off by 1e-8, declared and undeclared | 1.0; > 600 | ≤ 1; > 1 | — |

Agreement with the quadrature, worst of three points:

| | worst relative deviation |
|---|---|
| `B_1`, `B_00`, `B_11` | 2e-16, 3e-16, 8e-16 |
| `C_1`, `C_2`; `C_00` | 3e-15, 3e-15; 1e-15 |
| `C_11`, `C_12`, `C_22` | 6e-15, 1.2e-14, 1.1e-14 |
| `C_001`, `C_002` | 4e-15, 4e-15 |
| `C_111`, `C_112`, `C_122`, `C_222` | 2.5e-14, 7e-14, 7e-14, 3e-14 |
| `D_1`, `D_2`, `D_3`; `D_00` | 2.8e-14, 1.3e-14, 3.6e-14; 2.1e-14 |
| `D_11`, `D_12`, `D_13`, `D_22`, `D_23`, `D_33` | 2.2, 2.4, 3.6, 1.7, 2.4, 3.0 (e-13) |
| `D_001`, `D_002`, `D_003` | 1.0e-13, 7e-14, 1.2e-13 |
| `D_111`, `D_112`, `D_113`, `D_122`, `D_123` | 1.0, 2.4, 2.8, 3.9, 4.8 (e-12) |
| `D_133`, `D_222`, `D_223`, `D_233`, `D_333` | 3.4, 2.1, 4.4, 2.3, 1.7 (e-12) |
| `D_0000` | 2.8e-14 |
| `D_0011`, `D_0012`, `D_0013`, `D_0022`, `D_0023`, `D_0033` | 4.1, 9.4, 8.0, 7.2, 9.1, 5.8 (e-13) |
| `D_1111`, `D_1112`, `D_1113`, `D_1122`, `D_1123` | 0.5, 2.5, 1.6, 5.0, 6.6 (e-11) |
| `D_1133`, `D_1222`, `D_1223`, `D_1233`, `D_1333` | 2.7, 5.0, 9.8, 5.7, 2.2 (e-11) |
| `D_2222`, `D_2223`, `D_2233`, `D_2333`, `D_3333` | 1.9, 5.6, 4.9, 2.1, 0.8 (e-11) |

The growth with rank is the quadrature's own last digits in `D_0`, multiplied by
the inverse Gram matrix once per rank.

## Against COLLIER

Added after the hand-back, on the sprint branch merged at `e4fd239` or later (L1's
`ClosedForm` and R1's tables): `vibegraph-lib/tests/oneloop_tensor_reference.rs`,
hermetic. **No disagreement with the table**; no source file of the reduction
changed.

**Scalar integrals used.** `ClosedForm` wherever it does not refuse. Otherwise the
table: an entry's own scalar is its `"0"`, and the massive triangles inside a box
are solved from its `D_0`, `D_i` and `D_00` by the momentum and metric
contractions. So rank 0 of the massive triangles and the four-mass boxes, and
rank 0, rank 1 and `D_00` of the massive boxes, are identities there and no test.

`coefficients_match_collier`: 57 entries away from the Gram sequences. Largest
relative error / largest relative bound, by rank:

| Configuration | 0 | 1 | 2 | 3 | 4 |
|---|---|---|---|---|---|
| bubbles (12 entries) | 4e-15 / 1e-14 | 8e-15 / 4e-14 | 1e-14 / 4e-13 | | |
| `triangle.1m`, `2m`, `3m` | 6e-16 / 1e-14 | 3e-15 / 1e-13 | 1e-14 / 2e-12 | 6e-14 / 2e-11 | |
| `triangle.massive` | identity | 7e-15 / 5e-13 | 9e-14 / 2e-11 | 1e-12 / 4e-10 | |
| `box.0m` | 2e-16 / 1e-14 | 1e-15 / 5e-14 | 4e-15 / 4e-12 | 2e-14 / 2e-11 | 1e-13 / 1e-10 |
| `box.1m` | 8e-16 / 1e-14 | 6e-15 / 1e-13 | 1e-14 / 7e-12 | 1e-13 / 2e-10 | 1e-12 / 6e-9 |
| `box.2m-easy` | 1e-15 / 1e-14 | 2e-14 / 1e-12 | 2e-12 / 5e-10 | 1e-10 / 8e-8 | 1e-8 / 1e-5 |
| `box.2m-hard` | 1e-15 / 1e-14 | 4e-15 / 3e-13 | 4e-14 / 3e-11 | 4e-13 / 8e-10 | 3e-12 / 1e-8 |
| `box.3m` | 3e-14 / 1e-14 | 9e-13 / 1e-11 | 2e-11 / 3e-9 | 3e-10 / 2e-7 | 3e-9 / 9e-6 |
| `box.4m` | identity | 8e-15 / 2e-13 | 4e-14 / 1e-11 | 3e-13 / 6e-10 | 3e-12 / 2e-8 |
| `box.massive` | identity | identity | 1e-13 / 1e-10 | 7e-12 / 1e-8 | 2e-10 / 8e-7 |

Tolerances 1e-13, 1e-11, 2e-10, 3e-9, 1.5e-7 by rank plus twice the table's
`quad_rel`; the bound is asserted as well. The rank-0 bound of `box.3m` is below
its error because the table's own error there is 3e-14.

`components_match_collier`: all contravariant components of the seven entries that
have them, one monomial at a time, 2.2e-14 at worst (tolerance 1e-12).

`the_error_bound_covers_the_gram_sequences`: 42 entries. Boxes with massless lines,
relative error / bound:

| `gram_ratio` | rank 1 | rank 2 | rank 3 | rank 4 |
|---|---|---|---|---|
| 1.9e-1 | 2e-15 / 1e-13 | 1e-14 / 4e-12 | 2e-13 / 1e-10 | 2e-12 / 3e-9 |
| 1.5e-2 | 2e-14 / 3e-12 | 4e-12 / 1e-9 | 1e-9 / 9e-7 | 4e-7 / 3e-4 |
| 9.8e-4 | 1e-13 / 4e-11 | 4e-10 / 4e-7 | 2e-6 / 4e-3 | 1e-2 / 20 |
| 6.1e-5 | 7e-12 / 7e-10 | 1e-7 / 1e-4 | 7e-3 / 20 | 6e2 / 1e6 |

The largest error/bound over all sequences, judged where `quad_rel` is known, is
0.043. The bound overstates by 10² to 10⁴ here.

Mutations, the list below repeated against this file: 17 of 20 caught, the metric's
sign and symmetry factor by `components_match_collier`. Not caught: the unrefined
inverse, the accepted singular Gram matrix, the missing rank check. The unit tests
catch those three.

A first version integrated the massive triangles over a deformed contour. It did
not converge above threshold (rank 0 off by up to 1e-3 before any reduction) and
was replaced; the numbers above do not depend on it.

Gate with this file: `cargo fmt --all --check` exit 0; `cargo clippy --workspace
--all-targets -- -D warnings` exit 0; `cargo test --workspace --no-fail-fast` exit
0, 2742 passed, 0 failed, 31 ignored.

## Where the plain reduction fails

Massive box, `h` the distance of the third offset from the plane of the first
two (offsets of order one, so the Gram determinant falls as `h²`). Worst
coefficient of each rank, relative error / bound, first mass set:

| `h` | rank 1 | rank 2 | rank 3 | rank 4 |
|---|---|---|---|---|
| 1 | 1e-14 / 1e-13 | 6e-14 / 1e-11 | 4e-13 / 2e-10 | 2e-12 / 3e-9 |
| 0.1 | 4e-14 / 7e-12 | 3e-11 / 2e-8 | 3e-9 / 2e-5 | 2e-7 / 2e-2 |
| 0.01 | 3e-11 / 7e-10 | 4e-7 / 2e-4 | 3e-3 / 23 | 38 / 2e6 |
| 0.001 | 8e-9 / 7e-8 | 8e-3 / 2 | 8e3 / 2e7 | 8e9 / 2e14 |

- The error grows as `1/h²` per rank. Rank four has no digit left below
  `h ≈ 0.02`, rank three below `h ≈ 0.005`.
- The bound never understated the error (factor 1; largest ratio 0.23). It
  **overstates** it, by 10 to 100 at rank one and 10² to 10⁵ at rank four, so
  a cut on it rejects points that are still good.
- Massless box, one random rank-four numerator, 2000 points flat in `cos θ`:
  the bound exceeds 1e-6 on 2.7 % and 1e-4 on 1.0 %. The four orderings tried
  gave the same counts. (Scratch measurement, not in the tests.)

## A defect the last oracle found

The near-beam test failed at first, by a factor 1.9. I first blamed the test's
momenta (`sqrt(1 − cos²)` loses about 100 ulp there); fixing them did not cure
it. Single coefficients of the box were 6 times outside their bounds. An LU
inverse `X` has a small `ZX − 1`, but the solution `X·rhs` is off by `XZ − 1`,
which can be larger by the condition number. `Gram::new` now takes one Newton
step and puts the measured residual into the bound. The spread at 1e-5 from the
beam fell from 7e-7 to 1.5e-11. The Gram-line test had passed throughout.

## Mutations

Run in a scratch crate holding a copy of the module; all 20 were caught. One
later edit, for a clippy lint, turned the `1/(2^m m!)` factors into a table; the
mutations were not repeated after it.

| Change | Caught by (selection) |
|---|---|
| no `O(ε)` term in the metric prefactor | Feynman, both `cancelling_…`, `massless_triangle_…`; **not** renaming |
| metric prefactor `a` off by one | the same, UV poles |
| wrong sign in the shift of the integral without propagator 0 | 11 tests, both renaming tests among them |
| lower-point indices not compressed | 11 tests |
| `T_00` weight 1 for 2 in the Gram system | Feynman, renaming, `contracting_…`, UV poles |
| sign of the masses in `f_n` | Feynman, massive renaming |
| `D_0` arguments `p20`, `p31` swapped | Feynman, massive renaming |
| sign of the `f_n T_J` term | double poles, and 10 others |
| light-like bubble: series starts one term late | `light_like_bubbles_match_…` only |
| light-like bubble: `m_0 = 0` constant dropped | `light_like_bubbles_with_one_massless_line` only |
| light-like bubble: `μ² = 1` | both light-like tests |
| Euclidean metric in the contraction | both `cancelling_…`, `contracting_…`; **not** renaming |
| no `1/m!` for two metric tensors | the same three; **not** renaming |
| no `1/e_i!` for repeated momenta | renaming, double poles, `cancelling_…` |
| inverse not refined, residual assumed one ulp | `…_near_the_beam` only |
| input errors not propagated into the bound | all three bound tests, renaming |
| Gram defect dropped, bound scaled by 0.2 | all three bound tests |
| scaleless integrals sent to the supplier | `scaleless_integrals_vanish`, six massless tests |
| singular Gram matrix accepted | `integrals_without_a_reduction_are_errors` |
| rank check removed | the same |

## For downstream sessions

- **`q²` in a numerator is four-dimensional.** `contract` traces with a
  four-dimensional metric. The `(D − 4)`-dimensional part (`q̃²`, the `R_2`
  terms) is the amplitude code's to add; its integrals are in arXiv:0903.0356,
  and equal `(D − 4)` times the trace coefficients here.
- **Offsets must agree with the invariants to rounding.** The bound assumes it.
  Near a small Gram determinant a mismatch of 100 ulp is magnified unseen.
- **`scalar_precision` for L1** should be the measured accuracy of its functions,
  not `f64::EPSILON`.
- **COLLIER comparison (L3).** `get(&[0, 0, 1, 2])` is `D_0012`. COLLIER's
  coefficient arrays count `00` pairs in the first index; R1's table has already
  converted that, and agrees (above).
- **Exact zeros matter.** A massless bubble or triangle with no scale is skipped
  only if every argument is exactly `0.0`.
- **Cost**, release build, massless rank-four box: 27 µs to reduce, 17 µs per
  contraction. `contract` recomputes shared derivative prefixes, and a caller
  with many numerators at one point should add them up before contracting.

## Errors in the brief

- The brief's oracle 3 (shift covariance) is said to see "assembly errors the
  coefficient test cannot". It is blind to those involving the metric tensor,
  whose terms a shift leaves alone; two mutations show it. The propagator
  cancelling tests cover them.

## Found

- **A tighter bound.** At rank four the bound overstates by 10² to 10⁵, because
  errors of different coefficients that share a source are added as if
  independent. Closing it: propagate the response to each scalar integral
  separately, or compare two propagator orderings, and measure the rejected
  fraction on real phase-space points before the rescue work is sized.
