---
type: Backlog Item
title: "39 batch jobs were hard-killed at 8 h with no output: the stop on SIGTERM did not land"
description: "In the v0.3.0 timeout rerun, 39 of 134 jobs reached the 8 h limit in VEGAS and returned nothing, using 1250 of 2314 core-h. The deadline stop did not fire before the kill."
area: feature
state: open
priority: high
closes_when: "For one killed card, it is measured whether SIGTERM reached the process and how long its current iteration was. If the signal arrived, a stop request ends the run and writes a partial result within a bound independent of iteration length (checked between chunks, not only at iteration end), pinned by a test. If it did not, the harness-side cause is recorded."
blocked_by: []
opened: 2026-12-07
tags: [batch, signals, stop, cms, cost]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-07}
---
Found by `vg-validator` in the 8-hour rerun of the 134 v0.3.0 seed-1 timeouts
(campaign `v030-1009-s1d`, 2026-12-07). Six jobs did stop at the deadline,
at 1.1–3.0% relative error. The other 39 were killed inside VEGAS with no
result line:

| jet bin | killed |
|---|---|
| 0 jets | 17 |
| 4+ jets | 22 |

The 39 cost 1250 core-h and returned nothing. Killed cards with progress in
the log usually sat within a few percent of MadGraph (card 31 at 1.004, 63 at
1.012), so a partial result would have been useful.

`integrate` takes the first SIGTERM as a stop request (`vibegraph-cli/src/signals.rs`),
but the stop is acted on at an iteration boundary. One iteration on these cards
can outlast the batch system's grace before SIGKILL. The validator has also
reported it to `vg-batch`, so the signal's delivery is unconfirmed.

Iteration length does not separate killed from stopped jobs. Stopped card 41
ran about 4 min per iteration. It logged the stop 9.2 min before the limit and
finished 1.7 min later; card 253 did the same. Killed card 992 ran 148
iterations at about 3 min each, so it should have stopped had SIGTERM arrived.
That points to the harness, but job stdout was not stored and the batch API
shows no signal events, so it is not confirmed. Killed card 202 ran about
50 min per iteration, which no grace window covers. Fifteen of
the 17 killed 0-jet cards are the sign-changing interference cards in
[sign-changing-interference-cannot-meet-relative-target](sign-changing-interference-cannot-meet-relative-target.md).
