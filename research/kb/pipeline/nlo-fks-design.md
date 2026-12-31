---
type: Design
title: "NLO in FKS sectors: one Born per point, contributions kept apart, aMC@NLO's conventions"
description: "How the FKS subtraction is laid out in vibegraph: sectors, maps, limits, the n-body part and remnants as pure functions gated on a per-point dump of aMC@NLO, a point that yields labelled contributions, and the integrand over it."
status: draft
tags: [nlo, fks, subtraction, design, pipeline]
generated: {by: claude-code/claude-fable-5-2, at: 2026-12-31}
sources:
  - {id: s1, resource: "../sprints/fxfx-drell-yan/sessions/S1-report.md", title: "S1: FKS subtraction as aMC@NLO implements it"}
  - {id: audit, resource: "../sprints/fxfx-drell-yan/audit.md", title: "fxfx-drell-yan audit"}
  - {id: f1, resource: "../sprints/fxfx-drell-yan/decisions/F1-mirror-amcatnlo-in-fks-sectors.md", title: "F1"}
  - {id: fks, resource: "https://arxiv.org/abs/0908.4272", title: "Frederix, Frixione, Maltoni, Stelzer: Automation of NLO computations in QCD: the FKS subtraction"}
  - {id: dipoles, resource: "nlo-subtraction-design.md", title: "Fixed-order NLO QCD by Catani–Seymour dipole subtraction"}
---
A second subtraction scheme beside the [dipoles](nlo-subtraction-design.md),
decided in [F1](../sprints/fxfx-drell-yan/decisions/F1-mirror-amcatnlo-in-fks-sectors.md)
because NLO events need one Born configuration per point and because aMC@NLO
can print every piece of it. Written by the manager of the
[fxfx-drell-yan](../sprints/fxfx-drell-yan/sprint.md) sprint; no person has
reviewed it (`status: draft`). Being built: nothing below exists yet.

