---
type: Design Decision
title: "P8: a scan-maxima command stores one scan, and generate reads it by default"
description: "A new subcommand scans an existing grid once, at truncation 0 and share*16 unless told otherwise, and every generate job reads the result. Grid format 31. Command lines on grids it never touched keep their events."
decided: 2027-01-02
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: draft
tags: [sprint-p, unweighting, maxima, artifact, generate]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: design, resource: "../../../events/production-maxima-scan.md", title: "M0: production maxima scan"}
---
Adds a command and moves the grid format to 31. **To be confirmed by the user.**

**Question.** How is a strict maxima scan requested, stored and picked up
(`stored-maxima-scan-chosen-once`)?

**The choices,** argued in [the design](../../../events/production-maxima-scan.md):

| Question | Chosen | Not chosen |
|---|---|---|
| where | a subcommand, `scan-maxima ARTIFACT -o OUT` | an `integrate` option, which would have to refuse some thirty others |
| how many scans | one in an artifact; another recipe is another file | a list, where two jobs of a production could read different maxima |
| defaults | truncation 0, `share*16` | today's recipe, which would store what is there already |
| what `generate` uses | each setting from its flag, else from a chosen scan, else today's default | always today's default, with a flag to opt in |
| a flag that contradicts a chosen scan | scan as asked, with a warning | a refusal, although the sample would be correct |
| writing | a new file, or in place with `--force`; always by an atomic rename | in place by default |

**Precedent.** New behaviour is opt-in and the default keeps today's numbers: only an artifact that
somebody ran the command on behaves differently. `inspect` is the precedent for a command that takes
a grid. Trailing optional fields are how the format has grown before
([artifact versioning](../../../pipeline/artifact-format-versioning.md)).

**What users notice.** At the new command's defaults, copies fall to 0.018–0.098% of a file, from
0.35–0.75%, for 3.4 to 4.2 times the trials (three grids, M0's measurement). Version 0.5.0 refuses
format 31 files by number, and older files are still read.

**What it does not do.** It does not end copies. With a tail this heavy the largest weight is not found
by a finite scan. It also mends no bias between jobs, because there is none
([P9](P9-no-refusal-above-a-weight-threshold.md)).

**To undo.** Revert M1's command. The format field can stay, always absent.
