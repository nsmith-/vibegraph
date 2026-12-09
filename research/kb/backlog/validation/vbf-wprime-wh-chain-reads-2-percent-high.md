---
type: Backlog Item
title: "Card 653 (VBF W'→WH, M7000) reads 1.9% high against a refined MadGraph reference"
description: "At a 1% target, 20 seeds put card 653 at 1.0179 ± 0.0022 of MG, and longer runs read higher. MG 3.7.1 refined to 0.33% agrees with the reference, so the excess is vibegraph's."
area: validation
state: open
priority: high
closes_when: "The excess is traced to a named cause by per-subprocess |M|² at fixed points against MG standalone for the full chain, the cause is fixed, and ≥10 seeds at a fixed-in-advance iteration count agree with MG within 2σ combined."
blocked_by: []
opened: 2026-12-09
tags: [vbf, sigma, decay-chain, cms, campaign]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
Card 653 is `p p > vc j j $$z /exc QCD=0, (vc > h vw, vw > q q)`: a heavy
vector produced in VBF, with a nested decay chain.

**Measured** (sprint O ladder, `vg-validator`, v0.4.0): 20 seeds at a 1%
target give vg/MG = 1.0179 ± 0.0022. The correlation between log iteration
count and the ratio is +0.67, so longer runs read higher.

**Reported by `vg-sprint-O-physics`:** MG 3.7.1 refined to 0.33% gives
2.7760e-05 ± 9.11e-08 pb, 0.9986 of the 2.9.18 reference. The reference is
therefore not low. The relative-target stop rule biases estimates low
([target-stop-biased-low-on-heavy-tails](../performance/target-stop-biased-low-on-heavy-tails.md)),
so the unbiased vibegraph value is, if anything, above 1.02 × MG.

Suspects, in the order the physics session ranked them:

1. Breit–Wigner and narrow-width handling of the chain: the bwcutoff window
   on each resonance, and whether the total width in the propagator matches
   the widths the decay |M|² implies.
2. The `$$z` s-channel exclusion and `/exc` diagram removal, against MG's
   diagram and mass-window selection.
3. Spin correlation across the nested chain (h scalar, vw vector).

The fastest discriminator is the bit-exact method: per-subprocess |M|² at
fixed points against MG standalone for the full chain, then σ of the bare
production `p p > vc j j $$z /exc QCD=0` with vc stable. If production alone
agrees, the excess is in the chain.

The same card read about 0.95 at the campaign's fixed 120000 × 3 budget
([vbf-heavy-resonance-low-at-campaign-budget](vbf-heavy-resonance-low-at-campaign-budget.md)):
an under-trained grid there masks this excess.
