---
type: Session Report
title: "L3 report: the integral library joined and gated on COLLIER"
description: "The integral library agrees with COLLIER; keep a point if the error bound is below 1e-2, after choosing the first propagator by its bound: at most 1.1 % of flat two-to-two boxes is lost."
status: draft
tags: [nlo, one-loop, virtual, validation, report, sprint-one-loop-engine]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: impl, resource: "https://github.com/nsmith-/vibegraph/commit/5e9cbaf", title: "Commit 5e9cbaf: the join and the tensor gate"}
  - {id: nan, resource: "https://github.com/nsmith-/vibegraph/commit/c47f097", title: "Commit c47f097: a NaN coefficient fails the reference comparisons"}
  - {id: merge, resource: "https://github.com/nsmith-/vibegraph/commit/5db0ef1", title: "Commit 5db0ef1: one tensor gate, closed-form triangles, massive legs in the scan"}
---
Brief: [L3](L3.md), changed while it ran: the L2 session had written the same test
file, and the manager asked for one file, a review of L2's version, and the stability
question for massive legs too. Branch `claude/one-loop-L3`, forked at `97e7c9a`, with the
sprint branch at `98caa6b` merged in. There is
**no disagreement with COLLIER**: no formula or convention of [L1](L1-report.md)
or [L2](L2-report.md) was changed.

## Public interface

```rust
// oneloop/mod.rs
pub fn tensor_integrals(mu2: f64, propagators: &Propagators, rank: usize)
    -> Result<TensorCoefficients, TensorError>;      // every rank up to `rank`; panics unless 0 < mu2 < ∞
// oneloop/scalar/mod.rs
impl ClosedForm { pub const PRECISION: f64 = 1e-13; }  // the scalar_precision it passes to `reduce`
```

Then `contract(&coefficients, &offsets, &numerator)` as before. `PRECISION` is
the tolerance L1's comparison with COLLIER holds (worst 1.8e-14; 8e-14 between
orderings of one box over ten decades). 4e-15 is too small: the one-mass bubble
at `p² = −46`, `m² = 25` is off by 4.4e-15.

These two items are the only library changes. The rest is
`vibegraph-lib/tests/oneloop_tensor_reference.rs`, and one line in L1's
`oneloop_scalar_reference.rs` (below).

## Merged with L2's comparison

The merged `oneloop_tensor_reference.rs` is this session's, which
already made every comparison of L2's on the same entries: **no check of L2's was missing
from it**, so none was folded in. It calls the library function instead of wiring
the parts by hand. It adds to L2's: the relabelling
test, a bound on every component, contractions against an independent assembly on
the Gram sequences, the closed-form triangles and the phase-space scan.

## Review of L2's version

- **Layout mapping**: right, and the same as below, reached independently.
- **Its substitute for the massive triangles** is the same construction as here,
  also reached independently. It drops the `−4ε D_00` term, rightly: `D_00` has no pole.
- **Tolerances**: ten times the worst entry per rank, so set by one or two boxes; harmless,
  because each coefficient's own bound is asserted too.
- **`SCALAR_PRECISION = 1e-14`** passes on the table, but two orderings of one box
  differ by up to 8e-14 (L1), so the library declares 1e-13.
- **It passed with the finite part of every `C_0` set to `NaN`** (`f64::max`
  drops it).
- **It did not test the bound of a contraction**, the number a caller cuts
  on: dividing that by 1e5 passed.

The mutations below, against L2's file: caught are the layout, both metric symmetry
factors, the repeated-momentum factor, the Euclidean metric, the exchanged
components, `μ²`, the `O(ε)` term, the `D_0` arguments, the unpropagated input
errors, machine-epsilon precision and the wrong supplied triangle. Not caught: the
`NaN`, the contraction's bound, the unrefined inverse.

## Layout

Stated in `indices` in the test: a table key is the coefficient's name, one digit
per index, `00` per metric tensor, and goes to `get` digit by digit; the one
exception is `"0"`, the scalar, which is `get(&[])`. In `components` the digits
are Lorentz indices and `0` is the energy. L2's convention is COLLIER's as it stands.
`a_permuted_layout_disagrees` shows the comparison sees all five other
labellings of a box's momenta and the other one of a triangle's.

## Coefficients against COLLIER

