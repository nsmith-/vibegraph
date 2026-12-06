---
type: Backlog Item
title: "Narrow resonances at 3.5–8 TeV read 1.3–2.7% above MadGraph"
description: "Radion, Zprime, Wprime, XtoYY and NMSSM narrow-resonance cards at M ≥ 3.5 TeV read r = 1.013–1.027 at 5–9σ over 5 seeds, unchanged since v0.2.2."
area: validation
state: open
priority: low
closes_when: "One card (e.g. 516 RadionTo2W M8000) is compared per subprocess with a MadGraph 3.7.1 run, and the excess is traced (the PDF at large x, the Breit–Wigner window or width, the reference's survey) and explained or fixed."
blocked_by: []
opened: 2026-12-06
tags: [resonance, bsm, high-mass, pdf, sigma, gridpack, cms]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-06}
---
Five v0.3.0 seeds of `vg-validator`'s 1k gridpack scan (2026-12-06). r = σ/σ_MG, the unweighted mean of 5 seeds; pull uses the seed sd/√5 combined with the reference error.

| card | name | r | pull |
|---|---|---|---|
| 516 | RadionTo2W narrow M8000 | 1.0229 | +9.3 |
| 863 | ZprimeToZH narrow M5500 | 1.0271 | +6.8 |
| 854 | ZprimeTo2W narrow M5500 | 1.0150 | +6.5 |
| 148 | XtoYYprime M4500 | 1.0212 | +6.3 |
| 513 | RadionTo2W narrow M5000 | 1.0148 | +6.2 |
| 853, 855, 852, 856 | ZprimeTo2W narrow M5000, 4000, 6500, 3500 | 1.013–1.014 | +5.3 to +6.0 |
| 524 | RadionTo2Z narrow M4500 | 1.0168 | +5.4 |
| 105 | NMSSM XToYH MX 2400 | 1.0206 | +5.0 |
| 798 | WprimeToWH narrow M6000 | 1.0217 | +5.0 |

Every row reads the same on v0.2.2. The common factor is a heavy narrow
s-channel state, which suggests the PDF at large x (the interpolator near
x → 1 or its extrapolation), the Breit–Wigner window or width convention, or
the reference's survey. None of these has been checked.
