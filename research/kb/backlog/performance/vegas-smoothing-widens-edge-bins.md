---
type: Backlog Item
title: "VEGAS's smoothing widens the edge bins of a flat integrand"
description: "The refinement averages the first and last bin with zero, so a constant integrand does not keep a uniform grid: the effective sample is 0.74 of the points after 12 iterations."
area: performance
state: open
priority: medium
closes_when: "A constant integrand keeps a uniform grid under the smoothing, pinned by a test, and a five-seed check shows what the change does to the error of three banked rows."
blocked_by: []
opened: 2027-01-02
tags: [vegas, grid, smoothing]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: src, resource: "../../sprints/v06-backlog-sweep/sessions/I1-report.md", title: "I1 report, sprint P, Found 4"}
---
Seen at the default damping too. Related: [refine-grid-damping-order](refine-grid-damping-order.md).
