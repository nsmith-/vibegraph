---
type: Backlog Item
title: "EFT interference cards whose σ changes sign cannot meet a relative-error target"
description: "15 of the 17 killed 0-jet cards in the v0.3.0 timeout rerun are VBS_*Int EFT interference cards whose running σ changes sign. A relative target is unreachable near σ = 0."
area: feature
state: open
priority: medium
closes_when: "A run whose σ is consistent with zero or changes sign stops on an absolute-error target or ends with a named refusal or warning, instead of iterating to the wall limit. A test on a signed integrand with σ near 0 pins the stop. The VBS_*Int cards rerun and finish."
blocked_by: []
opened: 2026-12-07
tags: [interference, eft, signed, stop-rule, budget, cms]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-07}
---
Found by `vg-validator` in the 8-hour rerun of the 134 v0.3.0 seed-1 timeouts
(campaign `v030-1009-s1d`, 2026-12-07). Interference-only cards integrate a
signed |M|² term whose total can be small against its parts. When the running
σ changes sign, the relative error σ_err/|σ| does not fall with more points.
The convergence target then never fires, and the job runs to the kill. The
batch result is the same as in
[stop-signal-yields-no-result-on-long-iterations](stop-signal-yields-no-result-on-long-iterations.md).

Options: an absolute target (`--target-abs`, in pb) chosen per card, a relative
target measured against Σ|w| instead of |σ|, or a refusal once σ is within k
standard errors of 0 after a set budget. MadGraph's reference values for these
cards fix the scale an absolute target would need.
