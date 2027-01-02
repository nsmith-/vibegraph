---
type: Session Report
title: "M1 report: scalar triangles and boxes with massive propagators"
description: "C_0 and D_0 for all-massive propagators in closed form with a bound per value, compared with COLLIER and OneLOop in quadruple precision at 509 massive points."
status: draft
tags: [nlo, one-loop, scalar-integrals, massive-loops, collier, oneloop, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-01}
sources: [15f6f15ba15cd1876819b76986bce74aec7b1330, 2bdb0756, 09025163ab01213b7cf07cfa20b25ec1ba0ea547]
---
Answers the brief [M1](M1.md). Branch `claude/mlh-M1`, started at `754c090`. The
integrals are commit `15f6f15b`, two more tests `2bdb0756`, and `09025163` is the
merge of `feat-nlo` on which the gate ran.

## Public signatures

No call changes. `ClosedForm::c0`, `ClosedForm::d0` and `oneloop::tensor_integrals`
now accept propagators that are **all** massive, with any real masses, equal or not.
The trait `oneloop::ScalarIntegrals` has two new provided methods:

```rust
fn c0_with_precision(&self, invariants: [f64; 3], masses: [f64; 3])
    -> Result<(Laurent, Option<f64>), ScalarIntegralError>;
fn d0_with_precision(&self, invariants: [f64; 6], masses: [f64; 4])
    -> Result<(Laurent, Option<f64>), ScalarIntegralError>;
```

The second value bounds the relative error; `None` means the accuracy the
implementation states for all its values (`ClosedForm::PRECISION`), which is what the
massless integrals return. `tensor::reduction::reduce` seeds its bounds with it, so the
bounds of tensor coefficients follow without work by the caller. Masses are squared and
the argument order is the one in the rustdoc of `oneloop/mod.rs`.

## What was built

- **Triangles**, `scalar/massive_triangle.rs`. Equal masses and a light-like leg:
  `[f(a) - f(b)]/(a - b)` with `f = L²/2`, with the addition theorem in place of the
  cancellation at `a → b`. Everything else: the sum over three edges of 't Hooft and
  Veltman (Nucl. Phys. B153 (1979) 365), with the notation of Denner, arXiv:0709.1075.
- **Boxes**, `scalar/massive_box.rs`. The formula of Denner, Nierste and Scharf (Nucl.
  Phys. B367 (1991) 637) as printed in Denner and Dittmaier, arXiv:1005.2076, eq.
  `D0p0res`. Orderings of the propagators are tried until one has a small bound. Where
  the two roots of its quadratic are close (forward limit, heavy masses) the difference
  is the mean of the derivative over the segment between them, by the eight-point Gauss
  rule that the massless boxes use for the same purpose. The closed form stays; the rule
  only removes a cancellation.
- **Refused by name:** massless and massive propagators together; a triangle whose legs
  no real momenta have, or with a vanishing Källén function (both allowed for equal
  masses with a light-like leg); two equal legs exactly on the threshold, where the
  integral diverges; the leading Landau singularity; a box in which every pair of
  propagators is separated by more than `(m_j - m_k)²`. No closed loop of one quark with
  real external momenta met any of these in 13 400 boxes and triangles of
  `g g > h g`, `Z` and pentagon kinematics.

## Accuracy

Relative to OneLOop in quadruple precision, scratch sample (not committed) of 28 300
random points; the committed bank of 499 points shows the same.

| integrals | median | 99 % | worst |
|---|---|---|---|
| boxes, top loop, one leg `H` or `Z`, threshold to 5 TeV, `1 - \|cos\|` down to `1e-6` | 3e-15 | 4e-14 | 6e-14 |
| the same, bottom loop | 4e-16 | 2e-13 | 1e-12 |
| boxes that a pentagon reduces to | 2e-15 | 1e-13 | 1.1e-12 |
| triangles, equal masses with a light-like leg | 2e-16 | 1e-15 | 3e-15 |
| triangles that a pentagon reduces to | 2e-16 | 3e-15 | 1.7e-14 |
| random boxes, equal and unequal masses | 5e-16 | 6e-15 | 5e-14 |
| random triangles, unequal masses | 4e-16 | 3e-13 | 5e-11 |

Where it degrades: a triangle with three off-shell legs where its Källén function or its
leading Landau determinant is small beside its terms, or with masses far above its legs
(5.8e-13 at `m²` a thousand times the legs); a box at masses far above its invariants
(5e-6 at `m² = 1e10` with invariants of order one, its bound growing in proportion to `m²`); a box of a
light quark in the extreme forward limit. Thresholds cost nothing: on them and `1e-6`
beside them the errors are below 1e-15.

No sampled error exceeds 0.6 of its bound. The bound is usually ten or more times the
error (up to 1.7e-11 in the bank for a bottom box whose error is 2e-13).

## Deviations from the brief

- Files outside my list: `oneloop/mod.rs` (the two provided trait methods, rustdoc) and
  `oneloop/tensor/reduction.rs` (`Subintegral::scalar` uses the bound). A bound that the
  reduction ignores would have been no bound. None of the four directories of the other
  session is touched.
- Masses may differ. COLLIER checks it, and the same formula covers it.
- `tests/oneloop_tensor_reference.rs` changed too: its massive entries flip with the
  scalar ones.

## Oracles and mutations

Counts of the bank: 868 compared, 77 refused (before: 359 and 87), 499 of them also
against quadruple precision. Tensor table: 53 entries compared through the closed forms
alone, 4 with supplied scalars (before: 42 and 15).

