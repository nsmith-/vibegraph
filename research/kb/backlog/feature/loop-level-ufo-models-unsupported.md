---
type: Backlog Item
title: Loop-level UFO models are unsupported
description: "Loop UFOs (`loop_sm`, NLO models) are outside the LO release goal: on a process card their counterterm files and loop attributes are ignored, and `[QCD]` uses a tree-level model."
area: feature
state: open
priority: low
closes_when: The project adopts NLO in its charter and a loop-UFO process is computed and gated against MadGraph5_aMC@NLO; until then this stays as a deliberate refusal.
blocked_by: []
opened: 2026-09-07
tags: [non-sm-ufo, descoped-v1, nlo, ufo]
generated: {by: claude-code/claude-opus-5-5, at: 2026-10-06}
sources:
  - {id: todo, resource: "https://github.com/nsmith-/vibegraph/blob/466a60f/TODO.md#L926-L927", title: "TODO.md entry T080"}
---
The project's release goal is leading order, so loop-level UFOs are outside it.

The parser tolerates `loop_sm`'s attribute assignments: it skips
`.counterterm`/`.loop_particles` (`vibegraph-lib/src/ufo/particles.rs:147`).
`CT_vertices.py`, `CT_couplings.py` and `CT_parameters.py` are not read for a
process card's model. `[QCD]` is supported for processes whose virtual is known in
closed form ([design](../../pipeline/nlo-subtraction-design.md)), with a tree-level
model and no loop content. The other modes and orders (`[real=QCD]`, `[QED]`:
`Unsupported::LoopSpec`) and `!a!` (`Unsupported::PhotonTag`) are refused in
`vibegraph-lib/src/diagrams/check.rs`.

[Note 04](../../history/notes/04-ufo-parsing-future.md) holds the parser history.

What remains is the general virtual amplitudes and their renormalisation; the
subtraction exists. The [one-loop-engine](../../sprints/one-loop-engine/sprint.md)
sprint works on them. It is filed so the boundary stays visible.
