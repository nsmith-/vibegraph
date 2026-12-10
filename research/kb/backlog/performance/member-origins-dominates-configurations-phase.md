---
type: Backlog Item
title: "FlavorGroup::member_origins is 96% of the configurations phase after #320"
description: "After #320, member_origins is 18.47 G of the configurations phase's 19.17 G instructions on p p > 5j, 11.26 G of it in diagram_set_digest. The phase is about 2 s there, so it is low priority."
area: performance
state: open
priority: low
closes_when: "member_origins' cost on p p > 5j is cut by a measured callgrind factor with the artifact byte-identical, or shown to be inherent and recorded."
blocked_by: []
opened: 2026-12-10
tags: [integrate, configurations, multijet, cost]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-10}
---
Found by `vg-sprint-O-blockers` in #320's callgrind attribution
(`config_share::tests::bench_configurations_phase` on the 5j artifact,
inclusive Ir over `hadronic_from_pairs`):

| function | Ir | share of phase |
|---|---|---|
| `FlavorGroup::member_origins` | 18.47 G | 96.3% |
| └ `diagram_set_digest` | 11.26 G | 58.7% |
| phase total | 19.17 G | 100% |

The configurations phase is about 2 s on 5j and 9 s on card 204 after #320
(both measured on a cloud host, so not timing evidence). The channels phase
([channels-phase-dominates-five-jet-setup](channels-phase-dominates-five-jet-setup.md))
costs far more, so take that item first.
