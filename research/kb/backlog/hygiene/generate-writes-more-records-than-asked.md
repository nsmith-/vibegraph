---
type: Backlog Item
title: "generate --nevents N can write a few records more than N"
description: "An overweight draw is written as repeated records and the last draw's copies are all written, so a file asked for with 100 000 events has held 100 003; a check for exactly N trips."
area: hygiene
state: open
priority: low
closes_when: "The command's help and result say whether --nevents counts records or draws and the count written is reported; or the last draw is cut to the count asked for with its weight accounted."
blocked_by: []
opened: 2027-01-01
tags: [nlo, events, overweight, cli]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: r7, resource: "../../sprints/fxfx-drell-yan/sessions/R7-report.md", title: "fxfx-drell-yan R7 report"}
---
`vibegraph generate` keeps an event above the unweighting bound as repeated identical
records. The copies of the last draw are all written, so the file can hold a few
records more than `--nevents` (R7: 100 003 for 100 000; the manager's merged files:
100 012 over two files' worth). The files are sound and the comparison tool counts
draws, not records; only a consumer that checks for exactly N records is surprised.
