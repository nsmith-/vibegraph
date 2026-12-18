---
type: Backlog Item
title: "Reweighting a width or mass cannot move the Breit–Wigner window the events were drawn in, and nothing warns"
description: "Events are drawn inside bwcutoff·Γ of the card's pole; a reweight to another Γ or mass keeps that window, so σ differs from a direct run at the new point (−0.72% at WZ 2.44 → 4). No warning."
area: hygiene
state: open
priority: low
closes_when: "A reweight card that changes a width or mass of a resonance with a cut_decays BW window warns, naming the window and the hypothesis, and a test pins the warning; or the limitation is documented in the reweight docs beside MadGraph's."
blocked_by: []
opened: 2026-12-18
tags: [reweighting, breit-wigner, decay-chains, warnings]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-18}
---
Found by `vg-sprint-O-physics` in P4 (#349). On `g g > z u u~, z > u u~`
at 500 GeV, a reweight of `WZ` from 2.44 to 4 reads −0.72% against a direct
run at `WZ = 4` with `bwcutoff = 15`. All of it is the window: a direct run
whose absolute window is the card's (`bwcutoff` scaled by Γ_card/Γ_hyp)
agrees (P4's gate 2 at `WZ = 10`: 1.00002 ± 0.00161 over 20 seeds).

MadGraph has the same limitation. The fix is a warning, not a change to the
weights.
