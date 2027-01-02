---
type: Backlog Item
title: "The helicity filter keeps combinations whose interference is only rounding"
description: "In u u~ > u u~ QCD^2==2 six helicity combinations survive against MadGraph's two, which moves a colour flow's share of JAMP2 from 0.637 to 0.682. Cross sections do not move and no event is affected today."
area: validation
state: open
priority: low
closes_when: "On the banked uux_to_uux_qcd2 table the filter keeps MadGraph's two combinations and the JAMP2 shares agree, with no unsigned row losing a combination; or the signed-selection refusal in generate is lifted only together with this."
blocked_by: []
opened: 2027-01-02
tags: [helicity, interference, squared-orders, color-flow, tolerance]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: g2, resource: "../../sprints/v06-backlog-sweep/sessions/G2-report.md", title: "G2 report, Found"}
---
`HEL_PRUNE_REL = 1e-24` (`vibegraph-lib/src/helas/eval/compile.rs`) was chosen for `|M|²`, whose
cancellation residue is the square of a rounding error. An interference's residue is linear, about 1e-17
of the sum here. MadGraph's threshold is 1e-8. `generate` refuses a signed selection, so no event carries
a wrong flow, but lifting that refusal would expose it. Pinned in
`vanishing_interference_known_to_survive_the_filter`.