| test | compares against | cannot see | mutation that it fails on |
|---|---|---|---|
| `closed_forms_match_collier` | COLLIER, and OneLOop in quadruple precision against the returned bound | what COLLIER, OneLOop and the table's conversion share | all box and triangle mutations below |
| `massive_integrals_match_their_feynman_integrals` | quadrature over Feynman parameters on a deformed contour; no library, no formula of the module | errors below 1e-9 (triangles), 1e-4 to 1e-7 (boxes) | sign of an edge's absorptive part flipped; `iπ` flipped above threshold |
| `every_ordering_of_massive_propagators_agrees` | the integral itself, relabelled | symmetric errors | masses of two propagators exchanged |
| `thresholds_are_reached_from_both_sides` | continuity across `4m²` | an error on both sides alike | both roots on one side |
| `heavy_propagators_decouple` | the expansion in `p/m²` to first order | thresholds | treatment of close roots removed |
| `light_triangles_approach_the_massless_one` | the massless closed form | terms of order `m²`; boxes | sign of an edge's absorptive part |
| `the_complex_continuation_is_the_integral_along_the_path` | path integral of the derivative | the sheet the caller asks for | inversion term halved |
| `the_bound_of_a_scalar_integral_enters_the_reduction` | the bound of `d0_with_precision` | whether the bound is right | the integral's own bound ignored |
| `coefficients_match_collier` and the two component tests | COLLIER's tensors | as the first row | sign and mass mutations |
| generator, `gen_collier_reference.sh --check` | OneLOop against both COLLIER branches | an input wrong in both | two masses exchanged in the call of OneLOop: the generator stops |

Twelve mutations of the code were run one at a time in a worktree at `09025163`, on the
fourteen tests that see these integrals (all pass unmutated), and each fails one test at least:

| mutation | tests that fail |
|---|---|
| box: sides of the roots `r` exchanged, i.e. wrong sign of imaginary parts above threshold | 6, COLLIER, quadrature and orderings among them |
| box: both roots on one side | the same and the threshold test |
| box: masses of propagators 0 and 1 exchanged | 6, COLLIER, quadrature and orderings among them |
| triangle: sign of an edge's absorptive part | 6, COLLIER, quadrature and the massless limit among them |
| triangle with a light-like leg: `iπ` above threshold flipped | COLLIER (scalars and tensors), quadrature |
| triangle: masses rotated by one propagator | 6, COLLIER, quadrature and orderings among them |
| box: bound a fiftieth | COLLIER table (quadruple precision), orderings |
| triangle: bound a fiftieth | COLLIER table (quadruple precision) |
| box: close roots not treated | heavy masses, COLLIER table |
| reduction: the integral's own bound ignored | its own test only |
| dilogarithm: inversion term halved | 8 |
| box: normalisation at zero momenta | heavy masses only |

## Gate

Measured on `09025163ab01213b7cf07cfa20b25ec1ba0ea547`, with
`CARGO_INCREMENTAL=0` and no debug info.

| command | result |
|---|---|
| `cargo fmt --all --check` | passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | passed |
| the same with `--features vibegraph/extended-validation,vibegraph-lib/extended-validation` | passed |
| `pixi run --locked kb-lint` (with this report) | 0 errors, 11 warnings, none in this sprint |
| `cargo test --workspace --no-fail-fast` | 95 binaries, 3184 passed, 0 failed, 59 ignored (853 s) |
| hermetic worktree without submodules, at `8f72ea38` (`09025163` and this report), `cargo test --locked --workspace --no-fail-fast` | 95 binaries, 3184 passed, 0 failed, 59 ignored (857 s) |

`pixi` was not installed in this container; 0.84.1 from conda-forge was used outside the
checkout. `pixi run validate` was not run, as instructed.

## Errors in the brief

- "64 boxes with four masses" are boxes with four off-shell **legs** and massless
  propagators (`box.4m`). They need the four-mass massless box, which nothing here
  provides, and stay refused.
- Of the 23 banked massive entries 12 mix massless and massive lines and stay refused,
  as the brief allows. One more, the triangle with legs 50, 70, 200 and squared masses
  25, 9, 4, has legs that no real momenta have and stays refused. Ten flip.
- "Return an error bound as the massless functions do": those return none. They state
  one constant.

## For downstream sessions

- Nothing to call differently: give `tensor_integrals` the squared quark mass on every
  line. A loop with a massless line among massive ones is still refused, which covers
  any loop that is not closed on the heavy quark.
- An invariant exactly `0.0` is light-like and nothing else is. Pass exact zeros and not
  `1e-13` for a massless leg: the triangle with a light-like leg is the accurate one.
- OneLOop 3.7.2 and COLLIER's DD branch are not safe references for these integrals one
  by one; see below.

## Found

- **OneLOop 3.7.2 returns wrong finite parts without a warning** for some orderings of
  the propagators of boxes with four masses: 281 of about 7 900 random points at the order
  first tried. Also for triangles with a light-like leg and two equal legs, e.g. legs 0,
  160, 160 and `m² = 25`. Every such integral has orderings at which it agrees with both
  branches of COLLIER. The generator finds one and records it (`oneloop_ordering`,
  9 entries of the bank). Whether a MadLoop run that takes OneLOop for a
  heavy-quark loop asks for such an ordering I did not check.
- COLLIER's DD branch loses all digits in massive boxes near the forward limit; its COLI
  branch keeps about 4e-12 there.
- The massless box with four off-shell legs is still missing. No process of this sprint
  needs it.
- On exact thresholds the sides of the two coinciding roots have to be set apart by hand.
  The first version returned a wrong imaginary part of the size of the integral there;
  the banked points at `s = 4m²` found it, and points at `4m² ± 1e-4` did not.
