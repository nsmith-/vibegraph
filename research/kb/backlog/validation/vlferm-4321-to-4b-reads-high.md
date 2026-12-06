---
type: Backlog Item
title: "VLferm_EWcouplings_4321 → 4b reads 4–5% above MadGraph"
description: "1k scan cards 142, 786, 787, 788 read r = 1.038–1.047, +6 to +10σ over 5 seeds, unchanged since v0.2.2; two have seed χ²/dof 0.09."
area: validation
state: open
priority: medium
closes_when: "One of the four cards is localised per subprocess against a MadGraph 3.7.1 run of the same card, and the excess is explained (a reference sampling deficit, a model or width convention) or fixed."
blocked_by: []
opened: 2026-12-06
tags: [vector-like-fermions, bsm, multi-b, sigma, gridpack, cms]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-06}
---
Five v0.3.0 seeds of `vg-validator`'s 1k gridpack scan (2026-12-06). r = σ/σ_MG, the unweighted mean of 5 seeds; pull uses the seed sd/√5 combined with the reference error.

| card | mass, channel | r (v0.3.0) | pull | χ²/dof | r (v0.2.2) |
|---|---|---|---|---|---|
| 787 | 550 GeV, NN | 1.0412 | +9.6 | 0.81 | 1.0411 |
| 788 | 400 GeV, EE | 1.0383 | +9.5 | 0.09 | 1.0382 |
| 142 | 450 GeV, EE | 1.0382 | +8.3 | 0.79 | 1.0387 |
| 786 | 450 GeV, EN | 1.0469 | +6.1 | 0.09 | 1.0483 |

The excess is uniform across masses and channels, and the same on v0.2.2.
That points to something card-wide, such as a width or coupling convention in
the 4321 UFO, or the reference's sampling, rather than a phase-space region.
