---
type: Backlog Item
title: "NLO runs give no events, and there is no matching to a shower"
description: "A [QCD] run is a fixed-order cross section; generate refuses its record. NLO events need MC@NLO or POWHEG matching, which is not designed."
area: feature
state: open
priority: low
closes_when: "A [QCD] process gives an NLO event file by a matching scheme (MC@NLO or POWHEG) whose total σ equals the fixed-order one and whose distributions are compared with aMC@NLO after the same shower."
blocked_by: []
opened: 2026-12-31
tags: [nlo, matching, events, cms-gridpacks]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: d1, resource: "../../sprints/nlo-fixed-order/decisions/D1-catani-seymour-massless-dipoles.md", title: "nlo-fixed-order D1"}
  - {id: p1, resource: "../../sprints/nlo-fixed-order/sessions/P1-report.md", title: "nlo-fixed-order P1 report, Decisions 1"}
---
Decision [D1](../../sprints/nlo-fixed-order/decisions/D1-catani-seymour-massless-dipoles.md) leaves this out.
The weights of `R − ΣD` have either sign and belong to several kinematics at once,
so nothing in the unweighting applies ([P1](../../sprints/nlo-fixed-order/sessions/P1-report.md)).

NLO cards are the largest refusal class of the CMS gridpack campaign `v022-1009`:
170 of its 435 refused gridpacks (seed 1, v0.2.2) are NLO or split-order cards. They
ask for events. Many also need [jets](nlo-jet-definition-missing.md),
[massive partons](nlo-massive-coloured-partons-refused.md) or
[dynamical scales](nlo-dynamical-scales-refused.md).

What POWHEG needs beyond the subtraction is in
[beyond leading order](../../pipeline/beyond-leading-order.md).
