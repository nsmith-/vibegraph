---
type: Backlog Item
title: "The event scale of a sextet decaying to two heavy fermions and two bosons differs from MadGraph's"
description: "p p > s6 > u zt u zt has a mean scale of 0.550 of the partonic energy here and 0.523 in MadEvent 3.7.1. Two CMS suu cards of that shape read 13% and 6.5% low. The link between the two is not shown."
area: validation
state: open
priority: high
closes_when: "A replay of MadEvent's own events shows which clusterings differ and why, the scale agrees per event on the public toy, and cards 114 and 555 agree with a MadGraph reference on their own PDF set or the remainder is explained."
blocked_by: []
opened: 2027-01-02
tags: [scales, clustering, sextet, suu, cms]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: d1, resource: "../../sprints/v06-backlog-sweep/sessions/D1-report.md", title: "D1 report, sprint P, 'The 38 CMS cards' and 'Found in the last part'"}
---
Toy `vibegraph_toy_diquark_UFO`, protons, the sextet at 6.5 TeV, PDF 247000. With the heavy fermions stitched as a decay chain the scale (0.387 against 0.386) and σ agree, so only the
unstitched shape is wrong. σ on the toy differs by 0.7% only (969.9 ± 2.9 against 977.0 ± 2.5 ab, 2 seeds). Card 114 moves by 24% when the scale is halved.

The two card readings are one seed each, against 2.9.18 surveys, and with PDF 325300 in place of the cards' 325500. Place: `coupling/cluster`.
