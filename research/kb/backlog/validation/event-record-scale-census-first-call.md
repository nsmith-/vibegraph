---
type: Backlog Item
title: "No census says which banked rows print another point's scale"
description: "Grouped MadEvent without matching writes the scale of the point before its symmetry permutation. That is measured on one 2 → 6 row; every other clustered row's SCALUP and AQCDUP columns are unchecked."
area: validation
state: open
priority: low
closes_when: "Each banked row with ickkw = 0, a clustered scale and a folded channel is listed, with the share of its banked events whose printed SCALUP is not that of its own legs; and the scale columns of a row where that share matters are info with the number, or gated against corrected MadEvent."
blocked_by: []
opened: 2027-01-02
tags: [scales, samples-gate, madgraph-defects, clustering, reference]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: s1, resource: "../../sprints/v06-backlog-sweep/sessions/S1-report.md", title: "S1 report, Found 1 and 2"}
---
S1 showed that `uux_to_ccx_emmm_qcd0`'s scale offset is MadEvent's. 323 of its 10 000 events
print a scale that is not their own because of
[the unpermuted first call](../../validation/madgraph-permuted-first-call.md), and 86 because of stale on-shell
flags. The census in that concept asked only which rows' σ moves, so it does not cover the
record.

`bbx_to_ccx_emmm_qcd0` is the first to check: it has the same final state, and 81 events with stale
flags. Its scale columns gate, and pass. A KS floor of 1e-4 at 10 000 events is crossed at
D ≈ 0.028, so an offset like S1's 0.017 can pass it.
