---
type: Design Decision
title: "P23: the rank and per-PDG refusals go, with references from MadEvent with its smin capped"
description: "Stock MadEvent reads 0.6% and 1.2% low on two cards because it samples the region below its smin thinly. With smin capped below the cuts it agrees with us, so the cards run and the rows compare with the capped reference."
decided: 2027-01-02
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: draft
tags: [sprint-p, cuts, smin, refusal, madgraph, deviation]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: k1, resource: "../sessions/K1-report.md", title: "K1 report: the smin rows"}
---
[P20](P20-drop-three-refusals-that-rest-on-madevents-smin.md) said that three refusals go if each card agrees with MadEvent. One does. Two do not (five seeds a side):

| card | here | MadEvent 3.7.1 | pull | MadEvent, `smin` capped below the cuts | pull |
|---|---|---|---|---|---|
| a rank minimum over cut and uncut jets, 1 TeV | 0.23345(20) pb | 0.23198(36) | +3.6 | 0.23331(29) | +0.4 |
| three per-PDG cuts, 500 GeV | 4.836(5) ab | 4.777(18) | +3.1 | 4.836(8) | 0.0 |

**Options.** (a) Remove both, and bank the capped runs as references. (b) Keep both, as K1 did by the letter of P20. (c) Reproduce MadEvent's low reading.

**Choice: (a).** The capped run changes one line, and only where MadEvent samples, not what the cuts accept. It shows that our σ is right and that the stock number is a sampling loss with an error that does not show it. (b) denies users a right result.
(c) is not possible: the loss depends on the seed and the budget.

**Precedent.** The [defect policy](../../../validation/madgraph-defect-policy.md): a deviation is registered, with its measurement. D2's event scales already compare with a MadGraph whose [first call is patched](../../../validation/madgraph-permuted-first-call.md).

**What users notice.** Such cards run, where v0.5.1 refuses them. MadGraph may give about 1% less. **To be confirmed by the user.**

**To undo.** Each refusal is one commit, to be restored alone.
