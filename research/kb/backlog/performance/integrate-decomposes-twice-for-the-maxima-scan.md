---
type: Backlog Item
title: "integrate decomposes the card a second time for its maxima scan"
description: "After VEGAS, integrate's scan of the maxima builds the card's subprocesses and diagrams again. Only its log lines are silenced, so the time and the memory are paid twice."
area: performance
state: open
priority: medium
closes_when: "integrate's maxima scan reuses what the integration compiled, with the same maxima bit for bit, and the instruction count and peak RSS before and after are recorded on a card with many subprocesses; or the second pass is shown to cost under 1% there."
blocked_by: []
opened: 2027-01-02
tags: [integrate, maxima, decompose, startup, memory]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: m1, resource: "../../sprints/v06-backlog-sweep/sessions/M1-report.md", title: "M1 report, sprint P, Found"}
---
Found by M1. Its size is not measured.
