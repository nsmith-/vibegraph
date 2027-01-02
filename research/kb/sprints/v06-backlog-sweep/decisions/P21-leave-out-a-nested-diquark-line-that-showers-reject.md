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

**To undo.** One commit, with its row in the replay test.
