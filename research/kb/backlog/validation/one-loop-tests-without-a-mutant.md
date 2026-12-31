---
type: Backlog Item
title: "Some one-loop tests and refusals are not shown to catch anything"
description: "28 library tests of the engine failed under no mutant of the hygiene review, and three refusals have no test at all."
area: validation
state: open
priority: low
closes_when: "Each of the 28 tests has a recorded mutant that breaks it (from the report of the session that wrote it, or new) or is removed, and Rooting, ChargedVertex and the momentum-power refusal are reached by a toy model."
blocked_by: []
opened: 2026-12-31
tags: [nlo, one-loop, testing, mutation-testing]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: h1, resource: "../../sprints/one-loop-engine/sessions/H1-report.md", title: "one-loop-engine H1 report, Mutations and Found 4"}
---
[H1](../../sprints/one-loop-engine/sessions/H1-report.md) built its mutants against 145 library tests and lists by name the 28 that none
of them broke. Several have a mutant in the report of the session that wrote them, which
H1 did not repeat. No row of the engine's oracle table rests on one of the 28 alone.

Refusals without a test: `CountertermError::Rooting`, `CountertermError::ChargedVertex`
for a vertex without a conjugate, and `NumeratorError`'s momentum power. No vertex of the
Standard Model reaches them.
