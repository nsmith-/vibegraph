---
type: Backlog Item
title: "No NLO reference has lepton cuts or a rapidity window"
description: "Every banked NLO row is inclusive in the leptons but for a mass window; dipole cuts read on the real momenta instead of the mapped ones pass them all."
area: validation
state: open
priority: medium
closes_when: "A banked NLO row with lepton pT and η cuts (or a pair-rapidity window from the closed form) is gated, and the mutant that reads the dipoles' cuts on the real momenta fails it."
blocked_by: []
opened: 2026-12-31
tags: [nlo, drell-yan, cuts, fiducial, blind-spot]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: x2, resource: "../../sprints/nlo-fixed-order/sessions/X2-report.md", title: "nlo-fixed-order X2 report, Found 3 and With lepton cuts"}
  - {id: o1, resource: "../../sprints/nlo-fixed-order/sessions/O1-report.md", title: "nlo-fixed-order O1 report, Found 1"}
  - {id: h1, resource: "../../sprints/nlo-fixed-order/sessions/H1-report.md", title: "nlo-fixed-order H1 report, Found 1"}
---
The dipoles' cuts must act on the mapped momenta. Point tests hold that
(`each_dipole_is_counted_on_its_own_mapped_momenta`,
`real_points_are_the_subtracted_matrix_element`); no cross section does. A mass
window is blind to it ([X2](../../sprints/nlo-fixed-order/sessions/X2-report.md), Mutations), as it is to cuts applied in the
partonic frame.

Two routes:

- an aMC@NLO row with lepton cuts. X2 has one-sided numbers to compare: `ptl 25`,
  `etal 2.4`, `drll 0.4` in the Z window give LO 543.66(18) and NLO 569.22(40) pb;
- the rapidity-differential forms of hep-ph/0306192 in `dy_closed_form.py`, which
  test the boost but not the lepton angles ([O1](../../sprints/nlo-fixed-order/sessions/O1-report.md)).
