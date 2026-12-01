---
type: Backlog Item
title: MLM evaluates the matrix element twice per group per point
description: "Each flavour group calls eval_amp2 for the configuration draw and eval_m2 after moving αs, at the same momenta; one pass rescaled by the αs ratio would save about 14% of a two-jet point."
area: performance
state: open
priority: low
closes_when: "One matrix-element pass per group per point serves both the configuration draw and the weight, with the αs change applied as a rescaling that handles vetoed_m2 correctly, and the MLM σ and dump gates unchanged within tolerance."
blocked_by: []
opened: 2026-11-10
tags: [mlm, performance, matrix-element, alpha-s, v0.3]
generated: {by: claude-code/claude-opus-5-5, at: 2026-11-10}
sources:
  - {id: diag, resource: "../../performance/mlm-integration-cost-vs-madevent.md", title: "MLM integration cost against MadEvent"}
---
`eval_amp2` (17.6% of the MLM VEGAS phase) and `eval_m2` (14.4%) run at the same
momenta for each group ([profile](../../performance/mlm-integration-cost-vs-madevent.md)). At fixed coupling-order structure the αs
move is an overall factor per coupling-order class, so a rescaling of the first
pass may replace the second. Check whether every term scales the same way
(mixed QCD/QED orders do not) and what `vetoed_m2` needs. Estimated gain: @2 cost
×0.86 (inferred).


**Status (2026-12-02).** S2 (#241, squash d93ca1a9) implements this on the
clustering path. Its cost × variance on `pp_to_ll_0j2j_mlm` over 20 seeds is
0.38 [0.24, 0.60] of the per-group sum, and the MLM σ gates pass. What remains
is the dump gate: `validate-mlm-dumps` has not run on the S2 code because the
MLM dumps were not on the validation host. The enumeration oracle stands in for
now: the drawn group's scales, rewgt, record and clustering are bit-identical
to the per-group sum's. The item closes when the dump gate passes on main.
