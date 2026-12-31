---
type: Design
title: "FxFx merging as the pinned aMC@NLO does it: clustering, scales, Sudakov factors, cuts, the Pythia side"
description: "How FxFx merging is laid out in vibegraph: a clustering walk to 2→1 beside the MLM one, scales and matched partons, NLL Sudakov factors with their first-order term, the sharp cut, what the event tells Pythia, and the driver; each piece gated on a per-event dump."
status: draft
tags: [nlo, merging, fxfx, pythia, design, pipeline]
generated: {by: claude-code/claude-fable-5-2, at: 2026-12-31}
sources:
  - {id: s3, resource: "../sprints/fxfx-drell-yan/sessions/S3-report.md", title: "S3: FxFx in aMC@NLO and Pythia 8"}
  - {id: matching, resource: "nlo-matching-design.md", title: "MC@NLO matching to Pythia 8"}
  - {id: fks, resource: "nlo-fks-design.md", title: "NLO in FKS sectors"}
  - {id: fxfx, resource: "https://arxiv.org/abs/1209.6215", title: "Frederix, Frixione: Merging meets matching in MC@NLO"}
---
The third layer, on [the FKS point](nlo-fks-design.md) and
[the matching](nlo-matching-design.md). Written by the manager of the
[fxfx-drell-yan](../sprints/fxfx-drell-yan/sprint.md) sprint; no person has
reviewed it (`status: draft`). Being built: nothing below exists yet.

**The rules are not repeated here.** They are in
[S3's report](../sprints/fxfx-drell-yan/sessions/S3-report.md), each with its
routine in the pinned MadGraph tree and Pythia 8.312, and the ones marked
*(run)* there were seen in a run. A following session (R3) banks the per-event
dump; its corrections override S3 where they differ.

## What is mirrored, and what is not

The target is the pinned code, not the 2012 paper: the two differ (S3 §2.7,
§7), and only the code has an oracle.

- **No merging-scale function.** One sharp cut on the matrix-element side
  (`min μ_j ≥ ptj` and a kT jet count, for S and H kinematics apart); the
  upper cut is Pythia's veto at `qCut`, and the scale limit inside the Monte
  Carlo counterterm.
- **Clustering to 2 → 1** over the topologies of the process, electroweak
  propagators included, the pair kept as a resonance near the pole; scales
  with the pin's corrections (the `q → q V` vertices, running maxima).
- **Matched and unmatched partons** as the pin decides them, including the
  quark a lepton pair is clustered onto, which is not matched, not cut and
  gets no Sudakov factor.
- **Sudakov factors** at NLL per line, capped at 1, the first-order term
  capped at 0; the gluon line's heavy flavours at the model's masses, as the
  pin has them, although the reference setup has no `b` or `t` anywhere else.
- **Not mirrored: the saved counter** that chooses among topologies left
  valid at the end. A weight must be a function of the point. The rule here
  is the first valid topology in a fixed order; R3 measures how often the
  counter decides and whether it changes a scale, and points where it does
  are left out of the per-event comparison.

## Layout

`vibegraph-lib/src/nlo/fxfx/`:

| module | holds | S3 section |
|---|---|---|
| `cluster` | the walk to 2 → 1: allowed merges from the topology tables `coupling/cluster/` already builds, the smallest scale first, the measures, the kinematics after a merge, the terminal scale, the corrections | 2.2 |
| `scales` | which partons are matched; the start vertex for S and for H kinematics; `μ_0 … μ_n`, `μ_R`, `μ_F`; the lines and intervals that get a Sudakov factor | 2.2, 2.3 |
| `sudakov` | `Γ` for a quark, a gluon and a massive line, the integral, the exponent of a history, its first-order term, the caps | 2.4 |
| `cut` | the kT jet count with `R = 1` and the smallest-scale cut | 2.5 |
| `weights` | which factor multiplies which contribution of a point, the subtraction of the first-order term, the shower scales handed to the matching | 2.5 |

The clustering is a sibling of the MLM walk, sharing its tables and measures,
not a switch inside it: the two differ in the terminal process, the ordering
and the scales. The event's attributes and per-leg scales (S3 §2.6) belong to
the event writer; the Pythia settings and the veto's record (S3 §3) to the
driver under `validation/pythia/`, which showers both programs' files.

## Decisions of layout

1. **Clustering returns a record** (merges, scales, matched flags, the lines
   and intervals), and the Sudakov module takes that record and a running
   coupling: neither knows the other's internals, and each is compared with
   its own lines of the dump.
2. **The running coupling is an argument** (the PDF set's, as the pin uses),
   so the Sudakov integral is testable with a constant coupling against its
   closed form.
3. **The FxFx scales enter the matching as inputs**: the shower scale of S
   events and the limit inside the counterterm come from the clustering. The
   matching's scale function has the argument from the start.
4. **Per multiplicity, S + H is first checked without merging** against fixed
   order; the merged samples have no fixed-order counterpart, so their check
   is per event against the dump, then after the shower.
5. **The merged cross section is `Σ w` of accepted events over the number
   showered**, with signed weights; aMC@NLO's own files through the same
   driver, with seeds, give the null the comparison is read against.
6. **`njmax` is written explicitly** in every reference and in ours.

## Oracles

| piece | compared with | cannot see |
|---|---|---|
| clustering and scales | the closed forms for Drell–Yan with zero and one parton (S3 §2.3's table); then the dump's clustering records | gluon lines and running maxima, which need two partons |
| Sudakov, quark line | the closed form of the first-order term; the exponent with a constant coupling; the MiNLO form | the pin's quadrature tolerance (1e-7) |
| Sudakov, gluon line | an independent integral; R3's evaluation of the pin's routine | — |
| cut | the dump's cut record; the jet module's kT against FastJet | — |
| weights | the dump's typed contributions with and without the factors | — |
| events | the class counts Pythia assigns, against the file; with per-leg scales switched off as the negative control | — |
| merged σ and jet rates | aMC@NLO's files through the same driver, several seeds, a tolerance fixed beforehand | what both share beyond NLO |
