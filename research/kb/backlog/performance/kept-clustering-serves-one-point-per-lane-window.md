---
type: Backlog Item
title: "At --lanes 4, the kept proposal clustering serves only each window's last point"
description: "drawn_terms runs every point's draw_group before any term_at, and the single KeptClustering slot holds only the last; #328's proposal reuse is mostly lost at N > 1."
area: performance
state: open
priority: medium
closes_when: "The kept clustering is held per window point and taken by that point's term at N > 1, with grids byte-identical at --lanes 1 and 4, clusterings per point at --lanes 4 measured before and after (split by reuse path) on llj_mlm and ttx_decay_chain_dyn, and VEGAS ns/eval at --lanes 4 re-measured."
blocked_by: []
opened: 2026-12-11
tags: [clustering, scales, lanes, proton, cost]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-11}
---
Found by `vg-sprint-O-speed` while building S2. #328 keeps the group
proposal's cluster history (`KeptClustering`, keyed by channel and momenta
bits) for a drawn term with the same inputs. At `--lanes 4`, `drawn_terms`
draws every passing point's group (where the proposal clusters and keeps)
before any point's `term_at`, so the one slot ends holding the window's last
point and the other points' terms re-cluster.

The M3 timed #328 at −8.4% on llj_mlm at `--lanes 1` and −6.5% at `--lanes 4`.
The lanes-4 gain is presumably the second-`setclscales` reuse inside `term_at`,
which this ordering does not touch; the per-path split at `--lanes 4` has not
been counted. The fix is one kept entry per window point, indexed by passing
point.
