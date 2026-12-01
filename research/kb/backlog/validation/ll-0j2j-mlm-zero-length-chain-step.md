---
type: Backlog Item
title: "One pp_to_ll_0j2j_mlm event writes an extra zero-length step in its beam-1 PDF chain"
description: "On event 1294 vibegraph's <pdfrwt beam=1> chain has two entries with equal x and q where MadEvent's has one; totfact agrees to 4e-8, so it is a record-format difference."
area: validation
state: open
priority: low
closes_when: "The record writer drops a chain step equal in x and q to the one before it (or the case is attributed to MadEvent's rule), and validate_mlm_records' KNOWN_MISSES entry for ll_0j2j event 1294 is removed."
blocked_by: []
opened: 2026-12-01
tags: [mlm, lhef, record, madgraph-parity]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-01}
---
`validate_mlm_records` replays every banked event's `<mgrwt>`. On
`pp_to_ll_0j2j_mlm` event 1294, the two beam-1 chains differ:

| | count and codes | x | q |
|---|---|---|---|
| vibegraph | `2  2 21` | 0.29307460 0.29307460 | 139.21602 139.21602 |
| MadEvent | `1  2` | 0.29307460 | 139.21602 |

The extra step has the same x and q, so it contributes a ratio of 1, and
`<totfact>` agrees (8.4046207e-3 against 8.4046210e-3). The record writer
should not emit a step that changes neither x nor q. Whether MadEvent skips it
by construction or by a tie in the clustering is not established. Found by
sprint M's O6. The event is pinned in KNOWN_MISSES.
