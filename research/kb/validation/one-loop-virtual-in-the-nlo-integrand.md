---
type: Measurement
title: "The one-loop engine as the virtual of the NLO integrand"
description: "In place of the analytic virtual, the engine gives the same value to 2.0e-15 at 9376 Born points of e+ e- > j j and Drell–Yan, and the same cross sections; nothing there tests boxes."
status: draft
tags: [validation, nlo, one-loop, virtual, drell-yan, two-jet]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: w1, resource: "../sprints/one-loop-engine/sessions/W1-report.md", title: "W1 report (the comparison)"}
measured:
  - commit: 13bb0ce
    host: "cloud container, 4 vCPUs"
    command: "cargo test -p vibegraph-lib --features extended-validation --test nlo_loop_provider --test validate_nlo_drell_yan; cargo test -p vibegraph-lib --features extended-validation --lib nlo::integrand"
    data: "seeds and budgets in the text; the loop UFO from the mg5amcnlo submodule"
---
# The one-loop engine as the virtual of the NLO integrand

`OneLoopProvider` replaces the analytic quark-line provider in the integrands of the
[subtraction](../pipeline/nlo-subtraction-design.md), through library calls. Both processes
are in the analytic class, so every number has a second value.[^w1]

*Re-run by the manager* on the merged branch: `nlo::integrand` with the feature (30
passed) and `nlo_loop_provider` (4 passed). Worst deviation of the virtual on the
two-jet points 1.7e-15, of the Born 4.4e-16, and the two-jet cross section the same in
every printed digit.

## Point by point

At every fifth Born point the sampler visits, four flavours, seed 1. The deviation is
relative to the largest of the three coefficients.

| run | compared | median | 99% | worst | no value |
|---|---|---|---|---|---|
| `e+ e- > j j`, 91.188 GeV | 2820 | 4.8e-16 | 1.3e-15 | 1.6e-15 | 0 |
| `e+ e- > j j`, 500 GeV, `μR` 91.188 | 2839 | 5.0e-16 | 1.2e-15 | 1.7e-15 | 0 |
| `p p > e+ e-`, 60–120 GeV | 3717 | 5.0e-16 | 1.5e-15 | 2.0e-15 | 0 |

## Cross sections

- `e+ e- > j j` at 91.188 and 500 GeV, two seeds each: every part agrees in all nine printed
  digits.
- `p p > e+ e-`, 60–120 GeV, 40000 × 6 points, seeds 1–5: σ_NLO 1653.240 ± 1.971 pb with
  either virtual, against 1652.045 from the closed form. The largest shift of a part at one
  seed is 1.4e-13 of its error.

## The model

The engine needs `loop_sm`'s tree model. Its parameters equal those of the interned Standard
Model, and the Borns of 14 processes, up to `e+ e- > ve ve~ u u~ g`, are bit-identical.

## Cost

A virtual point takes 0.11–0.12 ms, which is 88–89% of an `e+ e- > j j` run (0.40–0.42 s
against 0.04–0.05 s) and about 75% of a `p p > e+ e-` run (0.7–0.8 s against 0.2 s), on four
threads at the dev profile. By process:
[time per point](../performance/one-loop-time-per-point.md).

## Beyond the class: `e+ e- > u u~ g`

At 300 generic points at 500 GeV the poles cancel the insertion operator to 3.0e-11. In the
collinear limit the bound is about 1e6 times the residual of the poles, and
at `y = 5e-6` and below (`y` the pair's invariant over `s`) the provider returns no value.
The debug assertion on the poles accepts the bound the provider states.

**Blind to:** every loop but a vertex correction on a massless quark line; the order of the
momenta inside the engine, since the virtual over the Born depends on `s` alone; an error
the integrand makes for both providers alike.

[^w1]: Report [W1](../sprints/one-loop-engine/sessions/W1-report.md).
