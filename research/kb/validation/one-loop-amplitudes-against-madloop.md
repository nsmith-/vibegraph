---
type: Measurement
title: "Renormalised one-loop amplitudes against MadLoop, per helicity"
description: "Seven four-leg processes: finite parts per helicity agree with MadLoop to 1.2e-10 on g g > g g and 1e-11 elsewhere; poles are the insertion operator's; the gluon Ward identity holds to 2e-15."
status: draft
tags: [validation, nlo, one-loop, madloop, madgraph-parity, ward-identity]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: r2, resource: "../sprints/one-loop-engine/sessions/R2-report.md", title: "R2 report (the references)"}
  - {id: c1, resource: "../sprints/one-loop-engine/sessions/C1-report.md", title: "C1 report (the counterterm parts)"}
  - {id: p1, resource: "../sprints/one-loop-engine/sessions/P1-report.md", title: "P1 report (the comparison)"}
  - {id: f1, resource: "../sprints/one-loop-engine/sessions/F1-report.md", title: "F1 report (the same after the performance work)"}
measured:
  - commit: 37aa2d0
    host: "the manager's host"
    command: "python validation/madgraph/gen_madloop_poles.py reference"
    data: "validation/oneloop/madloop_reference.json (MadGraph 3.7.1): 11 configurations of 8 points"
  - commit: 561ef48
    host: "cloud container, 4 vCPUs"
    command: "cargo test -p vibegraph-lib --features extended-validation --lib -- oneloop:: --nocapture"
    data: "the same bank; validation/nlo/madloop_poles.json for the bare poles. The feature gate came later (43408ed)"
---
# Renormalised one-loop amplitudes against MadLoop, per helicity

`RenormalisedAmplitude` against MadLoop with the `b` and `t` loops left out on both sides.
Each of the seven processes has four flavours in the loops, and four have five as well.
Each configuration has four sets of momenta at `μR` = 91.188 and 350 GeV. MadLoop
is run per helicity with its helicity filter off, and its loop, `R2` and ultraviolet parts
are banked apart.[^r2]

*Re-run by the manager:* the bank's finite parts recomputed from its helicity rows and its
ultraviolet poles from `n β₀`; `oneloop::` on the merged branch after P1 (113 passed) and
after F1 (115 passed), the enforced comparison among them.

## Finite parts

Worst deviation over helicities and all eight points, relative to the row's own Born and
its largest coefficient:[^p1]

| process | `n_f` | per helicity | helicity sum |
|---|---|---|---|
| `e+ e- > u u~` | 4 | 1.2e-12 | 2.4e-13 |
| `u u~ > z g` | 4 | 9.5e-12 | 1.5e-13 |
| `u u~ > g g` | 4 / 5 | 1.9e-12 / 2.1e-12 | 9.0e-13 / 9.1e-13 |
| `u g > u g` | 4 | 2.0e-12 | 1.8e-13 |
| `g g > g g` | 4 / 5 | 1.1e-10 / 1.2e-10 | 2.7e-15 / 2.4e-15 |
| `u u~ > d d~` | 4 / 5 | 1.8e-12 / 1.9e-12 | 5.2e-13 / 4.1e-13 |
| `u u~ > u u~` | 4 / 5 | 1.5e-12 / 1.6e-12 | 1.4e-13 / 1.4e-13 |

MadLoop's own accuracy on `g g > g g` is about 1e-10. The loop part alone agrees as well.
The counterterm parts agree to 9.9e-12 (`R2`) and 1.5e-11 (the ultraviolet
pole).[^c1] The test enforces 1e-9 and takes four of the eight points for `g g > g g`; on
its selection the worst is 9.2e-11, before and after the performance work.[^f1]

## Poles, scheme and gauge invariance

- **Bare loops:** the poles are `−⟨I⟩ + n γ_g/ε · B` to 5.3e-14 on eight processes and to
  1.4e-14 per flow and helicity as complex numbers. MadLoop's 28 banked pole points are met
  to 1.5e-12.[^p1]
- **Renormalised:** `−⟨I⟩` per flow and helicity to 6.5e-13 on ten processes at two scales,
  `u u~ > z z` and `u u~ > w+ w-` among them, and at one and three flavours.[^p1]
- **Scheme:** on eight processes the engine equals the analytic quark-line provider to
  4.7e-14, with `−8 + π²` time-like and `−8` space-like.[^p1]
- **Ward identity:** a longitudinal external gluon decouples to 1.8e-15 in the finite part.
  Without the rational terms and counterterms the residue is 3e-3 to 2e-2, except on
  `u u~ > z g`, where it vanishes either way.[^p1]

## Stability

400 points per process, flat in angle: at most 0.75% have a rounding bound above 1e-6 of the
result, none above 1e-4.[^p1]

**Blind to:** an imaginary part, a phase shared with the Born, and configurations without a
Born (the poles per flow and the Ward identity see those); what both codes read, the
counterterm files of `loop_sm`; terms that massless content makes zero (`½δZ`, the `μR` of
the counterterms); the unpaired axial triangle of a massless `b`, since `u u~ > z g` is
banked at four flavours only. Only `g g > g g` and the four-quark processes test the size
of the quark loops.

[^r2]: Report [R2](../sprints/one-loop-engine/sessions/R2-report.md).
[^c1]: Report [C1](../sprints/one-loop-engine/sessions/C1-report.md).
[^p1]: Report [P1](../sprints/one-loop-engine/sessions/P1-report.md).
[^f1]: Report [F1](../sprints/one-loop-engine/sessions/F1-report.md).
