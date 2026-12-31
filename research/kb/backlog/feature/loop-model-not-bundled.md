---
type: Backlog Item
title: "The loop UFO is read from a directory only, so no binary and no hermetic test has it"
description: "loop_sm's counterterms load from the mg5amcnlo submodule; nothing is interned. 44 library tests need the submodule, all finite-part tests of the renormalised amplitude among them."
area: feature
state: open
priority: medium
closes_when: "The Standard Model's loop content is compiled in beside the tree model, a banked test compares its digest with the submodule, THIRD-PARTY-NOTICES covers it, and the 44 tests run in the hermetic job."
blocked_by: []
opened: 2026-12-31
tags: [nlo, one-loop, ufo, hermetic-layer, bundling]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: h1, resource: "../../sprints/one-loop-engine/sessions/H1-report.md", title: "one-loop-engine H1 report, Found 1 and \"What the hermetic layer covers\""}
---
`LoopModel::load` reads `CT_vertices.py`, `CT_couplings.py` and `CT_parameters.py`
from disk. The hermetic layer therefore has no test of the counterterm diagrams, the
renormalised amplitude or the provider ([H1](../../sprints/one-loop-engine/sessions/H1-report.md)). It does test the integrals,
diagrams, numerators, loop colour and the poles of the bare amplitude.

What it takes, from the same report:

- a serialisable `LoopModel`: its expressions are the tree model's `Expr`, which is
  serialisable; `LaurentExpr` and the types above it are not;
- an entry in `gen_sm_blob`;
- `MU_R` and `lhv` among the interned parameters, or a second tree model: `loop_sm`
  lists the ghosts of its vertex in the opposite order;
- a digest test against the submodule in the banked layer;
- a line on `loop_sm` in `THIRD-PARTY-NOTICES`
  ([licensing](../../tooling/licensing.md)).
