---
type: Backlog Item
title: "On TT01j2lBSMRef, gluon-initial events' reweight ratios differ from MadGraph 2.9.18's by 1e-4 to 1e-2; qq̄ events agree to 1e-8"
description: "P4's gate 3 on CMS's card: qq̄ ratios match MG 2.9.18 to 1e-8, gg/qg differ by 1e-4–1e-2 (14.6% worst) already at ctG = 0. MG 2.9.18 and 3.7.1 agree on gg > t t~, so the cause is ours or post-2→2."
area: validation
state: open
priority: medium
closes_when: "The gg/qg difference is traced to a named cause (vibegraph's reading of the ctG-patched vertices, the decay chain, or the 1-jet classes) by a per-helicity or per-diagram comparison, and either fixed with gg/qg events agreeing as qq̄ does or recorded as a MadGraph defect; then the 4 ambiguous-b events are read."
blocked_by: []
opened: 2026-12-22
tags: [reweighting, smeft, ctg, cms, madgraph-parity, decay-chains]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-22}
sources:
  - {id: sprint, resource: "../../sprints/v041-campaign-blockers/sprint.md", title: "Sprint O record, P4"}
---
Found by `vg-sprint-O-physics` in P4's gate 3 (#349, merged without waiting
on it by the user's decision of 2026-12-22). Card: CMS's TT01j2lBSMRef
(tt̄ dilepton with decay chains, ctGpatched SMEFTsim, restrict_massless_2t),
2000 events, 354 hypotheses, MadGraph 2.9.18 with `change helicity False`,
measured by `vg-validator`.

- **qq̄ events** (0j and 1j) agree with MadGraph's weights to 1e-8.
- **Gluon-initial events** differ: median 5.5e-5 (0j gg), 2.5e-4 (1j gg),
  5.4e-4 (1j qg); worst 14.6%. No sign bias and no clear αs trend.
- **Already at ctG = 0:** all 121 hypotheses with ctG = 0 give one ratio
  per event (event 664: r = 0.99974533 at every one). So the sides disagree on
  \|M\|²(ctG = 0)/\|M\|²(card) for gluon-initial events.

**Ruled out:**
- The model: both sides read byte-identical UFO files.
- The helicity filter: MadGraph's is an exact-zero test after 20 calls.
- vibegraph's polynomial path: it agrees with direct evaluation at each point to 1e-9 on
  the repo's SMEFTsim with ctG freed (`vg-sprint-O-physics`).
- MadGraph's version: on `g g > t t~ NP<=1 SMHLOOP=0` at 800 GeV, 3 points, the
  patched UFO and the gridpack's card, MG 2.9.18 and 3.7.1 agree per helicity
  to 1.3e-15 at the card point and at ctG = 0 (`vg-validator`, 2026-12-22).
  R = \|M\|²(ctG = 0)/\|M\|²(card) is 0.827913810446, 0.846220709828 and
  0.864477700643 at the three points. The tables are on the validator host
  under `p4g3/bitexact/`.

**The patch is large:** at point 1, vibegraph on the *unpatched* SMEFTsim is
bit-exact with MadGraph at ctG = 0 (225.7239039866450). At the card, though,
its ctG part is 36.843 against MadGraph's 46.918 with the patched UFO, a
factor of 1.27 (`vg-sprint-O-physics`). The repo's `gg_to_ttx_ctg` oracle holds
vibegraph to MadGraph on the unpatched model, so the 27% is CMS's patch.
vibegraph ran the gate-3 events with the patched UFO, where the ctG part
differs only by about 1e-3, so it reads most of the patch. The check is
`cargo test -p vibegraph-lib --test standalone_jamps gg_to_ttx_ctg`, with the
table's UFO and card pointed at the patched model.

**vibegraph reads all of the patch** (`vg-validator`, 2026-12-22, on main
c91a7692). Pointed at the patched UFO and the gridpack's card,
`standalone_jamps gg_to_ttx_ctg` passes at the card point and at ctG = 0:
worst flow 4.6e-16, worst \|M\|² 9.4e-16. The patch changes only couplings.py
and parameters.py: `Gstrong = G` (from `norm_chromo_gs = True`) multiplies the
chromo-dipole couplings, which gain QCD order 1.

**Left:**
- **The αs fed to Gstrong per event:** MadGraph's reweighting takes the event's
  AQCDUP/SCALUP. The card's ctG part scales with G and G², so a different αs
  shifts r for every ctG = 0 hypothesis alike. The qq̄ agreement, which also
  carries the dipole, has to be explained under this hypothesis.
- **The top decays.**
- **The 1-jet gg/qg matrix elements.**

The 4 events of 2000 with a b from both the hard process and a top decay are
the only ones where P4's pairing share is not 1. Read them against MadGraph
once gluon-initial events agree.
