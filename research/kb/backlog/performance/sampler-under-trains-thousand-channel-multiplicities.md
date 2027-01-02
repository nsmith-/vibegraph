---
type: Backlog Item
title: "4-jet parts' quoted σ error does not cover their seed spread at the campaign budget"
description: "With the guard and the HT τ rule, CMS γ + 4-jet cards match MadGraph on the mean, but seeds still read γ+4j confidently low: on card 32, 4 of 20 beyond 3× their quoted error (χ²/dof 2.12)."
area: performance
state: open
priority: medium
closes_when: "A 4-jet part's quoted error covers its seed spread (χ²/dof ≲ 1.3 over 20 seeds) at `--fixed-budget --neval 120000 --niter 3` on cards 32 and 252, or the result's error is widened to cover it."
blocked_by: []
opened: 2026-11-28
tags: [vegas, multichannel, confidently-wrong, coverage, cms, multi-jet, photon, heavy-tail]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-05}
---
The mean deficit is closed. The
[refinement guard and the HT τ rule](../../phase-space/grid-refinement-guard.md)
bring cards 252, 32 and 232 within 2σ of MadGraph per multiplicity. What is
left is a per-seed heavy tail in the 4-jet parts at the campaign budget
(ByAlpha, `--fixed-budget --neval 120000 --niter 3`, guard on, log τ by the
rule):

| card | seeds | γ+4j mean ± sem (median) | sd | χ²/dof | seeds beyond 3× quoted |
|---|---|---|---|---|---|
| 32 GJets 4j HT 100–200 | 20 | 0.958 ± 0.030 (0.935) | 0.13 | 2.12 | 4 |
| 252 GJets 4j HT 40–70 | 20 | 0.997 ± 0.055 (0.994) | 0.25 | 1.58 | 1 |

On card 32 the typical seed reads γ+4j 7% low with a 5–7% quoted error (s3
0.782 ± 0.053, s4 0.818 ± 0.045), and rare high seeds (up to 1.37) restore the
mean. Under inverse-square τ the same card is worse: sd 0.21, median 0.878, one
seed of 20 refused on support. That is the missed-region signature, smaller
than before.

The two related items are general to heavy-tailed rows:
[fixed-budget-sigma-err-is-unwidened](../validation/fixed-budget-sigma-err-is-unwidened.md)
(the fixed-budget result quotes the unwidened error) and
[convergence-stop-biased-low-on-heavy-tails](../validation/convergence-stop-biased-low-on-heavy-tails.md)
(the target-run stop ends on iterations that missed the tail). Widening the
fixed-budget error may close this one. Otherwise the lever is coverage of the
high-√ŝ, wide-η-span 4-jet corner by the maps (the coverage screen in the
guard concept).

**A merged run can report a 4-jet part a third low** (sprint P, 2027-01-02). CMS card 351, Z → νν̄ with 0–4 jets, no cuts but `xqcut = 10`, 4-jet part over 945 channels, nb:

| reading | 0 | 1 | 2 | 3 | 4 jets | sum |
|---|---|---|---|---|---|---|
| merged, seed 1, stopped at an hour | 10.464(36) | 6.24(11) | 3.72(19) | 2.41(25) | 1.08(27) | 23.92(43) |
| merged, seed 2, its 1% target met | 10.424(15) | 6.457(58) | 4.11(13) | 2.57(18) | **1.03(12)** | 24.59(26) |
| each line alone | | 6.494(34) | 4.073(16) | 2.576(21), four seeds | **1.546(93)**, one seed | 25.15(11), with seed 1's 0 jets |

The record is 25.19(6). Both merged runs warned that the trained 4-jet σ lies below its survey (1.38(17) in seed 2). So a run that meets its target can still miss part of the 4-jet phase space, and the warning is the only sign. The line alone needs more seeds.
