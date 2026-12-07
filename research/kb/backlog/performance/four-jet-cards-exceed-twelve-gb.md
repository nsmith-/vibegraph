---
type: Backlog Item
title: "Seventeen 4+ jet cards peak near 24 GB, twice the batch request"
description: "In the v0.3.0 timeout rerun, 17 DY and Z→qq 4-jet cards were held at about 24 GB RSS in VEGAS against a 12 GB request. Where the memory goes is not measured."
area: performance
state: open
priority: medium
closes_when: "Peak RSS by phase (compile, bind, integrate) is measured on two of the 17 cards. Where the peak goes is named. Each card either runs under 12 GB or the campaign's memory request per card is set from the measured peak."
blocked_by: []
opened: 2026-12-07
tags: [memory, multijet, batch, cms]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-07}
---
Found by `vg-validator` in the 8-hour rerun of the 134 v0.3.0 seed-1 timeouts
(campaign `v030-1009-s1d`, 2026-12-07). All 17 are Drell–Yan or Z→qq with
4 jets, and each was in VEGAS at about 24 GB RSS:
- DYto2L-4Jets: 20, 21, 219, 221, 222;
- Zto2Q-4Jets: 65, 66, 359, 360, 361;
- DYJets_HT: 179, 180, 982, 983, 984, 985, 986.

The peak is during integration, not compile, so a per-thread or per-channel
structure is as likely as the evaluator arena.

The likely common cause is
[helicity-expansion-exceeds-memory-on-seven-gluon-sets](helicity-expansion-exceeds-memory-on-seven-gluon-sets.md),
but its measured case is a 5-jet card at about 5 GB. Peaks of 24 GB at 4+ jets
have not been traced to it.
