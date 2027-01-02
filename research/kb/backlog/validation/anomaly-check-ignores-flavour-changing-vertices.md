---
type: Backlog Item
title: "The anomaly check does not look at flavour-changing vertices"
description: "The check that a chosen set of quark loops leaves no uncancelled anomaly reads flavour-diagonal couplings only; with a CKM matrix a W vertex joins two flavours in one loop."
area: validation
state: open
priority: low
closes_when: "The anomaly check covers loops with flavour-changing vertices, or refuses by name a model and loop content for which it cannot decide, with a test on a model with a non-diagonal CKM matrix."
blocked_by: []
opened: 2027-01-02
tags: [one-loop, anomaly, ckm]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-02}
---
Found by the session that put massive quark lines into closed loops. Also from
its report: MadLoop's own `g g > g g` with heavy loops misses its scale dependence
by 5e-9, which bounds what that process can pin as a reference.
