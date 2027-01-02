---
type: Backlog Item
title: "ORDER>v with a negative v keeps more diagrams than MadGraph, and == with a negative v is not refused"
description: "fw~ fw > xw xw xw QED>-1 on the negative-order toy gives 28 diagrams against MadGraph's 16."
area: validation
state: open
priority: medium
closes_when: "ORDER>v with v < 0 has MadGraph 3.7.1's counts on vibegraph_toy_negorder_UFO or is refused by name, ORDER==v with v < 0 is refused as in MadGraph, and the pinned known-different rows are gone from signed_order_constraints.rs."
blocked_by: []
opened: 2027-01-02
tags: [coupling-orders, diagrams, madgraph, silent]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: g2, resource: "../../sprints/v06-backlog-sweep/sessions/G2-report.md", title: "G2 report, Found"}
---
Other pairs, here and MadGraph: `fw~ fw > xw xw QED>-1` 4 and 3, `fw~ fw > xw xw xw QED>-2` 31 and 16.
MadGraph also squares the constraint (`QED^2>2v`) and reads a negative squared value as counted from the
lowest order present (`apply_negative_sq_order`). `QED==-1` is an error there and gives 3 diagrams here.
