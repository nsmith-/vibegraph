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
weights cancel. Four CMS cards were refused this way after 10 to 71 hours each.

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

**Precedent.** None on signed weights. The guard's own reason is a number "set by those few draws"
(`support.rs`), which is not the case here.

**To undo.** Revert I1's commit for the guard. The two keys of the result record can stay.
