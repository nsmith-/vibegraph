---
type: Session Report
title: "L4 report: the reduction chooses its first propagator"
description: "integrate_numerator reduces from each cyclic choice of first propagator until the error bound passes; L3's 27 scans repeat exactly: a one-mass box near threshold loses 0.9 % of points, not 36 %."
status: draft
tags: [nlo, one-loop, virtual, tensor-reduction, report, sprint-one-loop-engine]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: impl, resource: "https://github.com/nsmith-/vibegraph/commit/7230345", title: "Commit 7230345: the choice of the first propagator"}
---
Brief: [L4](L4.md). Branch `claude/one-loop-L4`, forked at `5551315`. The new code
is `vibegraph-lib/src/oneloop/tensor/rotation.rs`, its tests
`tensor/tests/rotation.rs`.

## Public interface

```rust
// oneloop/mod.rs: with the closed-form scalar integrals
pub fn integrate_numerator(mu2: f64, propagators: &Propagators, offsets: &[LorentzVector<f64>],
    numerator: &Numerator, accuracy: Accuracy) -> Result<StableIntegral, IntegrationError>;

// oneloop/tensor/rotation.rs
pub struct Accuracy { pub target: f64, pub cut: f64 }              // both on Estimate::relative_error()
pub struct StableIntegral { pub estimate: Estimate, pub first: usize }   // value, bound, choice taken
pub enum IntegrationError { Tensor(TensorError), Unstable { best: StableIntegral, cut: f64 } }
pub fn integrate(scalars, scalar_precision, propagators, offsets, numerator, accuracy) -> …;   // any ScalarIntegrals
pub fn integrate_from(scalars, scalar_precision, propagators, offsets, numerator, first: usize)
    -> Result<Estimate, TensorError>;                              // one fixed choice

// oneloop/tensor/reduction.rs
Propagators::beginning_with(&self, first: usize) -> Propagators;   // same cyclic order, numbers moved, not recomputed
```

`offsets` are `p_1 … p_{N−1}` as for `contract`; the numerator is a polynomial in the
`q` of `D_0 = q² − m_0²`.

- Choices are tried in the order 0, 1, …; the search stops at the first bound below both
  `target` and `cut`. Otherwise the smallest bound wins.
- No bound below `cut`: `Unstable`, which carries the best attempt.
- The rounding of the re-expanded numerator is in the bound.
- A choice whose Gram matrix is singular in floating point is passed over; it is an error,
  in the caller's numbering, only if all are. This happens: of 99 triangles with
  collinear offsets, 56 are singular from some propagators and not from others.
- A refused scalar integral ends the search at once.

## The measurement repeated

