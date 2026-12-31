---
type: Backlog Item
title: "NLO refuses massive coloured partons"
description: "The NLO subtraction covers massless coloured legs only, so p p > t t~ [QCD] and e+ e- > b b~ [QCD] with a massive b are refused; the massive dipoles are not implemented."
area: feature
state: open
priority: low
closes_when: "The Catani–Dittmaier–Seymour–Trócsányi dipoles and their integrated terms are implemented, and e+ e- > t t~ [QCD] agrees with a banked aMC@NLO row by the multi-seed criterion."
blocked_by: []
opened: 2026-12-31
tags: [nlo, subtraction, dipoles, massive-quarks]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: d1, resource: "../../sprints/nlo-fixed-order/decisions/D1-catani-seymour-massless-dipoles.md", title: "nlo-fixed-order D1"}
  - {id: p1, resource: "../../sprints/nlo-fixed-order/sessions/P1-report.md", title: "nlo-fixed-order P1 report, Refusals"}
---
Decision [D1](../../sprints/nlo-fixed-order/decisions/D1-catani-seymour-massless-dipoles.md) restricts the
first NLO capability to massless partons. The run names the leg and its mass before
it asks for a virtual amplitude, so a wider provider alone does not lift this
([P1](../../sprints/nlo-fixed-order/sessions/P1-report.md)).

The massive case (hep-ph/0201036) changes the momentum maps, the kernels, `I` and
the poles. The virtual of a massive quark line is also missing: the analytic
provider covers a massless one only. The [design](../../pipeline/nlo-subtraction-design.md) holds the seams.
