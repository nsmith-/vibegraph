---
type: Sprint
title: "massive-loops-higgs-jet: cards a survey can hand over, massive quark loops, H + jet through the top loop"
description: "aMC@NLO run cards read and the NLO mode chosen from the cards; massive quark loops in the one-loop engine; loop-induced leading order; p p > h j at LO with the exact top loop against LHCHXSWG-2019-002."
status: draft
active: false
tags: [nlo, one-loop, massive-quarks, loop-induced, higgs, cards, gridpacks, feature, sprint-massive-loops-higgs-jet]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: fxfx, resource: "../fxfx-drell-yan/closeout.md", title: "fxfx-drell-yan record"}
  - {id: loop, resource: "../one-loop-engine/closeout.md", title: "one-loop-engine record"}
  - {id: record, resource: "closeout.md", title: "The sprint record"}
  - {id: g1, resource: "decisions/G1-scope-and-targets.md", title: "G1: scope, targets and the choices made for the owner"}
  - {id: e1, resource: "../one-loop-engine/decisions/E1-in-tree-tensor-integrals.md", title: "E1: integrals in tree, COLLIER as oracle"}
  - {id: engine, resource: "../../pipeline/one-loop-engine-design.md", title: "The one-loop engine: design"}
  - {id: paper, resource: "https://arxiv.org/abs/2005.07762", title: "Precise predictions for boosted Higgs production (LHCHXSWG-2019-002)"}
  - {id: li, resource: "../../references/papers/loop-induced-madgraph5.md", title: "Loop-induced processes in MadGraph5_aMC@NLO"}
---
**Closed 2027-01-02** on its seven exit criteria; the record is [closeout.md](closeout.md).

## Goal and exit criteria

The owner's request of 2027-01-01, after the gridpack survey's session said what
it would need of the NLO code ([log](../fxfx-drell-yan/log.md)): plan and
orchestrate four items, and by the end of the sprint `p p > h j` through the
massive top loop, compared with LHCHXSWG-2019-002. The owner then fixed the
comparison at **leading order**, where the process is a squared one-loop
amplitude ("something you can compute"), and allowed further tests of the massive
loops. The document's NLO needs two-loop amplitudes and is outside any one-loop
engine ([G1](decisions/G1-scope-and-targets.md)).

The work is on `feat-nlo`, parallel to `main`, to be merged as one pull request
when the owner asks.

Closed when each holds as a recorded measurement:

1. **The mode from the cards.** With the cards alone a `[QCD]` process takes the
   virtual that covers it, and a run card with `parton_shower` or `ickkw = 3`
   runs matched; the options remain as overrides. Pinned by tests, with the
   refusal when no choice fits.
2. **aMC@NLO run cards are read.** The aMC@NLO run card of a committed
   `validation/nlo/amcatnlo/` row gives the σ of the corresponding vibegraph
   card; every field is classified; a setting that cannot be honoured is refused
   by name.
3. **Nothing is left out silently.** While any loop content is left out, the run
   says which at warn level and in its record.
4. **Massive quark loops.** Triangles and boxes with internal masses agree with
   COLLIER; the provider includes closed loops of massive quarks; amplitudes
   with b and t in the loops agree per point with MadLoop; a five-flavour
   Drell–Yan card with `loop_sm-no_b_mass` integrates, and its cross section with
   one jet agrees with aMC@NLO's by the multi-seed criterion.
5. **Loop-induced leading order.** `[noborn=QCD]` gives a squared one-loop
   amplitude as the Born; amplitudes agree per point with MadLoop for a process
   with massless loops and for processes with the top loop.
