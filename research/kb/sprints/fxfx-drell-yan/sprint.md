---
type: Sprint
title: "fxfx-drell-yan: Drell–Yan with up to two jets at NLO, merged by FxFx"
description: "From a fixed-order NLO cross section for colour singlets to FxFx-merged, MC@NLO-matched events for p p > l+ l- + 0, 1, 2 jets: FKS sectors, five-point loops, Pythia 8 counterterms, the merging."
status: draft
active: false
tags: [nlo, fxfx, matching, merging, drell-yan, feature, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-fable-5-2, at: 2026-12-31}
sources:
  - {id: nlo, resource: "../nlo-fixed-order/closeout.md", title: "nlo-fixed-order record"}
  - {id: loop, resource: "../one-loop-engine/closeout.md", title: "one-loop-engine record"}
  - {id: f1, resource: "decisions/F1-mirror-amcatnlo-in-fks-sectors.md", title: "F1: the matched mode mirrors aMC@NLO sector by sector"}
  - {id: f2, resource: "decisions/F2-reference-setup.md", title: "F2: the reference setup"}
  - {id: record, resource: "closeout.md", title: "The sprint record"}
  - {id: audit, resource: "audit.md", title: "The audit of the seams"}
  - {id: fks, resource: "../../pipeline/nlo-fks-design.md", title: "NLO in FKS sectors: the design"}
  - {id: matching, resource: "../../pipeline/nlo-matching-design.md", title: "MC@NLO matching to Pythia 8: the design"}
  - {id: fxfxdesign, resource: "../../pipeline/nlo-fxfx-design.md", title: "FxFx merging: the design"}
  - {id: negdesign, resource: "../../pipeline/nlo-negative-weights-design.md", title: "Fewer negative weights: the order of work"}
---
**Closed 2027-01-01.** The four exit criteria are met as recorded measurements in
[the record](closeout.md), which also says what they do not show: the two-jet cross
sections read high on one side of aMC@NLO's inside every gate, and three gates that
need MadEvent's own runs were not rerun. What is open went to the backlog.

## Goal and exit criteria

The user's goal of 2026-12-31: "FxFx matched DY plus up to 2 jets at NLO".

Read here as: `vibegraph` writes event samples for `p p > l+ l- + 0, 1, 2 j`
at NLO in QCD, matched to Pythia 8 by MC@NLO and merged by the FxFx
prescription (Frederix, Frixione, arXiv:1209.6215), and Pythia 8 with its FxFx
jet matching turns them into one inclusive sample that agrees with
MadGraph5_aMC@NLO's. The sprint is closed when all of these hold, each as a
recorded measurement:

1. **Fixed order with jets.** σ_NLO of `p p > e+ e- j [QCD]` and of
   `p p > e+ e- j j [QCD]` with an infrared-safe jet cut agrees with a banked
   aMC@NLO fixed-order row by the multi-seed criterion (five seeds or more,
   unweighted mean, spread and χ²/dof read).
