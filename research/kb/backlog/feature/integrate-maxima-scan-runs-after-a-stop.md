---
type: Backlog Item
title: "integrate runs the maxima scan after a stop request and cannot skip it, so 39 stopped batch jobs were killed before writing a result"
description: "After VEGAS, integrate scans stored maxima (the bank phase), costing about one more iteration. A stopped run still pays it. In the v0.3.0 rerun 39 jobs were killed in it with no output."
area: feature
state: open
priority: high
closes_when: "A stop request is honoured in the bank phase: the run writes its artifact and result line without the maxima scan, or the scan checks the stop between chunks. A flag skips or bounds the scan for runs that will not generate. A test with a stop requested before bank pins that the result line is written."
blocked_by: []
opened: 2026-12-07
tags: [batch, signals, stop, maxima, generate, cms, cost]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-07}
---
Found by `vg-validator` in the 8-hour rerun of the 134 v0.3.0 seed-1 timeouts
(campaign `v030-1009-s1d`, 2026-12-07). Diagnosed by `vg-batch` from its logs.
39 jobs returned nothing; they cost 1250 of the run's 2314 core-h.

The SIGTERM stop fired on these jobs, and `signals.rs` ended VEGAS at the
iteration boundary as designed. Then `integrate` went on:
- `configurations`, about 240 s;
- `bank`, which runs `scan_stored_maxima` (`vibegraph-cli/src/integrate.rs`) at
  the integration's per-channel budget. On job 204 that took 4303 s, about one
  more iteration.

The result line is printed only after `bank`, so the batch system's kill
landed in the scan. Job 202 finished its last iteration with about 3000 s
left. The batch proxy's margin (180 s + 1.5× an iteration) did not count the
scan. Its fix, batch-proxy PR 29 (180 s + 2.75× the longest iteration), is
outside this repository.

On this side:
- A stopped run should not start a scan whose cost is one iteration.
- A survey that never generates has no way to skip or shrink the scan.

`generate` already handles an artifact with no stored maxima (it scans
then), so skipping the scan loses only time. Fifteen of the 17 killed 0-jet
cards are also in
[sign-changing-interference-cannot-meet-relative-target](sign-changing-interference-cannot-meet-relative-target.md).
