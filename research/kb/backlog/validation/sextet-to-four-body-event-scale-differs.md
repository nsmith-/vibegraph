---
type: Backlog Item
title: "The event scale of a sextet decaying to two heavy fermions and two bosons differs from MadGraph's"
description: "p p > s6 > u zt u zt has a mean scale of 0.550 of the partonic energy here and 0.523 in MadEvent 3.7.1. CMS suu cards of that shape agree with MadGraph on their own PDF set."
area: validation
state: open
priority: medium
closes_when: "A replay of MadEvent's own events shows which clusterings differ and why, the scale agrees per event on the public toy, and card 114 agrees with its reference over five seeds or the remainder is explained."
blocked_by: []
opened: 2027-01-02
tags: [scales, clustering, sextet, suu, cms]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: d1, resource: "../../sprints/v06-backlog-sweep/sessions/D1-report.md", title: "D1 report, sprint P, 'The 38 CMS cards' and 'Found in the last part'"}
---
Toy `vibegraph_toy_diquark_UFO`, protons, the sextet at 6.5 TeV, PDF 247000. With the heavy fermions stitched as a decay chain the scale (0.387 against 0.386) and σ agree, so only the
unstitched shape is wrong. σ on the toy differs by 0.7% only (969.9 ± 2.9 against 977.0 ± 2.5 ab, 2 seeds). Card 114 moves by 24% when the scale is halved.

**The two CMS cards that first read 13% and 6.5% low did so because of the PDF set.** Those runs used 325300 in place of the cards' 325500. On 325500, five seeds each against the 2.9.18 surveys,
card 114 reads 0.958 ± 0.017 and card 555 reads 0.998 ± 0.006 (orchestrator, 2027-01-02). So the scale difference on the toy is real, and what it does to σ on these cards is at most a few per cent.
Place: `coupling/cluster`.

**MadGraph 3.7.1 on card 114** (orchestrator, allowed by the user, five seeds of 20 000 events each, 2027-01-02): 17.074 ± 0.019 zb stock, 16.890 ± 0.019 with `first-call-unpermuted-momenta.patch`, against
16.784 ± 0.043 here (the seeds spread by ± 0.07). So the survey on record, 17.52 ± 0.30, was high, the registered deviation is 1.1% on this card, and −0.6% is left, between 1.5 and 2.2 standard errors.

