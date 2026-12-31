---
type: Measurement
title: The NLO two-jet rate in e+ e- annihilation against 1 + αs/π
description: "e+ e- > j j at NLO, 100 seeds at three energies: (K−1)/(αs/π) = 0.9997(3), 0.9996(4), 0.9994(6), and each part of the correction meets its own closed form."
status: draft
tags: [validation, nlo, subtraction, closed-form, seed-sweep]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: x1, resource: "../sprints/nlo-fixed-order/sessions/X1-report.md", title: "X1 report"}
  - {id: a1, resource: "../sprints/nlo-fixed-order/sessions/A1-report.md", title: "A1 report"}
measured:
  - commit: d35eb21
    host: "cloud container, 4 vCPUs, shared"
    command: "the ignored test two_jet_rate_converges (vibegraph-lib/src/nlo/integrand/tests.rs), 100 seeds, 160000 points x 6 iterations each"
---
# The NLO two-jet rate in e+ e- annihilation against 1 + αs/π

For massless quarks and an inclusive hadronic final state, `σ_NLO/σ_LO = 1 + αs/π`
at every energy, with photon and Z exchange both on. In Catani–Seymour subtraction
the two infrared-finite parts have closed forms too: `V + I = 2 C_F (αs/2π) σ_LO` and
`R − ΣD = −½ C_F (αs/2π) σ_LO`.

| √s, GeV | μR, GeV | `(K − 1)/(αs/π)` | seed χ²/dof | `V + I`, ratio | `R − ΣD`, ratio |
|---|---|---|---|---|---|
| 35 | 20 | 0.9997(3) | 0.92 | 0.9999(1) | 1.0005(8) |
| 91.188 | 91.188 | 0.9996(4) | 0.92 | 0.9996(2) | 0.9999(8) |
| 500 | 300 | 0.9994(6) | 0.96 | 0.9996(2) | 1.0004(16) |

The errors are of the unweighted mean over the seeds.[^x1] The two `V + I` ratios at
0.9996 are 2.3σ and 2.0σ low and share their seeds. That part is a constant times the
Born at every point, checked to 1e-11, so its integral cannot hide a constant.

The rate does not move with the dipole cut: `K − 1 = αs/π` at α = 1, 0.5 and
0.1.[^a1] The enforced tests are the hermetic
`two_jet_rate_matches_each_closed_form` and `two_jet_rate_does_not_depend_on_the_cut`.

**Sampling.** With flat phase space `R − ΣD` has infinite variance. With emission
through the inverse dipole map its weight's standard deviation over the mean settles
at 3.6.[^x1]

**Blind to** every term with an incoming parton, gluon Borns, and cuts read on the
wrong momenta: final–final maps never move a colourless leg.

[^x1]: Report X1.
[^a1]: Report A1.
