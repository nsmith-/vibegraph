---
type: Backlog Item
title: "A decay chain whose diagrams carry a Majorana fermion or an FNV vertex is refused, even when the stitched line is a boson"
description: "38 CMS gridpack cards (HNL, TypeIII, LQ S3, suu, VLQ to tau tau) are refused at enumerate: chain.rs refuses any glued diagram that violates fermion flow, whatever line is stitched."
area: feature
state: open
priority: high
closes_when: "A decay chain whose stitched propagators are all bosons enumerates when its core or decays carry a Majorana fermion. Its per-diagram, per-helicity amplitudes are checked against MadGraph on one HNL chain card. Chains that stitch a fermion line stay refused unless that case is validated too. The 38 cards below then run through gpdb, with a 5-seed σ on one card per family."
blocked_by: []
opened: 2026-11-24
tags: [majorana, fnv, decay-chain, cms, hnl, refusal]
generated: {by: claude-code/claude-opus-5-5, at: 2026-11-24}
---
`diagrams::chain` glues each core diagram to each decay diagram. It refuses as
soon as the glued diagram `violates_fermion_flow` (`chain.rs`, about line 509):

> in u d~ > e+ N1, a decay-chain diagram carries a Majorana fermion or a
> fermion-number-violating vertex; its lines are oriented per core and per
> decay, and orienting a line across the stitched propagator is not validated
> against MadGraph

The test is coarse. It fires whenever a Majorana appears anywhere in the glued
graph. But the stated risk is orienting a fermion line *across* the stitched
propagator. In the HNL cards that propagator is the W. No fermion line crosses
it, and the Majorana `N1` sits entirely inside the decay `w > l hnl`, as an
external leg.

Found by the sprint L validator on PR 11's head ba190428, once the param-card
ruling let the HNL cards bind. All seven `SM_HeavyN_Gen3Mass_NLO` gridpack cards
(84, 85, 438–442) are decay chains: `generate p p > w, (w > l hnl)`, plus
`w j` and `w j j`. Enumerate refuses all of them in 0.1 s. The param card now
binds on the real model, with 6 YUKAWA and 4 CKMBLOCK entries warned and
ignored. The Majorana chain refusal is these cards' remaining blocker.

Narrowing the refusal to chains that stitch a fermion line is the smaller
step. Each glued graph's fermion flow is then fixed by its core and its decays
separately. It still needs the bit-exact check against MadGraph before it is
trusted (`research/kb/validation/bit-exact-amplitude-debugging.md`).

## Also refused: PR 2's 31 target cards

On main 631cdbca, with PR 2's Majorana support merged, all 31 of the cards PR 2
was aimed at are refused here too, each in under 0.1 s:
- TypeIII `tr+ tr0`: 112, 113, 539–543.
- LQ S3m43: 100, 101, 478–482.
- suu: 114, 115, 551–555.
- VLQ `bp`/`tp` to `ta+ ta-`: 498–507.

Every one is a decay-chain card. PR 2 validates Majorana and FNV amplitudes on
undecayed processes (L-M1), so none of its campaign targets runs yet. With the
HNL cards that makes 38 cards. Each family's stitched lines must be checked: a
family that stitches only bosons is covered by the narrower step above, and one
that stitches a fermion needs the full orientation check.

**State after sprint P's [D1](../../sprints/v06-backlog-sweep/sessions/D1-report.md) (2027-01-02).** Chains
that stitch a boson, a Dirac fermion or a Majorana run, and agree with MadGraph per graph and helicity on 21
toy rows and with MadEvent's cross section on two MSSM chains. Two clauses are open. The heavy-neutral-lepton rows
need a session or a person allowed to run that model in MadGraph. The 38 cards are private. Commands for both
are in the report.

**Sprint P's D1 (2027-01-02):** the refusal is lifted for boson and fermion stitches, validated per graph, flow and helicity on toy models, with two MSSM chains gated in
σ. All 38 cards pass `integrate --check`, six of them after changes to their inputs (item). One seed a card, on the card's own PDF set, against MadGraph 2.9.18 surveys: HNL 84 1.005(9),
LQ 100 1.000(6) and 478 0.987(7), VLQ 498 1.013(15) and 503 1.005(7), suu 114 0.961(19) and 555 0.996(12). TypeIII 112 reads 0.992(7) on set 325300, where the card names 325500. Readings of the other
families on 325300 were off by up to 13%; that was the PDF set. **The HNL amplitude rows agree** per graph to 1.6e-14, run by the orchestrator with the model that the validator supplied; the
model stays out of the repository, so the rows stay `Unmeasured` there. 
Five seeds at 0.5% against the same surveys (orchestrator): HNL 84 1.008(8), LQ 100 1.000(5), VLQ 498 1.012(14), suu 555 0.998(6), **suu 114 0.958(17)**, 2.5 standard errors low, nearly all of
it the survey's own error. TypeIII 112 0.994(2), on 325500 and with a stand-in for its restriction file,
2.2 standard errors low against a reference of the releases whose `sde_strategy = 2` weight was wrong. Card 114 against MadGraph 3.7.1 with its known clustering fault patched: 0.994(4)
(sprint P, D2 and its log). All 38 pass `integrate --check` with their own param cards since a merged
parameter that a card leaves out follows the first (D2); the TypeIII ones with a stand-in for restriction files the inputs lack. Open: the run of the 38 cards through gpdb.
