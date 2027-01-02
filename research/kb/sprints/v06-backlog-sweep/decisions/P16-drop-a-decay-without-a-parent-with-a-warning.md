---
type: Design Decision
title: "P16: a decay whose parent is not in the process above it is dropped, with a warning"
description: "MadGraph discards a decay that is not nested in parentheses under its parent, and runs the rest. vibegraph does the same and names the dropped decay and the form that keeps it."
decided: 2027-01-02
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: draft
tags: [sprint-p, decay-chains, proc-card, madgraph-parity]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: src, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/b7687064b9a013317ca164aa1395bc9c0e39ae1e/madgraph/core/diagram_generation.py#L1396-L1431", title: "MadGraph: decays without a particle in the core"}
---
Turns a refusal into a run. **To be confirmed by the user.** Being built by L4.

**Question.** `(R2p23* > t~ nuEM, t~ > w- b~, w- > lepM anuEM)` decays the W beside the top, not under it. vibegraph refuses it.

**Options.** Drop the decay with a warning (chosen). Keep the refusal. Decay the W in the top, which is what the author meant.

**Why.** MadGraph discards it, with a warning in its log. The CMS cross sections of such cards hold an undecayed W, and a
sample with the decay would not be theirs. The item itself asks for a warning if MadGraph drops. Read in the
source by the orchestrator, and measured by L4 on 23 cards.

**What users notice.** The card runs. The warning names the decay and the nested form that would keep it. It also comes
where the parent is only in the initial state, where MadGraph says nothing.

**To undo.** Revert L4's commit.
