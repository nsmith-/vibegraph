---
type: Backlog Item
title: "The zero-τ-floor refusal fires on Z → νν̄ cards whose cross section is finite"
description: "τ_min = 0 is refused as collinear-divergent, but qq̄ → νν̄ through the Z alone is finite as ŝ → 0 (MadGraph gives 25190 pb on card 351); 9 ZJetsToNuNu and Zto2Nu-4Jets cards are refused."
area: feature
state: open
priority: medium
closes_when: "`p p > vl vl~` with no cuts, and an MLM Z → νν̄ card whose htjmin removes the 0-jet line, either integrate and agree with MadGraph, or are refused with a message that names the real reason; the 1k scan cards 199, 200, 1006–1010 and 351 are re-read."
blocked_by: []
opened: 2026-12-05
tags: [tau, shat, refusal, neutrinos, gridpack, mlm]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-05}
---
`proton.rs` refuses a decomposition whose τ floor is 0 (`ZeroTauFloor`),
because the τ map divides by `ln(1/τ_min)`. The message says the cross section
diverges. That holds for a massless final state with a photon or gluon
propagator, but not for qq̄ → νν̄, which runs only through the Z and stays
finite as ŝ → 0. On v0.3.0's 1k gridpack scan, seed 1, this refuses nine cards
that v0.2.2 timed out on (v0.2.4 refuses inclusive `p p > ve ve~` the same way):

- Zto2Nu-4Jets, card 351: no cut at all. MadGraph gives 25190 pb.
- ZJetsToNuNu HT bins, cards 199, 200 and 1006–1010: `htjmin` = 100–2500
  removes the 0-jet line outright, so that line contributes nothing, but it is
  still refused. That case overlaps
  `process-zeroed-by-cuts-not-flagged` (closed by sprint P's M2: the record has σ per process line).

Two things to settle:
- A τ map, or a finite floor, for a final state whose |M|² stays bounded at
  small ŝ, with the bias oracle in
  [cut-implied timelike floors](../../phase-space/cut-implied-timelike-floors.md).
- A line that the cuts zero should drop out of the sum, not refuse the card.

The W → ℓν cards that showed the same message have their own cause:
[shat-floor-ignores-mmnl](shat-floor-ignores-mmnl.md).
