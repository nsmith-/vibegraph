---
type: Backlog Item
title: "Sampling work for the merged two-jet part sits unmerged on a branch"
description: "X3's sector shares and rapidity draw for the matched integrand are on claude/fxfx-X3, gated without later merges; no gain in error at equal points is shown, and an H floor of 0.05 makes heavy points."
area: performance
state: open
priority: medium
closes_when: "The branch's sampling is rebased on main, shown to lower the error of the two-jet S and H parts at equal points over twenty seeds, and merged with its gates; or dropped with the measurement that says why."
blocked_by: []
opened: 2027-01-01
tags: [nlo, fxfx, sampling, heavy-tail, two-jets]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: x3, resource: "../../sprints/fxfx-drell-yan/sessions/X3-report.md", title: "fxfx-drell-yan X3 report"}
  - {id: k4, resource: "../../sprints/fxfx-drell-yan/sessions/K4-report.md", title: "fxfx-drell-yan K4 report"}
---
The fixed-order run draws sectors by their part of the variance and the emission's
rapidity by a trained map ([K4](../../sprints/fxfx-drell-yan/sessions/K4-report.md)); the
matched integrand draws the emitting leg evenly. X3 carried the shares and the draw
over on `claude/fxfx-X3` (code `454a2b92`, report `70201bb1`), gated there on a base
without the Born-level starting scale and with toy densities.

What is measured ([X3](../../sprints/fxfx-drell-yan/sessions/X3-report.md)): one seed's
wall time fell 5.7 times on a shared machine without loops, which is neither a cost
per point nor a gain in error; three seeds of the old code against the new give S
295.5 ± 3.1 against 297.5 ± 5.0 and H −65.6 ± 13.1 against −81.8 ± 5.8 (toy
densities), the same cross section and no decision on the scatter. X3 also found that
the heaviest H points are real emissions off a Born below the jet cut that are
evaluated with a probability as low as 0.05, and that channels of Borns with like
topology could share a grid (544 channels, many at the 512-point floor).

The merged two-jet part is the row this would serve: ten integrations scatter
between 410 and 453 pb with three at 410
([item](../validation/merged-two-jet-part-is-a-skewed-estimator.md)).
