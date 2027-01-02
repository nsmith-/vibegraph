---
type: Backlog Item
title: "Two reference codes are wrong in corners of the massive box"
description: "OneLOop 3.7.2 returns wrong finite parts for some propagator orderings of four-mass boxes; COLLIER's DD branch loses all digits in forward massive boxes. The bank uses COLI and is right."
area: validation
state: open
priority: low
closes_when: "The generator of the scalar reference bank refuses or cross-checks the affected corners by construction, and the two defects are written up where the bank's provenance is described, with a reproducing point each."
blocked_by: []
opened: 2027-01-02
tags: [one-loop, reference, collier, oneloop]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-02}
---
Found while banking scalar triangles and boxes with internal masses
(`validation/oneloop/scalar_reference.json`; the session's report is in
`research/kb/sprints/massive-loops-higgs-jet/sessions/M1-report.md`). Neither
affects a banked value: the bank is made with COLLIER's COLI branch and checked
in quadruple precision. They matter for anyone who extends the bank or uses one
of these codes as a second opinion.
