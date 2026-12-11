---
type: Backlog Item
title: "On v0.4.1, card 66's memory grows about 10 GB/h inside VEGAS iteration 2 until it is held at 36 GB"
description: "Card 66 (Z→qq̄ + 1–4 j) held flat at 16 GB through VEGAS iteration 1, then grew linearly at 9–10 GB/h in iteration 2 to 35.8 GB, where the pool held it. Cards 136 and 726 also climb."
area: performance
state: open
priority: high
closes_when: "The growth is reproduced locally on card 66 (or 136/726), attributed to a named allocation, and either bounded with σ and grids byte-identical, or shown inherent and recorded; card 66 runs VEGAS past iteration 2 with RSS measured flat or bounded under a batchable request."
blocked_by: []
opened: 2026-12-11
tags: [memory, vegas, campaign, multijet, cms]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-11}
sources:
  - {id: held, resource: "vbs-signed-cards-held-after-vegas.md", title: "The signed-σ cards held after VEGAS on v0.4.0"}
  - {id: bank, resource: "bank-phase-sets-card-986-memory-peak.md", title: "Card 986's bank-phase peak"}
---
Reported by `vg-validator` from batch campaign `v041-1009-s1c` (v0.4.1,
testmatch, `memory_mb 16000`, target 0.01, job 72e3db4c). The proxy's RSS
samples (every 600 s, rss / peak / cgroup MB):

| t (s) | phase | rss | peak | cgroup |
|---|---|---|---|---|
| 600 | compile | 10.7 GB | 15.6 GB | 13.4 GB |
| 10800 | VEGAS it. 1 | 16003 | 16003 | 18815 |
| 13800 | VEGAS it. 2 | 16738 | 17389 | 19466 |
| 18000 | VEGAS it. 2 | 26076 | 26407 | 28969 |
| 22200 | VEGAS it. 2 | 35062 | 35454 | 35204 |

Held at 22 486 s: "gone over cgroup memory limit of 18000 megabytes. Last
measured usage: 35829 megabytes". A 16000 MB request maps to an 18000 MB limit,
enforced near 2×. No σ was written.

RSS is flat through iteration 1 and grows linearly through iteration 2 without
levelling, which points to a structure accumulating per point or per block
inside an iteration, not a fixed peak. Cards 136 and 726 (VBS signed σ, default
12000 MB) also climb in early iterations (13.9 and 14.6 GB at iteration 3); all
three have no planned iteration count at submission. Card 986 (Drell–Yan + 0–4 j)
is flat at about 17 GB through 17 of 45 iterations. Not yet known: whether
v0.4.0 grew the same way (it records no RSS series), and which allocation grows.
