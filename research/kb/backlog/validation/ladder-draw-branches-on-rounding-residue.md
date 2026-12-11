---
type: Backlog Item
title: "A t-channel ladder's massless rung chooses its draw shape on a rounding residue, breaking weight–density reciprocity"
description: "In a three-rung ladder, b = m² − t_max reads 0 or −2.9e-11 against a ≈ 2.9e5, and t_pole_shapes picks the flat or pole draw on its sign; walk weight and 1/density disagree at 2101 of 4000 points."
area: validation
state: open
priority: high
closes_when: "A reciprocity census (walk weight against 1/density_at) runs over MapChoices channels of multi-rung processes (at least u u~ > g g g and p p > j j j); any channel that branches on a rounding residue gets a relative threshold or an analytic t_max for massless lines, with a test on the ill-conditioned geometry; σ is re-gated on ≥5 seeds where the map changes, or the census records no production channel is affected."
blocked_by: []
opened: 2026-12-11
tags: [phase-space, t-channel, multichannel, numerics, reciprocity]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-11}
sources:
  - {id: floor, resource: "../../phase-space/spacelike-floor.md", title: "The spacelike floor"}
---
Found by `vg-sprint-O-speed` while converting S3's lane tests (#336); it
predates S3. In `diagram_channel`'s test-local `ladder()`, the second rung's
massless spacelike line has `t_max = m²` up to rounding, so `b = m² − t_max`
reads 0 or −2.9e-11 against `a ≈ 2.9e5`. `t_pole_shapes` (`b > 0`) then picks
the flat or the pole-shaped draw on the residue's sign.

On the scalar path over 4000 points:
- one-ulp input nudges move the weight by more than 1e-9 at 2982 points, at
  worst by order one;
- the walk weight and `1/density_at` at the same point disagree at 2101
  points, by factors up to 1e5.

`density_is_reciprocal_weight` would catch this, but no test covers the
geometry; `a_three_rung_ladder_is_a_valid_map` still passes at 1e-9.

Not measured: whether `MapChoices` builds such ladders for real processes, and
whether σ moves. A weight that disagrees with its density biases the
multichannel combination wherever that channel's α is not zero, so this is a
physics question until the census says otherwise. Related:
[spacelike floor](../../phase-space/spacelike-floor.md).
