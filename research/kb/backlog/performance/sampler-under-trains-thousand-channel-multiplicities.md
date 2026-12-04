---
type: Backlog Item
title: "Multichannel sampling under-trains multiplicities with ~1000 channels, so CMS γ + 4-jet cards read 10–30% low at campaign cost"
description: "At ~945 γ+4j channels each trains on <512 accepted points an iteration, α is fixed by a 42-points-per-channel survey, and the maps under-cover a forward high-ŝ corner; σ rises with iterations."
area: performance
state: open
priority: high
closes_when: "A sampler change (survey sizing, an accepted-point floor that scales with channel count, re-allocation during training, or forward-jet channel coverage) brings CMS cards 232 and 252 within 2σ of MadGraph over 5 seeds, each multiplicity included, at no more than twice the niter-3 campaign wall time, with the 4-jet known issue's numbers re-measured."
blocked_by: []
opened: 2026-11-28
tags: [vegas, multichannel, allocation, survey, coverage, cms, multi-jet, photon, design]
generated: {by: claude-code/claude-opus-5-5, at: 2026-11-28}
---
The design item behind
[four-jet-photon-cards-confidently-low-at-campaign-budget](../validation/four-jet-photon-cards-confidently-low-at-campaign-budget.md),
which holds the measurements. The user ended that investigation on 2026-11-28
with this item as the next step. Cuts, MLM veto, αs/PDF reweighting and |M|²
all match MadGraph's own γ+4j events on both cards, so the deficit is sampling.

What the measurements leave as causes, in the order the data weight them:

1. **Under-training.** Under `BlockAllocation::ByAlpha` every γ+4j channel is
   held at the accepted-point floor: 2048 drawn points an iteration, under 512
   accepted, across 945 channels. Trained σ starts low and climbs with kept
   iterations (card 232 seed 4: γ+4j 0.451 → 0.910 from niter 3 to 6; most seeds
   still rising at iteration 6), while the untrained α-survey's own γ+4j
   estimate is unbiased (0.98 and 1.25 of MadGraph over 5 seeds on 232 and 252).
2. **Fixed α from a thin survey.** α is set once, before training, by a survey
   of about 42 points per channel per pass, and never re-allocated. The final
   σ share per channel barely follows α (quantiles 0.02–8 of its α share).
   Related: `adapt-survey-bounds-untested-at-hundreds-of-channels` (closed by S4),
   [alpha-survey-iteration-limited-on-wide-splits](alpha-survey-iteration-limited-on-wide-splits.md).
3. **Map coverage.** On MadGraph's events the untrained mixture under-covers a
   forward, high-ŝ corner (wide jet η-span forced by HT ≤ 70, small ΔR(γ, j)),
   dominated by qq → γggqq. It accounts for roughly 10–20% of γ+4j, not the
   whole deficit, and survives uniform α.

A fix is judged on σ per multiplicity against MadGraph's per-multiplicity
survey (in each gridpack's `SubProcesses/P*/G*/results.dat`), not on the total
alone, and over at least 5 seeds read by unweighted mean. The reported
χ²/dof cannot serve
(`vegas-chi2-per-dof-overflows-on-wide-splits`, fixed by sprint M S1),
and a check of the survey against the trained estimate
(`survey-and-trained-estimates-not-compared`, added by sprint M S1)
would have flagged these cards at run time.

**S5 baseline (main d78dacf4, 2026-12-04).** γ+4j acceptance over the 945
channels, ByAlpha, by iteration (ratio and median accepted points per channel),
stable to 0.1% across seeds:

| card | iteration 1 | iteration 2 | iteration 3 |
|---|---|---|---|
| 232 | 1.25%, 6 | 7.1%, 137 | 13.7%, 270 |
| 252 | 0.42%, 2 | 2.7%, 52 | 7.1%, 138 |

VEGAS refines every channel's grid after every iteration, warm-ups included,
with no minimum accepted count (`VegasGrid::refine_grid`). So 252's first
reshape of each γ+4j grid rests on a median of 2 points. Acceptance then rises
17× while trained σ falls below the part's own survey, which reads about right
(28 against MadGraph's 31.6 nb). The γ+4j ratio to MadGraph ends at 0.30.

Card 232 also refuses on effective sample size on 1 of 5 seeds (ess 11–12, in
both allocation modes) at the campaign budget.
