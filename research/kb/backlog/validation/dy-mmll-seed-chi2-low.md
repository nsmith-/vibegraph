---
type: Backlog Item
title: "dy_mmll's seed χ²/dof reads 0.05: its quoted error looks 4–5× the seed scatter"
description: "In sprint N's C4 (iii) σ gate, dy13_mmll_run_card at 120000 × 12 gave seed sd 0.15 pb against about 0.7 pb quoted per seed; χ²/dof 0.05 over 5 seeds. Same at N = 1 and N = 4."
area: validation
state: open
priority: medium
closes_when: "A 20+ seed ensemble on dy13_mmll at the banked budget measures the seed spread against the quoted error. The ratio is either shown nominal or attributed (iteration combination, refinement anticorrelation, or the stop rule's error formula), and the quoted error is fixed if it is inflated."
blocked_by: []
opened: 2026-12-08
tags: [vegas, error-calibration, seeds, drell-yan, hadronic]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-08}
---
Found by `vg-validator` in sprint N's C4 (iii) σ gate, on main 145b02e, v3 glibc
build, `-j4`, seeds 11/22/33/44/55. The unweighted mean is 644.2487 ± 0.066 pb
(sd/√5). Each seed quotes about 0.7 pb; the seed sd is 0.15 pb. The run is
bit-identical at `--lanes 4` and `--lanes 1`, so lanes play no part.

Five seeds cannot calibrate this alone, and the repo rule is that a χ²/dof far
below 1 is as loud as one far above. If the quoted error is 4–5× too large,
every `|pull| < 3` gate on this row is that much weaker than it reads. Related:
[vegas-seed-chi2-low-on-clean-cards](vegas-seed-chi2-low-on-clean-cards.md)
(fixed-beam controls at 0.28 and 0.61),
[quoted-sigma-error-uncalibrated-on-multijet-rows](quoted-sigma-error-uncalibrated-on-multijet-rows.md).
