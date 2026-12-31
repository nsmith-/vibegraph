---
type: Backlog Item
title: "Loop modes other than [QCD], NLO widths and s-channel selections beside [QCD] are refused"
description: "[real=QCD], [virt=QCD], [noborn=QCD] and the other modes, [QCD] on a decay, [QCD] with > z >, / a, $ z or $$ z, and cards mixing [QCD] and LO lines are refused by the card check."
area: feature
state: open
priority: low
closes_when: "Each refused form is either honoured with a gate against MadGraph5_aMC@NLO or recorded as not planned in the check.rs table, with [noborn=QCD] (loop-induced) decided separately."
blocked_by: []
opened: 2026-12-31
tags: [nlo, process-grammar, refusal]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: d1, resource: "../../sprints/nlo-fixed-order/decisions/D1-catani-seymour-massless-dipoles.md", title: "nlo-fixed-order D1"}
  - {id: p1, resource: "../../sprints/nlo-fixed-order/sessions/P1-report.md", title: "nlo-fixed-order P1 report, Decisions 5 and Refusals"}
---
The refusals are `LoopSpec` (`Mode`, `Decay`), `NloSelection` and
`MixedPerturbativeOrders` in `vibegraph-lib/src/diagrams/check.rs` ([P1](../../sprints/nlo-fixed-order/sessions/P1-report.md)).

- `[real=QCD]` and `[virt=QCD]` ask for part of a correction, which is not finite or
  not physical alone.
- `[noborn=QCD]` is a loop-induced process: a leading-order calculation with a
  squared one-loop amplitude, and no subtraction.
- `t > w+ b [QCD]` needs massive dipoles
  ([nlo-massive-coloured-partons-refused](nlo-massive-coloured-partons-refused.md)).
- A selection acts on the Born diagrams alone, while poles cancel only between whole
  amplitudes; it needs a definition for the loop and the real emission.
