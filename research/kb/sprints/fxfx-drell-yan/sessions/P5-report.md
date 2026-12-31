---
type: Session Report
title: "P5 report: five-point one-loop integrals"
description: "Pentagons to rank five as boxes, without a five-leg Gram determinant; checked against COLLIER, Feynman parameters, insertion-operator poles and a finite Ward identity; where the error bound degrades."
status: draft
tags: [nlo, one-loop, virtual, tensor-reduction, pentagon, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: reduction, resource: "https://github.com/nsmith-/vibegraph/commit/e837e74ab5d9f2938f09cfc4495865981cf54f2a", title: "oneloop: five-point integrals up to rank five"}
  - {id: collier, resource: "https://github.com/nsmith-/vibegraph/commit/9410d576667e667ab46a42e9711515a7e32f0373", title: "oneloop: check five-point tensors against COLLIER"}
  - {id: ward, resource: "https://github.com/nsmith-/vibegraph/commit/a58bcb32347fe68d2ebeeb28a2739ae3a996e967", title: "oneloop: Ward identities and renormalised poles with pentagons"}
  - {id: boxed, resource: "https://github.com/nsmith-/vibegraph/commit/db8345e34c2ecbc4400c0504731678a5a778affa", title: "oneloop: keep the small tensor table behind a pointer"}
---
Branch `claude/fxfx-P5`, forked at `fc1ddeb`. Brief: [P5](P5.md). All four
deliverables are done, and the COLLIER table is generated and committed: the
manager does not have to run the generator. Equation names are the `\label`s of
Denner and Dittmaier, hep-ph/0509141.

## Public interface

`oneloop::tensor::reduction`:

```rust
pub const MAX_PROPAGATORS: usize = 5;                                   // was 4
Propagators::pentagon([p10, p21, p32, p43, p40, p20, p31, p42, p30, p41], [m; 5]);   // COLLIER's order
TensorError::SingularCayley                                             // new variant: det Y = 0
struct TensorCoefficients                                               // no longer Copy
```

- `tensor_integrals`, `reduce`, `contract` and `integrate_numerator` keep their
  signatures and accept five propagators to rank five.
- `diagrams::MAX_LOOP_PROPAGATORS` (crate-private) is now `MAX_PROPAGATORS`, so the
  two cannot drift apart. Six propagators are refused by
  `LoopRefusal::TooManyPropagators { n: 6, .. }`.
- The scalar five-point function is the coefficient of rank zero:
  `tensor_integrals(mu2, &propagators, 0)?.get(&[])`.

## Method

Section 6 of the paper (eqs. `Eredcoeff`, `Eredcoeffa`, `Eredtensor1`,
`oldEfinal`), in `oneloop/tensor/pentagon.rs`. The only divisor is the determinant
of `Y_ij = m_i² + m_j² − (p_i − p_j)²`. The weights are written with `Y`, whose
entries are single invariants up to masses, instead of the paper's `X`, whose entries are sums
that cancel; the differences of products in them are 3×3 minors of `Y` (Jacobi's
identity). The derivation is in the module's rustdoc.

- Rank `P` needs the boxes to rank `P − 1`, and their metric-tensor coefficients
  to rank `P`.
- The one explicit rational term is `c_k/48` in `E_{k0000}`, at rank five only.
- The weights carry a running error bound, so the result is the same `Estimate` as
  for fewer propagators, and the choice of the first propagator works unchanged.

**Coefficients of a pentagon are not unique.** In four dimensions the metric is a
combination of the four offsets, so only contracted integrals and tensor components
can be compared with another library, never single coefficients.

## Deviations from the brief

- **No `e0` in `ScalarIntegrals`, and nothing but a doc line in `oneloop/scalar/`.** A
  scalar pentagon is a sum of boxes, so an implementation of the trait has nothing
  of its own to add.
- **The five-point entries are a third table.** `validation/oneloop/pentagon_reference.json`
  comes from `gen_pentagon_reference.py` and `pentagon_reference.f90`, run by the same
  `gen_collier_reference.sh`. It holds components, not coefficients (see above), and
  the two existing tables stay as they were: `--check` reproduces both with a largest
  relative change of 0.
- **Files outside the list**: `oneloop/numerator/mod.rs` builds the five-point
  `Propagators`; `oneloop/diagrams/` and `oneloop/amplitude/` changed in tests, and
  `diagrams/mod.rs` in the constant.
