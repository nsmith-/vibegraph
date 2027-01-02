---
type: Backlog Item
title: "61 of 69 banked MadEvent samples were made with the same iseed, so similar rows repeat one fluctuation"
description: "Rows with the same final-state structure carry correlated fluctuations (0.99 between two tt~ rows), and the samples gate counts them as independent evidence."
area: validation
state: open
priority: medium
closes_when: "The next reference bundle draws each row at its own recorded iseed, or the samples gate's P_FLOOR comment and trial count treat the rows that share a stream as one."
blocked_by: []
opened: 2027-01-02
tags: [samples-gate, madevent, refdata, seeds, statistics]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: s2, resource: "../../sprints/v06-backlog-sweep/sessions/S2-report.md", title: "S2 report, Found 1"}
---
The seed is 21. Azimuth histograms of `ee_to_ttx` and `ee_to_ttx_smlimit` correlate at 0.99, and
`ee_to_wpwm` and `ee_to_wpwm_cw` at 0.96. The second W-pair row was read as confirming the first, and it
was the same draw. This matters whenever two rows fail together.