2. **Matching.** For each multiplicity the S- and H-event weights sum to the
   fixed-order σ_NLO; the Monte Carlo counterterm agrees point by point with
   values dumped from aMC@NLO; showered through one Pythia 8 driver, vibegraph's
   and aMC@NLO's `p p > e+ e- [QCD]` samples agree in σ and in the shapes the
   matching controls (the pair's `pT`, the hardest jet).
3. **Merging.** The FxFx scales and Sudakov weights agree per event with values
   dumped from aMC@NLO; the cross section of each multiplicity's sample before
   the shower agrees with aMC@NLO's; after Pythia 8's FxFx matching the merged
   σ, the jet multiplicities and the differential jet rates agree under a
   tolerance decided before the comparison is read, with aMC@NLO's own
   seed-to-seed null beside it.
4. **Nothing the existing gates measure moves**, hermetic and banked layers.

What the criteria leave out is as binding: no electroweak corrections, no
massive coloured partons, no merging scheme but FxFx, no shower but Pythia 8,
no process but Drell–Yan (a `W` comes for free where it does).

## Where the branch stands

- Fixed-order NLO by Catani–Seymour dipoles for `e+ e- > j j` and for
  colour-singlet final states at proton beams, fixed scales, cuts on
  colourless legs only ([record](../nlo-fixed-order/closeout.md)).
- One-loop amplitudes for massless QCD of up to four loop propagators, in the
  library only ([record](../one-loop-engine/closeout.md)).
- MLM matching at leading order and a Pythia 8 comparison of matched samples
  ([gate](../../validation/mlm-pythia-matched-comparison.md)).

Missing, each with a backlog item: a jet definition, final-state partons at
proton beams, dynamical scales, loops of five propagators, the engine behind
the command line, NLO events and any matching.

## Stages

The stages overlap; the table says what waits for what.

- **Stage 0, surveys and references.** What aMC@NLO does at the pinned commit,
  from its source and the papers, in three parts (FKS subtraction, the Pythia 8
  Monte Carlo counterterms and event generation, FxFx); and what its runs cost
  on this host. No production code. The designs of stages B to D are written
  by the manager from these.
- **Stage A, prerequisites that need no design from stage 0.** Five-point
  one-loop integrals; the engine behind `vibegraph integrate`, with the loop
  model compiled in; a jet algorithm and jet cuts.
- **Stage B, FKS.** The subtraction in FKS sectors, in the conventions of
  aMC@NLO ([F1](decisions/F1-mirror-amcatnlo-in-fks-sectors.md)), gated on the
  dipole implementation where both run and on aMC@NLO fixed order with jets
  (exit criterion 1). Dynamical scales.
- **Stage C, matching.** Pythia 8 Monte Carlo counterterms, S and H events,
  signed unweighting, the event file Pythia needs (exit criterion 2).
- **Stage D, merging.** FxFx scales, Sudakov weights and the merging-scale
  function at the matrix-element level; the Pythia 8 driver; the gate (exit
  criterion 3).
- **Stage E, negative weights.** The user asked on 2026-12-31 that the sprint
  consider ARCANE reweighting (Shyamsundar, arXiv:2502.08053 and its companion
  2502.08052), which redistributes weight between the standard and the
  hard-remainder pathways to one final configuration. S4 reads it. The
  standard construction is built and gated first, because it is the one with
  point-by-point oracles in aMC@NLO; the matching design keeps the seam S4
  names, and the technique is added on top and gated on leaving every
  distribution unchanged while the negative fraction falls. If S4 shows it has
  to shape the event generator from the start, the order changes.
  S4 showed it does not; the order of work is in
  [the negative-weights design](../../pipeline/nlo-negative-weights-design.md).

## Sessions

Later rows are added when the stage before them reports.

| ID | Session | Agent | Where | Depends on |
|---|---|---|---|---|
| S1 | Survey: FKS subtraction as aMC@NLO implements it | validation-dev (Opus) | its own cloud session | — |
| S2 | Survey: MC@NLO for Pythia 8 in aMC@NLO, counterterms to event file | validation-dev (Opus) | its own cloud session | — |
| S3 | Survey: FxFx in aMC@NLO and in Pythia 8 | validation-dev (Opus) | its own cloud session | — |
| S4 | Survey: ARCANE reweighting against negative weights (arXiv:2502.08052, 2502.08053) | validation-dev (Opus) | its own cloud session | — |
| R0 | What aMC@NLO's event runs cost here, and the reference setup | validation-dev (Opus) | the manager's host | — |
| P5 | Five-point one-loop integrals | feature-dev (Opus) | its own cloud session | — |
| V1 | The engine as `vibegraph integrate`'s virtual; the loop model compiled in | feature-dev (Opus) | its own cloud session | — |
| J1 | Jet algorithms and infrared-safe jet cuts | feature-dev (Opus) | its own cloud session | — |
| R5 | MadLoop points for the virtuals of a lepton pair with one and two partons | validation-dev (Opus) | the manager's host | — |
| G1 | Signed weights through unweighting and the event file | feature-dev (Opus) | its own cloud session | — |
| R1 | The FKS per-point dump of aMC@NLO, banked | validation-dev (Opus) | S1's cloud session, continued | S1 |
| R2 | The Monte Carlo counterterm dump of aMC@NLO, built and banked | validation-dev (Opus) | S2's cloud session, continued | S2 |
| R3 | The FxFx per-event dump of aMC@NLO, banked | validation-dev (Opus) | S3's cloud session, continued | S3 |
| K1 | FKS sectors, sector functions, maps | feature-dev (Opus) | its own cloud session | S1; R1 for its banked oracle |
| K2 | FKS local limits, n-body part, remnants | feature-dev (Opus) | its own cloud session | S1; R1 for its banked oracle |
| B1 | A Born draw for proton beams with partons in the final state | feature-dev (Opus) | its own cloud session | — |
| M1 | The pieces of the Pythia 8 Monte Carlo counterterm | feature-dev (Opus) | its own cloud session | S2; R2 for its banked oracle |
| X1 | The FxFx clustering walk and its scales | feature-dev (Opus) | its own cloud session | S3; R3 for its banked oracle |
| X2 | The FxFx Sudakov factors | feature-dev (Opus) | its own cloud session | S3; R3 for its banked oracle |
| D1 | The Pythia 8 driver for NLO event files | validation-dev (Opus) | its own cloud session | S2, S3 |
| R6 | The fixed-order reference rows of aMC@NLO (one and two jets), banked | validation-dev (Opus) | its own cloud session | R0, J1 |
| R7 | The matched and FxFx 0+1 reference samples, summaries and the tolerance | validation-dev (Opus) | its own cloud session | R0, D1 |
| R8 | The FxFx 0+1+2 reference sample (the long run) | validation-dev (Opus) | its own cloud session | R0, D1 |
| E0 | The event layer for matched NLO samples, on a stand-in integrand | feature-dev (Opus) | its own cloud session | G1, D1 |
| K3 | The FKS point and integrand; σ against the dipoles | feature-dev (Opus) | its own cloud session | K1, K2, B1 |
| K4 | `p p > e+ e- j` and `p p > e+ e- j j` at fixed order against aMC@NLO | validation-dev (Opus) | its own cloud session | K3, J1, V1, R6 |
| M2 | The matched point: S and H weights | feature-dev (Opus) | its own cloud session | K3, M1, E0 |
| X3 | The FxFx weights on the matched point | feature-dev (Opus) | its own cloud session, beside M2 | K3, M1, X1, X2 |
| E1 | Fewer negative weights, the exact steps: baseline, sector sum, folding | feature-dev (Opus) | its own cloud session, beside X3 | M2, E0, X3 |
| E2 | Fewer negative weights: a Born-level scale for S, H summed over the sectors of one real configuration | feature-dev (Opus) | its own cloud session, beside X3 | E1, M2, X3 |

## Rules for every session

- [F1](decisions/F1-mirror-amcatnlo-in-fks-sectors.md) and
  [F2](decisions/F2-reference-setup.md) bind; both are drafts a survey may
  overturn, and a session that finds one wrong says so and stops rather than
  working around it.
- The earlier sprints' decisions stay: D2 (virtuals behind a provider), E1
  (loop integrals in tree, libraries as oracles). D1 and D3 are widened by this
  sprint, not withdrawn: the dipole implementation stays as it is and is the
  independent check of the FKS one.
- Formulae come from a paper's source or from the pinned MadGraph tree, and the
  rustdoc of the function that implements one names the paper and equation, or
  the file and routine. A formula taken from MadGraph's source is checked
  against the paper it implements, and a difference is reported.
- Validate at the finest level a reference offers: a value per phase-space
  point, per sector, per event, before any cross section. Every test says in
  its doc comment what error it would catch; each session reports one mutation
  per new oracle.
- Statistical gates use five seeds or more, combined by unweighted mean, with
  spread and χ²/dof; tolerances are fixed before the comparison is read.
- New code is additive. Nothing the existing gates measure may move.
- A test that needs the MadGraph submodule, a fetched PDF set or a MadGraph run
  is behind `extended-validation`; the gate of every session includes
  `cargo test --locked --workspace` in a checkout **without** the submodule.
- A session in its own cloud session follows [the dispatch
  notes](sessions/dispatch.md).
