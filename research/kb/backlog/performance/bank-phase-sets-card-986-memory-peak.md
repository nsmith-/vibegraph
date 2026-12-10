---
type: Backlog Item
title: "The bank phase sets card 986's memory peak once VEGAS share sums are windowed"
description: "With #324, card 986 peaks at 10.99 GiB RSS (11.80 GB) in the bank phase, 1.7% under the campaign's 12 GB request; VEGAS now peaks at 9.16 GiB. Any further cut has to come from bank."
area: performance
state: open
priority: low
closes_when: "Card 986's bank-phase RSS is attributed to named allocations, and either cut with σ and the artifact byte-identical, or its size is shown to be inherent and recorded."
blocked_by: []
opened: 2026-12-10
tags: [integrate, bank, memory, campaign]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-10}
---
Measured by the M3 session on #324's head 4839c877, card 986, `-j 4`, with the
same driver and sha256-checked inputs as the fd414a11 baseline. Peaks are from
`/usr/bin/time -l`, the per-phase maxima from RSS sampled every 30 s (GiB):

| phase | main fd414a11 | #324 |
|---|---|---|
| enumerate | 1.83 | 1.84 |
| amplitude_probe | 4.30 | 4.21 |
| channels | 8.41 | 7.23 |
| vegas | 17.05 | 9.16 |
| configurations | 14.56 | 9.62 |
| bank | 10.66 | **10.99** |

The sampled maximum equals `/usr/bin/time`'s peak RSS. Peak footprint fell from
24.46 to 7.89 GiB, now below peak RSS; that inversion is not diagnosed.

The margin is narrow in decimal units: 11.80 GB is 1.7% under 12 GB. A card
slightly larger than 986, or a higher `-j`, may exceed the request.
