---
type: Backlog Item
title: "A leading-order proton run drops points of negative total density without counting them"
description: "With a density set that goes negative the integrand discards such points, which biases σ(events) upwards against the integration; nothing in the statistics says how many."
area: validation
state: open
priority: medium
closes_when: "The run counts the dropped points and their weight and reports them, or keeps them with their sign now that events may carry signed weights; a test with a set that goes negative holds it."
blocked_by: []
opened: 2027-01-01
tags: [pdf, signed-weights, lo]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: g1, resource: "../../sprints/fxfx-drell-yan/sessions/G1-report.md", title: "fxfx-drell-yan G1 report, Found"}
---
[G1](../../sprints/fxfx-drell-yan/sessions/G1-report.md) (Found). It matters for leading-order runs with NLO sets, which the
sprint's reference rows use (`NNPDF30_nlo_as_0118_nf_4`); MadEvent's own treatment
differs too ([item](madevent-sigma-read-as-the-integral-of-the-modulus.md)). The
same report notes that `report_heaviest` in `generate.rs` recovers `w_max` as
`value/ratio`, negative for a negative point.
