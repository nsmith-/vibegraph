---
type: Backlog Item
title: "The ŝ floor ignores mmnl, so a card with ptl = 0 and only an mmnl cut is refused"
description: "shat_min_hint takes mmll² but not mmnl², so `p p > e+ ve` with mmnl = 120 and ptl = 0 is refused as having no lower bound on ŝ; this is why the WtoLNu-4Jets MLNu cards are refused."
area: feature
state: open
priority: high
closes_when: "mmnl² enters the cut-implied ŝ floor, `p p > e+ ve` with mmnl = 120, mmnlmax = 200 and ptl = 0 integrates, and a test pins the floor; the 1k scan cards 57, 58, 328 and 329 integrate."
blocked_by: []
opened: 2026-12-05
tags: [cuts, shat, tau, refusal, gridpack]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-05}
---
`vg-validator` traced the "no lower bound on ŝ" refusal on the WtoLNu-4Jets
MLNu cards (1k scan cards 57, 58, 328, 329) to one run-card line, `0.0 = ptl`,
which is MadGraph's default and which the CMS card states explicitly. Its
repro, on the v0.3.0 and v0.2.4 binaries alike, using `p p > e+ ve $ t t~ h`
with sm-ckm_no_b_mass, PDF 325300, `mmnl = 120` and `mmnlmax = 200`:

| run card | σ |
|---|---|
| no `ptl` line | 25.485 ± 0.025 pb |
| `0.0 = ptl` | refused: no lower bound on ŝ |
| `1.0 = ptl` | 25.750 ± 0.025 pb |

`shat_min_hint` in `vibegraph-lib/src/cuts.rs` reads `mmll` but not `mmnl`.
The `mmnl` cut is compiled (`mmnl_cut`) and applied to events, but it never
enters the floor, although the invariant mass of all leptons and neutrinos is
at most √ŝ, so `mmnl²` is a valid lower bound. `lepton_floor_term`, which
mirrors MadEvent's `setcuts.f` term, does include `mmnl²`; it only feeds the
`misset` refusal. With `ptl = 0` no pT floor bounds ŝ either, so τ_min = 0 and
`proton.rs` refuses the card.

The fix adds `mmnl²` to the floor, the way `mmll²` enters it. Check it with the
bias oracle in [cut-implied timelike floors](../../phase-space/cut-implied-timelike-floors.md),
because a floor that rises above the cuts' support biases σ. The νν̄ refusals
have a different cause:
[zero-tau-floor-refuses-finite-cross-sections](zero-tau-floor-refuses-finite-cross-sections.md).

2026-12-31: `p p > e+ ve` with `mmnl = 50` was met again when the aMC@NLO W row was
made; the leading-order run needs `dsqrt_shat = 50` beside it
([M1](../../sprints/nlo-fixed-order/sessions/M1-report.md)). A `[QCD]` run takes its mass floor from `mmnl`
(`Observable::mass_range` in `nlo/integrand/observable.rs`) and needs no such line.
