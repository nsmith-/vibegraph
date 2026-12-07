---
type: Backlog Item
title: "Seventeen 4+ jet cards peak near 24 GB, twice the batch request"
description: "In the v0.3.0 timeout rerun, 17 cards were held for memory at 24 GB against a 12 GB request, all with 4 or more jets. Where the memory goes is not measured."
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
(campaign `v030-1009-s1d`, 2026-12-07). The card list is in the validator's
local `rerun_report.json`.

The likely common cause is
[helicity-expansion-exceeds-memory-on-seven-gluon-sets](helicity-expansion-exceeds-memory-on-seven-gluon-sets.md),
but its measured case is a 5-jet card at about 5 GB. Peaks of 24 GB at 4+ jets
have not been traced to it.
