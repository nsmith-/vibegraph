---
type: Design
title: "MC@NLO matching to Pythia 8 on FKS sectors: counterterm pieces, S and H weights, the event"
description: "How aMC@NLO's matching for Pythia 8 is laid out in vibegraph: shower variables, kernel, modulations, leading-colour Borns and the shower scale as separate pure functions gated on a per-point dump; S and H weights; what is kept open for ARCANE."
status: draft
tags: [nlo, matching, mc-at-nlo, pythia, design, pipeline]
generated: {by: claude-code/claude-fable-5-2, at: 2026-12-31}
sources:
  - {id: s2, resource: "../sprints/fxfx-drell-yan/sessions/S2-report.md", title: "S2: MC@NLO for Pythia 8 in aMC@NLO"}
  - {id: s4, resource: "../sprints/fxfx-drell-yan/sessions/S4-report.md", title: "S4: ARCANE reweighting and the seam it needs"}
  - {id: fks, resource: "nlo-fks-design.md", title: "NLO in FKS sectors"}
  - {id: f1, resource: "../sprints/fxfx-drell-yan/decisions/F1-mirror-amcatnlo-in-fks-sectors.md", title: "F1"}
  - {id: mcatnlo, resource: "https://arxiv.org/abs/hep-ph/0204244", title: "Frixione, Webber: Matching NLO QCD computations and parton shower simulations"}
  - {id: scales, resource: "https://arxiv.org/abs/2611.06769", title: "Frederix, Torrielli: Born spreading with consistent shower starting scales in MC@NLO and FxFx merging"}
---
The second layer on [the FKS point](nlo-fks-design.md), decided in
[F1](../sprints/fxfx-drell-yan/decisions/F1-mirror-amcatnlo-in-fks-sectors.md).
Written by the manager of the [fxfx-drell-yan](../sprints/fxfx-drell-yan/sprint.md)
sprint; no person has reviewed it (`status: draft`). Being built: nothing below
exists yet.

**The formulae are not repeated here.** They are in
[S2's report](../sprints/fxfx-drell-yan/sessions/S2-report.md), each with its
source in the pinned MadGraph tree and Pythia 8.312. S2 read them and checked
its own algebra; it did not run MadGraph. A following session (R2) builds the
dump and compares, and its corrections override S2 where they differ.

## What is mirrored

The pinned aMC@NLO's default matching for Pythia 8, including what its papers
do not describe (S2 §12):

- the Born under a counterterm is the FKS-mapped one; the shower's projection
  enters only through the arguments of the parton densities (S2 §2). The
  mismatch in the pair's rapidity that follows is reproduced, not repaired;
- three modulations: the damping `D` in the shower scale, the no-emission
  factor `Π` that moves `(1−Π) S R` into S events below 10 GeV, and the `G`
  functions that replace the counterterm by FKS limits near the soft and
  collinear corners (S2 §1, §4);
- the counterterm is multiplied by `H_ij`, not by the sector function;
- the shower scale: reference `HT/2` of the Born with a 30 GeV floor, a range,
  one random draw per point with `P(scale > q) = D(q)` (S2 §3).

## Layout

`vibegraph-lib/src/nlo/mcatnlo/`:

| module | holds | S2 section |
|---|---|---|
| `shower` | Pythia 8's variables `z`, `ξ_sh`, the Jacobian to `(ξ, y)` and `qMC` for an initial and for a final emitter; the dead zones | 1 |
| `kernel` | `K` and the azimuthal `K̃` from the splitting functions, with their collinear forms; nothing of the damping, nothing of the Born | 1 |
| `modulation` | `D`, `Π`, `G_s`, `G_c`, `G_a` | 1, 3 |
| `colour` | the colour partners of a father from the leading-colour flows, the leading-colour Born of a flow (Odagiri's share of the full Born), its spin-correlated counterpart | 1 |
| `scale` | the reference scale, its range, the draw, the scale written for an S and for an H event | 3 |
| `point` | the typed contributions of S2 §4 added to those of the FKS point; the S weight and the H weight | 4 |
| `event` | which contribution, sector, colour flow an event takes; the record | 4, 6 |

## Decisions of layout

1. **Every piece is a pure function of what it is given**, and is tested
   against the dump with inputs taken from the dump: the kernel does not know
   the damping, the damping does not know the Born, the scale functions take
   a random number as an argument.
2. **The shower scale is behind one function.** The pin's S-event scale
   depends on the radiation point, which Frederix and Torrielli
   (arXiv:2611.06769) show costs formal accuracy and biases any method that
   spreads or folds over the radiation variables. The pin's choice is the
   default, because it is the one with a per-point oracle and the one the
   reference samples have; a choice from the Born point alone is added behind
   the same function for the negative-weights stage.
3. **An S event's colour flow is drawn from the Born point only** (the pin
   already does), and the S and H weights are functions that can be evaluated
   at a given configuration, with the density that configuration was sampled
   with: what [ARCANE reweighting](../sprints/fxfx-drell-yan/sessions/S4-report.md)
   needs, and the one seam that is costly to retrofit.
4. **`B`, `V`, the FKS counterterms, the Monte Carlo term and `R` stay
   separate contributions** to the end; unweighting comes last, on the
   modulus, with the sign kept.
5. **S + H is the fixed-order integrand point by point**, for any counterterm
   and modulation: the first test of the point, with no reference.
6. **Folding** (several radiation points per Born, summed before the modulus)
   is not in the first version; the point's interface takes a list of
   radiation points so it can be added.
7. **The event file** follows S2 §6 and §7: the attributes, scale and record
   Pythia reads, and the settings aMC@NLO imposes, passed by our driver.
   Whether momenta are written on the shower's mass shells, as aMC@NLO does by
   regenerating them with masses, or massless, is decided when the event
   stage is briefed, by what Pythia does with each.

## Oracles

| piece | compared with | cannot see |
|---|---|---|
| kernel for an initial emitter | the Catani–Seymour initial–initial dipole, at every angle (S2 §2) | a final emitter |
| kernel and variables in the collinear limit | the real matrix element near the limit, through the FKS collinear limit | the hard region |
| `D` | the distribution of the drawn scale, `P(scale > q) = D(q)` | — |
| each piece | the dump of aMC@NLO (`validation/nlo/mcatnlo/`), record by record | what the banked processes do not exercise |
| the point | S + H against the FKS integrand; the dump's typed contributions | — |
| σ_S + σ_H | σ_NLO at fixed order | shapes |
| events | aMC@NLO's event files through one Pythia driver: σ, the fraction of negative weights, shapes the matching controls | differences of higher order that both programs share |
