---
type: Backlog Item
title: "aQGC_ZlepZhadJJ (1k scan card 195) reads 37% above MadGraph"
description: "First integrated on v0.3.0: σ/σ_MG = 1.366 ± 0.027 (+13.7σ), on one seed. The VBS deficit of the 2.9.18 references (6–12%) cannot account for it."
area: validation
state: open
priority: medium
closes_when: "Card 195 is read on 5+ seeds of current main; if the excess holds, it is localised (per subprocess, or per coupling-order class against a MadGraph 3.7.1 run of the same card) and explained, or fixed."
blocked_by: []
opened: 2026-12-05
tags: [aqgc, vbs, eft, sigma, gridpack, cms]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-05}
---
In `vg-validator`'s v0.3.0 1k gridpack scan, seed 1, card 195
(aQGC_ZlepZhadJJ) integrates for the first time (v0.2.2 timed out or refused
it) and reads σ/σ_MG = 1.366 ± 0.027, +13.7σ with both errors. The validator
reports almost all the other newly integrated cards within 2σ, and this one as
the exception.

The VBS stable-boson cards read high against the gridpacks' MadGraph 2.9.18 by
a sampling deficit of 2.9.18 itself
([L-V1](../../sprints/v023-orders-majorana-timeouts/sessions/L-V1-report.md):
6–12% below 3.7.1). That is too small to explain 37%, so something specific to
this card is suspected: its anomalous-coupling vertices, its squared-order
selection, or a region the sampler or the reference misses.

Seeds 2–5 of the same scan (running from 2026-12-05) give the first scatter
reading. The heavy-tail caveats of
[convergence-stop-biased-low-on-heavy-tails](convergence-stop-biased-low-on-heavy-tails.md)
point the other way (low, not high), so a seed sweep is the first check.
