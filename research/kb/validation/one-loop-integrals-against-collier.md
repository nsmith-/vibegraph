---
type: Measurement
title: "One-loop integrals against COLLIER and OneLOop"
description: "359 scalar integrals agree with COLLIER to 1.8e-14 but for one entry; tensor coefficients to 2.5e-14 at rank 0 and 1.3e-8 at rank 4. The error bound held on every Gram sequence."
status: draft
tags: [validation, nlo, one-loop, tensor-reduction, collier, numerical-stability]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: r1, resource: "../sprints/one-loop-engine/sessions/R1-report.md", title: "R1 report (the tables)"}
  - {id: l1, resource: "../sprints/one-loop-engine/sessions/L1-report.md", title: "L1 report (the scalar integrals)"}
  - {id: l2, resource: "../sprints/one-loop-engine/sessions/L2-report.md", title: "L2 report (the reduction)"}
  - {id: l3, resource: "../sprints/one-loop-engine/sessions/L3-report.md", title: "L3 report (the tensor comparison and the bound)"}
  - {id: l4, resource: "../sprints/one-loop-engine/sessions/L4-report.md", title: "L4 report (the choice of first propagator)"}
  - {id: h1, resource: "../sprints/one-loop-engine/sessions/H1-report.md", title: "H1 report (the bound's looseness; the same output after hygiene)"}
measured:
  - commit: 4800596
    host: "the manager's host"
    command: "pixi run -e madgraph bash validation/oneloop/gen_collier_reference.sh [--check]"
    data: "validation/oneloop/scalar_reference.json, tensor_reference.json (COLLIER 1.2.10, OneLOop 3.7.2)"
  - commit: 5db0ef1
    host: "cloud container, 4 vCPUs"
    command: "cargo test -p vibegraph-lib --test oneloop_scalar_reference --test oneloop_tensor_reference -- --nocapture"
    data: "the two tables; printed output unchanged at 461081c"
  - commit: 7230345
    host: "cloud container, 4 vCPUs"
    command: "cargo test -p vibegraph-lib --lib percentages_lost_after_the_choice_of_first_propagator -- --ignored --nocapture"
    data: "27 scans of 1000 points, random rank-four numerators"
---
# One-loop integrals against COLLIER and OneLOop

The library (`vibegraph-lib/src/oneloop/{scalar,tensor}`) against tables written by
COLLIER in double precision, with OneLOop in quadruple precision as a second opinion on
the scalars and a quadruple-precision reduction on the tensors. The tables hold 446
scalar and 99 tensor entries. Deviations are relative to the largest Laurent coefficient
of the entry. The comparisons are hermetic tests.

*Re-run by the manager:* the generator's `--check` reproduced all 446 + 99 entries; the
scalar comparison and the library tests of `oneloop::` passed at L1's merge.

## The references

COLLIER and OneLOop agree to 5.8e-12 (one box, `s t` within 7e-6 of `p₁² p₃²`) and 7.8e-13
(one four-mass box), the rest to 1.8e-14 or better. COLLIER's tensors agree with the
quadruple-precision reduction to 6.6e-10 at worst (a three-mass box, rank four). COLLIER's
own error estimate is not usable: it was 5e-20 for a box off by 4.5e-6.[^r1]

## Scalar integrals

All 359 entries with massless triangles and boxes agree; the 87 others (internal masses in
`C_0`, `D_0`; four off-shell legs) are refused by name.[^l1]

| configuration | entries | worst |
|---|---|---|
| tadpoles, bubbles | 58 | 7.9e-16 |
| triangles, up to two legs / three legs | 42 / 24 | 9.7e-16 / 1.8e-14 |
| boxes, up to one leg / two adjacent | 39 / 48 | 1.2e-15 / 3.0e-15 |
| box, two opposite legs | 51 | 1.9e-14, and one entry 5.8e-12 |
| box, three legs | 97 | 1.6e-14 |

The one entry is COLLIER's error: the table records the same difference from OneLOop.
Independently of any table, the closed forms meet numerical integrals: bubbles, finite
triangles and boxes to 1e-9, divergent triangles to 4.5e-7, boxes beside the Landau
singularity to 2.4e-5.[^l1]

## Tensor coefficients

Worst deviation by rank over the 42 entries inside the engine's scope, away from small
Gram determinants:[^l3]

| rank | 0 | 1 | 2 | 3 | 4 |
|---|---|---|---|---|---|
| worst | 2.5e-14 | 9.3e-13 | 2.0e-11 | 2.6e-10 | 1.3e-8 |

The 1.3e-8 is one box with two opposite off-shell legs; the next worst at rank four is
2.7e-9. Its Gram determinant is ordinary, the recursion amplifies rounding, and the bound
(1.1e-4) covers it. Contracted tensor components agree to 8.8e-15.

## Stability

- **The bound never understated the error** on the 42 entries of the Gram sequences, for
  coefficients and for contractions.[^l3]
- **It is loose.** For a massless box near the beam it exceeds the error of a contraction
  by 7–67 at rank one and 2e2–4.2e5 at rank four[^h1], and by up to 5e6 further in.[^l3]
- **A cut of 1e-2 on it** keeps contractions whose real error is at most 6.8e-6.[^l3]
- **The first propagator matters.** Points lost to a cut of 1e-2 at rank four: a one-mass
  box at 100 GeV loses 36.3% from a fixed first propagator and 0.9% from the best cyclic
  choice; with the best choice no scan loses more than 1.1%. The choices agree with each
  other to 3.7e-12.[^l4]

**Blind to:** an error shared by the tables' conversion and the module's conventions, which
the numerical integrals exclude for the scalars; `D_0` of massive and four-mass boxes,
which the engine refuses; the loss of real matrix elements beside the beam, since the
scans are flat in angle with random numerators.

[^r1]: Report [R1](../sprints/one-loop-engine/sessions/R1-report.md).
[^l1]: Report [L1](../sprints/one-loop-engine/sessions/L1-report.md).
[^l2]: Report [L2](../sprints/one-loop-engine/sessions/L2-report.md).
[^l3]: Report [L3](../sprints/one-loop-engine/sessions/L3-report.md).
[^l4]: Report [L4](../sprints/one-loop-engine/sessions/L4-report.md).
[^h1]: Report [H1](../sprints/one-loop-engine/sessions/H1-report.md).
