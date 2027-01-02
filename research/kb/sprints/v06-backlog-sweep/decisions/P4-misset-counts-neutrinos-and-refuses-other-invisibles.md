---
type: Design Decision
title: "P4: misset counts neutrinos, as MadGraph does, and a final state with another invisible candidate stays refused"
description: "MadGraph 3.7.1 counts only |PDG| 12, 14 and 16 as missing ET and skips the cut without them. K1 implements that for Standard Model final states and refuses a dark-matter final state by name, because the CMS cards disagree with that rule by an unexplained factor."
decided: 2027-01-02
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: draft
tags: [sprint-p, cuts, misset, dark-matter, refusal]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: setcuts, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/b7687064b9a013317ca164aa1395bc9c0e39ae1e/Template/LO/SubProcesses/setcuts.f#L234-L237", title: "MadGraph setcuts.f: is_a_nu"}
  - {id: cuts, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/b7687064b9a013317ca164aa1395bc9c0e39ae1e/Template/LO/SubProcesses/cuts.f#L370", title: "MadGraph cuts.f: the cut is skipped without a neutrino"}
  - {id: item, resource: "../../../backlog/feature/misset-cut-unimplemented.md", title: "The item"}
---
Turns part of a refusal into a computed cut. **To be confirmed by the user.**

**Question.** The item asks for the neutrinos "and the model's invisible particles … as MadGraph
defines invisible". MadGraph 3.7.1 has no such definition: only neutrinos count, and a final
state without one is not cut at all. Yet on the bbDM_2HDMa cards, which set `misset = 150`,
a run with the cut off gave 2.7–454 times MadGraph's σ. Stock MadGraph would have ignored the
cut there too, unless those final states contain neutrinos. What should vibegraph do?

**Options.**
- **MadGraph's rule everywhere.** A dark-matter card would run with its `misset` ignored. That
  is the run the survey already found wrong by up to 454.
- **Count dark matter as invisible.** It is what the card's author meant, but no MadGraph
  version R2 read does it, so there is no reference for it.
- **MadGraph's rule, and a refusal where it is in doubt (chosen).** The cut is computed on the
  neutrinos. A subprocess without a neutrino is not cut, as in MadGraph. A final state
  with a neutral, colourless particle from outside the Standard Model is refused, and the
  message names the particle.

**Precedent.** What is not validated is refused by name and never runs with a silently different
meaning ([release scope](../../../pipeline/release-scope.md)). The choice is also the easiest to
undo.

**Evidence.** The orchestrator read both places in the pinned source. R2 ran MadGraph on
`u u~ > n1 n1 g` with `misset = 150` and the cut was never applied.

**What users notice.** Cards with neutrinos and a `misset` run. Dark-matter cards stay refused, with a
clearer message. When the cut is active and no subprocess has a neutrino, a warning says that it
does nothing.

**The item stays open.** Its seven cards are still refused. What would settle it: whether CMS
patches `cuts.f` or `setcuts.f` in those gridpacks, and what their final states are.
[The validator request](../validator-inputs.md) asks for both. R2 was refused access to
CMS's public card repository, and nobody looked for another way in.

**To undo.** The refusal is one check in its own commit. Removing it gives MadGraph's rule
everywhere.
