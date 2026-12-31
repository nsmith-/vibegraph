---
type: Backlog Item
title: "NLO electroweak corrections and the photon tag are refused"
description: "[QED], [QCD QED] and the !a! photon tag are parsed and refused; the subtraction and the virtuals cover QCD only."
area: feature
state: open
priority: low
closes_when: "A [QED] process line produces an NLO σ that agrees with aMC@NLO on a banked row, and !a! is honoured or refused with a reason of its own."
blocked_by: []
opened: 2026-12-31
tags: [nlo, electroweak, process-grammar]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: d1, resource: "../../sprints/nlo-fixed-order/decisions/D1-catani-seymour-massless-dipoles.md", title: "nlo-fixed-order D1"}
  - {id: p1, resource: "../../sprints/nlo-fixed-order/sessions/P1-report.md", title: "nlo-fixed-order P1 report, Refusals"}
---
Decision [D1](../../sprints/nlo-fixed-order/decisions/D1-catani-seymour-massless-dipoles.md) covers QCD
corrections only. The refusals are `Unsupported::LoopSpec` with
`LoopSpecRefusal::Orders`, and `Unsupported::PhotonTag`
(`vibegraph-lib/src/diagrams/check.rs`).

The missing pieces are dipoles with electric charges in place of the colour
matrices, a photon density with its factorisation terms, electroweak one-loop
amplitudes with their renormalisation, and the photon-tag definition.

2026-12-31: the in-tree [one-loop engine](../../pipeline/one-loop-engine-design.md) covers QCD
loops only; it needs electroweak loop lines, complex masses and their renormalisation for this.
