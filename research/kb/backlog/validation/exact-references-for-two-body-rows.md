---
type: Backlog Item
title: "Fixed-beam 2 → 2 rows could take their angle and cross section from a quadrature"
description: "The two W-pair rows now read an exact angle. Their sigma references are still MadEvent's, 0.2% off, and other fixed-beam 2 → 2 rows still read one banked draw."
area: validation
state: open
priority: low
closes_when: "The integrals cells of ee_to_wpwm and ee_to_wpwm_cw read the quadrature (7.196024 and 7.286727 pb) with tolerances sized to it, and each other fixed-beam 2 → 2 samples row reads an exact angle or has a stated reason not to."
blocked_by: []
opened: 2027-01-02
tags: [samples-gate, sigma, reference, tolerance]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: s2, resource: "../../sprints/v06-backlog-sweep/sessions/S2-report.md", title: "S2 report, Found 2 and 3"}
---
`validation/madgraph/gen_w_pair_angle.py` is the generator to extend. The tolerances today, up to 0.03 and
0.008, cover the offset of MadEvent's own number. The azimuth is uniform at unpolarized beams, so it could
take an exact reference on every row.