`percentages_lost_after_the_choice_of_first_propagator` (ignored, 27 scans of 1000 points,
L3's points and random numerators, rank four). It calls `integrate_numerator` with
`target = cut`. **Every cell of L3's table is reproduced to the digits it gives.**
Per cent lost; the pairs are the two leg orders with an `s` channel, "first" is
propagator 0 alone:

| Legs, energy | 1e-2 first | 1e-2 best | L3 best | 1e-4 first | 1e-4 best | L3 best | 1e-6 first | 1e-6 best | L3 best |
|---|---|---|---|---|---|---|---|---|---|
| massless, 50 GeV | 0.7, 0.6 | 0.7, 0.6 | 0.7, 0.6 | 2.2, 1.9 | 1.8, 1.6 | 1.8, 1.6 | 6.0, 5.9 | 5.4, 5.3 | 5.4, 5.3 |
| massless, 500 GeV | 0.8, 0.9 | 0.8, 0.8 | 0.8, 0.8 | 1.7, 2.1 | 1.6, 2.0 | 1.6, 2.0 | 7.5, 8.2 | 6.2, 6.9 | 6.2, 6.9 |
| massless, 14 TeV | 0.8, 0.9 | 0.6, 0.8 | 0.6, 0.8 | 2.7, 2.5 | 2.4, 2.2 | 2.4, 2.2 | 8.3, 8.1 | 6.4, 7.1 | 6.4, 7.1 |
| one mass, 100 GeV | **36.3**, 0.8 | 0.9, 0.8 | 0.9, 0.8 | **90.3**, 2.3 | 1.9, 2.2 | 1.9, 2.2 | **100**, 7.3 | 7.0, 6.9 | 7.0, 6.9 |
| one mass, 500 GeV | 0.7, 0.7 | 0.6, 0.7 | 0.6, 0.7 | 2.5, 2.3 | 2.1, 2.1 | 2.1, 2.1 | 8.2, 7.5 | 6.6, 6.6 | 6.6, 6.6 |
| one mass, 14 TeV | 0.9, 1.0 | 0.9, 0.9 | 0.9, 0.9 | 2.8, 2.2 | 2.7, 2.0 | 2.7, 2.0 | 8.7, 8.3 | 7.5, 6.8 | 7.5, 6.8 |
| two masses, 200 GeV | 2.9, 2.2 | 1.1, 0.8 | 1.1, 0.8 | 8.1, 8.5 | 3.4, 3.2 | 3.4, 3.2 | 30.4, 29.9 | 10.9, 10.5 | 11, 11 |
| two masses, 500 GeV | 0.8, 1.0 | 0.7, 0.7 | 0.7, 0.7 | 3.0, 2.5 | 2.3, 2.3 | 2.3, 2.3 | 8.4, 8.3 | 6.7, 6.8 | 6.7, 6.8 |
| two masses, 14 TeV | 0.9, 0.9 | 0.7, 0.9 | 0.7, 0.9 | 2.5, 2.9 | 2.2, 2.8 | 2.2, 2.8 | 7.9, 7.9 | 6.7, 7.0 | 6.7, 7.0 |

The order without an `s` channel loses, with the best choice, 0.4 % at 1e-4 and 1.2 % at
1e-6 for two masses at 200 GeV, and nothing elsewhere.

The bold row at 1e-2 is also an ordinary test, with a different seed: 34 % and 0.8 %,
in bands of 30–42 % and 0.1–2 %.

"First" is also the fraction of points that need a second reduction: 1 to 3 % at a target of 1e-2,
apart from the bold row.

**Cost**, release build, massless box, rank four: `reduce` 27 µs, `contract` 15 µs (17 µs in
L2's report), a search that stops at once 42 µs, one that tries all four 0.20 ms. Timed
while the machine was also compiling.

## Agreement between the choices

Worst relative difference from choice 0, random polynomials (not products), by rank:

| | 0 | 1 | 2 | 3 | 4 |
|---|---|---|---|---|---|
| bubbles | 1.8e-16 | 1.0e-15 | 2.3e-15 | | |
| triangles | 2.1e-15 | 4.3e-15 | 1.9e-14 | 3.0e-14 | |
| boxes | 1.2e-14 | 6.9e-14 | 4.8e-13 | 9.8e-13 | 3.7e-12 |

COLLIER's tensor components, 1088 comparisons (seven entries, every choice): worst
3.4e-14 (massive triangle, rank three, from propagator 2), tolerance 1e-12.

## Oracles

| Test | Compares against | Cannot see |
|---|---|---|
| `every_first_propagator_gives_the_same_integral` | choice 0, and choice 0 with `contract` exactly | metric-tensor terms, which no shift changes; errors common to all choices |
| `tensor_components_match_collier_from_every_first_propagator` | COLLIER's components | unit numerators only; well-conditioned points |
| `the_shifted_numerator_is_the_same_function` | direct evaluation at random `q` | a shift by another vector than the reduction is told |
| `the_error_bound_covers_the_rounding_of_the_shift` | a shifted constant known exactly | the rounding of offset differences |
| `every_choice_keeps_the_invariants_exact` | the recorded arguments of every `C_0` and `D_0`, by `==` | the momenta |
| `the_search_stops_at_the_target_and_otherwise_returns_the_best` | the four choices one by one, and the number of `D_0` calls | whether a bound is right |
| `choices_are_ranked_by_the_absolute_bound_within_the_cut` | the same, on 99 numerators where the orders differ | the same |
| `an_integral_no_choice_rescues_is_unstable` | massless box at `y = 1 − 1e-5`; a scalar integral that is `NaN` | — |
| `a_singular_choice_is_passed_over`, `errors_name_the_propagators_as_given` | constructed collinear offsets | — |
| `the_choice_of_first_propagator_saves_a_box_near_threshold` | L3's fractions | a wrong value with the right bound |

## Mutations

Run in a stand-alone crate holding the integral library and its two test files. All are caught.

| Change | Caught by |
|---|---|
| sign of the polynomial shift; spatial components shifted the other way | same integral, COLLIER, same function, rounding |
| terms two ranks below the source dropped | same integral, COLLIER, same function, search |
| the rank-one source not re-expanded | same integral, COLLIER, same function, rounding |
| `C(4,2) = 4` | same integral, COLLIER, same function |
| offsets not shifted | same integral, COLLIER, search |
| the old `p_0` with the wrong sign; masses not rotated | same integral, COLLIER |
| invariants not rotated; rotated the other way | exact invariants, same integral, COLLIER, search, errors |
| every invariant off by 1e-17 | exact invariants, same integral, COLLIER, search, unstable, threshold |
| best choice replaced by the first | search, ranking |
| best replaced by the last | search |
| only choice 0 tried | search, singular, threshold |
| target ignored | search, threshold |
| target honoured above the cut | search |
| cut ignored | unstable, singular, threshold |
| propagator numbers not translated back | errors |
| a singular choice ends the search | singular |
| `NaN` value keeps a finite bound | unstable |
| the shift's rounding left out of the bound | rounding |
| ranked by the relative bound; ranked without regard to the cut | ranking |

The two ranking changes survived at first; the ranking test was written for them. A third
survivor, extra bookkeeping for the rounding of offset differences, was removed with
its code: after a shift `−p_first` is itself an offset, and its size covers that rounding.

## Gate

At the workspace profile, with `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0` (disk use only).

| Command | Result |
|---|---|
| `cargo fmt --all --check` | rc 0, no output |
| `cargo clippy --workspace --all-targets -- -D warnings` | rc 0, ``Finished `dev` profile [optimized] target(s) in 23.86s`` |
| `cargo test --workspace --no-fail-fast` | rc 0; summed over its `test result` lines: 87 lines, 2813 passed, 0 failed, 34 ignored |

`pixi` is not installed here; `python3 scripts/kb.py lint` (what `pixi run kb-lint` runs): 0 errors. The `extended-validation` gates were not run: they need reference data this session
does not have, and no amplitude code changed.

## Deviations from the brief

- **Two numbers, not one**: `target` ends the search, `cut` refuses. With `target = cut` the
  function does what L3 recommends.
- **Ranked by the absolute bound**, among choices on the same side of the cut: all choices
  estimate one number, and the relative bound favours a wrong value for being
  large. The fractions lost do not depend on it.
- **`integrate_from` and `beginning_with` are public**, so that the table test can ask for each choice.
- `contraction.rs` is refactored: `contract` now wraps an internal `fold` that also takes a
  shifted numerator. Its results are unchanged: bit for bit the same as at `5551315` on 20 000 random
  rank-four contractions of massless boxes, value and bound.
- `Supplied` in the reference test now finds a massive triangle from any of its propagators.

## For downstream sessions

- Call `integrate_numerator` with `Accuracy { target: 1e-2, cut: 1e-2 }`, L3's
  recommendation. For smaller errors at small cost, lower `target` only.
- **For a sum of diagrams, do not drop a point at the first `Unstable`.** The cut is relative
  to that one integral, which may be small. Take `best.estimate`, add the errors, and
  compare the sum with the amplitude.
- Each call reduces anew. Add up all numerators over the same propagators first; if several are needed
  separately (helicities, colour flows), see Found 1.
- A `StableIntegral` always has a bound below the cut. `NaN` never passes.

## Errors in the brief

None.

## Found

1. **Reductions are not shared between numerators.** Evidence: 27 of the 42 µs of a call are
   `reduce`, which depends on the propagators only. Closing it: a type that holds the
   propagators and offsets, and keeps the reduction of each choice once made.
2. **`Estimate::relative_error` can be small for a value that is `NaN`**: `magnitude` drops a `NaN` part, so a
   `NaN` finite part beside finite poles keeps a finite bound. `integrate` guards against it;
   a caller of `contract` is not protected. Closing it: let `magnitude` keep a `NaN`.
