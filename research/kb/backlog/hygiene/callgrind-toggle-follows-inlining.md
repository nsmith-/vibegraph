---
type: Backlog Item
title: "Callgrind cost runs collect by symbol pattern, which follows inlining and can miscount a build by 7×"
description: "per_point_census.sh and sprint N's cost gates collect with --toggle-collect on a function pattern. In C4 (ii-a) that counted 7× more on the head than on main for identical work."
area: hygiene
state: open
priority: medium
closes_when: "The cost protocol measures from full collection, reading a named function's inclusive Ir, or a collection boundary that inlining cannot move (e.g. a #[inline(never)] marker or client requests). per_point_census.sh uses it. A check shows the same work counting the same on two builds with different inlining."
blocked_by: []
opened: 2026-12-08
tags: [callgrind, cost-gate, measurement, census]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-08}
---
Found by `vg-sprint-N-core` in sprint N's C4 (ii-a) (PR 287). Collected with
`--toggle-collect='*adapt_blocks_iteration*'`, the head's N = 1 run counted 7×
the Ir of main's for identical work. Which symbols carry the pattern depends on
what the compiler inlines, so the collected region moves between builds.

Core re-measured with full collection, reading the inclusive Ir of
`adapt_blocks_iteration_in_waves`, and those are the numbers PR 287 reports.

`scripts/per_point_census.sh` collects with `--toggle-collect='*value_in_channel*'`,
and so did sprint N's P-step cost gates. Their row tables compared builds
that differ in inlining, so a row's change can include a shift of the
collection boundary. Function-level inclusive counts read from a full
collection don't have this problem.

Reading a frame by substring is fragile too. `vg-sprint-N-chain` found in C4 (ii-c) that `callgrind_annotate | grep -m1 adapt_blocks_iteration_in_waves` first matched a rayon `join_context` line whose generic arguments contain the name, and on one row matched nothing. Name the frame by `file:function` from the summary table, e.g. `vegas.rs:vibegraph::vegas::adapt_blocks_iteration_in_waves::<…>`.
