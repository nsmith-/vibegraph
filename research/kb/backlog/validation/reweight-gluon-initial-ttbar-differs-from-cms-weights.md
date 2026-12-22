---
type: Backlog Item
title: "On TT01j2lBSMRef, gluon-initial reweight ratios differ from MadGraph 2.9.18's through its t-channel top width; the 4 ambiguous-b events remain to read"
description: "Cause found: MG's rw_me keeps Γt on t-channel tops that MadEvent and vibegraph zero (1e-15 match once zeroed). Left: read the 4 ambiguous-b events, where the two sides compute different ratios."
area: validation
state: open
priority: medium
closes_when: "On each ambiguous-b event (344, 456, 1149, 1476; at least 344), MG width-zeroed at the recorded assignment equals vibegraph's |M_p|² for that pairing, and the observed mg/vg − 1 is reproduced by the product of the pairing-share, other-pairing and width factors."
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

**Cause, found 2026-12-22** (`vg-validator`, user-approved runs):
- **MadGraph's generation zeroes the width:** a fresh 2.9.18 generation from the gridpack's proc card zeroes
  Γt on every top propagator whose momentum contains exactly one incoming leg,
  in `output madevent`.
- **Its reweighting keeps it:** `output standalone`, which `rw_me` is built
  from, keeps it.
- **vibegraph matches the generation:** it follows MadEvent. With those calls
  zeroed, MG matches vibegraph to 1e-15 on the full decay chain, and at event
  1246 (`g g > t t~ g`) to the 11-digit precision of the dumped momenta.
- **The width accounts for the observed difference:** MG's width-on/zeroed
  ratio predicts event 1246's observed difference to 6e-8.

The defect is recorded in
[madgraph-reweight-defects-undrafted](madgraph-reweight-defects-undrafted.md).
vibegraph's ratio is the consistent one, and no option copies `rw_me`.

**Left: the 4 ambiguous-b events** (344, 456, 1149, 1476, 1-based). On these
the two sides compute different quantities by design:
- **MadGraph** takes the recorded assignment's \|M_rec(θ′)\|²/\|M_rec(θ)\|², with its width defect.
- **vibegraph** takes [\|M(θ′)\|²/\|M(θ)\|²]·[F(θ′)/F(θ)] over every pairing,
  coherently, with interference.

So a comparison of weights cannot settle them. Two identities can:
- **(i)** MG width-zeroed at the recorded assignment equals vibegraph's \|M_p\|²
  for that pairing.
- **(ii)** The observed mg/vg − 1 equals the product of three factors computed
  independently:
  - F(θ′)/F(θ);
  - R(θ′)/R(θ), where R = \|M\|²/\|M_rec\|²;
  - Wt(θ)/Wt(θ′), MG's width-on/zeroed factor.

On 344 the width alone predicts −4.88e-4 against an observed +1.213e-2, so the
pairing part must supply about +1.26e-2. The reading of these events is
[reweight-mg29-recorded-pairing-mode](../feature/reweight-mg29-recorded-pairing-mode.md)'s
question too.
