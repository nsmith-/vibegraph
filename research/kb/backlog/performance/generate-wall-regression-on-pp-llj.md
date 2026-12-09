---
type: Backlog Item
title: "generate on p p > l+ l- j uses its threads less well at v0.4.0: wall up 45% at equal CPU"
description: "20 000 events without reweighting: plain 3.55 → 5.16 s wall and v3 3.31 → 5.03 s from v0.2.1 to v0.4.0, at about equal CPU (6.76 → 6.99 s). The e+e− rows got faster in wall."
area: performance
state: open
priority: medium
closes_when: "The change that serialised generate on p p > l+ l- j is identified (by bisection, or by reading its threading), and wall at -j 4 returns to v0.2.1's or the item records why it cannot; CPU and wall are both reported."
blocked_by: []
opened: 2026-12-09
tags: [generate, threads, regression, proton, wall-time]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
Found by `vg-validator` in the README re-measure at v0.4.0 (2026-12-09), from
the no-reweighting `generate` run of `bench_reweight.py`. Same Ice Lake host,
same cards and seed, release assets.

| build | v0.2.1 wall | v0.4.0 wall | CPU |
|---|---|---|---|
| plain | 3.55 s | 5.16 s | 6.76 → 6.99 s |
| x86-64-v3 | 3.31 s | 5.03 s | |

The CPU is about equal, so the run is less parallel, not more expensive. Over
the same span the e+e− rows' `generate` wall fell. No diagnosis yet. One
candidate is a serial stage added to the proton path between v0.2.1 and
v0.4.0, such as the maxima scan, configurations, or per-event clustering run
outside the thread pool.

Related: [reweighting-lost-parallel-overlap](reweighting-lost-parallel-overlap.md),
which the M3 Max measured from the same tool's wall difference. These may be
one cause.
