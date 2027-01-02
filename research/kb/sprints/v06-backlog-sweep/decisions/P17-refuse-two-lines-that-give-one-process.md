---
type: Design Decision
title: "P17: two process lines that give the same process stay an error, which says why"
description: "MadGraph generates a process twice when two lines give it, and its cross section counts it twice without saying so. vibegraph refuses the card, and the message says what MadGraph does."
decided: 2027-01-02
decided_by: Nicholas Smith
status: stable
tags: [sprint-p, proc-card, duplicates, refusal, cross-section]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: src, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/b7687064b9a013317ca164aa1395bc9c0e39ae1e/madgraph/interface/madgraph_interface.py#L3374", title: "MadGraph: the duplicate-process error"}
---
**Decided by the user, 2027-01-02:** "if P17 is the case where madgraph doubles cross sections silently, let's leave that as an
error on our side stating so." It reverses the orchestrator's choice of the same day, which was not built.

**Question.** When two lines with different process numbers give one subprocess, MadGraph generates it twice and adds both to σ. That is
usually a mistake in the card. CMS's LQLQToBLTNu cards do it: once the W decay is dropped
([P16](P16-drop-a-decay-without-a-parent-with-a-warning.md)), their lines are equal in pairs, and the cross section on record
is twice that of the process.

**Options.** Refuse, and say what MadGraph does (chosen). Sum with a warning. Sum with an explicit consent.

**Is it silent?** Yes (L4, 3.7.1, card 98). The log warns that the W decay is discarded, and nothing in it or in the run log says that
two lines are then the same process. The four lines read 3.06e-7 pb each and are added. Only lines that carry the same `@N` and have equal
amplitudes make MadGraph stop, with "Duplicate process … found".

**Why.** A warning can be missed, and the error is then a factor of up to 2.

**What users notice.** The card is refused, as before. The message names the two lines and the process, says that MadGraph
adds both without a word, and says to remove one. Where a dropped decay made the lines equal, it says that too. So cards 98
and 99 stay refused, for this reason.

**To undo.** Nothing to revert but the message.
