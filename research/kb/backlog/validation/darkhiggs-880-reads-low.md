---
type: Backlog Item
title: "DarkHiggs Zp3000 (1k scan card 880) reads 2.4% below MadGraph"
description: "First integrated on v0.3.0: r = 0.976, −5.4σ over 5 seeds (χ²/dof 1.35); apart from card 72 it is the only large negative pull among 438 cards."
area: validation
state: open
priority: low
closes_when: "Card 880 is compared per subprocess with a MadGraph 3.7.1 run, and the deficit is explained or fixed, or a 20-seed reading shows it under 3σ."
blocked_by: []
opened: 2026-12-06
tags: [dark-higgs, bsm, sigma, gridpack, cms]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-06}
---
Five v0.3.0 seeds of `vg-validator`'s 1k gridpack scan (2026-12-06). r = σ/σ_MG, the unweighted mean of 5 seeds; pull uses the seed sd/√5 combined with the reference error. Card 880 (DarkHiggs_noDHdecay_Zp3000_s251_Chi300) reads r = 0.9762 with
seed sd 0.0013 and χ²/dof 1.35. v0.2.2 never integrated it, so there is no
earlier value. A low reading with consistent seeds is the signature of a region
every seed misses, or of a reference that is high.
