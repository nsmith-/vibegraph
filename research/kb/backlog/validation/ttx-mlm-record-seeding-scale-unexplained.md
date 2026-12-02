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

**Lead from Linux stand-in dumps (2026-12-02).** The banked run was made on
macOS. A Linux replay with the same seed and cards is a different MadEvent run
(σ 1085.0 against 1085.7 pb), but two Linux replays are identical to each other.
So the replay was dumped as a scratch stand-in, with nothing banked. On its
events:

- beam-2 q misses on 887 of 9951 compared events; beam 1 misses on 42;
- `<totfact>` misses on 2252.

The 1081 events whose PDF record agrees only with the beams flipped are exactly
the `imirror=2` events, which is a labelling difference.

The dump points at MadEvent's `reweight.f` (lines 1114–1118):

- In the second `setclscales` call, with `ickkw>0`, it sets
  `pt2ijcl(jcentral(1))` to `q2fact(1)`.
- It sets `pt2ijcl(jcentral(2))` to `q2fact(2)` only when `jcentral(2)` differs
  from `jcentral(1)`.
- In tt̄ the two always coincide at the tt̄ vertex. So the central vertex takes
  beam 1's first-call scale, and a beam with no ISR step inherits it.

Counts among bare (non-emitting) legs:

| leg | condition | takes beam 1's scale | takes its own beam's scale |
|---|---|---|---|
| 1 | always | 7931 | — |
| 2 | the two beams' first-call scales differ | 1285 | 846 |

That asymmetry matches the misses sitting on beam 2. Not yet done: an
event-by-event reconciliation of the 887 with the 1285, and an explanation of
the 846. If it holds, the cause is attributed to MadGraph (a beam-asymmetric
override), and the remaining work is to record that defect, or to mirror it in
the replay so the misses go to zero.

The Linux stand-in counts differ from the macOS pins (892 and 2320, plus 197
stale heads against 219) because the event files differ. The pins stay on the
banked macOS run.

**Blocker for closing.** The banked run's own dumps exist only on the macOS host
that made it. Each closing route needs a user decision:

- copy those dumps over (the manifest's sha256 values verify them);
- replay on macOS;
- re-bank the row on Linux, which needs a new refdata cut.
