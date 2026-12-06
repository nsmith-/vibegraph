---
type: Backlog Item
title: "validate_samples' low-m_ll test prints a 'flat RAMBO' leg that is neither flat nor aligned"
description: "the_low_m_ll_region_is_binned_against_madgraph draws from the 25-channel mixture's grid and feeds that draw to channel 0 as its coordinates; its printed flat σ and spectra mean nothing."
area: hygiene
state: open
priority: low
closes_when: "The leg draws a flat-RAMBO point in the coordinates channel 0 reads (or the leg is removed), its comment says what it computes, and a check pins the draw's length to the channel's ndim."
blocked_by: []
opened: 2026-12-06
tags: [tests, validation, rambo, vegas]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-06}
---
Found by `vg-sprint-N-core` during sprint N's C2, and checked by the planner on
main at `vibegraph-lib/tests/validate_samples.rs:1656–1672`. Leg 2 calls
`integ.adapt_grid`, which is the mixture's grid, with a selection coordinate at
`u[0]`. It then passes the draw to `integ.event_in_channel(0, &u, …)`, which
reads it as channel 0's own coordinates. The integrand is the 25-channel
combiner, not the flat RAMBO the comment describes. The old VEGAS draw silently
drew one coordinate short; C2's seam draw requires the exact length and exposed
it. The test only prints: it writes no report cell and gates nothing.
