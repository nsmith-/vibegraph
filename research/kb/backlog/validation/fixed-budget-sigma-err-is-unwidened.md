---
type: Backlog Item
title: "A fixed-budget run quotes the unwidened σ error, about 15% small on heavy-tailed rows"
description: "sigma_err is the unwidened error; rel_err_scaled (per channel max of quoted and iteration scatter) covers the seed spread. S2 MLM draw, 60 seeds: sd/quoted 1.16, sd/widened 1.04."
area: validation
state: open
priority: medium
closes_when: "The result's headline error is the widened one, or both are reported with the widened one named as the run's precision. Banked gate pulls are re-read under the multi-seed criterion with the error they now use, and changed lines are re-recorded."
blocked_by: []
opened: 2026-12-02
tags: [statistics, heavy-tail, quoted-error, fixed-budget, mlm]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-02}
sources:
  - {id: chi2, resource: "chi2-per-own-sigma-misreads-heavy-tails.md", title: "χ²/dof against each sample's own σ"}
---
**Where it bites.** The default `--target-rel` mode stops on `rel_err_scaled`,
the widened error. So a default run's stated precision holds. A
`--fixed-budget` run reports `sigma_err` from the unwidened per-iteration
errors.

**Measured at sprint M's S2** (`pp_to_ll_0j2j_mlm`, one flavour group drawn per
point, `--fixed-budget --neval 120000 --niter 6 -j 4`, 60 seeds):

| quantity | seed sd ÷ error |
|---|---|
| @0 | 0.93 |
| @1 | 1.13 |
| @2 | 1.15 |
| run | 1.16 |
| run, widened error | 1.04 |

Main's per-group sum reads 0.98 for the run on 20 seeds.

**The cause** is per-part heavy tails (f/q weights), the own-σ effect of
[chi2-per-own-sigma-misreads-heavy-tails](chi2-per-own-sigma-misreads-heavy-tails.md).
It is not cross-part covariance: the 60-seed part correlations are consistent
with zero.

**Expected scope.** The 2→6 rows are likely affected too. Changing the headline
error moves every banked gate's pull.
