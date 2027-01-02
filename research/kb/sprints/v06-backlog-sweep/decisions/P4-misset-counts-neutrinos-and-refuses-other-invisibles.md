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
  - {id: item, resource: "../../../sprints/v06-backlog-sweep/sessions/K1-report.md", title: "The item"}
---
Turns part of a refusal into a computed cut. **The user's answer, 2027-01-02:** if CMS patches
MadGraph to count dark-matter particles, a run-card flag may allow it. See "The flag" below.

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

## The flag

**Does MadGraph have a list of particles to treat like neutrinos?** Not for its cuts. The pinned 3.7.1 tests the three
PDG codes line by line (`setcuts.f:235-237`), and no run-card entry adds to them. A list does exist in
MadWeight, a separate tool (`madgraph/madweight/particle_class.py:2-3`, `invisible_list`, with sneutrinos and
neutralinos). The cuts do not read it. Patching the cut is known practice: a user's note of 2019 on the
[SPRACE wiki](https://www.sprace.org.br/twiki/bin/view/Main/Brenoorzari) adds
`if (abs(idup(i,1,iproc)).eq.1000022) is_a_nu(i)=.true.` to `setcuts.f` after the neutrinos. Read from a search
result only. Whether CMS's bbDM gridpacks do this is fact 9 of the validator request.

**If they do,** K1 adds a run-card entry with the PDG codes to count beside the neutrinos:
- Absent, nothing changes: MadGraph's rule, and the refusal for a dark-matter final state, whose message names
  the entry.
- Present, the listed codes count as `is_a_nu` does, and the refusal no longer applies to them.
- The precedent is `identical_decay_pairing`: a run-card entry of our own, whose default is MadGraph's behaviour.
- The reference is MadGraph with that one line patched in, run here on a public model.

**They do** (2027-01-02). All seven gridpacks, on MadGraph 2.9.18, ship one `setcuts.f` whose only real change is a line that
marks PDG 52, the dark-matter particle, as `is_a_nu`. The orchestrator read the diff. So the user's condition is met, and **K1 builds
the entry.** It also explains the 2.7–454: stock MadGraph, like vibegraph with the cut off, cuts nothing on
these final states, because `cuts.f` skips the cut when the summed energy is zero. The gridpacks do cut.
