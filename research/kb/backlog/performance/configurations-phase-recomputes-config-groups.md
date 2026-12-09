---
type: Backlog Item
title: "The configurations phase recomputes a group's config_groups once per channel member"
description: "integrate's configurations phase took about 240 s on campaign job 204 with no sampling in it. config_share::hadronic calls config_groups(g.diagrams()) inside the per-channel member loop."
area: performance
state: open
priority: medium
closes_when: "config_groups is computed once per group (or memoised), the configurations phase is timed before and after on a ≥5-jet card with the stage tool, and the artifact is byte-identical."
blocked_by: []
opened: 2026-12-09
tags: [integrate, configurations, multijet, cost, campaign]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
Found by `vg-sprint-O-blockers` in sprint O's B1 (#303). The finding is
from reading the code; nothing was measured. On job 204 of the v0.3.0 timeout
rerun the `configurations` phase took about 240 s. It does no sampling, and a
stop request does not end it.

In `vibegraph-lib/src/config_share.rs`, `hadronic` loops over each group's
channel members (`for id in pairs`). Inside that loop it calls
`config_groups(g.diagrams(), model)`. That is one recomputation per member
instead of one per group.

The phase's output (channel members and configuration shares) goes into the
artifact that `generate` reads, so it cannot be skipped on a stop the way the
maxima scan is.
