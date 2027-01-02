---
type: Design Decision
title: "P17: two process lines that give the same process are summed, with a warning"
description: "Lines with different process numbers that generate one subprocess count it twice, as in MadGraph. vibegraph refused such a card; it now runs it and says that the cross section counts the process twice."
decided: 2027-01-02
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: draft
tags: [sprint-p, proc-card, duplicates, madgraph-parity, cross-section]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: src, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/b7687064b9a013317ca164aa1395bc9c0e39ae1e/madgraph/interface/madgraph_interface.py#L3374", title: "MadGraph: the duplicate-process error"}
---
Reverses a deliberate refusal. **To be confirmed by the user:** of the sprint's decisions, this is the one to look at twice.
Being built by L4.

**Question.** When two lines give one subprocess, MadGraph generates it twice and adds both to σ. vibegraph refuses, because that is
usually a mistake in the card. CMS's LQLQToBLTNu cards do it: once the W decay is dropped ([P16](P16-drop-a-decay-without-a-parent-with-a-warning.md)),
their lines are equal in pairs, and the cross section on record is twice that of the process.

**Options.**
- **Sum, with a warning** that names the lines and says that σ counts them twice (chosen).
- Sum only with an explicit consent. Safer against a mistake, but the two cards do not run as shipped.
- Keep the refusal.

**Why.** The default is MadGraph's behaviour, as for `identical_decay_pairing`, and the warning is more than MadGraph gives. The
double count is visible since M2: the result has σ per process line, so the two equal entries stand side by side. Lines
that share a process number stay refused. MadGraph refuses those too when the amplitudes are equal.

**The cost.** A warning can be missed, and the error is then a factor of up to 2.

**To undo.** Revert L4's second commit. It does not touch P16's, but the two CMS cards then stay refused.
