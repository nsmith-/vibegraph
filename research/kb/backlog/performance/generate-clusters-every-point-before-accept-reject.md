---
type: Backlog Item
title: "generate computes the exact clustered scale on every drawn point, though most are rejected"
description: "Unweighting needs the weight before accept/reject, so clustered rows cluster every drawn point. A first accept/reject on a cheap weight times a bound would cluster only the candidates."
area: performance
state: open
priority: medium
closes_when: "A two-stage accept/reject in generate clusters only first-stage candidates, the event sample equals the one-stage sample in distribution (σ, efficiency and overweight fraction compared over ≥5 seeds on a clustered row), and the per-event cost is measured; or a measurement records why not."
blocked_by: []
opened: 2026-12-09
tags: [generate, unweighting, clustering, scales, cost]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
Raised by the user on 2026-12-09, with
[vegas-adaptation-pays-for-exact-clustered-scales](vegas-adaptation-pays-for-exact-clustered-scales.md).
The [accept/reject loop](../../events/unweighting.md) accepts a point with
probability min(1, w/w_max_j), so every drawn point needs its full weight. On a
clustered row that includes the clustering and the scale-dependent αs and PDFs.
At typical efficiencies most drawn points are rejected.

**The scheme.**
1. Compute a cheap weight w_c, for example at a stand-in scale.
2. Accept on min(1, B·w_c / w_max_j), with B a bound on w/w_c.
3. Cluster only these candidates. Accept again on w / (B·w_c).

It is exact when B bounds w/w_c. Otherwise a point exceeds the bound, and the
event carries the excess as an overweight, the way the truncated w_max already
does.

**To measure.**
- The distribution of w/w_c on the clustered rows, which sets B and the
  overweight fraction.
- The share of generate's per-point time in clustering, scales and PDFs.

Where the clustering also decides the MLM veto, w_c needs the veto's
pass/fail, or B must cover it.