- **Existing tests changed**: the refusal test asks for six propagators
  (`u u~ > z z z g`) instead of five; the test loops over processes also take the
  2 → 3 ones, at a tolerance of 1e-9 where 2 → 2 keeps 1e-11. No other assertion moved.
- The backlog item `one-loop-five-propagators-refused` is closed by this work, but its file
  is not deleted here: the dispatch allows this report only.

## Oracles

| Test | Compares against | Cannot see |
|---|---|---|
| `massive_pentagons_match_feynman_parameter_integration` | direct four-dimensional quadrature, ranks 0–5, one point with a vanishing four-offset Gram determinant; worst 1.1e-10 | infrared poles, absorptive parts |
| `contracting_with_an_offset_cancels_a_propagator_of_a_pentagon` | boxes on their own momenta, all four offsets, every rank; worst 1.2e-8 at rank five | an error in the boxes; the scalar integral |
| `cancelling_a_propagator_of_a_pentagon_leaves_no_rational_term` | the box left by `q² − m_0²`; worst 1.5e-7 | an error in the boxes |
| `the_double_poles_of_pentagons_are_soft_limits_of_the_numerator` | the soft limit of the numerator, no reduction; worst 2.7e-9 | everything but double poles |
| `renaming_the_propagators_of_a_pentagon_leaves_the_integral` | all 120 orders of the propagators; worst 9.8e-9 | an error common to all orders |
| `a_pentagon_with_a_singular_cayley_matrix_is_an_error` | the named refusal | nearly singular matrices |
| `pentagon_tensors_match_collier` | COLLIER, 24 points, 126 components each, five first propagators; the table itself is within 3e-9 (mostly 1e-14) of an independent 50-digit reduction | internal masses; conventions shared with the table's conversion |
| `every_flow_has_the_poles_of_the_colour_charges_with_pentagons` | colour charges, per flow and helicity, `u u~ > z g g`, `u u~ > z d d~`, `g g > z u u~`; worst 8.8e-11 | finite parts |
| `the_interference_has_the_poles_of_the_insertion_operator_with_pentagons` | the insertion operator, same processes; worst 8.8e-14 | finite parts, imaginary parts |
| `a_longitudinal_gluon_decouples_from_the_poles` (two processes added) | the Ward identity, poles; at most 4.7e-14 | gauge-invariant sets left out; finite parts |
| `renormalised::a_longitudinal_gluon_decouples` (extended-validation, two processes added) | the Ward identity **with the finite part**, rational terms and counterterms; at most 1.9e-14 | gauge-invariant sets left out |

The last one is the only end-to-end check of the finite part of a 2 → 3 amplitude so far.

## Mutations

One switch in `pentagon.rs`, seven mutants; the unmutated binary passed everything.

| Mutant | Caught by |
|---|---|
| `c_k/48` dropped | Feynman parameters, both contraction tests, renaming, COLLIER; **no amplitude test** |
| sign of the `V` terms | the same, and the finite Ward identity; no pole test |
| `D(0)` missing from the differences | all but the double poles |
| factor 2 of the metric terms dropped | as the sign of `V` |
| sign of `E_0` | every oracle |
| the boxes' errors left out of the bound | the bound's assertions in the propagator-cancelling, renaming and COLLIER tests |
| two momenta of a box exchanged | every oracle |

Pole tests are blind to the `V` and metric terms: a passing pole test says little
about the tensor part of a pentagon. The singular-matrix test and the six-propagator
refusal were not mutated.

## Where the error estimate degrades

Relative to the largest component of the rank, best first propagator, from
`pentagon_tensors_match_collier` (`--nocapture` prints it). The ratio is the
smallest normalised Gram determinant of a box inside the pentagon.

| Configuration | Box ratio | Error, rank 3 / 4 / 5 | Bound, rank 3 / 4 / 5 |
|---|---|---|---|
| ordinary (14 points) | 1e-2 – 6e-1 | ≤ 8e-15 / 4e-13 / 3e-9 | ≤ 8e-10 / 3e-8 / 1e-6 |
| collinear leg | 1e-3 | 2e-15 / 1e-13 / 9e-12 | 1e-8 / 3e-6 / 5e-4 |
| | 8e-5 | 2e-12 / 8e-10 / 1e-6 | 3e-6 / 1e-2 / 30 |
| | 5e-6 | 9e-11 / 2e-6 / 3e-2 | 9e-4 / 45 / 2e6 |
| soft leg | 4e-8 | reference's own 1e-10 | 2e-13 / 6e-13 / 7e-12 |
| four offsets coplanar | 3e-3 | 1e-15 / 8e-15 / 3e-14 | 1e-9 / 4e-8 / 2e-6 |

