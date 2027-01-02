---
type: Design Decision
title: "P18: the enumerate result record drops its per-diagram rows"
description: "With --output-ldjson, the result record of enumerate nested all of diagrams.json, 134 MB on a same-sign WW card. It keeps the totals, one row per subprocess and the file's path, inside schema 4."
decided: 2027-01-02
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: draft
tags: [sprint-p, ldjson, result-record, enumerate, memory]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Changes a format that users' tools read. **To be confirmed by the user.** Being built by E1.

**Question.** `enumerate --output-ldjson` repeats the whole summary file inside its one-line record. On card 703 the file is 327 MB and the
record is first built in memory. Write it in a stream, or make it small?

**Options.** Drop the rows per diagram and per configuration, and keep the totals, a row per subprocess with its counts, and `summary_path`
(chosen). Stream the full record. Leave it.

**Why.** It is [P1](P1-result-record-drops-channel-rows.md) again: the record's size should not grow with the card's diagrams, and a reader
that caps its input at 10 MiB, as the campaign's does, loses such a record whole. The rows are in `diagrams.json`, whose path is
in the record. The schema moves to 4 in this release anyway.

**Who reads it.** `gpdb` in `vibegraph-valdb` takes the counts from the log line, not from this record. Nothing in this repository was
found that reads the rows; E1 checks that again.

**What users notice.** A tool that read diagrams out of the record reads them from the file instead. `diagrams.json` does not change.

**To undo.** Revert E1's commit for the record, which is separate.

**Built** (E1, f952a79). On card 703 the record goes from 134 MB to 628 KB; 327 MB above is the indented `diagrams.json`, which is unchanged. Each set keeps `configuration_count` and `contact_count`, and the record
gains the totals `subprocesses` and `diagrams`. Three survey scripts in valdb read `diagram_list`, from the file and not from the record. To undo: revert that commit.
