---
type: Backlog Item
title: "ORDER==v keeps diagrams MadGraph drops when a vertex has a negative power of the order"
description: "fw~ fw > xw xw xw QED==1 on the negative-order toy gives 12 diagrams against MadGraph's 9, so the cross section is wrong without a message."
area: validation
state: open
priority: high
closes_when: "Every == row G2 surveyed on vibegraph_toy_negorder_UFO has MadGraph 3.7.1's diagram count, a card whose == leaves no diagram is refused as MadGraph refuses it, and the pinned known-different == rows are gone from signed_order_constraints.rs."
blocked_by: []
opened: 2027-01-02
tags: [coupling-orders, diagrams, smeft, madgraph, silent]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: g2, resource: "../../sprints/v06-backlog-sweep/sessions/G2-report.md", title: "G2 report, Found"}
---
MadGraph's `==` also records its value as an upper bound that `reduce_orders` spends vertex by
vertex. `walk_assignments` in `vibegraph-lib/src/diagrams/mod.rs` takes its budgets from `<=` and `=`
only. Only a model with a vertex of negative order can show it. `SMEFT_alpha_UFO`'s vev insertions are
such vertices. Counts here and in MadGraph: 12 and 9 above, 6 and 3 for `xw xw > xw xw QED==0`, both
re-run in MadGraph by sprint P's orchestrator.

With `| CouplingOp::ExactEq` added to the budgets, G2 matched MadGraph on all 25 rows it surveyed.
