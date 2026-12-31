---
type: Design Decision
title: "The reference setup: four massless flavours, no heavy-quark loops, anti-kT jets, Pythia 8"
description: "F2: every comparison with aMC@NLO in this sprint uses one physics setup both programs can run identically; R0 confirms or corrects it by running it."
decided: 2026-12-31
decided_by: claude-code/claude-fable-5-2
status: draft
tags: [nlo, fxfx, validation, reference, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-fable-5-2, at: 2026-12-31}
sources:
  - {id: r2, resource: "../../one-loop-engine/sessions/R2-report.md", title: "one-loop-engine R2: MadLoop without heavy-quark loops"}
  - {id: anomaly, resource: "../../../backlog/validation/one-loop-massless-b-axial-anomaly-undetected.md", title: "The axial anomaly with a massless b and no top"}
---
The manager's decision; unreviewed (`status: draft`), provisional until R0 has
run it.

**Decision.** Reference runs and vibegraph's runs for this sprint share:

- **Partons:** `g`, and `u d s c` with their antiquarks, all massless. No `b`
  in the proton or in jets.
- **Loops:** no `b` and no `t` in any loop, by the mechanism of
  [R2](../../one-loop-engine/sessions/R2-report.md); the strong coupling runs
  with four flavours and the PDF set is a four-flavour one, from the sets the
  repository already pins if one fits, else one more pinned set.
- **Leptons:** `e+ e-` with a window on the pair's mass around the `Z`, so the
  photon pole is cut away and no lepton cut touches a parton.
- **Jets:** anti-kT, `R = 0.4` at fixed order; the merging uses what FxFx
  prescribes (kT measures), which S3 reports.
- **Scales:** fixed at `m_Z` for the fixed-order rows; for the merged samples
  the FxFx scales, as the method defines them.
- **Shower:** Pythia 8, driven by one driver for both programs' event files,
  with the settings aMC@NLO writes for it; hadronisation and multiparton
  interactions off in the comparisons, so the jets compared are the shower's.

**Why.** The one-loop engine leaves out heavy-quark loops
([design](../../../pipeline/one-loop-engine-design.md)). A `Z` couples axially to
a closed quark loop, and that contribution cancels within a massless doublet:
with `u d s c` in the loops it is zero, with a massless `b` and no `t` it is
not and is not physical. Four flavours make both programs compute the same
well-defined thing. It is a setup for comparing codes, not a recommendation for
physics: a five-flavour run with the `(t, b)` loops needs
[massive loops](../../../backlog/feature/one-loop-massive-quark-loops-missing.md).

**What R0 must confirm.** That aMC@NLO runs this setup in fixed-order and in
event mode with `ickkw = 3`; what it costs; and that excluding the loops leaves
its renormalisation consistent with four-flavour running (the poles cancel in
its own check).
