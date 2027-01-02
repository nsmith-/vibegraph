---
type: Design Decision
title: "P5: an iteration's residual is divided by the residual's own variance"
description: "chi2_per_dof of a run no longer explodes on an iteration that quotes almost no error, and a channel's is its scatter over its mean quoted variance. Values of ordinary runs move by a few percent; the heavy-tail warning is kept on 11 of 13 runs."
decided: 2027-01-02
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: draft
tags: [sprint-p, vegas, chi2, reporting]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: branch, resource: "https://github.com/nsmith-/vibegraph/tree/sprint-p/M3", title: "M3's branch, read at 278aed07"}
---
Changes a printed and recorded number on unchanged cards. σ, its error and the stop
do not use it. **To be confirmed by the user.**

**Question.** `chi2_per_dof` divided each iteration's residual by that iteration's own
variance. An iteration with one or two light points quotes almost none, and it then sets
the value alone: a channel of a cut `e+ e- > mu+ mu- e+ e-` card read 55 090 while its
iterations agreed. What should be printed?

**Options.**
- **A. The pooled ratio everywhere** (scatter over mean quoted variance, which the stop rule
  already uses). It cannot explode. But it hides a spike: on a heavy-tailed card the old
  run value is above 3 on 13 of 48 runs, and the pooled one on none.
- **B. Pooled for channels, the old formula for runs.** A run stays exposed.
- **C (chosen). Pooled for channels; for a run or a part, each residual over the variance that
  residual has**: σᵢ²(1 − 2/k) + m/k, with m the median σᵢ². The m/k term is the
  mean's own error, which the old formula left out. An iteration that quotes no variance is
  left out of a run's value, as before, and counted in a channel's.

**Why C.** With equal errors it is the textbook value, and at k = 2 it is exact. An
iteration that quotes almost no error contributes at most k·r²/m, with r its residual, so
nothing is clamped. One that quotes none at all is not in a run's value. It keeps the warning on 11 of the 13 runs. The other two go from 3.0 to 1.4 and
from 5.3 to 2.8.

**Precedent.** The item forbids a clamp, and the stop rule already judges channels by the
pooled ratio ([convergence stop](../../../phase-space/convergence-stop-rule.md)).

**Evidence.** The orchestrator read the formula and its tests and re-derived the equal-error and
k = 2 cases by hand. The counts are M3's, over 24 seeds a row, and were not re-run when
this was decided.

**Corrected on 2027-01-02.** The form first accepted also counted a run's iterations that quote
no variance. On a card whose cut passes about 3 points in 1e6 most iterations are empty, and M3
measured 35–74 over five seeds, where the old value reads 0.45–0.67. The orchestrator's check by
hand could not see that, because it covered only iterations that quote an error.

**What it cannot do.** A run whose iterations *mostly* quote almost no error can still read
high. And no form, the old one included, flags the 18 of those 48 runs that lie more than
3 quoted errors from the converged value. χ²/dof is not evidence that a heavy-tailed run is right.

**What users notice.** Channel values in the thousands and above disappear. Run values move by a
few percent on ordinary cards. In a channel, an iteration that quotes no error now counts, where
it was left out before. Schema 4's notes say so.

**To undo.** Revert M3's three χ² commits (5701578f, 274206b9 and f003eec3). No stored format depends on them.
