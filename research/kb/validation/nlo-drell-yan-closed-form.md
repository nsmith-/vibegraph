---
type: Measurement
title: NLO Drell–Yan against the closed form, by initial state
description: "p p > e+ e- at NLO, 13 TeV, two mass windows and three scales: LO, the q q̄ and q g corrections and σ_NLO each within 2.3σ of coefficient-function quadrature."
status: draft
tags: [validation, nlo, drell-yan, closed-form, pdf, seed-sweep]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: x2, resource: "../sprints/nlo-fixed-order/sessions/X2-report.md", title: "X2 report"}
  - {id: o1, resource: "../sprints/nlo-fixed-order/sessions/O1-report.md", title: "O1 report"}
  - {id: m2, resource: "../sprints/nlo-fixed-order/sessions/M2-report.md", title: "M2 report"}
measured:
  - commit: ca670c5
    host: "cloud container, 4 vCPUs"
    command: "cargo test -p vibegraph-lib --features extended-validation --test validate_nlo_drell_yan -- --nocapture (seeds 1-5, 400000 points x 6 iterations; the_z_window_agrees_at_a_larger_budget is 1600000 x 6)"
    data: "validation/nlo/dy_closed_form_reference.json, written by validation/nlo/dy_closed_form.py (5f43eac)"
---
# NLO Drell–Yan against the closed form, by initial state

`p p > e+ e-` at 13 TeV, NNPDF23 LO, `μR = μF = μ`, pb. The reference is the MS-bar
coefficient functions convolved with the same density grid, by quadrature good to
about 1e-5.[^o1] Errors are the larger of the quoted one and the seed spread, of an
unweighted mean of five seeds.[^x2]

| window, GeV | μ | | vibegraph | closed form |
|---|---|---|---|---|
| 60–120 | M_Z | LO | 1455.32(34) | 1455.609 |
| | | `q q̄` correction | 473.80(30) | 473.781 |
| | | `q g` correction | −276.99(36) | −277.345 |
| | | NLO | 1652.12(54) | 1652.045 |
| 60–120, 1.6M × 6 | M_Z | LO | 1455.51(21) | 1455.609 |
| | | `q q̄` | 473.77(11) | 473.781 |
| | | `q g` | −277.43(18) | −277.345 |
| | | NLO | 1651.85(30) | 1652.045 |
| 200–400 | M_Z | LO | 1.88432(39) | 1.885218 |
| | | `q q̄` | 0.42554(37) | 0.425585 |
| | | `q g` | 0.06826(56) | 0.067469 |
| | | NLO | 2.37812(72) | 2.378272 |
| 60–120 | 2 M_Z | LO | 1621.61(37) | 1621.904 |
| | | `q q̄` | 581.99(32) | 582.171 |
| | | `q g` | −536.22(32) | −536.362 |
| | | NLO | 1667.38(56) | 1667.713 |
| 60–120 | M_Z/2 | LO | 1275.21(30) | 1275.488 |
| | | `q q̄` | 369.56(24) | 369.646 |
| | | `q g` | 4.29(61) | 3.793 |
| | | NLO | 1649.06(63) | 1648.927 |

The largest pull is −2.3, on LO in the 200–400 GeV window. The rows share their
seeds, so the low LO readings are one fluctuation: 40 other seeds at 1.6M × 6 points
read 1455.692(70) through the leading-order path and 1455.659(59) through the NLO
path's Born, +1.2σ and +0.8σ.[^m2]

**Blind to** `μR` and `μF` exchanged ([item](../backlog/validation/nlo-no-reference-with-unequal-scales.md)),
to anything a lepton cut would show ([item](../backlog/validation/nlo-no-reference-with-lepton-cuts.md)),
and to dipoles between an incoming and an outgoing parton.

With `ptl = 25`, `etal = 2.4`, `drll = 0.4` in the Z window the run gives LO 543.66(18)
and NLO 569.22(40) pb. These have no reference.

[^x2]: Report X2.
[^m2]: Report M2.
[^o1]: Report O1.
