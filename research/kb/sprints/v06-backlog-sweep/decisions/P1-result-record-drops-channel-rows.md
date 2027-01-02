---
type: Design Decision
title: "P1: the integrate result record drops its per-configuration and per-channel rows"
description: "ldjson schema 4 replaces the configurations and channels arrays by counts and moves three per-iteration channel vectors to the debug log, so the record's size no longer grows with the card."
decided: 2027-01-01
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: draft
tags: [sprint-p, ldjson, result-record, output, schema]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-01}
sources:
  - {id: item, resource: "../../../backlog/feature/result-record-embeds-every-configuration.md", title: "The item: a 10 MiB cap cut the record of cards 51, 14 and 204"}
  - {id: modes, resource: "../../../tooling/cli-output-modes.md", title: "CLI output modes"}
---
Changes a file format that users' tools read. **To be confirmed by the user.**

**Question.** The item names the `configurations` array (62 080 rows on card 51).
M2 found that `channels` and three vectors in each `iterations` entry also grow
with the card, up to 11 421 channels. Do they go too?

**Options.**
- **A (chosen).** `configurations` and `channels` become `configuration_count` and
  `channel_count`. `channel_points`, `channel_accepted` and `channel_floors` move to a
  debug log line per iteration. The rows stay in the artifact and in
  `inspect --ranking`.
- **B.** Only `configurations` goes. Fewer readers change, and the record still
  grows with the channel count.

**Why A.** The item closes on a size "bounded independently of the configuration
count", and the channel count follows it. The schema moves once in this sprint, so
choosing A later would cost a second version.

**Precedent.** None for removing fields. The item itself allows moving rows to the
artifact or to `inspect`.

**Evidence.** Readers were searched for in this repository and on every branch of
`vibegraph-valdb`: `gpdb/parse.py` uses `len(result["channels"])` and one diagnosis
script reads a channel's σ. The size measurement is M2's to add.

**What users notice.** A reader of schema 3 accepts version 4, and reads
`channel_count` in place of the array's length. `gpdb` needs that change before a
campaign uses v0.6. σ, error, multiplicities and the stop fields do not change.

**To undo.** Revert M2's commit for the channel arrays, which is separate from the
one for `configurations`. That gives B, still at version 4.