Away from the Gram sequences. Worst deviation of any coefficient of the rank,
relative to its largest Laurent coefficient; "—" is not compared.

| Configuration | Entries | Coeff. | rank 0 | 1 | 2 | 3 | 4 |
|---|---|---|---|---|---|---|---|
| bubbles, all masses (6 kinds) | 12 | 48 | 4.4e-15 | 8.3e-15 | 1.3e-14 | | |
| triangle, 1 leg | 4 | 52 | 5.2e-16 | 3.1e-16 | 6.0e-16 | 1.6e-15 | |
| triangle, 2 legs | 4 | 52 | 3.1e-16 | 1.6e-15 | 2.6e-15 | 4.7e-15 | |
| triangle, 3 legs | 5 | 65 | 6.3e-16 | 2.6e-15 | 1.5e-14 | 5.9e-14 | |
| box, no leg | 4 | 184 | 1.9e-16 | 9.6e-16 | 4.4e-15 | 1.8e-14 | 1.1e-13 |
| box, 1 leg | 4 | 184 | 8.0e-16 | 6.1e-15 | 1.1e-14 | 1.2e-13 | 1.4e-12 |
| box, 2 opposite legs | 3 | 138 | 1.3e-15 | 1.7e-14 | 1.6e-12 | 1.4e-10 | 1.3e-8 |
| box, 2 adjacent legs | 3 | 138 | 1.4e-15 | 4.0e-15 | 4.1e-14 | 4.0e-13 | 2.9e-12 |
| box, 3 legs | 3 | 138 | 2.5e-14 | 9.3e-13 | 2.0e-11 | 2.6e-10 | 2.7e-9 |
| *box, 4 legs* | 2 | 90 | — | 8.3e-15 | 3.9e-14 | 3.2e-13 | 3.3e-12 |
| *triangle, massive* | 6 | 72 | — | 7.4e-15 | 9.5e-14 | 9.8e-13 | |
| *box, massive* | 7 | 287 | — | — | 1.3e-13 | 6.7e-12 | 1.8e-10 |

Upright rows go through `tensor_integrals` alone (42 entries, 999 coefficients).
Tolerances are 1e-13, 5e-12, 1e-10, 1e-9, 5e-8 for ranks 0 to 4, plus twice the
entry's `quad_rel`; every deviation must also lie inside the entry's own bound
(largest ratio 0.04).

**The 1.3e-8** is one box, `(314, 0, 266, 0, −780, 1412)`; the other two of its
kind are far better. It is rounding, not a formula: the recursion multiplies by
`Z⁻¹f`, 11 there against 0.1 to 9 elsewhere, and the error grows a hundredfold
per rank; [R1](R1-report.md)'s quadruple-precision reduction by the same
recursion has COLLIER's value to 1.8e-14. Its normalised determinant, 0.07, is
ordinary. A small Gram determinant is therefore not the only place digits go,
and the bound (1.1e-4) does see this one.

**Italic rows: the scalar table has no value for them.** Of the scalar integrals
the 30 `extended` entries need beyond the closed forms, `scalar_reference.json`
holds none, in any ordering, so the brief's route covers **zero** entries.
They are taken from the tensor entry instead, and all 30 are covered:

- the top integral is the entry's own rank zero;
- a massive box's four triangles follow from its `D_0`, `D_i` and `D_00` by
  reading the first two reduction steps backwards, with no division.

What is used up that way is not compared (rank 0; for massive boxes also rank 1
and `D_00`). The 41 coefficients left overdetermine the four triangles: one of
them off by 1e-6 fails the test.

**An independent check of what is used up.** The tables allow none: no massive
triangle or box occurs in two entries. But a triangle with equal masses and a
light-like leg is elementary, `(F(a) − F(b))/(a − b)` with
`F(s) = ½ ln²((β+1)/(β−1))`. `supplied_triangles_have_their_closed_forms`
compares 18 with it, to 1e-14: two tabulated ones, and all four of four massive
boxes. That tests rank one and `D_00` of those four, given `D_0`. **Still
untested**: `D_0` of every massive and four-mass box (9 entries, and 9 on the Gram
sequence), rank 0 of the other massive triangles (4, and 6), and rank one and `D_00` of
the boxes with unequal masses (3, and 9). For these the evidence is R1's
comparison with OneLOop, which does not involve this code. All are outside the
first engine's scope: `tensor_integrals` refuses them.

