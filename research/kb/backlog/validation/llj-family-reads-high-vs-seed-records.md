---
type: Backlog Item
title: The ℓℓj-family rows all read about +0.2% high against their seed records
description: pp_to_llj, llj_dyn, llj_fixed, uux/ddx_to_epemg and the MLM rows read +0.15–0.23% against MadEvent seed records with 0.07–0.22% errors, flat in budget and across scale choices.
area: validation
state: blocked
priority: medium
closes_when: The +0.2% is attributed (vibegraph physics, reference, or statistics) using the M3 uux/ddx_to_epemg 20 + 20 seed ladder, and either fixed or recorded with its cause.
blocked_by: []
opened: 2026-10-20
tags: [sigma-gate, llj, drell-yan, seed-sweep, refdata]
generated: {by: claude-code/claude-opus-5-5, at: 2026-10-20}
---
Waits on the user's M3 banking batch: the 20 + 20 seed ladder on
`uux_to_epemg`/`ddx_to_epemg` requested in the comment on PR #42.

Readings on tree `340683c` against the refdata-10 seed records:
`pp_to_llj` +0.20%, `pp_to_llj_dyn` +0.21% (80 seeds), `pp_to_llj_fixed`
+0.23% (80), `uux_to_epemg` +0.19% / +0.23% (1× / 4×), `ddx_to_epemg`
+0.21% / +0.15%, `pp_to_llj_mlm` +0.23%, `pp_to_llj_xqcut_only` +0.19%.
The ladders are flat, so it is not budget, and it appears under both fixed
and dynamical scales. Read the M3 ladder against this list.

Detail: [V1 report, Found 2](../../sprints/sigma-calibration-rerecord/sessions/V1-report.md).

Sprint K evidence (K-C2, 2026-11-18): the DY1j single-leg `ptj` 70–100 card
reads +0.166% against MadGraph 3.5.7 (pull 3.0 by seed spread), and the
rank-cut form equals the single-leg form on both sides, so the DY1j rank-cut
offsets of +0.20–0.28% are this family's offset, not the rank cut
([K-C2 report](../../sprints/v022-smeft-and-refusals/sessions/K-C2-report.md)).

**Evidence that part of the offset is the reference's** (fxfx-drell-yan
[R6](../../sprints/fxfx-drell-yan/sessions/R6-report.md), Found 7, another density
set, other cuts and MadGraph 3.7.1): for `p p > e+ e- j` MadEvent at 10 000
events, as the seed records are made, gives 224.62 ± 0.08 pb over 40 seeds, and
224.88 ± 0.06 with a refine at 0.0007; aMC@NLO by points gives 224.93 ± 0.09 and
vibegraph 224.80 ± 0.07. So the 10 000-event records read about 0.11% low there.
The test on this item's own card is a tight refine with `NNPDF23_lo_as_0130_qed`.