- Collinear legs are what costs digits, through the boxes; soft legs do not.
- A vanishing Gram determinant of the four offsets costs nothing, as intended.
- The worst ordinary error, 3e-9, is COLLIER's own at that point.
- The bound covered the error everywhere, and overstates it by 1e4 to 1e8.

On flat phase space without cuts at 500 GeV, 400 points
(`how_often_the_sum_is_inaccurate`, ignored, `release-debug`, three threads on a
four-core cloud machine):

| Process | bound > 1e-6 | > 1e-4 | > 1e-2 | worst pole error | ms/point |
|---|---|---|---|---|---|
| `u u~ > z g g` | 12% | 2.5% | 0.5% | 2.2e-9 | **15** |
| `u u~ > z d d~` | 7% | 0.5% | 0 | 9.8e-10 | 2.7 |
| `g g > z u u~` | 13% | 3.5% | 1% | 6.0e-9 | 15 |

The poles are known, so the last-but-one column is a true error; the finite part's
true error was not measured. The 2 → 2 processes take the same time as at `fc1ddeb`,
built and run side by side.

## Gate

On `db8345e`, which has all the Rust code; the only later code commit reformats
`gen_pentagon_reference.py`. The builds ran with `CARGO_PROFILE_{DEV,TEST}_DEBUG=0`,
because two builds with debug information at once ran out of memory. Test totals are summed over
the `test result` lines.

| Command | Result |
|---|---|
| `cargo fmt --all --check` | rc 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | rc 0 |
| `cargo test --workspace --no-fail-fast` | rc 0; 89 binaries, 2870 passed, 0 failed, 37 ignored |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | rc 0; 89 binaries, 2870 passed, 0 failed, 37 ignored |
| `cargo test -p vibegraph-lib --features extended-validation --lib oneloop::` | rc 0; `128 passed; 0 failed; 3 ignored` |
| `cargo test -p vibegraph-lib --features extended-validation --test oneloop_tensor_reference` | rc 0; `9 passed; 0 failed; 1 ignored` |
| `pixi run -e madgraph bash validation/oneloop/gen_collier_reference.sh --check` | `committed tables reproduced`, `committed table reproduced`, largest relative change 0 |

`pixi run validate` was not run, as the dispatch asks.

## For downstream sessions

- **An accuracy cut on the bound rejects good points.** At a cut of 1e-4, 2.5% of the
  uncut `u u~ > z g g` points would be refused, although no pole there is off by more
  than 1e-8. A rescue should be judged by a true error, not by how many points the bound flags.
- **MadLoop comparison**: the bare loops, the rational terms and the counterterms of
  `u u~ > z g g` and `g g > z u u~` are consistent up to a gauge-invariant set. What is
  left for MadLoop to test is such sets and the overall finite normalisation.
- The three processes stay at rank four in their pentagons, so nothing but the integral tests
  exercises rank five and `c_k/48`.
- A pentagon may have two off-shell legs. With three, a box inside may have four, which
  `ClosedForm` refuses by name.
- `TensorCoefficients` is no longer `Copy`.

## Errors found in the brief and conventions

- "One constant sets the limit": the limit was also in the sizes of the tensor and
  numerator tables. They now derive from `MAX_PROPAGATORS`.
- The checkout's git identity was `Claude <noreply@anthropic.com>`, not the owner's
  as `AGENTS.md` says of cloud environments. It was set in this clone before the first commit.

## Found

- The error bound is too pessimistic to serve as a rejection criterion at five points (numbers
  above). It adds the box errors as independent, rank after rank.
- `gen_collier_reference.sh` needs under ten seconds, and the `madgraph` pixi
  environment installs in a cloud session.
- `cargo doc` with `-D warnings` and `--document-private-items` fails on unresolved and
  redundant links outside `oneloop/`; CI does not run it.
