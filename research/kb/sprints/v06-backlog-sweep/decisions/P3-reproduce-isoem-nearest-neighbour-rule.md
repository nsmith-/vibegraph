---
type: Design Decision
title: "P3: photon isolation from leptons reproduces MadGraph's off-by-one"
description: "With isoEM = T, MadGraph rejects an event as soon as a charged lepton or another photon is inside R0gamma, whatever its pT. K1 reproduces that, in one named place, instead of applying the Frixione formula the run card describes."
decided: 2027-01-02
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: stable
tags: [sprint-p, cuts, photon, isolation, madgraph, defects]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: cuts, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/b7687064b9a013317ca164aa1395bc9c0e39ae1e/Template/LO/SubProcesses/cuts.f#L1174-L1207", title: "MadGraph cuts.f: isolation from electromagnetic energy"}
  - {id: policy, resource: "../../../validation/madgraph-defect-policy.md", title: "Policy for MadGraph defects"}
---
Sets the meaning of a cut that is refused today, so no present number moves.
**Confirmed by the user, 2027-01-02:** reproduce it, and write a defect report for upstream.

**Question.** `cuts.f` sorts the photons and leptons by distance from the photon under
test. The photon itself comes first, at distance 0. The sum of pT skips it (`do i=2,nem`),
but the comparison with the limit does not (`do i=1,nin`, reading `isorted(i)`). So the
nearest neighbour's pT is compared with the limit at distance 0, which is 0. Any charged
lepton or other photon inside `R0gamma` rejects the event. Should vibegraph do the same?
Isolation from jets has no such slip.

**Options.**
- **Reproduce it (chosen).**
- **Apply the documented formula.** It accepts events that MadGraph rejects, so σ
  would be higher than MadGraph's on these cards.
- **Refuse `isoEM = T`.** It would refuse cards that set `ptgmin` and leave `isoEM` at its
  default, cards 425 and 427 among them.

**Precedent.** The [defect policy](../../../validation/madgraph-defect-policy.md), which the user
verified: a failure in MadGraph's code is reproduced by default, with a comment that names it
at the site. A deviation needs a case that reproducing is impractical, and here it is one
comparison. The sprint plan's shorter line, "explained and recorded, not emulated", says
otherwise. The policy is the reviewed text, so it wins.

**Evidence.** R2 found it. The orchestrator read the lines above in the pinned 3.7.1 source and
agrees. R2's accept and reject tables, made with MadGraph's own `cuts.f`, hold the real
behaviour, and K1 must match them. R2 reads the same code in 2.6.0, 2.9.0 and 2.9.27 (not
re-checked).

**What users notice.** Cards with `ptgmin > 0` run and agree with MadGraph. With `isoEM = T` the
isolation from leptons and photons is stricter than the run card's comments describe.

**Where the two rules differ.** With a charged lepton inside the cone, or with a second photon there
and `epsgamma` above 1. Below that, two photons cannot both pass the documented formula either: each
pT would have to be at most `epsgamma·f` times the other, with f < 1 inside the cone. So on cards 425
and 427, which have two photons, the slip changes nothing if they keep `epsgamma = 1` and have no
charged lepton. The cards were not available here to check that. R2's table separates the rules at
103 points with a lepton and 20 with a second photon.

**K1 also** adds the defect to [MadGraph defects](../../../validation/madgraph-defects.md) and
writes the upstream report with a reproducer that runs without vibegraph. Filing it is the user's.

**To undo.** K1 puts the rule in one function and one commit. Reverting that commit gives the
documented formula. R2's rows with a lepton or photon inside the cone then become a registered
deviation.
