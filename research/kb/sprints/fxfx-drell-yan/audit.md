---
type: Audit
title: "fxfx-drell-yan audit: what an FKS integrand and signed-weight events can reuse"
description: "Snapshot at ac292fb of the seams NLO events meet: the Born sampler, the dipole integrand's structure, matrix elements on request, scales, unweighting and the event writer, kT clustering, the Pythia drivers."
status: draft
tags: [nlo, fks, matching, events, audit, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-fable-5-2, at: 2026-12-31}
sources:
  - {id: sprint, resource: "sprint.md", title: "fxfx-drell-yan sprint"}
---
From a read-only survey by an Explore agent at `ac292fb` (source read, nothing
built or run); the manager has not re-verified the line numbers. Paths are under
`vibegraph-lib/src/` unless they say otherwise.

## Findings the designs rest on

1. **No function returns a bare Born point.** The leading-order
   `ProtonIntegrand` (`proton.rs`) owns channels, the `τ` mixture, cuts, PDFs
   and scales in private fields; its nearest entry points, `value_in_channel`
   and `event_in_channel`, return a weight that already holds `|M|²`, the PDFs
   and the cuts, and nothing where that vanishes. The subprocess is summed or
   drawn inside, not returned. The dipole integrand has what an FKS integrand
   wants, privately and for colour-singlet final states only:
   `BornMap::draw(draw, u) -> Drawn {xi, sqrt_shat, momenta, weight}`
   (`nlo/integrand/proton.rs`), built from `outer_point`, `TauMixture` and a
   uniform `ScaledMultiChannel`.
2. **The parts are never combined at one Born point.** `B`, `V+I`, `R−ΣD` and
   `K+P` are separate VEGAS channels added in quadrature
   (`nlo/integrand/mod.rs`, `Part`). An S event needs them at one point with
   one weight.
3. **VEGAS takes signed weights; unweighting and emission do not.**
   `unweight.rs` drops `w ≤ 0` in the scan and in the trial; `AcceptedPoint`
   has no sign; `lhef/emit.rs` normalises by sums it assumes positive (part
   shares, quotas, the error estimate, `XMAXUP`); `generate` refuses signed
   squared-order selections. The writer itself accepts a negative `XWGTUP` and
   `IDWTUP = −4`, has a trailer for a per-event scale block, and **cannot write
   attributes on `<event>`**.
4. **`nlo.json` stores a result and no grids**, so nothing can generate from
   it.
5. **Scales are fixed at bind time.** `Renormalisation::at` is evaluated once
   and `αs` is burnt into the amplitudes; `μF` is a field. The virtual and the
   insertion operator already take `μR` per call. Leading order moves `αs` per
   point through `ScaleAwareAmplitude` (`helas/eval/rescale.rs`).
6. **Matrix elements.** `eval_m2`, colour-correlated and spin-correlated Borns
   exist on an unpruned evaluator (`helas/eval/run.rs`); per-flow `|JAMP|²`
   (`eval_jamp2`), complex flows per helicity (`eval_hel_jamps`, crate-private)
   and the flows' colour tags exist. There is **no leading-colour Born per
   colour link**; it has to be built from the flows. The NLO path compiles one
   evaluator per ordered leg list (`Subprocesses`, `nlo/subtraction.rs`), with
   no sharing across flavours; leading order groups flavours by equal `|M|²`,
   which does not guarantee equal virtual or real terms.
7. **kT clustering is diagram-guided.** `coupling/cluster/` ports MadGraph's
   `cluster.f` for MLM: merges allowed by the process's diagrams, non-QCD
   merges included, a 2 → 2 core. Its measures (`dj`, `djb`) are reusable; a
   plain kT sequence over a list of partons is not there.
8. **Pythia.** `validation/pythia/mlm_match.cc` subclasses
   `JetMatchingMadgraph` to observe it and is built against `pythia8-config`
   (the lock pins 8.312); its table has no weight column, and the statistics of
   `mlm_match.py` have not been read for signed weights.
9. **Cards.** `[QCD]` selects the NLO path (`vibegraph-cli/src/integrate.rs`);
   `fixed_scales` (`nlo/integrand/run_card.rs`) refuses dynamical scales,
   `ickkw ≠ 0` and every active parton cut, a field counting even where the
   process has no such leg; `Observable::accepts` is shown colourless legs
   only. `p` expands by the leading-order enumeration, a swapped beam ordering
   recorded as `mirrored`.

## Costs on record

Per point (µs), from the nlo-fixed-order sprint's C1 and C2: `u u~ > g g`
`|M|²` 1.4, colour-correlated 2; `e+ e- > u u~ g g` 12 and 15;
`u u~ > g g g` 14 and 24; `g g > g g g` 160 and 420.

## Refactors, largest first (the agent's judgement)

1. Signed weights through unweighting, emission and generation, and an NLO
   artifact with grids and maxima.
2. Coloured final states on the hadronic NLO path: emission maps per sector,
   partons or jets shown to the observable.
3. A bare Born draw (momenta, momentum fractions, Jacobian with the channel
   weight and flux) with cuts, luminosity and the flavour label as separate
   calls, the caller appending its own dimensions.
4. The pieces combined at one Born point.
5. Scales and `αs` per call, one evaluation per kinematic configuration.
6. One amplitude store keyed by flavour class with an unpruned evaluator; small
   openings (`eval_hel_m2`, `eval_hel_jamps`, a leading-colour-per-link helper,
   a kT jet-rate function, attributes on the event tag).

New entry points beside the existing ones keep the leading-order and dipole
paths, and so the existing gates, unmoved.
