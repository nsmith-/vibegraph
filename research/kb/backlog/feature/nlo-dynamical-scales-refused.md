---
type: Backlog Item
title: "NLO refuses dynamical scales"
description: "A [QCD] run needs fixed_ren_scale and fixed_fac_scale true; the default choice is defined by clustering tree diagrams and has no meaning on the real term and its dipoles."
area: feature
state: open
priority: medium
closes_when: "A scale that is a function of the momenta (e.g. the lepton-pair mass or HT/2) is evaluated on the real momenta for R and on each dipole's mapped momenta, and one row with it agrees with aMC@NLO or a closed form."
blocked_by: []
opened: 2026-12-31
tags: [nlo, scales, run-card]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: d3, resource: "../../sprints/nlo-fixed-order/decisions/D3-fixed-scales-and-colourless-cuts.md", title: "nlo-fixed-order D3"}
---
Decision [D3](../../sprints/nlo-fixed-order/decisions/D3-fixed-scales-and-colourless-cuts.md), point 1. The
two subtraction schemes map the counterterm's momenta differently, so with a
dynamical scale the difference from MadGraph is of higher order but not zero. A gate
needs a scale both programs evaluate alike, such as the mass of a colour-singlet
final state, or a closed form.

In the code `αs` is moved once before the process is bound
(`Renormalisation::at`, `NloProcess::bind`), and `μF` is one number per beam.
