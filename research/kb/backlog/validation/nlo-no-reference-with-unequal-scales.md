---
type: Backlog Item
title: "No NLO reference has μR ≠ μF"
description: "Every banked NLO row has μR = μF: densities read at μR, or the two beams' μF exchanged, pass the Drell–Yan reference and are caught by hermetic tests alone."
area: validation
state: open
priority: medium
closes_when: "dy_closed_form.py writes a row with μR ≠ μF (and one with μF1 ≠ μF2, or a stated reason why not), validate_nlo_drell_yan gates it, and the mutant that reads the densities at μR fails that gate."
blocked_by: []
opened: 2026-12-31
tags: [nlo, drell-yan, scales, blind-spot]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: x2, resource: "../../sprints/nlo-fixed-order/sessions/X2-report.md", title: "nlo-fixed-order X2 report, Found 2 and Mutations"}
  - {id: o1, resource: "../../sprints/nlo-fixed-order/sessions/O1-report.md", title: "nlo-fixed-order O1 report, Blind spots"}
  - {id: h1, resource: "../../sprints/nlo-fixed-order/sessions/H1-report.md", title: "nlo-fixed-order H1 report, Found 1"}
---
[X2](../../sprints/nlo-fixed-order/sessions/X2-report.md) ran mutants against the banked rows. "Densities at `μR`", "the two beams'
`μF` exchanged" and "both orderings with the first one's `μF`" all pass, because
`μR = μF` in every row. They fail
`real_points_are_the_subtracted_matrix_element` and other hermetic tests with a toy
density and unequal scales.

The closed form takes the two scales separately already: the Born carries no `αs`,
so `μR` enters through `αs(μR)` alone ([O1](../../sprints/nlo-fixed-order/sessions/O1-report.md)). The aMC@NLO rows share the gap
([M1](../../sprints/nlo-fixed-order/sessions/M1-report.md)).
