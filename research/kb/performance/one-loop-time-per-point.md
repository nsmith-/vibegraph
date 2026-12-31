---
type: Measurement
title: "Time per point of the renormalised one-loop amplitude"
description: "0.12 ms for e+ e- > u u~, 0.8–1.0 ms for two-gluon processes and 4.2 ms for g g > g g on one core, 50 to 413 times less than the first version, most of it from allocations."
status: draft
tags: [performance, nlo, one-loop, numerator]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: f1, resource: "../sprints/one-loop-engine/sessions/F1-report.md", title: "F1 report (the levers and the profile)"}
  - {id: p1, resource: "../sprints/one-loop-engine/sessions/P1-report.md", title: "P1 report (the first timings)"}
measured:
  - commit: 698863e
    host: "cloud container, shared, Xeon at 2.80 GHz, one thread, dev profile (opt-level 2)"
    command: "cargo test -p vibegraph-lib --lib time_per_point -- --ignored --nocapture (nine repetitions over five points, medians)"
    data: "no reference data; loop_sm from the mg5amcnlo submodule. Since 43408ed the test needs --features extended-validation"
---
# Time per point of the renormalised one-loop amplitude

One call of `RenormalisedAmplitude::interference`: loops, counterterms and Born, summed
over colour and helicity. "Before" is the first complete version (`da3c531`), which formed
every numerator separately. Milliseconds.[^f1]

| process | before | after | factor |
|---|---|---|---|
| `e+ e- > u u~` | 5.99 | 0.117 | 51 |
| `u u~ > e+ e-` | 5.92 | 0.118 | 50 |
| `u u~ > z g` | 322.7 | 0.78 | 413 |
| `u u~ > g g` | 179.3 | 0.95 | 189 |
| `u g > u g` | 178.8 | 0.85 | 211 |
| `g g > g g` | 1698 | 4.22 | 403 |
| `u u~ > d d~` | 31.9 | 0.273 | 117 |
| `u u~ > u u~` | 91.1 | 0.522 | 175 |

*Re-run by the manager* on its own host, after only: `g g > g g` 3.3, `u u~ > z g` 0.65,
`u u~ > g g` 0.78.

About 90% of the old time went into allocating and copying the index lists of monomials.
Tables for the products of polynomials gave a factor of 50 on `g g > g g`; summing helicities
and colour chains inside the walk 2.9; one walk per kind of loop with fewer counterterm
evaluations 1.65; tables for the steps 1.7. The deviations from MadLoop did not
move.[^f1]

After, `g g > g g` splits into 2.0 ms of numerators, 0.97 of integrals, 0.91 of counterterms
and 0.05 of Born, so no single part gives another large factor. For `e+ e- > u u~` 70% is the
evaluation of the model's counterterm couplings, repeated at every point although it depends
on `μR` and the parameters only. What is left to gain is in the
[backlog](../backlog/performance/one-loop-point-repeats-work.md).

**Limits.** The host was shared, and two runs that scattered by up to a factor of two were
discarded. The release profile was not measured. The first version took 1597 ms for
`g g > g g` in an earlier measurement on another container.[^p1] The entry points per flow,
helicity and diagram are slower and are not timed here. An integration is parallel over
points; one point uses one thread. In a cross section the share is in
[the engine in the NLO integrand](../validation/one-loop-virtual-in-the-nlo-integrand.md).

[^f1]: Report [F1](../sprints/one-loop-engine/sessions/F1-report.md).
[^p1]: Report [P1](../sprints/one-loop-engine/sessions/P1-report.md).
