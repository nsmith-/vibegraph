---
type: Backlog Item
title: "A positive misset cut is refused as unimplemented"
description: "bbDM_2HDMa cards (7) set misset = 150; vibegraph refuses it, so the missing-ET-cut DM samples cannot run."
area: feature
state: open
priority: medium
closes_when: "misset is implemented as cuts.f's missing-ET cut (the vector sum of the neutrinos' and the model's invisible particles' pT, as MadGraph defines invisible), with σ on a bbDM card against MadGraph by the multi-seed criterion, and the 7 cards integrate."
blocked_by: []
opened: 2026-11-17
tags: [cuts, run-card, refusal, dark-matter, cms-gridpacks]
generated: {by: claude-code/claude-opus-5-5, at: 2026-11-17}
---
The CERN host's survey refused gridpacks 154, 155 and 870–874 (bbDM_2HDMa) for
`misset = 150`. Its driver reset the cut to 0 and read σ 2.7–454× MadGraph's,
so the refusal was correct.

Read how cuts.f decides which particles are invisible before implementing it.
For a BSM model that probably depends on the PDG code. A non-positive
`misset` is the "off" value and compiles to the default cuts; this item covers
real values.

**What 3.7.1 does (2027-01-02, sprint P's
[R2](../../sprints/v06-backlog-sweep/sessions/R2-report.md)).** It counts PDG 12, 14 and 16 and nothing
else, in every version read from 2.6.0 to 3.7.1. Stock MadGraph therefore cuts nothing on a bbDM event
without a neutrino, so this cut does not explain the 2.7–454×, unless CMS patches `setcuts.f`. That is
a question to the validator ([P4](../../sprints/v06-backlog-sweep/decisions/P4-misset-counts-neutrinos-and-refuses-other-invisibles.md)). Decisions and a
σ row for the neutrino rule are banked.
