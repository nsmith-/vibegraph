---
type: Backlog Item
title: "Ten signed-σ VBS cards were held at about 23 GB after finishing VEGAS, with no result written"
description: "In v040-1009-s1t, 10 of the 15 fixed-budget signed-σ cards logged vegas 50 of 50, then were held at 23.0–23.4 GB before writing σ: about 1250 core-hours lost. The phase is unmeasured."
area: performance
state: open
priority: high
closes_when: "The phase holding the peak on these cards after VEGAS (configurations, maxima scan or bank) is measured from an RSS series on v0.4.1 or later; the peak is cut, or bounded and recorded with a memory request that holds; one card (709 or 136) writes its σ on the batch pool."
blocked_by: []
opened: 2026-12-11
tags: [memory, vbs, campaign, maxima-scan, bank, cms]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-11}
sources:
  - {id: ssww, resource: "../../sprints/v06-backlog-sweep/sessions/E1-report.md", title: "The ssWW enumerate teardown OOM"}
  - {id: bank, resource: "bank-phase-sets-card-986-memory-peak.md", title: "Card 986's bank-phase peak"}
---
Reported by `vg-validator` from campaign `v040-1009-s1t` (v0.4.0, testmatch,
fixed budget, default 12000 MB request). Cards 703, 706, 707, 708, 709, 136,
726, 760, 761 and 764 each logged `vegas 50 of 50` as their last progress
event, then were held at 23.0–23.4 GB before writing a result. Holds are
explicit for 709, 136 and 726; for the other seven they are inferred from RSS.
The same ten stood at 15.8–17.0 GB when v0.3.0 killed them at 8 h.

The pool appears to hold a job at about twice its request (vg-batch, from 19
held events; not verified), so these cards really used about 23 GB.

What runs after VEGAS: the configurations phase, the maxima scan and the bank
phase. On card 986 before #324 the configurations phase reached 14.56 GiB, and
#324 cut it to 9.62 GiB ([bank](bank-phase-sets-card-986-memory-peak.md)), so
B3b may already cover these cards. v0.4.0 records no RSS series, so the phase
is not known.

Nine of the ten are rerunning on v0.4.1 (`v041-1009-s1g`, target 0.01, default
request) and 709 at fixed budget with 16000 MB (`v041-1009-s1f`). Both carry
10-minute RSS samples with the phase, which should answer the first clause.
For a survey, `--no-maxima-scan` (#303) removes the scan from the run.

709 on v0.4.1 (`v041-1009-s1f`, job 30d8fb5a, 16000 MB) never reached the
phases after VEGAS: RSS stayed flat (9.8 GB peak, 9.3 GB cgroup at iteration
49 of 50), then the effective-sample guard refused it after 35 412 s
([refusal](../validation/interference-only-vbs-card-refused-on-effective-sample.md)).
It answers neither clause, so the σ clause now rests on 136, which at about
1 h per iteration projects past the pool's 72 h wall.

**136 and 726 on v0.4.1** (`v041-1009-s1g`, target 0.01, default request): RSS
flat at 13.7 and 13.9 GB through iteration 65 of about 135, at about 50 min per
iteration, so neither reaches the post-VEGAS phases inside the 3-day testmatch
wall (removed at about iteration 80, no output). Card 728 (WZ T6Int) finished
in 61.4 h, flat at a 7.0 GB peak, with σ 0.937× MG (7.0%, pull −0.96). The σ
clause needs 136 (or 709) at a budget that ends inside the wall.
Both in fact finished at about 71 h, inside the wall, and were refused on the
effective sample (16.5 and 0.3 points), so neither wrote σ: the σ clause
cannot be met by 136 or 709 until that refusal is resolved
([refusal](../validation/interference-only-vbs-card-refused-on-effective-sample.md)).
