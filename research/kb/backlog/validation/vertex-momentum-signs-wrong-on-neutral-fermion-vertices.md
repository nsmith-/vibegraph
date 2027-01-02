---
type: Backlog Item
title: "Neutral fermion vertices that read a momentum have wrong signs against MadGraph"
description: "An FFV or FFS vertex that reads a fermion's momentum is right in some graphs and wrong in others, and a derivative pseudoscalar coupling has the opposite sign in every graph, all at real coefficients."
area: validation
state: open
priority: high
closes_when: "A committed toy with one structure per coupling order agrees with MadGraph 3.7.1 per graph and helicity on neutral and charged vertices, in every rooting, or the structure is refused by name; and a public model with such a vertex has one agreeing row."
blocked_by: []
opened: 2027-01-02
tags: [amplitudes, lorentz, rooting, sign, silent, bsm, alp]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Measured by sprint P's session A1 on a toy model against MadGraph, as ratios per graph to a plain coupling in
the same row (the orchestrator has not re-run them yet):

| structure | result |
|---|---|
| `P(3,1)*ProjP(2,1)` on a neutral vector | +1 in the graph with one fermion off shell, −1 in the other |
| other structures with a fermion's momentum | some have a wrong modulus too |
| `P(-1,3)*Gamma(-1,2,-2)*Gamma5(-2,1)` on a neutral scalar, the derivative coupling of an axion-like particle | −1 in every graph |
| a single-chirality chain of two gammas on a neutral vertex | looks wrong, not separated yet |

The third row leaves |M|² right where every graph has the same number of such vertices. Its
interference with any other graph has the wrong sign. Nothing warns the user.

Causes read in the code: `LorentzEvalTree::swap_legs` relabels `P`; the momentum stored with a ket runs out
of the vertex; and no term carries the sign of a boson's momentum beside a single
gamma on a neutral vertex. The charged case is
[its own item](../../sprints/v06-backlog-sweep/decisions/P22-charged-vertices-follow-madgraphs-reading.md).

**Reach, from A1's census** of 312 models of the CMS store and those of the MadGraph checkout. A neutral
vertex that reads a fermion's momentum is in `Branon_UFO`, `SM_Composite_Top_Ops_UFO` and `VBFDM_D6a`. The
derivative scalar coupling is only in `SMEFTatNLO`, on vertices with a Goldstone leg, which unitary gauge
does not reach. The SM, SMEFTsim and dim6top have neither. 42 archives above 12 MB were not scanned.
