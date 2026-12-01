---
type: Backlog Item
title: "Hadronic points evaluate every flavour group's matrix element, where MadGraph7 draws one flavour from a PDF prior"
description: "shared_scale_sum evaluates all flavour groups per point (64 on p p > l+ l- l+ l- j j QCD=0); MG7 draws one flavour per point from a PDF-luminosity prior and evaluates one matrix-element row."
area: performance
state: open
priority: medium
closes_when: "A hadronic run can draw one flavour group per point from a luminosity prior, with weights from the mixture density over (point, group). σ gates pass and a ≥5-seed sweep is within the multi-seed criterion. Cost × variance against the per-group sum is recorded on a ≥20-group row and a ≤4-group row over ≥10 seeds (20+ on the deciding pair), and the draw is adopted where it wins or the rejection is recorded."
blocked_by: []
opened: 2026-11-30
tags: [performance, flavour-groups, sampling, pdf, madgraph7-comparison]
generated: {by: claude-code/claude-opus-5-5, at: 2026-11-30}
sources:
  - {id: mg7-prior, resource: "https://github.com/MadGraphTeam/MadGraph7/blob/7fedffe/madspace/src/phasespace/integrand.cpp#L889-L1000", title: "madspace integrand: PDF prior for adaptive flavour sampling"}
  - {id: mlm-item, resource: "mlm-every-group-matrix-element-evaluated-per-point.md", title: "The MLM special case"}
  - {id: channel-set, resource: "../../phase-space/channel-set.md", title: "Channels merged by map identity"}
---
`ProtonIntegrand::shared_scale_sum` (`proton.rs`) reads the two PDF rows once
per point, then calls `group_term` for every flavour group, so the matrix-element
cost grows with the group count. Grids are already shared exactly across groups
by map identity ([channel-set](../../phase-space/channel-set.md)). The matched
case is a separate item, because its configuration draw needs AMP2:
[mlm-every-group-matrix-element-evaluated-per-point](mlm-every-group-matrix-element-evaluated-per-point.md).
A one-term draw built there should be reusable here.

**The observation (unattributed).** `p p > l+ l- l+ l- j j QCD=0` at 13 TeV has
180 subprocesses, 64 flavour groups and 37,620 (group, configuration) pairs on
3,192 maps. The α-survey took 130 s for 6 × 40k points, about 0.54 ms per point
of wall time on 4 vCPUs. MG7 v0.4.0's VEGAS survey of the same process on the
same host took 19 µs per point. The two matrix elements differ (MG7 runs generic
C++ at AVX-512 width), so the gap is not all flavour summing. Profiling the
`group_term` share first is part of this item.

**MG7's design.** madspace evaluates one flavour row per point. It draws the row
from a prior equal to the product of the beam PDFs × each flavour's constant
factors, masked to the flavours active in the sampled channel's diagrams. The
draw can then adapt, by a discrete VEGAS-like table or MadNIS flavour levels.
The prior deliberately leaves out the matrix element.

**Constraints here.**
- **Unbiasedness.** The weight must divide by the mixture density over (point,
  group): Σ_j α_j g_j(x) p_j(group | x), not the sampled channel's p alone, and
  p_j must be positive wherever a group in channel j contributes.
- **Determinism.** The draw takes its own RNG substream, so `-j` does not move
  the artifact's bytes.
- **Per-member records.** The per-member σ split and event-time group selection
  must still work from the drawn term.

The net effect is cost × variance, not cost alone: the discrete draw adds the
variance that the per-group sum avoids.

**What S2 covers (#241).** The one-group draw already runs for dynamical scale
choice −1 runs whose scale is clustered in a drawn configuration, through
`draws_configuration()`. Its prior is the calibrated shared-scale luminosity
c_g·L_g with a 5% defensive share. This item is the remaining fixed-order case:
the non-clustering `shared_scale_sum` and the closed-form scale choices.
