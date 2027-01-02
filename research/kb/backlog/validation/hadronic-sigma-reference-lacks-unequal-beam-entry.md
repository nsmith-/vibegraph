---
type: Backlog Item
title: "hadronic_sigma_reference.json lacks the unequal-beam entry that its generator writes"
description: "gen_hadronic_sigma.sh writes default, mmll_60_120 and beams_6500_4000, and the manifest cites the file for pp_to_ll_beams_6500_4000, but the committed file holds only the first two."
area: validation
state: open
priority: low
closes_when: "The committed file holds the beams_6500_4000 entry from the banked run, or the entry leaves the generator and the citation leaves the manifest."
blocked_by: []
opened: 2027-01-02
tags: [validation, references, manifest]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
No gate fails, because the row's σ gate reads the seed record
`output/seeded_sigma/dy13_beams_6500_4000`. The manifest's `artifacts` list for the row still names a
file that holds nothing for it.

Found by sprint P's [G1](../../sprints/v06-backlog-sweep/sessions/G1-report.md).