## Tensor components

`contract` with unit numerators against `TNten_cll`, 303 components of the seven
entries, relative to the rank's largest:

| | rank 1 | 2 | 3 | 4 |
|---|---|---|---|---|
| bubble, massless; two-mass | 1.3e-17; 4.1e-17 | 5.0e-17; 3.0e-17 | | |
| triangle, 2 legs; massive | 7.6e-17; 1.2e-15 | 1.0e-16; 2.4e-15 | 1.8e-16; 1.9e-15 | |
| box, no leg | 3.5e-16 | 3.8e-16 | 7.7e-16 | 1.0e-15 |
| box, 1 leg | 1.4e-15 | 1.9e-15 | 6.1e-15 | 4.8e-15 |
| box, massive | 2.6e-16 | 3.5e-16 | 8.8e-15 | 6.7e-15 |

Tolerance 1e-12. The components are far better than the coefficients they are
built from: errors of coefficients cancel in the tensor.

## The error bound, measured

All 42 `gram.*` entries: single coefficients, and 20 contractions per rank with
random numerators against the table's coefficients assembled by an independent
recursion in the test. **The bound never understated the error** (largest
error/bound of a coefficient 5.1e-3; 0.69 with `PRECISION` at machine epsilon).

Massless box, `y = (1 + cos θ)/2` the distance from the beam. Real error / bound:

| `y` | coefficients, rank 2 | rank 3 | rank 4 | contraction, rank 4 |
|---|---|---|---|---|
| 0.25 | 1e-14 / 4e-11 | 2e-13 / 1e-9 | 2e-12 / 2e-8 | 2e-14 / 4e-8 |
| 0.063 | 1e-13 / 8e-10 | 1e-11 / 1e-7 | 7e-10 / 1e-5 | 9e-12 / 5e-5 |
| 0.016 | 4e-12 / 1e-8 | 1e-9 / 8e-6 | 4e-7 / 3e-3 | 1e-8 / 1e-2 |
| 3.9e-3 | 6e-11 / 2e-7 | 8e-8 / 5e-4 | 9e-5 / 0.8 | 1e-6 / 0.2 |
| 9.8e-4 | 4e-10 / 4e-6 | 2e-6 / 4e-2 | 1e-2 / 2e2 | 1e-4 / 2e2 |
| 2.4e-4 | 2e-9 / 6e-5 | 4e-5 / 2 | 0.8 / 5e4 | 2e-2 / 6e4 |
| 6.1e-5 | 1e-7 / 1e-3 | 7e-3 / 1e2 | 6e2 / 1e7 | 7 / 8e6 |

The full table, the massive box, triangles and bubbles included, is printed by
`the_error_bound_covers_the_loss_near_a_vanishing_gram_determinant` under
`--nocapture`. The massive box behaves the same. For this box the bound overstates
coefficients by 3e3 to 3e4 at rank two and 8e3 to 6e4 at rank four, and rank-four
contractions by 2e5 to 5e6: more than L2's 10² to 10⁵, whose scalars were
declared good to 4e-15.

## What a caller should cut on

1. **Choose the first propagator by its bound.** Reduce from each of the four cyclic
   choices, contract, keep the result with the smallest `relative_error()`. The
   integral does not depend on the choice; the accuracy does, sometimes by many orders.
2. **Then keep the point if the bound is below 1e-2.** For an amplitude, compare the
   sum of the diagrams' `error` with the size of the summed amplitude, since
   diagrams cancel. Do not cut on single coefficients or on the Gram determinant.

A bound of 1e-2 means a real error of about 1e-5 at worst:

| Cut on the bound | Worst real error kept, 2640 contractions on the Gram sequences | Worst error kept, all 27 scans, rank 4 |
|---|---|---|
| 1 | 3.3e-4 | 2e-6 |
| 1e-2 | 6.8e-6 | 5e-8 |
| 1e-4 | 3.7e-8 | 6e-10 |
| 1e-6 | 6.6e-10 | 1e-11 |

The first error is against the table. The second is the difference from the
best-bounded of the other choices, no reference being available there.