**The formulae are not repeated here.** They are in
[S1's report](../sprints/fxfx-drell-yan/sessions/S1-report.md), sections 1 to
7, each with its source in the pinned MadGraph tree and in arXiv:0908.4272, and
each compared with numbers the running MadGraph printed. This concept fixes how
they are laid out in the code and what each piece is tested against. Massless
partons only.

## Layout

`vibegraph-lib/src/nlo/fks/`, beside `dipole/`, `insertion/` and `integrand/`:

| module | holds | S1 section |
|---|---|---|
| `sectors` | the pairs `(i, j)` of a set of Born processes, merged sectors, the symmetry factors `ς` and `iden_comp`, the denominator pairs of each `S` | 1 |
| `sfunction` | `S_ij` with `h(z)` and its analytic soft, collinear and soft-collinear limits | 2 |
| `map` | Born ⊗ `(ξ, y, φ)` → real for a final and for an initial `j`; inverse; `ξ_max`; Jacobians; the four kinematics of a point (event, soft, collinear, soft-collinear) | 3 |
| `limits` | `σ̂` at the three counter-events from colour- and spin-correlated Borns; the prefactors `f_R, f_S, f_C, f_SC` | 4 |
| `nbody` | `𝒬`, the eikonal integrals `I_kl`, the virtual taken at `Q_ES`, the scale logarithms | 5b, 5c |
| `remnant` | the degenerate collinear remnants of an initial `j` | 5a |
| `point` | one phase-space point: a Born draw, a sector, three radiation variables in; a list of labelled contributions out | 4, 5, 8 |
| `integrand` | the cross section: Born channels, a sector drawn per point, cuts and scales per contribution | 6, 7, 8 |

## Decisions of layout

1. **Sectors are enumerated over the whole process**, never one subprocess at
   a time: a pair enters a denominator only if its reduced Born is among the
   Borns requested (S1 §1). The enumeration takes the list of Born leg sets
   the process card expands to and returns, per Born, its sectors with the
   real legs each reaches.
2. **Both beam orderings are separate Borns.** The dipole integrand evaluates
   a mirrored ordering on the same point; sectors `(i, 1)` and `(i, 2)` have
   different maps, so here an ordering is a Born of its own. Reusing a matrix
   element by reflection is an optimisation for later.
3. **A point returns contributions; it does not sum them.** Each contribution
   carries its type (Born, virtual, integrated, real, soft, collinear,
   soft-collinear, remnant), the kinematics it lives on (event or one of the
   counter-events, all sharing the Born), and three coefficients: of 1, of
   `ln(μR²/Q_ES²)` and of `ln(μF²/Q_ES²)`, with the powers of the coupling and
   the parton densities left to the caller. That is aMC@NLO's own record
   (`WEIGHT` in the dump) and it is what cuts, scales per kinematics, a later
   Monte Carlo counterterm, S and H events and reweighting all need. Nothing
   inside a point reads a cut, a scale choice or a PDF.
4. **Subtraction parameters are arguments.** `ξ_cut`, `δ_I`, `δ_O` and the
   technical ranges default to aMC@NLO's (0.5, 1, 1) and can be varied:
   independence of them tests the local terms against the integrated ones, and
   independence of `Q_ES` tests the virtual's conversion.
5. **The virtual** is `VirtualAmplitude::interference(p, B, Q_ES²).finite`,
   with no constant, plus the `β0` logarithm (S1 §5c). Any provider behind the
   trait serves: the analytic one for a quark line, the one-loop engine for
   the rest.
6. **The Born is drawn by a map of its own**, with a density that is nonzero
   on all of the Born phase space. A real event that passes a jet cut can
   project onto a Born whose parton is softer than the cut (the sector
   function suppresses it, it does not forbid it), so the Born draw may not
   apply the jet cut; the cut scale only shapes its density. The draw returns
   momenta, both momentum fractions and its weight, and nothing that depends
   on a matrix element.
7. **One sector per point**, drawn with a probability the integrator adapts,
   the n-body contributions evaluated on every point: aMC@NLO's organisation,
   and the one an event generator needs. A switch sums the sectors instead,
   for tests.
8. **Cuts are applied per contribution on its own kinematics** by an
   observable that sees the partons: the event's `n+1` partons for the real
   term, the Born's for everything else. The jet rule is aMC@NLO's (S1 §6):
   with `n` Born partons, `n` or `n+1` jets pass.
9. **Scales per contribution** (S1 §7): on the Born kinematics for the n-body,
   soft and soft-collinear terms, on the collinear counter-event for the
   collinear term and remnant, on the event for the real. Fixed scales first;
   a function of the momenta slots in at the same place.

## Oracles

| piece | compared with | cannot see |
|---|---|---|
| sectors, `ς`, denominators | the sector lists of aMC@NLO's generated code, banked for `p p > e+ e- [QCD]` and `p p > e+ e- j [QCD]` | a rule that differs only for processes not banked |
| `S`, maps, Jacobians, limits, prefactors, n-body, remnants, each alone | the per-point dump of aMC@NLO (`validation/nlo/fks/`), record by record; inputs to each piece are taken from the dump, so a piece is tested without the others | the absolute normalisation of the measure (ratios only); anything the banked processes do not exercise |
| a whole point | the dump's `WEIGHT` lines | compensating errors inside one weight, which the piecewise comparisons see |
| partition | `Σ S_ij = 1` over the sectors of a real process, at random points | — |
| local against integrated | σ independent of `ξ_cut`, `δ_I`, `δ_O` | an error common to both sides |
| the virtual's conversion | σ independent of `Q_ES` | — |
| σ_NLO | the dipole implementation wherever both run (`e+ e- > j j`, `p p > e+ e-`, `p p > e+ ve`); closed forms; aMC@NLO fixed-order rows with a jet | a defect shared with aMC@NLO's formulae in a process the dipoles cannot run |

The dump is made by a patch to the pinned tree that prints what the integrator
adds and changes no weight (S1 §9).

## What it reuses

Colour- and spin-correlated Borns and the real matrix elements
(`nlo/subtraction.rs`: `Subprocesses`, `CorrelatedBorn`, `RealSubprocess`), the
Casimirs and `γ` of a parton (`nlo/insertion/kernels.rs`), the virtual
providers, the PDFs, `massless_dot` and the transverse basis of
`nlo/dipole/kinematics.rs`, the integrator (`budget::integrate_channels`), and
the jet module. `γ'`, the eikonal integrals, the `P̂'` of the remnants and the
maps are new; the dipole insertion operator has the same poles and another
finite part and cannot stand in.

## Order of construction

1. The dump banked (patch, generator, reference).
2. In parallel: `sectors` + `sfunction` + `map`; `limits` + `nbody` +
   `remnant` (inputs from the dump); the Born draw.
3. `point` and `integrand`; σ gates without jets against the dipoles.
4. Jets, the one-loop engine as the virtual: `p p > e+ e- j` against aMC@NLO.
5. Two partons in the Born, with five-point loops.
6. Scales that depend on the momenta.
