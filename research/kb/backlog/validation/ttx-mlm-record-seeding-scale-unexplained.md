---
type: Backlog Item
title: "pp_to_ttx_0j1j_mlm: 9% of events' beam-2 seeding scale and 23% of totfact disagree with MadEvent's record"
description: "Replaying the banked tt̄ MLM <mgrwt> gives 892 events whose beam-2 chain is seeded at μF where MadEvent uses the emission scale, and 2320 whose <totfact> is off by >1e-2."
area: validation
state: open
priority: high
closes_when: "validate_mlm_dumps runs on the current code over dumps regenerated from the banked run, the 892 seeding and 2320 totfact events are joined by index against its per-event results, and the cause is either fixed (misses gone, counts re-pinned) or attributed to MadGraph with a recorded defect."
blocked_by: []
opened: 2026-12-01
tags: [mlm, scales, ttx, madgraph-parity, validation]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-01}
sources:
  - {id: scales, resource: "../../scales-pdf/mlm-scales.md", title: "MLM scales"}
  - {id: permuted, resource: "../../validation/madgraph-permuted-first-call.md", title: "MadGraph's permuted first call"}
---
`validate_mlm_records` replays the `<mgrwt>` record of each banked MLM event.
The replay exists since #83 (2026-11-02), and sprint M's O6 extended it to gate
every field. On `pp_to_ttx_0j1j_mlm` (run_01, byte-identical in refdata-9, 13 and
14) it disagrees with MadEvent in two ways.

- **Beam-2 seeding scale, 892 of 10000 events.** The `<pdfrwt beam="2">` q is off
  by far more than printed precision. On event 5, MadEvent seeds at 30.365 (the
  event's emission scale, equal to its asrwt); vibegraph seeds at 243.6 (μF). The
  totfact is 4.9997 against 3.5663.
- **`<totfact>`, 2320 events, off by >1e-2.** These include all 892. The other
  1428 agree on every printed field, which points at a density the record does
  not print, plausibly the matrix element's own μF under the same seeding.

**Why it is not a replay artifact.** All 15 contributing configurations of every
missed event cluster cleanly, and none, header-matching or not, gives MadEvent's
seed. The tops are on shell. The replay fills the record by the same rule as
`validate_mlm_dumps`.

**Why it may matter for σ.** `<totfact>` is the event's MLM weight factor.
`sigma_ttx_0j1j_mlm_vs_madevent` passes, so any σ effect is within that gate;
its size per multiplicity is not measured.

**Open lead.** The jcentral/mt2last override census on this row counts 1876
calls, about 938 events if both calls override, close to the 892. Unproven.
mg5amcnlo#453 (the permuted first call) is not the cause:
[madgraph-permuted-first-call](../../validation/madgraph-permuted-first-call.md)
records every permuted tt̄ event agreeing.

**Blocker for closing.** The MadEvent dumps `validate_mlm_dumps` reads are not in
the reference bundle, and no current host has them. Regenerating them with
`gen_kt_cluster_dumps.sh` is a MadGraph run that needs the user's approval.
The disagreement has been known and informational since #83. The misses are
pinned at exact counts in `validate_mlm_records`' KNOWN_MISSES.
