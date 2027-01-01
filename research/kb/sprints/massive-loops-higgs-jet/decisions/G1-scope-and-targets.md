---
type: Design Decision
title: "G1: what the sprint aims at, and the choices made for the owner"
description: "H + jet is compared at leading order, where it is a squared one-loop amplitude; massive integrals stay in tree; the run mode follows the run card; one public PDF set may be fetched."
decided: 2027-01-01
decided_by: claude-code/claude-fable-5-2
status: draft
tags: [nlo, one-loop, massive-quarks, loop-induced, higgs, cards, sprint-massive-loops-higgs-jet]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: paper, resource: "https://arxiv.org/abs/2005.07762", title: "Precise predictions for boosted Higgs production (LHCHXSWG-2019-002)"}
  - {id: e1, resource: "../../one-loop-engine/decisions/E1-in-tree-tensor-integrals.md", title: "E1: integrals in tree"}
  - {id: log, resource: "../../fxfx-drell-yan/log.md", title: "The survey's answers and the card probes"}
---
Points 1 and 5 are the owner's words; the rest are the manager's, unreviewed.

1. **The Higgs target is leading order** (owner, 2027-01-01). `g g > h g` and its
   crossings have no tree amplitude; the leading order is the square of a one-loop
   amplitude with a top loop, which is what the massive loop code computes. The
   document's NLO with the exact top mass uses two-loop amplitudes evaluated
   numerically and is not attempted, nor is any approximation to it. The purpose
   of the process is to exercise the massive loops; further tests of them are
   welcome (owner).
2. **Massive integrals are written in tree**, as
   [E1](../../one-loop-engine/decisions/E1-in-tree-tensor-integrals.md) decided for
   the massless ones: COLLIER and MadLoop are oracles and are never linked. Real
   masses only; the complex-mass scheme stays refused.
3. **The mode follows the run card.** aMC@NLO's gridpacks are event runs. A run
   card with `parton_shower` is a matched run to that shower; `ickkw = 3` is an
   FxFx run; neither gives fixed order. The virtual is the closed form where it
   covers the process and the loop engine elsewhere. An option given on the
   command line wins. The record says what was chosen.
4. **A `[QCD]` run with massive quarks in the model includes their loops** once
   they exist; until then it says which it leaves out. The theory with heavy
   quarks left out, which the earlier sprints validated against aMC@NLO run with
   `/ b t`, must stay reachable and named, because its references are banked.
5. **One public PDF set is needed**, `PDF4LHC15_nnlo_mc`, for the document's
   setup. **Not allowed yet.** The manager told the owner it would let sessions
   fetch it through the repository's fetch script and took the owner's going on
   for consent; the reference session (RB) declined to act on that, rightly: its
   consent names one other set, and silence is not a statement. The owner is
   asked in words; until the answer is quoted here no session fetches the set.
6. **The sprint stays on `feat-nlo`** (owner): parallel to `main`, merged as one
   pull request when an acceptable level of features is shown.
