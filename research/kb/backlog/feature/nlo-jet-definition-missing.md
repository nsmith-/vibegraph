---
type: Backlog Item
title: "NLO has no infrared-safe jet definition, so every cut on a parton is refused"
description: "A per-parton cut is not infrared safe with one more parton, and there is no jet algorithm: a [QCD] run refuses ptj, etaj, drjj, draj, drjl and the other parton cuts, the default card's included."
area: feature
state: open
priority: medium
closes_when: "An infrared-safe jet algorithm (anti-kT) defines the objects the jet cuts of a [QCD] run act on, in the real term and on each dipole's mapped momenta, and one row with a jet cut agrees with aMC@NLO by the multi-seed criterion."
blocked_by: []
opened: 2026-12-31
tags: [nlo, jets, cuts, ir-safety]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: d3, resource: "../../sprints/nlo-fixed-order/decisions/D3-fixed-scales-and-colourless-cuts.md", title: "nlo-fixed-order D3"}
  - {id: p1, resource: "../../sprints/nlo-fixed-order/sessions/P1-report.md", title: "nlo-fixed-order P1 report, Refusals"}
---
Decision [D3](../../sprints/nlo-fixed-order/decisions/D3-fixed-scales-and-colourless-cuts.md), point 2. The
refusal comes from `parton_cuts` in `nlo/integrand/observable.rs`, read by
`fixed_scales` (`run_card.rs`); a jet algorithm would replace it there
([P1](../../sprints/nlo-fixed-order/sessions/P1-report.md)).

`e+ e- > j j` with a jet cut needs only this item. A Born with a jet at proton beams
also needs sampling maps
([nlo-coloured-final-states-at-proton-beams-refused](nlo-coloured-final-states-at-proton-beams-refused.md))
and a virtual outside the analytic provider's class.

2026-12-31: a virtual outside the analytic class is available in the library, not in the
[CLI](cli-cannot-use-the-loop-engine.md); the sampling maps are not.
