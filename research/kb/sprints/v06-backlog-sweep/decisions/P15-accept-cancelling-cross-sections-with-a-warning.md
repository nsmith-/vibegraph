---
type: Design Decision
title: "P15: a cross section that cancels is reported with a warning, not refused"
description: "The effective-sample floor of 20 reads (Σ|w|)²/Σw². Positive weights keep today's number. A signed σ that is not measured for cancellation is accepted, and the warning says it is a bound."
decided: 2027-01-02
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: draft
tags: [sprint-p, effective-sample, signed-weights, interference, refusal]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: brief, resource: "../sessions/I1.md", title: "I1 brief"}
---
Changes an outcome users see: an exit code 2 without an artifact becomes a result with a warning. **To be confirmed
by the user.** Being built by I1.

**Question.** A run is refused when `(Σw)²/Σw²` is below 20. With signed weights that number also falls when the
weights cancel. Four CMS cards were refused by this rule after 10 to 71 hours each, for another reason (below).

**Options.** Count the sample on |w|, and accept with a warning (chosen). Keep the refusal and name
cancellation in its message. Lower the floor.

**Why.** The number is `1/(relative error)²` to leading order, so a floor of 20 refuses whatever is not known to 22%,
for any reason. `(Σ|w|)²/Σw²` asks the question the guard was built for: does a handful of points carry the
result? I1 measured 20 seeds a card: cancelling cards read 3000 to 7000 there and below 20 today, and a card whose cuts
leave few points reads the same in both. On one cancelling card the seeds scatter by 0.104 fb where the
runs quote 0.111, so the refused runs were honest measurements. An interference term consistent with zero
is a result, and a fit can use it.

**The stop rule already reads Σ|w|.** A run with `--target-rel` stops when its error is that fraction of Σ|w|, so today a
cancelling card can meet its target and then be refused. That rule does not change. Where it applies, the warning says
that the target was on Σ|w|, and how large the error is relative to σ.

**What it cannot see.** A region missed altogether. Neither number sees that
([item](../../../backlog/validation/quoted-error-too-small-when-a-spike-is-missed.md)).

**Also decided: no early end.** A linear projection of today's number would wrongly stop 36 of 60 acceptable runs of
one card, and the safe rule catches 5 of 36 refused ones. The cost is accepted.

**Amended the same day: not when one iteration sets the error.** The validator's tables of the four refused CMS cards (709, 764,
136, 726) show something else than cancellation. One iteration holds most of the variance (I1: 85 to 93%; the orchestrator's
cruder count: 67 to 86%), and its value equals its error, which is what a single point gives. So a region was missed and
then hit once. The first form of this decision would have accepted 709. A cancelling run is therefore
accepted only if no kept iteration carries more than max(1/2, 3/(k+2)) of the variance, where k is the number of kept
iterations: 3/4 for two, 3/5 for three, half from four up. On I1's groups that refuses 3 to 5% of honest runs at any k from 2 to 6, and 13 to
23% of the spiking ones, so most short spiking runs still pass with the warning. **The four cards stay
refused,** with a message that gives this reason.

**The cause on 709** (I1, on one subprocess of the card): the automatic draw of ŝ puts nearly all points at low ŝ, and the operator's
interference lies at high ŝ. With `--map-tau log` the effective sample goes from about 12 to 10⁵. The message suggests that flag.

**Precedent.** None on signed weights. The guard's own reason is a number "set by those few draws"
(`support.rs`), which is not the case here.

**To undo.** Revert I1's two commits for the guard together. The two keys of the result record can stay.
