---
type: Design Decision
title: "P7: a UFO model that ships running.py is refused"
description: "MadGraph uses running.py to evolve the listed parameters with the event's scale. vibegraph ignored the file silently; it now refuses the model and says how to run with fixed parameters."
decided: 2027-01-02
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: draft
tags: [sprint-p, ufo, running, smeft, refusal]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: u1, resource: "https://github.com/nsmith-/vibegraph/tree/sprint-p/U1", title: "U1's branch and report, read at 94c74a9c"}
---
Refuses a model that loaded before. **To be confirmed by the user.**

**Question.** The item allows refusing such a model or applying its running. Which, and is the
presence of the file enough?

**Options.**
- **Apply the running.** That is a new physics feature, and MadGraph itself needs an extra library
  for it.
- **Refuse only if the file lists running elements.** It needs the file to be parsed.
- **Refuse on presence (chosen).** The message says that removing the file runs the model with the
  parameters fixed at their param-card values.

**Precedent.** What is not supported is refused by name and never runs with a silently different
meaning ([release scope](../../../pipeline/release-scope.md)).

**Who is affected.** U1 found no such file in the ten public SMEFTsim 3 models, in the models that
MadGraph ships, or in this repository's toys. Only MadGraph's own test input `SMEFTatNLO_running`
has one. The public SMEFTatNLO 1.0.3 was **not checked**, because its download failed. Two past
sprints listed SMEFTatNLO as out of scope.

**To undo.** Revert c80f73a6, which holds nothing else.
