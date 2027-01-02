---
type: Design Decision
title: "P22: charged vertices take the coupling and structure MadGraph binds, and results of some models change"
description: "A charged vertex used its own coupling in place of its Hermitian partner's. The fix changes cross sections in 2HDM, MSSM, NMSSM and similar models, refuses vertices without a partner, and warns about one-way models."
decided: 2027-01-02
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: draft
tags: [sprint-p, ufo, coupling, hermitian, 2hdm, mssm, refusal, release-notes]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: a1, resource: "../sessions/A1-report.md", title: "A1 report"}
---
Corrects numbers that users have. **To be confirmed by the user,** who decided on 2027-01-02 that it ships in v0.6 and not in a patch release.

**What was wrong.** A vertex whose particles are not their own antiparticle set was evaluated with its own coupling. MadGraph reads the legs the other way and so uses the partner's. The two agree for the imaginary
couplings of most vertices, and differ for real and complex ones. Three errors in the signs of vertex momenta came with it.

| MSSM default card, 1500 GeV | before | after | MadGraph 3.7.1 |
|---|---|---|---|
| `b b~ > w+ h-` (fb) | 713.64(10) | 17.422(5) | 17.434(5) |
| `b b~ > x1+ x2-` (fb) | 9.363(3) | 6.817(2) | 6.814(2) |

The first is wrong in every release, the second since v0.2.3. 27 public models have such a vertex between bosons, and 23 have such a Yukawa vertex. Standard Model results do not move.

**Choices made with it.**
- **A charged vertex without a partner is refused by name when a process uses it.** It gave a number before. Options were to keep the number, or to guess the partner. Public models concerned: X53, `MonoTops_UFO`, `RPVMSSM_UFO` and
  `Vector_Triplet_free_Width`.
- **A model that writes a vertex in one direction only gets a warning.** MadGraph has its graphs in the other direction. A refusal would stop models whose processes do not meet it.
- **An old grid with a wrong coupling is refused, by a check that existed.** Each grid stores |M|² at probe points, and `generate` and `scan-maxima` compare them at 1e-10. Tried on two MSSM grids from before the fix: both commands
  refuse them by name and ask to integrate again. Grids of unaffected processes stay usable, format 24 and later. Old event samples carry no mark, so the release notes say it.

**Contacts of four fermions** came second, by the same rule: [what changed](../sessions/A1-report.md#contacts-of-four-fermions). SMEFTsim's charged scalar and tensor
operators together were off by −7.6% or +8.4% in σ from v0.2.3 to v0.5.1. dim6top's tensor contacts are refused, before and after ([item](../../../backlog/feature/dim6top-tensor-contacts-refused.md)).

**On models of the CMS store** (MadGraph 3.7.1, 2027-01-02), nine processes agree per helicity and colour flow: SMEFTsim U35 with a complex CKM element, `SM_Composite_Top_Ops_UFO`, whose neutral vertices read the top's momentum, and
`2HDM_UFO`. On the last one `b b~ > w+ h-` at 1500 GeV and the model's default card read 40.845(25) pb before; it reads 1.3590(8) now, and MadGraph gives 1.357(1).

**To undo.** The fix is not meant to be undone. The refusal (75652a73) and the warning (1d0286b9) are commits of their own.
