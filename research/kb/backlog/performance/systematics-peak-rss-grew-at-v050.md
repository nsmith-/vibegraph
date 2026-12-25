---
type: Backlog Item
title: Systematics peak memory grew by about 45% at v0.5.0
description: "The 926-weight cms systematics run's peak RSS rose from 694 to 1026 MiB on x86 and from 700 to 992 MiB on the M3 between v0.4.0 and v0.5.0; #345's 16-slot PDF knots are the suspect, unconfirmed."
area: performance
state: open
priority: low
closes_when: "The growth is attributed with a heap profile or a per-member byte count (pdf_member_bytes × 880 members) at v0.4.0 and v0.5.0, and either accepted as #345's documented ×16/nf knot cost or reduced."
blocked_by: []
opened: 2026-12-25
tags: [systematics, memory, pdf, rss, v0.5.0]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-25}
sources:
  - {id: sys, resource: "../../performance/systematics-cost-vs-madgraph.md", title: "Systematics against MadGraph, v0.5.0"}
---
The README remeasure on the v0.5.0 release assets (`vg-validator` on x86 and
the M3 session, 2026-12-24) found the cms request's peak RSS up on both hosts.
Each host used the same harness and `ru_maxrss`:

| host | v0.4.0 | v0.5.0 |
|---|--:|--:|
| x86 | 694 MiB | 1026 MiB |
| M3 Max | 700 MiB | 992 MiB |

The default request also grew on the M3, from 98 to 132 MiB.

**The suspect is #345.** PDF knots are now stored for all 16 flavour slots,
so each member takes 16/n_f times its old knot memory. The cms request holds
880 members, and the release notes state this cost. The growth has not been
measured against that prediction. MadGraph's systematics module takes
3092 MiB on the same run.
