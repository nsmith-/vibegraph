---
type: Backlog Item
title: "Polarised VBS WZ cards read 6–15% above MadGraph at 6–9σ"
description: "In the v0.3.0 timeout rerun, the converged polarised VBS WZ cards read 8–15% high (710, 713, 715, 719, 720, 731) and 701 reads +3.4%; every other converged card is within 2.3σ."
area: validation
state: open
priority: high
closes_when: "One card (e.g. 715, WminusZ LL) is compared per subprocess and per diagram with a MadGraph 3.7.1 run on the same parameters. The excess is traced to the polarised propagator, the polarised decay or the reference, and fixed or explained. The polarised cards then read within 2σ over 5 seeds."
blocked_by: []
opened: 2026-12-07
tags: [polarization, vbs, wz, sigma, gridpack, cms]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-07}
---
Found by `vg-validator` in the 8-hour rerun of the 134 v0.3.0 seed-1 timeouts
(campaign `v030-1009-s1d`, 2026-12-07). One seed per card, converged to 1%.
r = σ/σ_MG.

| card | name | r − 1 | pull |
|---|---|---|---|
| 710, 720 | PolarizLL, W→had or leptonic Z | +8.2% | +5.7σ |
| 713 | WminusZ LT | +9.2% | +7.4σ |
| 715, 719 | WminusZ LL | +14.9% | +8.1σ |
| 731 | WZ TL | +10.9% | +9.4σ |
| 701 | VBSOSWpLWm | +3.4% | +3.1σ |

Each row is one seed, so a seed spread is not yet measured. The size of the
excess and its pattern (largest for LL, present in every polarisation tried)
make a defect more likely than statistics. Candidates are the polarised
propagator numerator, the decay helicity projection, and how the reference
splits the polarisations. Related: [polarized-leg-mirror-key-unchecked](polarized-leg-mirror-key-unchecked.md).

The per-card data is `steering/survey-v030/rerun_report.json` in `nsmith-/vibegraph-valdb` at 80639f0 (branch `survey/v030`).
