---
type: Backlog Item
title: "dynamical_scale_choice = 3 (Σ m_T / 2) is refused at hadron beams, including where vibegraph's own squared-order defaults select it"
description: "pp cards with choice 3 refuse with UnhonouredScaleChoice, and a pp squared-order card with no run card gets choice 3 from the #168 defaults and is refused; MG7 v0.4.0 makes HT/2 its default scale."
area: feature
state: open
priority: high
closes_when: "Choice 3 is evaluated at hadron beams, gated by a banked MadEvent pp reference row that selects it (σ under the multi-seed criterion) and a per-event SCALUP replay of that row in validate_scales; `p p > t t~ QED^2==2` with no run card integrates; the scales.rs refusal text and the ClosedForms doc say which choices remain refused."
blocked_by: []
opened: 2026-11-30
tags: [scales, run-card, squared-orders, madgraph-parity, mg7, refusal, hadronic]
generated: {by: claude-code/claude-opus-5-5, at: 2026-11-30}
---
`ClosedForms` (`vibegraph-lib/src/coupling/scales.rs`) honours closed-form
scale choices only where a banked run checks them: choice 3 and 4 at fixed
beams (`gg_to_gg_cg`'s run selects 3 and carries a per-event `SCALUP`). Every
closed form at hadron beams returns `ScaleError::UnhonouredScaleChoice`.
`fixed-beam-closed-form-scales-1-2-5` covers choices 1, 2 and 5 at fixed beams
only; nothing tracked choice 3 at hadron beams.

**vibegraph's own defaults route into the refusal.** `process_defaults.rs` sets
`dynamical_scale_choice = 3` for a card with a squared-order interference
constraint (the #168 defaults that mirror MadGraph) and for non-QCD gluon
emission. Measured on 190a8f2d (v0.2.3's code): `import model sm` /
`generate p p > t t~ QED^2==2` with no run card refuses at `integrate --check`
with this error. The v0.2.3 notes advertise squared-order constraints and these
defaults without saying a pp card is then refused unless its run card sets
another scale. CMS gridpack cards carry their own run cards, which is likely
why the campaign did not see it.

**MadGraph7.** MG7 v0.4.0 makes HT/2 its default
(`scale.dynamical_scale_choice = "half_transverse_mass"`), and MadEvent cards
with choice 3 map onto it. Any comparison against MG7 defaults, or an MG5 card
set to match them, hits the refusal.

Informational only (a user comparison, 2026-11-30, pp → tt̄ at 13 TeV,
NNPDF40_lo_as_01180): MG7 at its HT/2 default gives 380.7 ± 0.3 pb (one seed,
100k events). At a fixed μ = 173 GeV, MG7 reads 410.11, 410.90 and 410.33
(± 0.30) pb over three seeds and vibegraph 410.24, 410.16 and 410.33 (± 0.23),
a difference of 0.21 ± 0.24 pb. The MadEvent reference row stays the gate.
