---
type: Backlog Item
title: "The validation report does not show a run's NLO K factor"
description: "A cell takes one kind of σ pair, so the nlo_* rows show LO and NLO; K is gated by the test and written into the nlo cell file, but the report prints the manifest's note instead."
area: validation
state: open
priority: low
closes_when: "report.md shows the K measured in the current run, with its reference and pull, for every nlo_* row."
blocked_by: []
opened: 2026-12-31
tags: [nlo, validation-report]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: m2, resource: "../../sprints/nlo-fixed-order/sessions/M2-report.md", title: "nlo-fixed-order M2 report, Manifest"}
---
`validate_nlo_amcatnlo` enforces K, so a wrong one fails the suite. A reader of the
report, though, sees the K recorded in `validation/manifest.toml` when the row was
added, not the one just measured ([M2](../../sprints/nlo-fixed-order/sessions/M2-report.md)).
