---
type: Backlog Item
title: "Defects found in MadGraph5_aMC@NLO at the pin have not been reported upstream"
description: "The reference sessions of the FxFx sprint found about ten defects or hazards in MadGraph 3.7.1 by reading and by runs. Reporting them is an outward action for the owner to decide."
area: hygiene
state: needs-user
priority: low
closes_when: "The owner decides for each whether to report it; each is reported or recorded as not to be."
blocked_by: []
opened: 2027-01-01
tags: [madgraph, upstream]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: r6, resource: "../../sprints/fxfx-drell-yan/sessions/R6-report.md", title: "fxfx-drell-yan R6 report"}
  - {id: r8, resource: "../../sprints/fxfx-drell-yan/sessions/R8-report.md", title: "fxfx-drell-yan R8 report"}
  - {id: r7, resource: "../../sprints/fxfx-drell-yan/sessions/R7-report.md", title: "fxfx-drell-yan R7 report"}
  - {id: r2, resource: "../../sprints/fxfx-drell-yan/sessions/R2-report.md", title: "fxfx-drell-yan R2 report"}
  - {id: s2, resource: "../../sprints/fxfx-drell-yan/sessions/S2-report.md", title: "fxfx-drell-yan S2 report"}
  - {id: m1, resource: "../../sprints/fxfx-drell-yan/sessions/M1-report.md", title: "fxfx-drell-yan M1 report"}
  - {id: x1, resource: "../../sprints/fxfx-drell-yan/sessions/X1-report.md", title: "fxfx-drell-yan X1 report"}
  - {id: s3, resource: "../../sprints/fxfx-drell-yan/sessions/S3-report.md", title: "fxfx-drell-yan S3 report"}
  - {id: r3, resource: "../../sprints/fxfx-drell-yan/sessions/R3-report.md", title: "fxfx-drell-yan R3 report"}
---
Each with the session that has the evidence:

- MINT weights iterations by 1/error, biasing totals low at loose accuracy ([R6](../../sprints/fxfx-drell-yan/sessions/R6-report.md), [R8](../../sprints/fxfx-drell-yan/sessions/R8-report.md)).
- Event files write points above the unweighting bound with unit weight and no
  warning: 0.1%, 2.6% and 8.7% of the modulus with 0, 1 and 2 jets ([R7](../../sprints/fxfx-drell-yan/sessions/R7-report.md), [R8](../../sprints/fxfx-drell-yan/sessions/R8-report.md)).
- `assign_emsca_and_flow_statistical` leaves `jpartner` from an earlier call where
  no counterterm survives ([R2](../../sprints/fxfx-drell-yan/sessions/R2-report.md)); `isspecial` is indexed by the position in
  the partner's list ([S2](../../sprints/fxfx-drell-yan/sessions/S2-report.md), [M1](../../sprints/fxfx-drell-yan/sessions/M1-report.md)); `add_wgt` is called without `orders` ([S2](../../sprints/fxfx-drell-yan/sessions/S2-report.md)).
- FxFx clustering: a tie decided by round-off, and a scale `√|t + m²|` ([X1](../../sprints/fxfx-drell-yan/sessions/X1-report.md));
  vibegraph reproduces both to agree with the pin.
- The automatic `njmax` is one too high; `write_born_fks` prints a debug line ([S3](../../sprints/fxfx-drell-yan/sessions/S3-report.md)).
- `sChan_order` draws at random which invariant is generated first, so the
  integration variables do not fix the point ([R3](../../sprints/fxfx-drell-yan/sessions/R3-report.md)).
- A failed parallel compile job hangs the pool without printing the error ([R3](../../sprints/fxfx-drell-yan/sessions/R3-report.md)).
- With `nn23lo1` and `ickkw = 3` the two-loop coupling is NaN below 0.7 GeV and a
  channel loops in the integrator ([R3](../../sprints/fxfx-drell-yan/sessions/R3-report.md)).
