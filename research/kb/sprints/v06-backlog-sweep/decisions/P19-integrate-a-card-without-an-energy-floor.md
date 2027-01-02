---
type: Design Decision
title: "P19: a card whose cuts give no lower bound on ŝ integrates where its diagrams show σ finite"
description: "p p > vl vl~ without cuts was refused as divergent, which is false. It is now drawn from 1e-4 of the lightest mass in its propagators. A card that is not shown finite stays refused, with the reason."
decided: 2027-01-02
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: draft
tags: [sprint-p, cuts, tau, refusal, neutrinos, mlm]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Turns part of a refusal into a cross section. Built by T1 (a9bd37e0, ec896067).

**Question.** With massless final legs and no cut, ŝ reaches 0. Every such card was refused with "the cross section diverges". For a Z to neutrinos it does
not. Which cards may run, and from where is ŝ drawn?

**Options.**
- **Integrate where a power count over the diagrams shows σ finite (chosen).** Every propagator is massive and the partonic cross section falls at least as fast as ŝ, after
  two powers taken off for each power of α_s. The draw starts at 1e-4 of the lightest propagator mass, collider energy or upper cut.
- Integrate every such card from a small floor, as MadGraph does. A photon exchange then gives a number set by the floor.
- A map from ŝ = 0. It would read the PDFs at any x.
- Keep the refusal, with a correct message.

**Why.** What is not shown stays refused by name ([release scope](../../../pipeline/release-scope.md)), and MadGraph agrees on the cards that run.

**Evidence.** Five seeds a side: `znunu_nocut` 8592.7(3.9) against 8586.5(2.1) pb; `znunu_0j1j_mlm` 111.615(48) against 111.40(15) pb. What the floor leaves out of the first was
integrated: 2.5e-7 of σ. Tests compare the count with the matrix element at two energies. They cannot see a class of diagrams that no test lists.

**Part of it: a phase space that no point can pass** (an MLM card whose `htjmin` removes the 0-jet line) leaves the sum with a warning, where it has no floor. Elsewhere it is still sampled at
zero, so cards that integrate today do not move.

**What users notice.** Z to neutrinos runs without cuts and says where the draw starts. `p p > e+ e-` without cuts stays refused, and the message names the photon. `enumerate` with a run
card whose cuts remove every line is refused, as `integrate` refuses it.

**To undo.** Revert ec896067 and a9bd37e0 in that order, with the σ rows `znunu_*`.