**Rejected fraction at rank 4**, in per cent, flat in `cos θ`, 1000 points, one random
numerator each, `M = μ = 91.1876`; "first" is a fixed first propagator, "best" the choice
above. The two leg orders with an `s` channel; the order without one (`t` and `u`)
never loses more than 0.4 % at 1e-4 with "best".

| Legs, energy | 1e-2 first | 1e-2 best | 1e-4 first | 1e-4 best | 1e-6 first | 1e-6 best |
|---|---|---|---|---|---|---|
| massless, 50 GeV | 0.7, 0.6 | 0.7, 0.6 | 2.2, 1.9 | 1.8, 1.6 | 6.0, 5.9 | 5.4, 5.3 |
| massless, 500 GeV | 0.8, 0.9 | 0.8, 0.8 | 1.7, 2.1 | 1.6, 2.0 | 7.5, 8.2 | 6.2, 6.9 |
| massless, 14 TeV | 0.8, 0.9 | 0.6, 0.8 | 2.7, 2.5 | 2.4, 2.2 | 8.3, 8.1 | 6.4, 7.1 |
| one mass, 100 GeV | **36**, 0.8 | 0.9, 0.8 | **90**, 2.3 | 1.9, 2.2 | **100**, 7.3 | 7.0, 6.9 |
| one mass, 500 GeV | 0.7, 0.7 | 0.6, 0.7 | 2.5, 2.3 | 2.1, 2.1 | 8.2, 7.5 | 6.6, 6.6 |
| one mass, 14 TeV | 0.9, 1.0 | 0.9, 0.9 | 2.8, 2.2 | 2.7, 2.0 | 8.7, 8.3 | 7.5, 6.8 |
| two masses, 200 GeV | 2.9, 2.2 | 1.1, 0.8 | 8.1, 8.5 | 3.4, 3.2 | 30, 30 | 11, 11 |
| two masses, 500 GeV | 0.8, 1.0 | 0.7, 0.7 | 3.0, 2.5 | 2.3, 2.3 | 8.4, 8.3 | 6.7, 6.8 |
| two masses, 14 TeV | 0.9, 0.9 | 0.7, 0.9 | 2.5, 2.9 | 2.2, 2.8 | 7.9, 7.9 | 6.7, 7.0 |

At 1e-2 with "best", rank three loses at most 0.2 % and every rejected point has
`|cos θ| > 0.96`. The counting error is about 0.3 on 0.8.

