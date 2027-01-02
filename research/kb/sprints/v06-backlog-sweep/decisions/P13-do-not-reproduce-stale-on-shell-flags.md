---
type: Design Decision
title: "P13: MadEvent's stale on-shell flags are a registered deviation"
description: "MadEvent clusters some events with resonance flags left by an earlier event. vibegraph does not copy this, since an event's weight would depend on the events before it. The effect on a cross section that reads the scale is unmeasured."
decided: 2027-01-02
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: draft
tags: [sprint-p, madgraph-defects, scales, clustering, deviation]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: s1, resource: "../sessions/S1-report.md", title: "S1 report"}
---
Changes nothing in the code. **To be confirmed by the user:** the
[policy for MadGraph defects](../../../validation/madgraph-defect-policy.md) leaves every deviation to
them.

**Question.** `checkbw` (`cluster.f:421`) clears on-shell flags only for the propagators of the current
configuration. A flag set under another configuration survives, and a later event clusters a pair as a
resonance it does not have. That moves the event's scale. What should vibegraph do?

**Options.**
- **Registered deviation (chosen).** Each event is clustered from its own flags, as today.
- **Reproduce it.** The weight of an event would depend on which events came before it, so on the thread
  count and the order of evaluation. Every guarantee of reproducible output would go.
- **Refuse the cards.** That is every clustered card with a resonance.

**Precedent.** The other stale-state defect with a registered deviation is the permuted first call, kept
for the same reason: reproducing is impractical and refusing would stop cards that users need.

**What is known of the size.** On `uux_to_ccx_emmm_qcd0` it moves the scale of 86 of 10 000 events, and
no cross section, as nothing there reads the scale. αs(μR)² on those events changes by 26% on average. Over the
whole sample that would be +0.22%, which is an indication and not a measurement. No banked row whose σ reads
the scale carries stale flags.

**What users will notice.** Nothing new. A comparison with MadGraph on a default-scale card with
resonances can differ at the level of a few per mille for this reason.

**To undo.** There is no code to revert. Another outcome would be new work.
