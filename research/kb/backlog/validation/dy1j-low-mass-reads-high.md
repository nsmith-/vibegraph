---
type: Backlog Item
title: "DY1jToLL_M-1to10 reads 7–9% above MadGraph on v0.2.2 and v0.3.0 alike"
description: "1k scan cards 408 (pT 200–400) and 410 (pT 400–600) read r = 1.090 and 1.073, +16σ over 5 seeds, unchanged since v0.2.2; the ℓℓj rows at higher mass read only +0.2%."
area: validation
state: open
priority: medium
closes_when: "The excess on 408 and 410 is localised (per subprocess against a MadGraph 3.7.1 run of the same card, and the m_ll ≤ 10 GeV cut path checked against cuts.f) and explained or fixed."
blocked_by: []
opened: 2026-12-06
tags: [drell-yan, low-mass, sigma, gridpack, cms]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-06}
---
Five v0.3.0 seeds of `vg-validator`'s 1k gridpack scan (2026-12-06). r = σ/σ_MG, the unweighted mean of 5 seeds; pull uses the seed sd/√5 combined with the reference error.

| card | pT bin | r (v0.3.0) | pull | χ²/dof | r (v0.2.2) |
|---|---|---|---|---|---|
| 408 | 200–400 | 1.0900 | +15.6 | 0.91 | 1.0904 |
| 410 | 400–600 | 1.0734 | +16.4 | 1.75 | 1.0735 |

The ℓℓj family at the Z reads only +0.2%
([llj-family-reads-high-vs-seed-records](llj-family-reads-high-vs-seed-records.md)),
so something specific to the 1–10 GeV mass window is suspected: the photon pole
at small m_ll, the mmll/mmllmax cut path, or a region the reference's own survey
misses. The value has not moved since v0.2.2, so this is not a regression.
