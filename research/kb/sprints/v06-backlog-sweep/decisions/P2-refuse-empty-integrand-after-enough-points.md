---
type: Design Decision
title: "P2: an integrand without a passing point is refused after enough points, not at the first kept iteration"
description: "integrate refuses once the points drawn would have found, with probability 0.999, any region that the full budget could integrate; the item's literal rule would wrongly refuse 70% of cards that pass 1 point in 1e6."
decided: 2027-01-01
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: draft
tags: [sprint-p, vegas, refusal, batch]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-01}
sources:
  - {id: item, resource: "../../../backlog/performance/zero-weight-integrand-runs-to-point-cap.md", title: "The item"}
---
Changes when a run is refused. It departs from the item's wording.
**To be confirmed by the user.**

**Question.** The item asks for a refusal "at the first kept iteration in which no
point has passed the cuts". Is that safe?

**Options.**
- **The literal rule.** At the default budget it judges on 3.6e5 points. A cut that
  passes one point in 1e6 gives none of them with probability e^−0.36 = 70%,
  although the 400M-point budget would integrate the card.
- **B (chosen).** Refuse at the first kept iteration with no weight so far **and**
  N ≥ ln(1000)/20 × N_max points drawn. N_max is the most points the run could
  average. 20 is the existing `MIN_EFFECTIVE_POINTS`. A card whose full run would
  just reach that floor is wrongly refused with probability at most 1e-3.

**Why B.** A refusal that depends on luck is worse than a slow one. The check is
arithmetic: a region with pass rate 20/N_max is missed with probability
exp(−20 N/N_max), which is 1e-3 at the threshold.

**Precedent.** The effective-sample floor of 20 points is the accepted limit for a
cross section. The early stop uses the same number.

**What users notice.** A card that the cuts zero stops early: after 20.8M points where a default target run
took 119.8M, and after 70.7M where one with large iterations took 393.4M (M3's measurements). Short fixed budgets stop
at the first kept iteration. 3 of 47 seeds of a card that is refused either way now get the "none passed the cuts" refusal
instead of "an effective 1 point".

**The item** stays open until the user accepts the changed wording.

**To undo.** Revert 2718ddbf, b8f52e18 and 6129765a. Runs then go to the cap again.
