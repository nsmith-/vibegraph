---
type: Design Decision
title: "P12: two rows of the samples gate read the W angle against its exact distribution"
description: "The angular columns of ee_to_wpwm and ee_to_wpwm_cw are compared with a committed quadrature of MadGraph's |M|² instead of the banked MadEvent events, which are a p = 0.003 draw. The pass threshold does not change, and both cells gate again."
decided: 2027-01-02
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: draft
tags: [sprint-p, samples-gate, validation, madevent, reference]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: s2, resource: "../sessions/S2-report.md", title: "S2 report"}
---
Changes what a gate compares with. Nothing changes for users. **To be confirmed by the user,** whose
ruling of 2026-11-22 made these two cells informational until the cause was known.

**Question.** vibegraph's W angle failed against MadGraph's banked sample on 15 of 20 seeds. The cause is
the banked sample. What should the gate read?

**Options.**
- **The exact distribution (chosen).** The process has one angle at fixed beams, so MadGraph's own |M|²
  integrated over it gives the distribution and σ without an event generator. A committed table of 34 kB.
- **A new, larger MadEvent sample.** It needs a new reference bundle and a release, and is a random draw
  again.
- **Leave the cells informational.** A real error in the shape would then pass.

**Evidence.** S2's, and the orchestrator's own, which shares no code with it:

| check | result |
|---|---|
| σ from a textbook amplitude written for this check | 7.196023 pb, against 7.196024 in the table |
| its angular distribution | every quantile within 3e-6 of the table |
| the 10 000 banked events against the table | KS D 0.0180, p 3.0e-3 (and 5.0e-3 for the second row, drawn from the same random stream) |
| samples drawn from the table itself, against the bank | 15.8 of 20 read below 0.05 on average |

So a perfect generator would have failed as vibegraph did.

**Is this loosening a test?** No. The threshold `P_FLOOR` is the same, the cells go from informational to
gating, and a new χ² on 2 million events per seed rejects a 2% tilt that the old comparison could not see.
What is lost is a comparison with MadEvent's *events* for the angle on these rows. Spins, beams and scales
are still read from them.

**To undo.** Revert the merge of `sprint-p/S2`. The two cells are then informational again.
