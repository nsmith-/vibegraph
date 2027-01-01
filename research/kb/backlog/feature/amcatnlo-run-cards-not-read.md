---
type: Backlog Item
title: "aMC@NLO run cards are not read"
description: "A [QCD] run reads vibegraph's leading-order run card; aMC@NLO's names for the same settings (muR_ref_fixed, mll_sf, jetalgo, req_acc_FO) are unknown parameters."
area: feature
state: open
priority: medium
closes_when: "vibegraph integrate accepts the aMC@NLO run card of a committed validation/nlo/amcatnlo/ row (custom_fcts apart), every field classified as the leading-order card's are, and gives the σ of the corresponding vibegraph card."
blocked_by: []
opened: 2026-12-31
tags: [nlo, run-card]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: d3, resource: "../../sprints/nlo-fixed-order/decisions/D3-fixed-scales-and-colourless-cuts.md", title: "nlo-fixed-order D3"}
  - {id: m1, resource: "../../sprints/nlo-fixed-order/sessions/M1-report.md", title: "nlo-fixed-order M1 report, Card correspondence"}
  - {id: log, resource: "../../sprints/fxfx-drell-yan/log.md", title: "fxfx-drell-yan manager's log, the card probes and the survey's answers"}
---
Decision [D3](../../sprints/nlo-fixed-order/decisions/D3-fixed-scales-and-colourless-cuts.md), point 3. The
correspondence for the fields the banked rows use is tabulated in [M1](../../sprints/nlo-fixed-order/sessions/M1-report.md). The
field classification a new card format needs is
[run-card field classification](../../run-card/field-classification.md).

Two rows bound the lepton-pair mass through a Fortran function (`custom_fcts`),
because the card has no upper edge for it; such a function cannot be read.

Raised to medium on 2027-01-01: the gridpack survey hands the binary the run card
MadGraph ran with, which for the 170 NLO gridpacks of its list is this format
([log](../../sprints/fxfx-drell-yan/log.md)). A CMS-style card has 30 names the reader
does not know; and as it has no `drjj`, `draj`, `drjl`, the leading-order defaults of
0.4 are taken for it and refused as cuts on partons.

