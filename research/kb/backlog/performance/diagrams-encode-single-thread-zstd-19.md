---
type: Backlog Item
title: "enumerate writes its diagrams file with one thread at zstd level 19, 40% of a large card's wall"
description: "On the largest same-sign WW card the encode of diagrams.json.zst takes about 58 of 137 s on one thread. A lower level or more threads changes the file's bytes, which digests may depend on."
area: performance
state: open
priority: low
closes_when: "The level and the thread count are chosen from measured size and instruction counts on one large and one small card, with every reader of the file's digest checked; or the cost is recorded as accepted."
blocked_by: []
opened: 2027-01-02
tags: [enumerate, zstd, diagrams, wall]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: e1, resource: "../../sprints/v06-backlog-sweep/sessions/E1-report.md", title: "E1 report, sprint P, Found"}
---
Found by E1. Level and thread stayed as they were in sprint P so that the bytes stay stable. The wall times come from a cloud machine.
