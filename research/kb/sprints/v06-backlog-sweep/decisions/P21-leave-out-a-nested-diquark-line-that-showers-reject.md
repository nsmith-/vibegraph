---
type: Design Decision
title: "P21: the inner line of two nested epsilon decays is left out of the event, because Pythia rejects it"
description: "Resonance records follow MadEvent line by line. Where a diquark decays at an epsilon vertex right below another one, Pythia 8 rejects every event of MadEvent's own file, so that one line is not written."
decided: 2027-01-02
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: draft
tags: [sprint-p, lhef, resonances, epsilon, diquark, pythia, deviation]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
A registered deviation from MadGraph. **To be confirmed by the user.** Being built by D2.

**Question.** D2 makes events with an on-shell diquark carry the intermediate lines that MadEvent writes. In one topology, `bt > ut~ d3~, d3~ > ut dt`, with an epsilon vertex directly below
another, Pythia 8 rejects all events at hadron level: 0 of 300 accepted from MadEvent's file and 0 of 500 from ours. Without the `d3~` line, 300 of 300 pass. Today's file has no such line and is accepted. What should be written?

**Options.**
- MadEvent's record everywhere. A file that works today would stop working.
- **Leave out that one line, keep the others, and count the event in the warning (chosen).**
- Leave out all intermediate lines of such an event, as today. The W's are lost with them.

**Why.** The record is there to be showered. D2 already departs in one gluon case where Pythia rejects 197 of 400 of MadEvent's events. One rule covers both: MadEvent's record, except where Pythia rejects it.

**What users notice.** In that topology a shower does not know the inner diquark's mass constraint, and the run warns with a count. σ and the final state do not change.

**As built** (D2), the rule is wider and has a second case:
- The inner diquark's line is left out whenever a quark beside it ends a colour line of one of its daughters, also where the outer particle is off shell and not listed. There Pythia hangs on MadEvent's record. 25a5ccb9.
- `g g > d3 d3~`: the two diquarks share one new colour line in place of MadEvent's gluon labels. Pythia fails on 116 and 65 of 150 of MadEvent's events, by colour flow, and reads 300 of 300 of ours. 522dd6ec.

Counts with Pythia 8.312 at hadron level, one process per event. They are measured and not gated. The list is in [resonance records](../../../events/resonance-records.md).

**To undo.** Each is one commit, with its row in the replay test.
