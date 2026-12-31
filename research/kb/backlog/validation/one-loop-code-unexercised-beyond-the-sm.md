---
type: Backlog Item
title: "Loop diagrams and colour are tested on Standard-Model content only"
description: "Closed loops of coloured scalars, Majorana octets, and like-fermion contact vertices in an attached tree reach branches of the engine that no test runs; two of them are suspected wrong."
area: validation
state: open
priority: low
closes_when: "Before any model with such particles is admitted to the engine, a census on it passes against MadLoop, closed scalar loops keep both directions where they differ, and TreeShape records the pairing at a contact vertex."
blocked_by: []
opened: 2026-12-31
tags: [nlo, one-loop, bsm, diagrams, color]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: g1, resource: "../../sprints/one-loop-engine/sessions/G1-report.md", title: "one-loop-engine G1 report, Found"}
  - {id: q1, resource: "../../sprints/one-loop-engine/sessions/Q1-report.md", title: "one-loop-engine Q1 report, Found"}
---
- **Closed scalar loops.** The enumeration would merge the two directions of a loop of a
  coloured scalar ([G1](../../sprints/one-loop-engine/sessions/G1-report.md)). Nothing exercises this.
- **Like fermions at a four-fermion vertex** inside a tree attached to the loop: two trees
  that differ only in the pairing would be taken for one and their counterterm attached
  once ([Q1](../../sprints/one-loop-engine/sessions/Q1-report.md)). The same report closes it by adding the pairing to `TreeShape`.

No Standard-Model process reaches either. Admitting [other loop
UFOs](../feature/loop-level-ufo-models-unsupported.md) does.
