---
type: Design Decision
title: "P10: every event file says which scan it used and how far weights exceeded it"
description: "generate adds one header line and two pairs in the closing comment, for unchanged command lines too. Event records do not change, but a byte comparison of whole files with an older version does."
decided: 2027-01-02
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: draft
tags: [sprint-p, lhef, generate, maxima, output]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: design, resource: "../../../events/production-maxima-scan.md", title: "M0: production maxima scan"}
---
Changes the comments of every event file. **To be confirmed by the user.**

**Question.** The item asks for the largest weight over its maximum and the most copies of one event in
`generate`'s result. Should the event file carry them too?

**Options.** In the result record only. In the file as well (chosen). In the file only after
`scan-maxima`.

**Why.** Shards are merged as files, and the result records are often gone by then. The largest ratio of a
merged sample is the maximum over its shards, and the scan's recipe and seed show whether two shards
used the same maxima. Writing it always means that a missing line can only mean an older version.

**Precedent.** The closing comment already carries the drawn, written and duplicate counts, for the same
reason.

**What users notice.** One more header line (`maxima share truncation 0.003 scan seed …`), and
`most_copies` and `largest_weight` at the end of the count line. No event record changes. A tool that
compares whole files with those of an older version sees a difference. The reader in this repository
looks the pairs up by name.

**To undo.** M1 keeps it in a commit of its own.
