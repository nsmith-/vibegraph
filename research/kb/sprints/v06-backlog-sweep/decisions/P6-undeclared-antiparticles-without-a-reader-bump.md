---
type: Design Decision
title: "P6: an undeclared antiparticle gets an entry, and only the affected artifacts are refused"
description: "A UFO particle that names its antiparticle only through antiname now resolves. MODEL_READER_VERSION stays at 1, so existing artifacts keep working; one that embeds such a model is refused by name."
decided: 2027-01-02
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: draft
tags: [sprint-p, ufo, particles, artifact, versioning]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: u1, resource: "https://github.com/nsmith-/vibegraph/tree/sprint-p/U1", title: "U1's branch and report, read at 6487c899"}
---
Decides which existing files still load. **To be confirmed by the user.**

**Question.** The loader now appends the antiparticle that a UFO names only by `antiname`, as
MadGraph's lookup by either name does. That changes what the reader makes of such a model. Must
the reader version rise, which refuses every existing artifact?

**Options.**
- **Raise `MODEL_READER_VERSION`.** Safe, and it throws away every grid that users have.
- **Keep it at 1 and refuse only what is affected (chosen).** An artifact whose embedded model has a
  particle without its antiparticle is refused, and the message names both.
- **Keep it and repair old artifacts while loading.** The enumeration stored in them was made
  without the particle, so a repaired model would not match it.

**Precedent.** [Artifact versioning](../../../pipeline/artifact-format-versioning.md): the version
pins what the reader makes of a UFO directory, so a change calls for a bump. This is an
exception to that rule. It is sound because an affected artifact can be told from its bytes,
and every other model reads as before: no UFO in this repository lacks the `.anti()` line, and
the version's known-answer digests pass unedited. U1 added such a toy to that test.

**A stricter rule than MadGraph's.** An `antiname` that is the name of an unrelated particle is
refused. MadGraph takes whichever particle comes first.

**What users notice.** Such models load. Existing artifacts of other models keep working.

**A limit.** The same session refuses three things that older versions passed over silently: a
`Parameter` in a loop, a dictionary propagator without key 0, and `running.py`. An old artifact
made from such a model cannot be told apart, and still runs.

**To undo.** Revert bfe9e536, 6487c899 and the antiparticle part of 30e4f6e0. The reader version needs no
change either way.
