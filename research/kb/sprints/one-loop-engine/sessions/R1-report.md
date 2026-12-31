---
type: Session Report
title: "R1 report: COLLIER reference tables"
description: "446 scalar and 99 tensor one-loop integrals from COLLIER in the oneloop module's normalisation, agreeing with OneLOop, closed forms and a quadruple-precision reduction."
status: draft
tags: [nlo, one-loop, oracle, report, sprint-one-loop-engine]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: tables, resource: "https://github.com/nsmith-/vibegraph/commit/4800596", title: "test(oneloop): COLLIER reference tables for scalar and tensor integrals"}
  - {id: collier, resource: "https://arxiv.org/abs/1604.06792", title: "Denner, Dittmaier, Hofer: COLLIER"}
  - {id: ez, resource: "https://arxiv.org/abs/0712.1851", title: "Ellis, Zanderighi: Scalar one-loop integrals for QCD"}
  - {id: olo, resource: "https://arxiv.org/abs/1007.4716", title: "van Hameren: OneLOop"}
---
Brief: [R1](R1.md). Files, all under `validation/oneloop/`:

- `collier_reference.f90` calls COLLIER at points read from standard input and
  prints raw numbers; `quad_crosscheck.f90` holds the independent
  quadruple-precision evaluations.
- `gen_collier_reference.py` defines the points, converts, compares and writes;
  `gen_collier_reference.sh [--check]` builds in a temporary directory and runs
  it. About 6 s.
- `scalar_reference.json` (190 kB), `tensor_reference.json` (462 kB): a header
  stating convention, conversion, versions and the meaning of every field, then
  one entry per line.

## The conversion

COLLIER absorbs `c(ε) = Γ(1+ε)(4π)^ε` in its parameters and returns, linearly in
them, `T = T_fin + a₂ Δ_IR⁽²⁾ + a₁ Δ_IR⁽¹⁾ + a_UV Δ_UV`. Its measure
`(2πμ)^{2ε}/(iπ²)` is `(4π)^ε` times the module's `μ^{2ε}/(iπ^{D/2})`, and
`Γ(1+ε)/r_Γ = 1 + ε²π²/6 + O(ε³)`, so

- `ε⁻²` = `(T(Δ_IR⁽²⁾ = L) − T(0))/L`,
- `ε⁻¹` = `(T(Δ_UV = Δ_IR⁽¹⁾ = L) − T(0))/L`: ultraviolet and infrared single
  poles are **added**, as the module's one `ε` requires,
- `ε⁰` = `T(0) + π²/6 · ε⁻²`,

with `SetMuUV2_cll(mu2)` and `SetMuIR2_cll(mu2)` both called with the entry's
`mu2`. The `ln μ²` of the pole terms is inside COLLIER's coefficients of `Δ`, so
nothing else is needed. The manager's expectation is right as stated.

