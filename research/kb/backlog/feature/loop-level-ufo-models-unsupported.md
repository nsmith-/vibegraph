---
type: Backlog Item
title: Loop-level UFO models are unsupported on a process card
description: "A library loader reads loop_sm's counterterms for the one-loop engine; on a process card a loop UFO is still a tree-level model, and no other loop UFO has been used in an amplitude."
area: feature
state: open
priority: low
closes_when: The project adopts NLO in its charter and a loop-UFO process is computed from a process card and gated against MadGraph5_aMC@NLO; until then this stays as a deliberate refusal.
blocked_by: []
opened: 2026-09-07
tags: [non-sm-ufo, descoped-v1, nlo, ufo]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: todo, resource: "https://github.com/nsmith-/vibegraph/blob/466a60f/TODO.md#L926-L927", title: "TODO.md entry T080"}
  - {id: u1, resource: "../../sprints/one-loop-engine/sessions/U1-report.md", title: "one-loop-engine U1 report, Found"}
---
What exists: `LoopModel` (`vibegraph-lib/src/ufo/loop_model/`) reads `CT_vertices.py`,
`CT_couplings.py`, `CT_parameters.py`, the `counterterm` attributes and
`loop_particles`, and the [one-loop engine](../../pipeline/one-loop-engine-design.md)
computes massless QCD amplitudes from it, in agreement with MadLoop
([measurement](../../validation/one-loop-amplitudes-against-madloop.md)). It is a library
path with one model, `loop_sm`, read from a directory.

What remains:

- **A process card.** The loader of a card's model skips `.counterterm` and
  `.loop_particles` and does not read the `CT_*` files. `[QCD]` uses a tree-level model
  and the analytic virtual. The CLI (closed by the fxfx-drell-yan sprint) and the
  bundled model (closed by the fxfx-drell-yan sprint) have items of their own.
- **Other loop UFOs**, by what stops each today ([U1](../../sprints/one-loop-engine/sessions/U1-report.md)):
  - MadGraph's test model `DM_pion` defines `reglog` as `cmath.log(z.real)` and is
    refused; for a real argument that equals the accepted form.
  - `LoopSMTest` and `LoopSMEWTest` define an object twice and are refused.
  - `SMEFTatNLO_running` defines couplings conditionally, which the tree-level loader
    refuses ([item](ufo-conditional-definitions-outside-parameters-refused.md)).
  - A model that loads still meets
    [untested branches](../validation/one-loop-code-unexercised-beyond-the-sm.md).
- **The charter.** The release goal is leading order
  ([decision](../../decisions/release-scope-lo-mlm.md)).

Other modes and orders (`[real=QCD]`, `[QED]`: `Unsupported::LoopSpec`) and `!a!`
(`Unsupported::PhotonTag`) are refused in `vibegraph-lib/src/diagrams/check.rs`.
[Note 04](../../history/notes/04-ufo-parsing-future.md) holds the parser history.
