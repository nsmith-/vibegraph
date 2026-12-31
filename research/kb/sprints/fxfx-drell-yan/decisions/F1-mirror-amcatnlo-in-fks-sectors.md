---
type: Design Decision
title: "The matched mode mirrors aMC@NLO sector by sector: FKS subtraction and its Pythia 8 counterterms"
description: "F1: NLO events are built in FKS sectors with aMC@NLO's own Monte Carlo counterterms, so each piece has a point-by-point oracle; the dipole implementation stays as the independent fixed-order check."
decided: 2026-12-31
decided_by: claude-code/claude-fable-5-2
status: draft
tags: [nlo, fks, matching, mc-at-nlo, scope, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-fable-5-2, at: 2026-12-31}
sources:
  - {id: d1, resource: "../../nlo-fixed-order/decisions/D1-catani-seymour-massless-dipoles.md", title: "D1: Catani–Seymour dipoles for fixed order"}
  - {id: fks, resource: "https://arxiv.org/abs/0908.4272", title: "Frederix, Frixione, Maltoni, Stelzer: Automation of NLO computations in QCD: the FKS subtraction"}
  - {id: amc, resource: "https://arxiv.org/abs/1405.0301", title: "Alwall et al.: MadGraph5_aMC@NLO"}
  - {id: fxfx, resource: "https://arxiv.org/abs/1209.6215", title: "Frederix, Frixione: Merging meets matching in MC@NLO"}
---
The manager's decision; unreviewed (`status: draft`), and provisional until the
surveys S1 to S3 report. The user's goal names the method ("FxFx matched"); it
does not say how the NLO events underneath are organised.

**Decision.** Events at NLO are generated in **FKS sectors**, with the
subtraction, the Monte Carlo counterterms for Pythia 8, the shower scale and the
FxFx weights taken from MadGraph5_aMC@NLO as the pinned tree implements them and
its papers describe them. The Catani–Seymour implementation of
[D1](../../nlo-fixed-order/decisions/D1-catani-seymour-massless-dipoles.md) is
not extended to partons in the final state at proton beams; it stays, and is the
independent check of the FKS cross sections wherever both run.

**Why not match on top of the dipoles.**

- *An event needs one Born configuration.* An S event carries the Born
  kinematics and a weight `B + V + ∫(MC − subtraction)`. A dipole's
  counterterm lives on its own mapped Born, a different one per dipole at a
  given real point, so `R − ΣD` is not a statement about any one Born. FKS
  partitions the real matrix element so that each sector has one map.
- *FxFx is defined through MC@NLO.* Its weights act on the event and
  counter-event kinematics of the FKS construction.
- *The oracles.* With the same sectors, map and counterterms, the Monte Carlo
  counterterm, the shower scale and the FxFx weights are functions of a
  phase-space point that MadGraph can be made to print. A matching built on
  dipoles and Pythia's kernels would be a new derivation with no reference
  below the level of showered distributions, where a bug and a difference of
  higher order look alike. AGENTS.md asks for the finest linear oracle first.
- *The cost* is a second subtraction scheme in the library. What it reuses:
  the tree amplitudes with colour and spin correlations, the virtual providers
  and their conventions, the PDFs and the proton integrand. What is new: the
  sector functions, the FKS maps, local and integrated counterterms, and the
  degenerate collinear remnants.

**What is not decided here.** Whether the Born under a Monte Carlo counterterm
is the FKS-mapped one or the shower's own projection, how the soft region is
damped, and how much of aMC@NLO's phase-space sampling is copied: S1 and S2
read the source and the designs follow them.

**Consequences.** The backlog item on final-state partons at proton beams
closes through FKS, not through sampling maps for dipoles, and its
`closes_when` is rewritten at close-out. Fixed-order results exist in two
schemes; a disagreement between them where both run is a defect in one.
