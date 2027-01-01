---
type: Backlog Item
title: "The MadEvent extraction scripts read the integral of |w|, not the signed cross section"
description: "extract_sigma.py and madevent_seeds.sh take the first field of results.dat, the integral of |w|; the signed σ is the tenth. 0.11% apart on the two-jet row with an NLO set."
area: validation
state: open
priority: medium
closes_when: "Both scripts read the signed field, a test holds it on a results.dat where the two differ, and every banked leading-order reference made with an NLO density set is checked for the difference."
blocked_by: []
opened: 2027-01-01
tags: [madgraph, reference, pdf]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: r6, resource: "../../sprints/fxfx-drell-yan/sessions/R6-report.md", title: "fxfx-drell-yan R6 report, Found 6"}
---
extract_sigma.py and madevent_seeds.sh take the first field of results.dat, the integral of the modulus; the signed cross section is the tenth. They differ for a density set that goes negative: 0.11% on the two-jet Drell-Yan row with NNPDF30 NLO.

[R6](../../sprints/fxfx-drell-yan/sessions/R6-report.md) (Found 6). Harmless for the positive leading-order sets the banked
references use, so no committed number is known to be wrong; any reference made
with an NLO set through these scripts would be high.
