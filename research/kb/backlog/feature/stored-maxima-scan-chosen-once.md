---
type: Backlog Item
title: A strict maxima scan cannot be run once and stored for every production job
description: "integrate stores maxima only at 0.003 truncation and the default budget; a stricter scan reruns per generate job, so merged jobs unweight against different maxima and under-count rare large weights."
area: feature
state: open
priority: high
closes_when: "A command scans an existing grid at a chosen --max-truncation (0 included) and --scan-points (share*K included) and stores the result in the artifact with its settings and expected acceptance; generate reads it by default; generate's result reports its largest weight over the maximum and its most copies of one event; the refuse-above-a-threshold question is decided."
blocked_by: []
opened: 2026-12-30
tags: [unweighting, maxima, generate, production, gridpack, user-request]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-30}
sources:
  - {id: code, resource: "https://github.com/nsmith-/vibegraph/blob/6a2d868e/vibegraph-lib/src/generate.rs#L990-L1033", title: "stored_maxima_mismatch: when generate rescans"}
---
Requested by `vg-simshop`. The user filed it at high priority on 2026-12-30.

**What happens now.** `integrate` stores one scan in the artifact
(`StoredMaxima`): the default `--scan-points` budget at `--max-truncation`
0.003. `generate` reads it only when the run asks for exactly that budget and
truncation. Anything stricter, such as truncation 0 or a `share*K` budget
("never stored by `integrate`, so it always scans"), rescans in every
`generate` job.

**Why that matters in production.** Each job then finds its own maximum. When
equal-weight jobs are merged, a rare large weight raises only the maximum of
the job that drew it, so merged samples under-count those weights. The
maximum has to be fixed once, for all jobs. The user would like overweight
events handled by plain unweighting against the largest weight, sampling more
until the count is reached, rather than by copies.

The user's tt + 0/1 jet SMEFTsim sample (v0.5.0, quota strategy) had 2.8% copies
in 10 000 events, against 0.4–0.7% in the documented benchmarks at 0.003.

**Asked for:**
1. **A scan that writes into an existing grid,** at a chosen `--max-truncation`
   (0 included) and `--scan-points` (`share*K` included), without integrating
   again. `generate` then uses the stored maxima unless told otherwise.
2. **A record of the scan:** its settings, plus the summed maximum or the
   expected acceptance, so the cost in trials is visible before a production.
3. **Reporting in `generate`:** it still writes copies for any weight above the
   stored maxima, and its result gains two numbers: the largest weight relative
   to its maximum, and the largest number of copies of one event.

**Open, for the design:**
- whether `generate` should be able to refuse a run, rather than write copies,
  above some weight-over-maximum. The session proposes or argues against it,
  with measured copy rates;
- a new subcommand or an `integrate` option;
- whether an artifact holds one stored scan or several, and how `generate`
  picks between them;
- how the gridpack passes the choice through. `vg-batch` has a separate request
  to pass `--max-truncation` and `--max-scale` through.
