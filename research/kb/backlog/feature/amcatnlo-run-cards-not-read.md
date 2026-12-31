---
type: Backlog Item
title: "aMC@NLO run cards are not read"
description: "A [QCD] run reads vibegraph's leading-order run card; aMC@NLO's names for the same settings (muR_ref_fixed, mll_sf, jetalgo, req_acc_FO) are unknown parameters."
area: feature
state: open
priority: low
closes_when: "vibegraph integrate accepts the aMC@NLO run card of a committed validation/nlo/amcatnlo/ row (custom_fcts apart), every field classified as the leading-order card's are, and gives the σ of the corresponding vibegraph card."
blocked_by: []
opened: 2026-12-31
tags: [nlo, run-card]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: d3, resource: "../../sprints/nlo-fixed-order/decisions/D3-fixed-scales-and-colourless-cuts.md", title: "nlo-fixed-order D3"}
  - {id: m1, resource: "../../sprints/nlo-fixed-order/sessions/M1-report.md", title: "nlo-fixed-order M1 report, Card correspondence"}
---
Decision [D3](../../sprints/nlo-fixed-order/decisions/D3-fixed-scales-and-colourless-cuts.md), point 3. The
correspondence for the fields the banked rows use is tabulated in [M1](../../sprints/nlo-fixed-order/sessions/M1-report.md). The
field classification a new card format needs is
[run-card field classification](../../run-card/field-classification.md).

Two rows bound the lepton-pair mass through a Fortran function (`custom_fcts`),
because the card has no upper edge for it; such a function cannot be read.
