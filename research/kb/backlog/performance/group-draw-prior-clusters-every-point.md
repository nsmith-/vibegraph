---
type: Backlog Item
title: The flavour-group draw's prior clusters every point
description: "The group draw's prior is read at a full kT clustering's scales, 16–21% of pp_to_ll_0j2j_mlm's VEGAS phase; a prior that does not cluster leaves the estimator unbiased."
area: performance
state: needs-user
priority: medium
closes_when: "A prior without the proposal clustering is measured against the current one on pp_to_ll_0j2j_mlm, llj_mlm and jj: cost × variance over ≥5 seeds each, the stage share re-profiled, and the user has chosen whether it replaces the clustered prior."
blocked_by: []
opened: 2026-12-22
tags: [mlm, clustering, group-draw, variance, per-point-cost]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-22}
sources:
  - {id: diag, resource: "../../performance/mlm-integration-cost-vs-madevent.md", title: "MLM integration cost against MadEvent"}
---
Filed at the user's request from the `matched-mixture-reclustering-per-point-cost`
profile (8ca7e0cc, callgrind, `--fixed-budget --neval 20000 --niter 4 --seed 1
-j 1`). Stage 5a, the proposal clustering, is 16.3% of `pp_to_ll_0j2j_mlm`'s
VEGAS-phase Ir at `--lanes 1` and 21.3% at `--lanes 4`.

`ProtonIntegrand::group_prior` reads every group's luminosity at one set of
scales: the first open group's, clustered in its first configuration
(`quiet_scales`). The prior only shapes the flavour-group draw. The calibration
documents that any prior leaves the estimator unbiased, so a prior read at a
scale that needs no clustering (a closed-form choice, or the previous point's)
would remove most of stage 5a. It would move the draw probabilities, and so
every value and the variance.

**Not byte-identical.** It changes results and the variance. Deciding needs
cost × variance over ≥5 seeds on the matched and clustered rows, read against
the seed spread, and the user's sign-off. A kept clustering that a term now
reuses would no longer exist, so the term's own clustering cost has to be in
the comparison.