**No rescue method should be the next session.** With the best choice, at most 4
points in 1000 have a real error above 1e-6 and at most 1 above 1e-3, all beside the
beam, where jet cuts apply. The remedy that matters is the choice of the first
propagator: without it a one-mass box 9 GeV above threshold loses a third of its
points, 3.6 % of them to errors really above 1e-6. It costs up to four reductions
(27 µs each by L2's measurement), and only for points whose first bound fails. It is
not in the library; the caller has to rotate the propagators and shift the
numerator, as the scan does. The distribution is flat and the numerators random: a
real matrix element peaks toward the beam, so its loss without jet cuts is larger.

## Oracles

| Test (`oneloop_tensor_reference`) | Compares against | Cannot see |
|---|---|---|
| `coefficients_match_collier` | COLLIER's coefficients, 57 entries | the contraction; conventions shared with the table; for italic rows, the scalars themselves |
| `a_permuted_layout_disagrees` | itself, relabelled | anything but labels |
| `tensor_components_match_collier` | COLLIER's own tensor assembly | an error in both `offsets` and table momenta |
| `the_error_bound_covers_the_loss_near_a_vanishing_gram_determinant` | the table's values, 42 entries | from a determinant of 1e-6 down, at the highest ranks, an error common to COLLIER's two branches |
| `supplied_triangles_have_their_closed_forms` | elementary closed form of equal-mass triangles | `D_0`; unequal masses |
| `a_cut_on_the_error_bound_keeps_the_central_region` | the best-bounded of the other three choices of first propagator | an error all four share: a wrong metric sign or symmetry factor passes it |

## Mutations

Each on a scratch copy of the merged file. "Coefficients", "layout", "components",
"Gram", "triangles" and "scan" are the six tests in the order above.

| Change | Failed |
|---|---|
| layout: momentum indices reversed in `get` | coefficients, layout, Gram |
| `{gg}` symmetry `1/8 → 1/4` | components, Gram |
| `{gp}` symmetry `1/2 → 1` | components, Gram |
| repeated momenta: `1/2! → 1` | components, Gram, scan |
| Euclidean metric in the contraction | components, Gram |
| `p_y`, `p_z` exchanged in the offsets | components, Gram, scan |
| `μ²` not passed through (`1` instead) | all but the scan |
| no `O(ε)` term in the metric prefactor | all but the scan |
| `p20`, `p31` exchanged for `D_0` | coefficients |
| `scalar_precision` = `f64::EPSILON` | coefficients, scan (values outside their bound); Gram passes |
| `scalar_precision` = 4e-15 | coefficients (the one-mass bubble) |
| `scalar_precision` = 0 | coefficients, Gram, scan |
| input errors not propagated into the bound | coefficients, Gram, scan |
| contraction's bound divided by 1e5 | Gram, scan |
| one supplied massive triangle off by 1e-6 (in the test) | coefficients, components, Gram, triangles |
| finite part of every `C_0` set to `NaN` | all but the triangles, and L1's test |
| inverse Gram matrix not refined, its residual not measured | **nothing here** |

The last one survives: declaring the scalars good to 1e-13 hides an error that
small. L2's `the_error_bound_covers_the_massless_box_near_the_beam` is what
guards it (L2's own mutation run; not repeated here).

At machine epsilon the values do not change, only the bounds.

## A vacuous pass, fixed

Both table tests folded deviations with `f64::max`, which drops a `NaN`. L1's
test as merged passes with the finite part of every triangle set to `NaN`. It now
also asks for finite values, and the new test uses a maximum that keeps `NaN`; the mutation
that shows it is the `C_0` one above. The library is not affected: a `NaN`
coefficient came with a `NaN` bound in the overflowing cases I tried.

## Gate

On the merged tree, at the workspace profile, with `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0` (disk use only).

| Command | Result |
|---|---|
| `cargo fmt --all --check` | rc 0, no output |
| `cargo clippy --workspace --all-targets -- -D warnings` | rc 0, ``Finished `dev` profile [optimized] target(s) in 26.25s`` |
| `cargo test --workspace --no-fail-fast` | rc 0; summed over its `test result` lines: 87 lines, 2761 passed, 0 failed, 31 ignored |

`oneloop_tensor_reference` in that run: 6 passed, 0 failed. `pixi` is not installed
here; `python3 scripts/kb.py lint` (what `pixi run kb-lint` runs): 0 errors.
The `extended-validation` gates were not run: they need reference data this
session does not have.

## Deviations from the brief

- The scalar table did not serve the massive entries; see above.
- Entry count: the 30 `extended` entries are 15 away from the Gram sequences and
  15 on them.
- The scan also asserts that a judged value and the best of the others agree within
  the sum of their bounds, that a cut of 1e-2 keeps no error above 1e-4, and that with the best
  choice it loses less than 2 %.

## For downstream sessions

- Call `tensor_integrals(mu2, &Propagators::…, rank)`, then `contract`, for the first
  propagator that gives the smallest bound. Pass exact
  zeros for light-like invariants.
- Write a cut as **keep if `bound < cut`**, never reject if `bound > cut`: a
  `NaN` bound must be rejected.
- `relative_error()` is `0` for an exact zero.
- Work with contracted values. At `y = 4e-3` a rank-four coefficient is off by
  1e-4 while the contraction is off by 1e-6.
- `TensorError::SingularGram` is a real outcome at exact edges, and is separate
  from the bound.

## Errors in the brief or the conventions

- Conventions: none.
- The brief expects `scalar_reference.json` to hold some massive pinched
  integrals; it holds none.

## Found

1. **The library does not choose the first propagator.** Evidence: the one-mass row
   above, 36 % against 0.9 %. Closing it: a function that takes propagators, offsets
   and numerator, tries the cyclic choices until a bound passes, and returns the best.
2. **The bound is loose**, by up to 5e6 for a rank-four contraction. At the cut
   recommended here that costs about 1 %; tightening it (a separate response to each scalar
   integral) is worth it only for a caller that needs a guaranteed 1e-6.
3. **One `scalar_precision` for all integrals** is set by the least accurate family.
4. **The `polylog` crate is LGPL-3.0-only**, still open with the owner;
   untouched here.
