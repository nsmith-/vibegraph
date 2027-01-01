---
type: Measurement
title: NLO cross sections and one-loop poles against MadGraph5_aMC@NLO
description: "Five fixed-order rows (e+ e- > j j at 91 and 500 GeV, Drell–Yan at the Z and at 200–400 GeV, W+) agree with aMC@NLO in LO, NLO and K, every 20–40-seed pull within 1.9σ; poles meet MadLoop's to 3e-13."
status: draft
tags: [validation, nlo, amcatnlo, madloop, madgraph-parity, seed-sweep]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: m1, resource: "../sprints/nlo-fixed-order/sessions/M1-report.md", title: "M1 report (the references)"}
  - {id: m2, resource: "../sprints/nlo-fixed-order/sessions/M2-report.md", title: "M2 report (the comparison)"}
measured:
  - commit: 27e774b
    host: "cloud container, 4 vCPUs"
    command: "vibegraph integrate <validation/nlo proc card> --run-card <row's card> --fixed-budget --niter 6 --neval 400000|1600000 --seed <s>; seeds in the table"
    data: "validation/nlo/amcatnlo_sigma_reference.json, written by validation/madgraph/gen_nlo_sigma.sh (a00de35, dc17e02; MadGraph 3.7.1)"
  - commit: 27e774b
    host: "cloud container, 4 vCPUs"
    command: "cargo test -p vibegraph-lib --test madloop_poles -- --nocapture"
    data: "validation/nlo/madloop_poles.json, written by validation/madgraph/gen_madloop_poles.py"
---
# NLO cross sections and one-loop poles against MadGraph5_aMC@NLO

Both programs run at the same fixed scales with the same density grid and parameter
card. aMC@NLO uses FKS subtraction and MadLoop virtuals, so only the total is
comparable, not the parts. Errors on both sides are the larger of the quoted error
and the seed spread; aMC@NLO's quoted NLO error understates its spread in the
Z window (χ²/dof 3.67 over ten seeds).[^m1]

## Cross sections

σ in pb; the pull is vibegraph minus aMC@NLO over the combined error.[^m2]

| row (`nlo_…`) | points, seeds | | vibegraph | aMC@NLO | pull |
|---|---|---|---|---|---|
| `ee91_jj` | 400k × 6, 8001–8020 | LO | 32972.5(21) | 32970.2(19) | +0.83 |
| | | NLO | 34210.4(22) | 34205.6(28) | +1.37 |
| | | K | 1.037544(20) | 1.03747(10) | +0.70 |
| `ee500_jj` | 400k × 6, 8001–8020 | LO | 2.17252(11) | 2.17230(14) | +1.19 |
| | | NLO | 2.25406(13) | 2.25420(23) | −0.49 |
| | | K | 1.037534(28) | 1.03770(13) | −1.26 |
| `dy13_m60_120_mu_mz` | 400k × 6, 8101–8120 | LO | 1455.40(17) | 1455.83(17) | −1.82 |
| | | NLO | 1651.69(27) | 1652.04(44) | −0.68 |
| | | K | 1.13487(15) | 1.13478(33) | +0.27 |
| | 1.6M × 6, 6001–6040 | LO | 1455.659(59) | 1455.83(17) | −1.00 |
| | | NLO | 1652.048(96) | 1652.04(44) | +0.01 |
| | | K | 1.134915(55) | 1.13478(33) | +0.42 |
| `dy13_m200_400_mu_mz` | 400k × 6, 8101–8120 | LO | 1.88545(20) | 1.88520(41) | +0.55 |
| | | NLO | 2.37845(36) | 2.37879(54) | −0.52 |
| | | K | 1.26148(17) | 1.26182(40) | −0.80 |
| `wp13_mlnu50` | 400k × 6, 8201–8220 | LO | 9371.9(11) | 9369.7(27) | +0.76 |
| | | NLO | 10446.9(21) | 10443.9(30) | +0.81 |
| | | K | 1.11470(24) | 1.11465(46) | +0.10 |
| | 1.6M × 6, 8301–8320 | LO | 9371.19(57) | 9369.7(27) | +0.54 |
| | | NLO | 10446.44(94) | 10443.9(30) | +0.81 |
| | | K | 1.114741(83) | 1.11465(46) | +0.20 |

The closed forms give K = 1.037561 for the `e+ e-` rows, 1.134951 and 1.261537 for
the two Drell–Yan windows and 1.114767 for the W; both programs agree with them.

`validate_nlo_amcatnlo` enforces LO, NLO and K of every row on seeds 11–15 at
400k × 6: |pull| < 3, relative difference < 0.003, relative error < 0.0015, seed
χ²/dof < 5. Its largest pull is −2.35, on the Z-window LO, for which the 1.6M sweep
above is the context. The W row's K scatters more than its quoted error at this
budget ([item](../backlog/validation/nlo-w-row-k-error-understated.md)).

## Two readings of aMC@NLO's runs

aMC@NLO's integrator (MINT, `combine_iterations` in `mint_module.f90`) weights
the iterations of each integration job by one over their error. An iteration
that misses a peak reads low and quotes a small error, so it counts too much,
and at a loose accuracy the total comes out low by more than its error. The
reference file therefore holds, for the rows whose run logs were kept, a second
reading (`by_points`): the same iterations averaged by their number of points.
A row's `gate_reads` names the reading its gate compares with; the five rows
above read aMC@NLO's own numbers, since their logs were not kept, and may carry
the same bias below their errors.

Rows with jets (σ in pb; anti-kT, fixed scale):

| row | | aMC@NLO's own | by points | vibegraph, seeds 11–15 |
|---|---|---|---|---|
| `ee500_jj_ptj100_etaj15` | NLO | — | 1.81263(23) | gate pull −0.03 |
| `dy13_4f_j_ptj30` | LO | 224.876(105) | 224.93(9) | 224.884(58) |
| | NLO | 308.10(28) | 308.13(39) | 308.61(27) |
| `dy13_4f_jj_ptj30` | LO | 77.850(22) | 77.963(27) | 78.059(33) |
| | NLO | 84.00(32) | 83.97(37) | 84.68(22) |

The two-jet leading order is where the bias shows: MadEvent gives 77.980(24) and
vibegraph's ordinary tree-level integration 78.011(26) for the same setup, both
with the by-points reading and 5σ from aMC@NLO's own. The record of how this was
found is the `fxfx-drell-yan` sprint's R6 report.

## Poles and finite parts

Seven processes at four points each (two kinematic points, two `μR`), relative to
the size of the terms:

| quantity | processes | largest difference |
|---|---|---|
| Born, colour- and spin-summed | all seven | 9e-15 |
| `1/ε²` and `1/ε` of `−I` | all seven, gluon legs in both states included | 2.6e-13 |
| finite part of the analytic virtual | `e+ e- > u u~`, `u u~ > e+ e-`, `d u~ > e- ve~` | 2.8e-13 |

MadLoop's normalisation, scheme and `μR` placement are those of
[the design](../pipeline/nlo-subtraction-design.md#conventions), so nothing is
converted.

## Sensitivity

A dropped `P` operator moves K by only +4.4σ in the Z window at `μF = M_Z`, where it
nearly cancels, and by −146σ in the 200–400 GeV row. The second row is what tests
factorisation and has to stay in the gate.

**Blind to** effects below about 1e-3 of σ, `μR ≠ μF`, lepton cuts, and a finite
error of `I` for a process with gluon legs. `αs(M_Z)` is 0.118 here and 0.118000446
in aMC@NLO's grid interpolation, 1e-7 in K.

[^m1]: Report M1.
[^m2]: Report M2.