Measured on the committed table against the closed forms written out in a
separate plain-double script (not the generator's code), by the difference of
the `ε⁰` coefficient:

| Integral | Invariants, `μ²` | with `π²/6` | without | (without)/`ε⁻²` |
|---|---|---|---|---|
| zero-mass box, Euclidean | −8.471, −21.66; 100 | 1.9e-17 | 3.59e-2 | 1.644934 |
| zero-mass box, `s > 0 > t` | 6632, −833.8; 2500 | 4.7e-22 | 1.19e-6 | 1.644934 |
| zero-mass box, `t > 0 > s` | −22.51, 257.1; 8315.25 | 1.7e-18 | 1.14e-3 | 1.644934 |
| one-mass triangle, Euclidean | −3.153; 2500 | 0 | 5.22e-1 | 1.644934 |
| one-mass triangle, timelike | 5049; 2500 | 3.3e-19 | 3.26e-4 | 1.644934 |

**The step `L` matters.** At `L = 2²⁰` COLI returned pole coefficients of the
zero-mass box near `u = 0` wrong by up to 7e-5 with no error flag, while its
`T(0)` was right to 1e-15. At `L = 1, 16, 1024` they are right to 1e-12. The
tables use `L = 16`.

## Scaleless integrals

Raw answers, both COLLIER branches:

| | COLLIER | `Δ_UV` part | Table |
|---|---|---|---|
| `A_0(0)` | 0 | 0 | 0 |
| `B_0(0;0,0)` | `Δ_UV − Δ_IR⁽¹⁾`; 0 at equal `Δ` | 1 | 0 |
| `C_0(0,0,0;0,0,0)` | COLI: 0, error flag −6; DD: NaN, flag −10 | 0 | 0 |

OneLOop returns zero for all three (for the triangle with an error message). The
table's zero is the module's convention, and those entries say so in `source`.

## Scalar table against OneLOop

OneLOop 3.7.2 in quadruple precision with `olo_onshell(0)`. The measure is the
largest difference of the three Laurent coefficients relative to the largest of
them; the worst entry per configuration:

```text
$ pixi run -e madgraph bash validation/oneloop/gen_collier_reference.sh
scalar: configuration, points, largest relative difference from DD, OneLOop, closed form (arXiv:0712.1851)
  tadpole.scaleless       1   0.0e+00   0.0e+00         -
  tadpole.massive         6   1.6e-16   1.6e-16         -
  bubble.scaleless        1   0.0e+00   0.0e+00   0.0e+00
  bubble.massless         6   1.3e-16   1.5e-16   1.5e-16
  bubble.lightlike        5   3.3e-16   1.1e-16         -
  bubble.one-mass        18   4.4e-12   7.9e-16         -
  bubble.equal-mass       9   2.8e-15   3.0e-16         -
  bubble.two-mass        12   1.1e-15   4.5e-16         -
  triangle.0m             1         -   0.0e+00   0.0e+00
  triangle.1m            12   4.2e-16   4.8e-16   4.8e-16
  triangle.2m            29   3.3e-11   9.7e-16   5.6e-16
  triangle.3m            24   1.8e-14   1.8e-14         -
  box.0m                 13   3.6e-16   3.6e-16   3.6e-16
  box.1m                 26   1.7e-15   1.2e-15   1.2e-15
  box.2m-easy            51   4.3e-11   5.8e-12   5.8e-12
  box.2m-hard            48   1.9e-15   2.2e-15   2.2e-15
  box.3m                 97   9.1e-15   5.9e-15   5.9e-15
  box.4m                 64   7.8e-13   7.8e-13         -
  triangle.massive       14   5.8e-15   5.7e-15         -
  box.massive             9   1.2e-14   1.0e-14         -
```

There is no disagreement beyond rounding. The two largest numbers are COLLIER's
rounding and not a dispute: 5.8e-12 at `s t` within 7e-6 of `p₁²p₃²` (a 0/0 of
the closed form) and 7.8e-13 at one hierarchical four-mass box. The closed-form
column is a third evaluation (triangles 1, 2 and boxes 1 to 5 of
arXiv:0712.1851 with its section 2.2 continuation).

Coverage: every sign pattern of the invariants of every massless family (4, 8,
16, 16, 32, 64 for the boxes), at least three points each (one for the four-mass
box), with the legs in random rotations and reflections. `real_kinematics` says
whether real momenta have the invariants: 82 box and 2 triangle points do not and
test the `+i0` only. `scope` is `core` for what L1 implements (359 scalar and 69
tensor entries) and `extended` for the four-mass box and internal masses in `C`,
`D` (87 and 30).

Three points with `s t = p² p'²` exactly are flagged by COLLIER in both branches
(−6 or −7, values 0 or 1e50). Their value is OneLOop's, `source` says so, and it
equals the two-sided limit of the closed form to double precision.

## Tensor table

Index layout: coefficients are keyed by the sorted index string, metric pairs
first (`"0"` the scalar, `"00"`, `"0012"`); COLLIER's `TN(n0, n1, n2, n3)` is the
string with `n0` pairs `00`, `n1` ones, and so on. The decomposition is in the
header (`fields.decomposition`): the index sums are unrestricted, so `T_12`
enters the tensor twice. Seven entries carry the full contravariant components
from `TNten_cll`; the header's formula evaluated in the generator reproduces them
to 1.5e-15.

The oracle is a `D`-dimensional Passarino–Veltman reduction in quadruple
precision on OneLOop's scalars, sharing nothing with COLLIER. It sees the
rational terms of ultraviolet and infrared origin, so it also tests the
conversion for tensors. Largest relative difference of any single coefficient,
per rank from 0:

```text
  bubble.massless         2  1.7e-19  3.3e-19  1.4e-16
  bubble.lightlike        2  1.1e-16  1.1e-16  1.2e-16
  bubble.one-mass         3  1.3e-16  9.8e-17  4.1e-16
  bubble.equal-mass       2  3.7e-17  1.8e-17  1.2e-15
  bubble.two-mass         2  1.2e-16  2.8e-17  2.1e-16
  triangle.1m             4  5.1e-16  3.1e-16  6.2e-16  2.3e-15
  triangle.2m             4  4.6e-16  1.3e-15  2.5e-15  5.2e-15
  triangle.3m             5  5.6e-16  2.7e-15  1.6e-14  6.4e-14
  triangle.massive        6  1.3e-15  2.4e-15  3.1e-14  3.0e-13
  box.0m                  4  1.9e-16  7.7e-16  4.1e-15  1.7e-14  6.0e-14
  box.1m                  4  7.7e-16  6.6e-15  1.3e-14  1.7e-13  2.0e-12
  box.2m-easy             3  1.3e-15  6.4e-15  2.0e-14  1.6e-13  1.1e-12
  box.2m-hard             3  1.1e-15  2.1e-15  1.6e-14  2.4e-13  2.2e-12
  box.3m                  3  2.6e-14  5.6e-13  9.0e-12  8.8e-11  6.6e-10
  box.4m                  2  1.2e-15  8.0e-15  4.5e-14  4.2e-13  4.2e-12
  box.massive             7  6.0e-15  2.5e-14  3.3e-13  4.3e-12  5.5e-11
```

`quad_rel` in each entry is this number, and is the precision to believe.
`source` is the branch with the smaller one. COLLIER's own estimate
(`collier_abs_err`) is recorded but does not bound the error: at
`box.2m-easy [314, 0, 266, 0, −780, 1412]`, not near a vanishing Gram
determinant, COLI at requested accuracy 1e-15 is off by 4.5e-6 at rank 4 where
it estimates 5e-20 absolute; DD is right to 1.8e-14.

**Gram sequences** (`gram.bubble`, `gram.triangle`, `gram.box`; massless and
massive internal lines; momenta and invariants exact doubles). At rank `N`, down
to a normalised determinant of 1e-4 (box) and 1e-6 (triangle), the banked values
agree with quadruple precision to 2e-12 (massless) and 3e-11 (massive; the
worst are the two points with the largest determinant). Below
that the quadruple-precision reduction has itself lost its digits (`quad_rel` is
null, `quad_err` says how badly) and the evidence is only that COLI and DD agree,
to 9e-14.

## Gate

```text
$ pixi run -e madgraph bash validation/oneloop/gen_collier_reference.sh --check
scalar_reference.json: 446 entries, largest relative change 0.0e+00
tensor_reference.json: 99 entries, largest relative change 0.0e+00
committed tables reproduced
```

The tolerance is per entry and rank: 100 times the entry's largest measured
disagreement (COLI–DD, OneLOop, quadruple precision), never below 1e-12. It has
only been exercised on this host, where the change is zero (also with the
Fortran compiled at `-O0`). The generator refuses to write a table if a scalar
disagrees with OneLOop or the closed form by more than 1e-10, a tensor
coefficient with quadruple precision by more than 1e-8, or the assembly by more
than 1e-13.

Mutations, each reverted; all stop the generator with "independent evaluations
disagree":

| Change | Entries that disagree |
|---|---|
| no `π²/6` in the conversion | one-mass triangles by 7.4e-2, and every double-pole entry |
| `Δ_UV` left at 0 when reading the single pole | tadpoles, bubbles, tensors |
| `μ_IR² = 1` | one-mass triangle by 0.97, every infrared-divergent entry |
| `1/(D−1)` and the like without their `ε` terms in the quadruple reduction | 98 tensor entries, `B` at rank 2 by 0.14 |
| index sums restricted to `i ≤ j` in the assembly | `T_12`-type components by 0.15 |
| `p20` and `p31` exchanged for OneLOop | 167 box entries |

What the comparison cannot see: an error common to COLLIER, OneLOop and the
published closed forms. The points were not compared with MadLoop.

## Deviations

- The generator has a Python driver between the shell script and the Fortran,
  for the points, the conversion and the JSON.
- The cross-check of the tensors (the quadruple-precision reduction) was not
  asked for. Without it the large-`L` error above and COLI's wrong estimate
  would have been banked.
- `SetReqAcc_cll(1d-15)`, not COLLIER's default 1e-8. At the default, the
  worst rank-4 box in the Gram sequences is off by 2e-6 where the banked value
  is right to 5e-14.

## For downstream sessions

- Compare per coefficient with `quad_rel` (tensors) or `oneloop_rel` (scalars)
  as the reference's own error. A pole that vanishes analytically can be a
  rounding remainder here, so compare relative to the largest of
  the three Laurent coefficients, not component by component.
- Components are contravariant, `T^{μ…}`; the module's formula writes `T_{μ…}`.
- An argument written `0.0` is exactly zero; every other number is the double
  the libraries were given.
- The `special` scalar entries are the removable singularities a closed form
  needs a limit for: equal virtualities in the two-mass triangle,
  `s t = p² p'²` in the two-mass-easy and three-mass boxes, `s = p²` in the
  one-mass box.
- A rank-4 double-precision reduction should be expected to fail well before the
  end of the `gram.box` sequence: rank `P` costs up to `P` powers of
  `gram_ratio`.

## Errors in the brief or the module's conventions

None found. The rustdoc's `r_Γ`, argument order, metric and "scaleless is zero"
all hold against the libraries, and L1's `Im B_0(s;0,0) = +π` and L2's
ultraviolet poles (`B_1: −1/2`, `C_00: 1/4`, `D_0000: 1/24`) match the table.

## Found

- **DD fails on triangles with a negative Källén function** (`triangle.3m`,
  `triangle.massive`), and on some boxes with such a pinched triangle, including
  points with real momenta. It flags −7 or −10, but for the massive box
  `[-10,-20,-35,-15,-50,-45]` it returns a finite wrong value (0.0107 + 0.0055i
  for 3.8e-4) beside the flag. Nothing to do here; anyone running COLLIER in
  mode 2 or 3 must read the error flag.
- **Resolving the end of the Gram sequences.** Showing which value is right below
  a normalised determinant of 1e-4 needs more than quadruple precision.
  Closed by an arbitrary-precision reduction, if rescue work wants that range.