6. **`p p > h j` at LO with the exact top loop** against the document's table 1,
   in its setup (13 TeV, `m_H = 125`, `m_t = 173.2` on-shell,
   `PDF4LHC15_nnlo_mc`, `μ_R = μ_F = sqrt(m_H² + p_T²)`, no jet cut), the
   cumulative cross section in the Higgs `p_T`:

   | `p_T` above, GeV | 400 | 450 | 500 | 550 | 600 | 650 | 700 | 750 | 800 |
   |---|---|---|---|---|---|---|---|---|---|
   | σ, fb | 11.9 | 6.5 | 3.7 | 2.1 | 1.28 | 0.79 | 0.49 | 0.32 | 0.20 |

   | `p_T` above, GeV | 850 | 900 | 950 | 1000 | 1050 | 1100 | 1150 | 1200 | 1250 |
   |---|---|---|---|---|---|---|---|---|---|
   | σ, fb | 0.135 | 0.090 | 0.061 | 0.041 | 0.029 | 0.0199 | 0.0139 | 0.0098 | 0.0070 |

   The table has two or three figures and no statistical error, so agreement
   means within its rounding at each threshold, five seeds, with a MadGraph
   loop-induced run of the same setup beside it as the reference with an error.
   The table's heavy-top column (32 fb at 400 GeV) is computed too, at tree level
   with the effective vertex, to tell an error of the setup from one of the loop.
7. **Nothing the existing gates measure moves**, hermetic and banked layers.

Left out, as binding: NLO for `h j` in any form (the two-loop virtual, the
effective theory at one loop and rescaled combinations); massive coloured
external legs; electroweak loops; complex masses; any loop model but `loop_sm`.

## Where the branch stands

Read by a scan of the tip on 2027-01-01 (file and line in the briefs; a scan, so
each session checks what it builds on):

- The engine takes massless loop lines only; masses are refused in four places
  (enumeration content, the numerator walk, `C_0` and `D_0`, the provider's
  choice of content). `A_0` and `B_0` take masses, and so does the tensor
  reduction. COLLIER tables with massive triangles and boxes are banked and
  asserted refused.
- The provider returns an interference with a tree Born. Loop amplitudes per
  helicity exist, projected on the Born's colour flows; a process without a Born
  has no entry point, and `[noborn=QCD]` is refused on the card.
- FKS takes a scale per contribution through a trait; the run card and the
  command refuse anything but fixed scales, except under `ickkw = 3`.
- `loop_sm` has the top Yukawa vertex and the `R2` and `UV` terms of `g g h`.
  The submodule has `hgg_plugin`, a tree-level model of the effective vertex.
- The card side: [the probes](../fxfx-drell-yan/log.md) of a CMS-style card set.

## Sessions

Each in a cloud session of its own (Opus), on a branch `claude/mlh-<ID>` off
`feat-nlo`, under [the dispatch notes](sessions/dispatch.md).

| ID | Session | Agent | Depends on |
|---|---|---|---|
| C1 | aMC@NLO run cards; the mode and the virtual from the cards; the notice of loops left out | feature-dev | — |
| M1 | Scalar triangles and boxes with internal masses | feature-dev | — |
| M2 | Massive quark lines in loops: enumeration, numerators, counterterms, the provider | feature-dev | — (finite parts need M1) |
| I1 | Loop-induced leading order, built and gated on massless loops (`g g > a a`) | feature-dev | — |
| RA | MadLoop points: virtuals with b and t loops; loop-induced amplitudes | validation-dev | — |
| RB | MadGraph cross sections: `p p > h j` loop-induced in the document's setup; five-flavour one-jet NLO | validation-dev | — |
| H1 | `p p > h j` with the top loop: amplitudes against RA, σ against the table and RB | validation-dev | M1, M2, I1, RA, RB |
| M3 | Five-flavour Drell–Yan: virtuals against RA, a CMS-style card as shipped, σ with one jet against RB | validation-dev | M1, M2, C1, RA, RB |

## Rules for every session

The rules of [fxfx-drell-yan](../fxfx-drell-yan/sprint.md) stand: finest oracle
first, one mutation per new oracle, five seeds or more with spread and χ²/dof,
tolerances fixed before the comparison is read, additive code, the hermetic job
in a checkout without the submodule. Added from that sprint's mistakes: both
`clippy` lines (with and without `extended-validation`); a session reports the
commit its "passed" was measured on, and that commit is pushed.
