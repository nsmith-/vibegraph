---
type: Design Decision
title: "P9: generate never refuses a run over its largest weight"
description: "A limit on weight over maximum measures the size of the job and removes exactly the jobs that hold rare weights, which biases the merged sample. generate reports the two numbers and writes copies."
decided: 2027-01-02
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: draft
tags: [sprint-p, unweighting, maxima, generate, refusal]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: design, resource: "../../../events/production-maxima-scan.md", title: "M0: production maxima scan"}
---
Answers the question the item leaves open. Nothing changes for users. **To be confirmed by the user.**

**Question.** Should `generate` be able to refuse a run, rather than write copies, above some weight over
its maximum?

**Options.** Never, and report the numbers (chosen). Refuse above a default. An option that is off by
default.

**Why never.**
- The largest weight grows with the number of events. On M0's Drell–Yan grid it passes 5 times the
  maximum in 5% of jobs of 1000 events and in 93% of jobs of 100 000.
- A refused job is one that met a rare large weight. Refusing above 3 loses 19% of the 1000-event jobs
  and halves the region above 4. The refusal creates the bias it is meant to prevent.

**The item's premise does not hold.** It says that jobs with maxima of their own under-count rare large
weights once merged. An event of weight w is drawn with probability min(1, w/M) and written
max(1, w/M) times on average, so w/M in either case, whatever the job's maximum M is. M0 measured
agreement on three grids. The orchestrator checked it independently with a toy of 2 million
events a case: the share of a heavy tail is 0.1053(3) and 0.1054(2) with a scan per job, 0.1052(3)
and 0.1056(2) with a shared one, and 0.1056 in truth. It falls, to 0.098 and 0.103, only when each event is
counted once. So a deficit seen in practice points at a step that **drops the copies**.

**Precedent.** MadGraph cuts the weight, logs it and goes on ([unweighting](../../../events/unweighting.md)).

**What it cannot see.** A region that neither the grid nor the scan ever samples.

**To undo.** Nothing to revert. A limit could be added later as an option.
