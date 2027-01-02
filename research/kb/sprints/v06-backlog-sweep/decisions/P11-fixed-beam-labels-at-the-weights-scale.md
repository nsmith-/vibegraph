---
type: Design Decision
title: "P11: a fixed-beam event's labels are drawn at the scale its weight used"
description: "With the clustering scale, FixedBeamIntegrand drew helicity, colour flow and subprocess at another scale than the weight. Fixing it moves labels on about 0.5% of events of some mixed-order cards; cross sections, momenta and weights stay."
decided: 2027-01-02
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: draft
tags: [sprint-p, generate, fixed-beam, event-labels, scale]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: x1, resource: "https://github.com/nsmith-/vibegraph/tree/sprint-p/X1", title: "X1's branch and report"}
---
Changes event files of unchanged cards at the same seed. **To be confirmed by the user.**

**Question.** A point's scale is clustered in a configuration drawn for it. The weight, `SCALUP` and
`AQCDUP` used that one. `select_event` used the configuration of the sampling channel instead. Should
the labels follow the weight?

**Options.**
- **Yes, for everyone (chosen).**
- **An option that keeps the old labels.** It would keep a defect available. Nothing needs it.
- **Change only the reweighting audit.** The audit was right to refuse: the recorded coupling and the
  selected |M|² did not belong together.

**Precedent.** Proton beams already store the scales with the event and read them back. A plain defect
in this crate's own code is fixed, not offered as an option.

**Evidence, from X1.** On five cards the reweighter's |M|² equals the integrand's at the drawn
configuration bit for bit, on every event. At the same grid and seed, 20 000 events each:

| card | what moves |
|---|---|
| `g g > z u u~` (one power of αs) | nothing, the file is identical |
| `u u~ > u u~ g QED=2 QCD=3` | nothing, the file is identical |
| `u u~ > d d~ g QED=2 QCD=3` | `SPINUP` on 97 events, `ICOLUP` on 31; σ, weights, momenta, `SCALUP` and `AQCDUP` are identical |

**What users notice.** Reweighting works on fixed-beam cards with a clustered scale, where it refused
the file. Labels can move on mixed-order fixed-beam cards. The largest shift X1 found in a helicity's
share was 0.32% of that share. Proton beams, fixed scales and the other dynamical scales are not
affected.

**To undo.** Revert 94f48e51. The audit's new message is separate, in a1c52607.
