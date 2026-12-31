---
type: Session Report
title: "L1 report: the massless-propagator scalar integrals, in every channel"
description: "ClosedForm implements ScalarIntegrals: all A0 and B0, massless C0 and D0 up to three off-shell legs; checked by numerical integration in every channel and on R1's COLLIER table; polylog is LGPL-3.0-only, which needs a decision."
status: draft
tags: [nlo, one-loop, virtual, feature, report, sprint-one-loop-engine]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: impl, resource: "https://github.com/nsmith-/vibegraph/commit/a81968a", title: "Commit a81968a: the scalar integrals and their tests"}
  - {id: collier, resource: "https://github.com/nsmith-/vibegraph/commit/6ab65f0", title: "Commit 6ab65f0: the comparison with COLLIER's table"}
---
The brief is [L1](L1.md), extended while it ran by the manager's request to
compare with [R1's COLLIER table](R1-report.md). Everything it asks for is implemented and tested.
**One decision is needed before a release**: the `polylog` crate the brief and
[E1](../decisions/E1-in-tree-tensor-integrals.md) name is licensed
LGPL-3.0-only, and this workspace is `MIT OR Apache-2.0` (see Found, 1).

## Public interface

In `vibegraph-lib/src/oneloop/scalar/mod.rs`:

```rust
#[derive(Clone, Copy, Debug)]
pub struct ClosedForm { /* mu2 */ }
impl ClosedForm { pub fn new(mu2: f64) -> ClosedForm }  // panics unless 0 < mu2 < ∞
impl ScalarIntegrals for ClosedForm { /* mu2, a0, b0, c0, d0 */ }
```

Nothing else is public. `oneloop/mod.rs`, `laurent.rs` and `tensor.rs` are
unchanged. The files are `scalar/{mod,dilog,bubble,triangle,four_point,tests}.rs`.
`polylog = "2.6"` is new in `vibegraph-lib/Cargo.toml`; `Cargo.lock` gains that
one package.

## Where the formulae come from

arXiv was reachable; the sources were fetched and read.

- `A_0`, `B_0`: Ellis and Zanderighi (EZ), arXiv:0712.1851, sec. 4.1 and 4.2.
  `B_0` is written in the inverse roots `t = 1/γ`, which stay regular at
  `p² → 0`.
- `C_0` with one and two off-shell legs: EZ triangles 1 and 2. With three legs
  EZ give no formula (they call the FF library), so it is the standard
  dilogarithm form in `z, z̄`. I derived its continuation; the numerical
  integral is its only check.
- `D_0`: EZ boxes 1 to 5, which are Bern, Dixon and Kosower's.
- Near `s t = p₂² p₄²` the easy and three-leg boxes are evaluated as a divided
  difference (an eight-point Gauss rule over the elementary derivative)
  instead of EZ's first-order expansion in `1 − r`. The same device covers the
  zero of the three-leg triangle's Källén function.

## Deviations from the brief

- **The numerical integrals use a trapezoidal rule in `ln(x/(1 − x))`**, not
  nested Gauss–Legendre. It converges geometrically through the logarithmic
  end-point singularities these integrands have.
- **The continuation oracle is mostly exact, not an extrapolation.** The Feynman
  parameters are rotated by phases, which reaches the real invariants directly
  in 70 of the 76 box sign patterns and in all triangle ones. The other 6
  contain the leading Landau singularity; there the invariants are complex and
  the result is extrapolated, as the brief suggests.
- **One oracle was added**: the divergent triangles integrated at `ε < 0`,
  where they converge. It closes the dimension shift's blind spot.
- **`D_0` accepts all 24 orderings of the propagators**, not only the 8 that
  keep the legs cyclic, because the massless Feynman integral has that symmetry.
  So a vanishing `p20` or `p31` works when some ordering gives one of the five
  boxes.
- **More refusals than the brief lists**: degenerate boxes (below), the
  exact leading Landau singularity, a negative squared mass, and a non-finite
  argument.

## Gate

At the workspace profile, with `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0` (disk use only).

```text
$ cargo fmt --all --check                                   -> rc 0, no output
$ cargo clippy --workspace --all-targets -- -D warnings     -> Finished `dev` profile; rc 0
$ cargo test --workspace --no-fail-fast                     -> rc 0; 85 test binaries,
                                                               2721 passed, 0 failed, 31 ignored
$ cargo test --workspace --test oneloop_scalar_reference
test closed_forms_match_collier ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
$ cargo test --workspace --lib oneloop
test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 1792 filtered out; finished in 4.95s
```

The COLLIER test was written after the full run had started, so it ran by itself;
the library sources are the same in both. The totals are sums over the run's
`test result` lines. `kb.py lint`, run with a private Python environment because
`pixi` is absent here, gives 0 errors. The `extended-validation` gates were not
run: they need reference data this session does not have.

## Oracles

Agreement is the worst case measured; "off" is relative.

| Test (`oneloop::scalar::tests` unless noted) | Compared with | Measured / tolerance | Cannot see |
|---|---|---|---|
| `dilog::tests::the_dependency_has_the_known_values` | exact constants: `1`, `−1`, `1/2`, unit circle, across the cut | passes at 4e-15 (real), 1e-13 (cut) | errors away from the listed points |
| `dilog::tests::the_continuation_is_the_integral_along_the_path` | `Li₂(1 − r)` integrated along `ln r → ln r ± iπ, ± 2πi` | passes at 1e-12 | the caller asking for the wrong sheet |
| `bubble_matches_its_feynman_integral` | deformed-contour integral; 6 mass pairs, 16 `p²` | 1.9e-10 / 1e-9 | the pole (asserted by value) |
| `bubble_on_its_threshold` | the closed value at a double root | passes at 3e-7 (square-root approach) | anything off threshold |
| `tadpole_follows_from_the_bubble` | `A_0 = m² (B_0(0; m, m) + 1)`, bubble integrated | passes at 1e-10 | the pole (asserted by value) |
| `three_leg_triangle_matches_its_feynman_integral_in_every_channel` | rotated-contour integral; 9 shapes × 8 sign patterns | 9.0e-12 / 1e-10 | the divergent triangles |
| `divergent_triangles_are_the_integral_above_four_dimensions` | the integral at `ε < 0`, Laurent coefficients by interpolation | 4.5e-7 / 3e-6 | continuation (Euclidean only) |
| `boxes_match_the_six_dimensional_box` | rotated-contour `D = 6` box through the dimension shift; 70 sign patterns; poles cancel to 1e-13 | 9.5e-10 / 1e-8 | `δI₄ = −½ Σ cᵢ δI₃[i]`, for instance a common normalisation |
| `boxes_match_the_six_dimensional_box_beside_the_landau_singularity` | the same, extrapolated; the other 6 patterns | 2.4e-5 / 1e-4 | errors below 1e-4 |
| `poles_have_their_closed_forms` | poles written out per topology, all signs | passes at 1e-13 | the constants |
| `the_scale_enters_as_a_power` | the series at another `μ²` | passes at 1e-13 | scale-independent terms |
| `every_ordering_of_the_propagators_agrees` | 24 (box) and 6 (triangle) orderings, all signs | 4.2e-15 / 1e-12 | errors with the same symmetry |
| `boxes_are_smooth_where_the_prefactor_vanishes` | interpolation through `s t = p₂² p₄²` | 7.4e-11 / 1e-9 | a smooth error of the formula |
| `imaginary_parts_follow_the_feynman_prescription` | `Im B_0 = +π` and `π√λ/p²`; real in the Euclidean region | passes at 1e-14 | real parts |
| `small_arguments_stay_finite` | finiteness at `±1e-100`, `±1e-14`; the equal-leg limit | asserted | accuracy at small arguments |
| `scaleless_integrals_vanish`, `unsupported_configurations_are_refused` | exact values; the refusal's name and reason | exact | nothing numerical |
| `segment_mean_is_a_divided_difference` | a computed Gauss–Legendre rule | passes at 1e-14 | |

## The COLLIER table

`vibegraph-lib/tests/oneloop_scalar_reference.rs` reads
`validation/oneloop/scalar_reference.json`. All 359 `core` entries agree and
all 87 `extended` ones are refused. The agreement came at the first run; no
code was changed for it.

| Configurations | Entries | Worst, relative to the largest coefficient |
|---|---|---|
| tadpoles, bubbles | 58 | 7.9e-16 |
| triangles, up to two legs | 42 | 9.7e-16 |
| triangle, three legs | 24 | 1.8e-14 |
| boxes, no leg and one leg | 39 | 1.2e-15 |
| box, two adjacent legs | 48 | 3.0e-15 |
| box, two opposite legs | 51 | 5.8e-12 (one entry; the rest below 1.9e-14) |
| box, three legs | 97 | 1.6e-14 |

The one large difference is `D_0(0, −12, 0, −20, −15, −16.0001)`, next to
`s t = p₂² p₄²`. It is COLLIER's: the table records the same 5.8e-12 between
COLLIER and OneLOop in quadruple precision. The tolerance is 1e-13 plus twice
the entry's own `oneloop_rel`. The entries tagged `special` are all computed
through their limits, none refused. The test cannot see an error shared by the
table's conversion and the module's conventions.

## Mutations

Each was applied to a scratch copy of the module; the tests named failed.

| Change | Failed |
|---|---|
| Box 2: `π²/3 → π²/6` | the 6-D box, and nothing else |
| Second sheet of `Li₂(1 − r)` ignored | path integral, Landau-side 6-D box, orderings |
| `Li₂(1 − r)` slope halved in the removable limit | smoothness, and nothing else |
| `ζ₂/2 ×` double pole added to every `C_0` and `D_0` | the integral at `ε < 0`, and nothing else |
| `+i0` flipped | six tests, both 6-D ones and the imaginary parts among them |
| Three-leg triangle: `Li₂(z)` on the other side of its cut | its Feynman integral, both 6-D tests |
| Three-leg triangle: sign in the near-degenerate slope | its Feynman integral, and nothing else |
| Bubble: `±iπ` of the two roots exchanged | its Feynman integral, the imaginary parts |
| Bubble: a series coefficient; the wrong mass in `ln m0` | its Feynman integral; that, threshold and small arguments |
| Tadpole: `1 → 2` | the tadpole test, and nothing else |
| `μ²` missing from the logarithm | scale, poles, bubble, `ε < 0`, smoothness |
| Box 2: single pole halved | poles, scale, 6-D box |
| Three-leg box: `s` for `t` in one ratio | orderings, smoothness, both 6-D tests |
| `Li₂` reflection constant doubled | path integral, both 6-D tests |
| Equal-leg limit removed | small arguments, smoothness |
| One coefficient of `polylog`'s real `Li₂` changed by 1e-11 (a patched copy) | the dependency's known values, path integral, smoothness |
| Mass refusal removed; Landau refusal removed | the refusals test |
| `B_0(0; 0, 0)` given a constant | the scaleless test |
| `+i0` flipped; equal-argument limit removed | the COLLIER table (256 and 2 entries off) |
| A Gauss weight changed by 1e-10 | rule, path integral, smoothness, triangle |

## For downstream sessions

- **A scaleless integral is zero, poles included.** `B_0(0; 0, 0)` hides
  `1/ε_UV − 1/ε_IR`, so renormalisation must restore the ultraviolet pole.
- **`D_0` refusals to expect from the reduction**: internal masses; four
  off-shell legs; the leading Landau singularity `p20 p31 = p21 p30` at the
  exact point, in the channels where the box diverges there; and degenerate
  kinematics, where the vanishing invariants contain a triangle or a
  three-pointed star of propagators (a massless box at exactly `t = 0`).
  `D_0` with all six invariants zero returns zero.
- **Precision.** In a one-off run (not a committed test) of 4000 random points
  per box pattern, with all signs and magnitudes spread over up to 10 decades,
  different orderings of the same box agreed to 8e-14 at worst. That measures
  rounding, not the formula. Beside the Landau singularity on the second sheet
  the box is ill-conditioned in its arguments and nothing here changes that.
- **Range.** Ratios and pairwise products of the non-zero arguments must be
  representable; beyond about 150 decades of spread a result can be non-finite.
  The rustdoc says so.
- **The normalisation is pinned twice**, by the integral at `ε < 0` and by
  COLLIER.
- Iterating on this module alone is fast in a scratch crate whose `lib.rs` has
  `#[path = ".../oneloop/mod.rs"] pub mod oneloop;` (about 8 s for a build and
  all its tests, against minutes for the library crate).

## Errors in the brief or conventions

- None found in the conventions.
- The brief asks for "every relabelling the integral's symmetry allows" and
  lists boxes by legs; for massless propagators the symmetry is all 24
  orderings, larger than the 8 of EZ sec. 4.4.
- The dispatch notes' `CARGO_PROFILE_DEV_OPT_LEVEL=0` makes the
  three-dimensional integrals run for minutes. They take about 5 s at the
  workspace profile.

## Found

1. **`polylog` is LGPL-3.0-only.** Evidence: `cargo info polylog` and the
   `license` field of its `Cargo.toml` (2.6.0). Every `vibegraph` binary would
   link it statically, `THIRD-PARTY-NOTICES` does not mention it, and
   `research/kb/tooling/licensing.md` does not cover a copyleft dependency. The
   owner should accept its terms (and extend the notices) or replace it. It is
   used at one place each in `dilog.rs` and `triangle.rs`, through real and
   complex `Li₂`; a crates.io search for alternatives turned up only general
   special-function libraries, which I did not evaluate.
2. **`research/refs/README.md` does not list this sprint's papers**
   (arXiv:0712.1851, hep-ph/9306240, arXiv:1005.2076). AGENTS.md asks for it to
   be kept current; the file is outside this session's files.
