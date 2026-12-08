---
type: Backlog Item
title: "The e+e− configuration-draw route evaluates each point's matrix element alone, so ee_uuxg gains nothing from lanes"
description: "FixedBeamIntegrand's path for alpha_s-dependent cards that draw a configuration gathers the whole point through the scalar body; ee_uuxg's lane ratio is about 1 at every N."
area: performance
state: open
priority: low
closes_when: "FixedBeamIntegrand's configuration-draw route evaluates the matrix element and AMP2 on lane packs (bucketed by what each point needs, as the proton route does), bitwise per lane against scalar, with N = 1 bytes unchanged and ee_uuxg's lane-ratio measured."
blocked_by: []
opened: 2026-12-08
tags: [lanes, simd, fixed-beam, e+e-, configuration-draw]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-08}
---
Found by `vg-sprint-N-chain` in sprint N's C4 (ii-c) (PR 292). In the route its
stage table calls path G, each live lane's value runs through the scalar body:
configuration draw, scales, αs, Σ S·|M|², split. ee_uuxg is the only banked
e+e− row with no lane gain. Its callgrind Ir at N = 4 against main N = 1 is
+0.3%; ee_mumu and ud_sde_strategy_2 are −40%.

The template is the proton route's per-group buckets from C4 (ii-b) (PR 293):
draw per point in point order, evaluate the matrix element on packs, and
finish the scalar remainder per point in point order.
