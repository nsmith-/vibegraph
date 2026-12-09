---
type: Backlog Item
title: "The bank phase takes 44–46% of a niter-3 run on the γ+jets MLM cards"
description: "On cards 232 and 252 (1068 channels) at --niter 3, writing the artifact (the bank phase) takes 143–220 s, nearly as long as VEGAS itself. It has not been profiled."
area: performance
state: open
priority: medium
closes_when: "The bank phase on card 232 or 252 is profiled at main, and its cost is either cut to a small share of a niter-3 run or recorded with its cause and the reason it is irreducible."
blocked_by: []
opened: 2026-12-04
tags: [performance, artifact, bank, wide-splits, mlm]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-04}
---
Measured in sprint M's S5 baseline: main d78dacf4,
`--fixed-budget --neval 120000 --niter 3 -j 4`, 5 seeds × 2 allocations per
card.

| card | wall | bank phase | VEGAS |
|---|---|---|---|
| 232 | about 500 s | about 220 s | about 144 s |
| 252 | about 310 s | 141–145 s | — |

On card 32 at 31a5550f, bank was 311 s after 191 iterations, so it grows with
the run, but slowly. At campaign settings it is the largest phase after VEGAS.

Start by checking what the phase does on these cards: serialisation, the
stored-maxima scan (O3), and compression. The phase is `PhaseName::Bank` in
`vibegraph-cli/src/phase.rs`.

Card 204 (DYBto2LB-4Jets_MLL-120_HT-800to1500, 4240 channels, v0.3.0 v3 musl,
campaign `v030-1009-s1d`) spent 4302.7 s in bank after 23018 s of VEGAS: the
largest cost after VEGAS on that card, against 241 s for configurations
(`vg-validator`, from the job's phase records).
