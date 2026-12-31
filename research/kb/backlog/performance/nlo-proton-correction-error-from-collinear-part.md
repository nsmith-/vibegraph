---
type: Backlog Item
title: "The K + P part sets the error of the NLO correction at proton beams"
description: "In the Z window K + P is 6 pb with an integrated modulus of 964 pb: its q q̄ and q g pieces are large and cancel, and they are sampled independently."
area: performance
state: open
priority: low
closes_when: "The q q̄ and q g pieces of K + P are sampled on common points (or the split is shown not to help), with the K error per second on dy13_m60_120_mu_mz recorded before and after over 20 seeds."
blocked_by: []
opened: 2026-12-31
tags: [nlo, variance, sampling, drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: x2, resource: "../../sprints/nlo-fixed-order/sessions/X2-report.md", title: "nlo-fixed-order X2 report, Results, Parts"}
  - {id: p1, resource: "../../sprints/nlo-fixed-order/sessions/P1-report.md", title: "nlo-fixed-order P1 report, Found 3"}
---
One seed at 1.6M × 6 points: `B` 1455.3, `V + I` 80.4, `R − ΣD` 110.3 (modulus 187),
`K + P` 6.0 (modulus 964) pb ([X2](../../sprints/nlo-fixed-order/sessions/X2-report.md)). At the default 0.1% target the error quoted
on σ_NLO is 0.16% in this window, because the target is on `Σ|w|` summed over the
parts ([P1](../../sprints/nlo-fixed-order/sessions/P1-report.md)).

Sampling on common points loses the labels that separate the two initial states
unless each point carries both values, which the reference comparison needs.
