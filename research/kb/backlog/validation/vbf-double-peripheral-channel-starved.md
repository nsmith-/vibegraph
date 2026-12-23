---
type: Backlog Item
title: "Card 667's double-peripheral VBF channel is found by only some seeds, because unadapted t-channel maps rarely reach small |t| on both W lines"
description: "On 667, ch17 (g159 p27, ~3.7% of σ) holds both W exchanges at |t| ≲ m_W². Its map samples |t| ~ 1/(m_W² − t); found on 6/10 seeds (0.991 of MG), missed on 4 (0.951)."
area: validation
state: open
priority: medium
closes_when: "A sampling change makes 667's double-peripheral channel found on every seed (≥20 seeds, its χ²/dof O(1)), with 667, 665 and 653 within 2σ of MG by unweighted mean over ≥20 seeds each, and no banked row's σ regressing."
blocked_by: []
opened: 2026-12-23
tags: [vbf, phase-space, t-channel, vegas, multichannel, sigma, cms]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-23}
sources:
  - {id: sprint, resource: "../../sprints/v041-campaign-blockers/sprint.md", title: "Sprint O record, P2"}
  - {id: valdb, resource: "https://github.com/nsmith-/vibegraph-valdb/tree/steering/sprinto-p2-667-inputs", title: "valdb steering/sprinto-p2-667-inputs (inputs, alpha-floor and two-stage runs)"}
---
Named by `vg-sprint-O-physics` in Sprint O P2, from `vg-validator`'s runs.
Card 667 is VBFZprimeTo2W M7000 narrow (Γ/M ≈ 1.4e-7).

- **The region:** ch17 is group 159 (`u u~ > u d~ ta- vt~ d d~`), diagram 0:
  W+(0,1) and vz(0,1,2,3). Both t-channel W virtualities sit at |t| ≲ m_W²,
  so both jets are at low pT, each along its own beam. The group is
  pairing-weighted (ch18 is the other assignment of the d~).
- **Why the map misses it:** the unadapted map samples |t| roughly as
  1/(m_W² − t). In a local probe (substitute PDF, structure only), the median
  |t| was about 3.5e5 GeV² and 12 of 637 draws fell below 1e3 GeV². |M|² falls
  with the squared propagator in both t's, so one point with both |t| small
  outweighs a typical point by 1e3–1e5.
- **Why it never recovers:** at about 640 points per iteration the survey sees
  too little variance, drives α to the floor (about 1e-4), and the channel stays
  starved. The signature is χ²/dof 1e5–1e11. Group 140's floored channel has the
  same weakness, hidden there by its adapted main channel.
- **The effect, two-stage stop, 10 seeds** (main 59df3434):
  - found (share > 1%) on 6 of 10 seeds: mean 0.9906 of MG, share about 0.037;
  - missed on 4: mean 0.9509;
  - overall 0.9747 ± 0.0080, against v0.4.0's 0.9707 ± 0.0090 on the same
    seeds.

  Raising the α floor to 0.01 did not help (+0.0117 ± 0.0098).

**Candidate fixes** (designed, not built):
1. **Squared-propagator t sampling:** draw massive spacelike lines as
   ∝ 1/(m² − t)². This changes every map with a W/Z t-channel line, so it needs
   the full σ regression.
2. **Don't starve unreliable channels:** the survey does not lower α while the
   channel's own per-iteration χ²/dof says its estimate is unreliable. This is
   narrower but costs budget.

`vg-sprint-O-physics` proposed a local A/B before building either:
- baseline, (1) and (2), 10 seeds each with a substitute PDF;
- read ch17's share and χ²/dof;
- the winner gated by ≥20 seeds of σ on 667, 665 and 653 on `vg-validator`.

**How MadEvent reaches the corner** (`vg-sprint-O-physics`, from the 3.7.1 source
and the gridpack's channel files in valdb):
- **The t grid:** MadEvent draws t uniformly on that invariant's VEGAS grid,
  but `configure_integral` (`myamp.f`) presets the grid with `setgrid` itype 1
  (`dsample.f`). That puts 90% of the bins log-spaced in |t| from the jets' ptj²
  upwards, ignoring m_W². So each decade of |t| starts with about 14% of points,
  against 2% in our map for 100–1000 GeV².
- **The budget:** each channel is its own job with a fixed point budget and no α
  floor.
- **Both pairings in one channel:** they share one channel (`symfact.dat`
  `2 -1`), with `DSIG` summing the permutations, where we have ch17 and ch18.
- **A third fix candidate:** log-|t| sampling from ptj², as MadEvent does.

The reference itself: MG's 1.5901e-05 ± 0.22% is the gridpack's survey total,
with no refine or 3.7.1 check. Our seeds that find ch17 read 0.9906 ± 0.010 of
it; they would sit near 1.04 if MG also missed the corner.

**Scatter beyond ch17:** on ch17's found seeds, the other channels sum to the
adapted-seed medians within 0.002 of MG. ch19, ch23 and ch25 are spiky on 4–10
seeds, but each is ≲0.5% of MG.
