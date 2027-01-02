---
type: Design Decision
title: "P20: three refusals that rest on MadEvent's smin go, each with a MadGraph row"
description: "misset below 0, and two over-counts by ranked and per-PDG minima, were refused because MadEvent's smin was read as a cut on ŝ. On a proton run it is only the scale of a sampling map. K1 removes them."
decided: 2027-01-02
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: draft
tags: [sprint-p, cuts, tau, refusal, misset, madgraph]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Turns refusals into cross sections. To be built by K1.

**Question.** `refuse_misset_floor`, `refuse_rank_smin_overcount` and `refuse_smin_overcount` refuse a card on which MadEvent's `smin` exceeds what the cuts allow, because MadEvent was thought to drop the
ŝ between the two. T1 found that it does not. Keep them?

**Options.** Remove them (chosen). Keep them, as cards whose reference MadEvent samples thinly. Warn.

**Why.** The orchestrator read the source. On a proton run `genps.f` draws the energy variable from 0 to 1, `myamp.f:568-582` passes `smin/s` as the width of a map, and `transpole.f` leaves a draw below the
width where it is. So the region is sampled thinly and weighted correctly. A refusal that names a false reason keeps good cards out.
**The exception:** with MadGraph's `dressed` lepton beams, `smin/s` is the lower end of the draw (`genps.f:274`, `:297-298`) and does cut. vibegraph has no such beams.

**Evidence wanted.** One MadGraph row for each of the three, on a card where `smin` exceeds the cuts' own bound, five seeds a side. If a row disagrees, that refusal stays.

**What users notice.** Cards with `misset = -1`, the off value of old templates, and cards with such ranked or per-PDG minima run.

**To undo.** One commit each.
