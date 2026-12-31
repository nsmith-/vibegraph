---
type: Design
title: "A general one-loop provider: loop diagrams, four-dimensional numerators, tensor integrals, counterterms from the loop UFO"
description: "How a one-loop QCD amplitude is assembled from loop diagrams, numerators polynomial in the loop momentum, in-tree tensor integrals and the loop UFO's R2 and UV vertices, and the oracle each piece meets."
status: draft
tags: [nlo, one-loop, virtual, design, pipeline]
generated: {by: claude-code/claude-fable-5-2, at: 2026-12-31}
sources:
  - {id: audit, resource: "../sprints/one-loop-engine/audit.md", title: "one-loop-engine audit"}
  - {id: e1, resource: "../sprints/one-loop-engine/decisions/E1-in-tree-tensor-integrals.md", title: "E1"}
  - {id: nlo, resource: "nlo-subtraction-design.md", title: "Fixed-order NLO QCD by Catani–Seymour dipole subtraction"}
  - {id: madloop, resource: "https://arxiv.org/abs/1103.0621", title: "Hirschi et al.: Automation of one-loop QCD corrections (MadLoop)"}
  - {id: openloops, resource: "https://arxiv.org/abs/1111.5206", title: "Cascioli, Maierhöfer, Pozzorini: Scattering amplitudes with open loops"}
  - {id: r2, resource: "https://arxiv.org/abs/0903.0356", title: "Draggiotis, Garzelli, Papadopoulos, Pittau: Feynman rules for the rational part of the QCD one-loop amplitudes"}
---
The engine lives in `vibegraph-lib/src/oneloop/` and plugs into the `VirtualProvider`
of the [subtraction design](nlo-subtraction-design.md) as `OneLoopProvider`. It is a
library: no command uses it
([backlog](../backlog/feature/cli-cannot-use-the-loop-engine.md)). It was built in the
[one-loop-engine](../sprints/one-loop-engine/closeout.md) sprint; no person has reviewed
the design (`status: draft`).

## What is computed

For a Born subprocess, the colour- and helicity-summed interference
`2 Re ⟨M₀|M₁⟩` of the renormalised one-loop amplitude with the Born, as the
coefficients of `1/ε²`, `1/ε` and 1 multiplying `(αs/2π)·(4π)^ε/Γ(1−ε)`, with
`μR` inside the logarithms: the contract of `VirtualAmplitude::interference`.

```text
M₁ = Σ_loop diagrams  colour × ∫ N(q) / (D_0 … D_{N−1})     four-dimensional numerator,
                                                              D-dimensional integral
   + Σ R2 diagrams                                            the numerator's (D−4)-dimensional part
   + Σ UV counterterm diagrams                                MS-bar renormalisation
   + Σ_external legs ½ δZ · M₀                                zero for massless content
```

With the integrals' measure written out, a loop diagram enters as
`i/(16π²) · (4π)^ε/Γ(1−ε) · colour · Σ_r N_{μ1…μr} T^{μ1…μr}`. A counterterm's coupling
holds its `g²/(16π²)` and its `i` already, and multiplies `(4π)^ε/Γ(1−ε)` as it is.

The bare sum of loop diagrams has the poles `−⟨I⟩ + n γ_g/ε · B`, with `⟨I⟩` the
insertion operator, the Born squared of order `αs^n` and
`γ_g = 11/6 C_A − 2/3 T_R n_f`; renormalisation removes the second term. The engine is
tested on the bare poles before any counterterm enters.

## Decisions

1. **Diagrammatic, with numerators polynomial in the loop momentum.** Each
   loop diagram is cut at one loop propagator; walking the loop from the cut,
   every step (a vertex with its attached tree current, then a propagator
   numerator) is at most linear in `q`, so the numerator is built as a
   polynomial `N(q) = Σ_r N_{μ1…μr} q^{μ1}…q^{μr}` of rank at most the number
   of loop propagators, per helicity, by the evaluator's existing bare kernels.
   The trees attached to the loop are ordinary off-shell currents. Closing the
   cut is a trace over the cut line's index. The signs are those of the tree
   evaluator, taken over the graph with the loop included: an open fermion line through
   the loop takes no sign of its own. The polynomial is contracted with
   the tensor integrals of [the integral library](../sprints/one-loop-engine/decisions/E1-in-tree-tensor-integrals.md).
2. **Four-dimensional numerators; rational terms from the loop UFO.** The
   numerator is evaluated in four dimensions and the integrals in `D`: the
   reduction's own `D`-dependence gives the rational terms of the
   four-dimensional numerator. What the numerator's `(D−4)`-dimensional part
   would add (`R2`) is a finite set of tree-like vertices, which a loop UFO
   states in `CT_vertices.py`. They are read from the model, not written in
   code, and so are the ultraviolet counterterms.
3. **'t Hooft–Veltman, read as conventional dimensional regularisation.** The
   loop UFO's `R2` couplings carry the scheme switch `lhv`; it is set to the
   't Hooft–Veltman value. The subtraction's insertion operator is the same in
   that scheme and in conventional dimensional regularisation (same `γ_i`,
   `K_i`). A test pins it: the engine reproduces the analytic provider's finite parts
   (`−8 + π²` time-like, `−8` space-like), which a dimensional-reduction value would
   miss by a constant. The four-dimensional helicity scheme is refused, since
   `loop_sm`'s four-gluon `R2` vertex ignores the switch.
4. **Loop diagrams from the diagram library's own loop enumeration**, in
   Feynman gauge with ghosts, in a loop-diagram type of their own (an ordered
   cycle of loop propagators, each loop vertex with its attached trees), not by
   generalising the tree `Diagram`: the tree code's momenta, numbering, fermion
   lines and rooting all assume a tree.
5. **Scope of the first engine.** QCD corrections; massless coloured external
   legs (the subtraction's own limit); loops of gluons, ghosts and massless
   quarks, up to four loop propagators. Closed loops of massive quarks are
   left out consistently — in the diagrams and in the counterterms, which the
   UFO labels by loop content — which is the theory with the heavy quarks
   decoupled. The refusal is typed: a process that needs five loop
   propagators, a massive loop line or a coloured massive leg is refused by
   name. Leaving a quark out breaks its doublet: a massless `b` without the `t`
   leaves an axial anomaly in a `Z` amplitude that nothing detects
   ([backlog](../backlog/validation/one-loop-massless-b-axial-anomaly-undetected.md)).
6. **Renormalisation.** MS-bar for `αs` with the light flavours, from the UFO's
   `UV` vertices, which stand in the place of a loop and are attached to the loop
   diagrams, once per loop content they name. `loop_sm` has no counterterm vertex of the
   kind that is inserted in a Born diagram (`UVtree`); the engine handles one. Massless
   external legs have no wavefunction correction in dimensional regularisation (the
   self-energy is scaleless), so loop diagrams that are self-energies on external legs
   are not generated, and tadpoles are not either.
7. **The loop UFO's own tree model.** The Born and the attached trees are evaluated on
   the `LoopModel`'s tree model, and the provider refuses any other evaluation, the
   interned Standard Model included: the counterterm vertices name Lorentz structures
   that only the loop UFO has. `loop_sm`'s tree parameters and Born amplitudes equal the
   interned model's.
8. **Every value has a rounding bound.** The Passarino–Veltman reduction carries a
   running error bound through to the contracted integral. An integral is reduced from
   each cyclic choice of first propagator until the bound is below a target of 1e-9 of
   its size; if none reaches it, the choice with the smallest bound among those under
   1e-2 is kept. An integral that stays inaccurate is still added with its bound, because
   only the bound on the sum says whether the sum is good. The engine's method returns
   a typed error where that bound exceeds 1e-2 of the result; behind `VirtualAmplitude`,
   which has no error channel, the value is `NaN` and `rounding_bound` is infinite. The
   bound is loose
   ([backlog](../backlog/performance/one-loop-error-bound-loose.md)), and there is no
   higher-precision rescue
   ([backlog](../backlog/performance/one-loop-reduction-has-no-higher-precision-rescue.md)).
9. **Add numerators before integrating.** The integral is linear in the numerator and the
   reduction depends on the propagators alone. So the numerators, weighted with colour
   and the conjugate Born, are summed over colour chains, helicities and diagrams with
   the same trees round the loop, inside the walk where the loop lines agree. A point
   costs one trace per kind of loop, not one per diagram, chain and helicity. Tables of
   polynomial products and of the walk's steps are built when the amplitude is compiled.

## Pieces and seams

| Piece | Where | Reads | Hands on |
|---|---|---|---|
| Scalar integrals | `oneloop/scalar` | invariants, masses | Laurent series; the dilogarithm is the crate `polylog` |
| Tensor reduction, contraction, choice of first propagator | `oneloop/tensor/{reduction,contraction,rotation}` | the scalar integrals, offset momenta, a numerator's coefficient tensors | Laurent series with an error bound |
| Loop UFO content | `ufo/loop_model` | `CT_vertices.py`, `CT_couplings.py`, `CT_parameters.py`, `counterterm`, `loop_particles`, `MU_R`, `lhv` | counterterm vertices with type, loop content and Laurent-valued couplings |
| Loop diagrams | `oneloop/diagrams` | the model with ghosts, a Born process, the loop orders | loop diagrams: cycle, attached trees, symmetry factor, closed-loop sign, coupling orders |
| Numerators | `oneloop/numerator` | a loop diagram, external momenta, helicities, the bound model | per helicity and colour structure, the numerator's coefficient tensors with the propagators' offset momenta and masses |
| Counterterm diagrams | `oneloop/counterterm` | loop and Born diagrams, counterterm vertices | tree amplitudes with one `R2` or `UV` insertion, two-point insertions included |
| Colour | `oneloop/color`, on the algebra of `helas/color` | loop and counterterm colour structures, the Born basis | the rectangular matrix `⟨loop structure \| Born flow⟩`, exact |
| Amplitude | `oneloop/amplitude/{mod,renormalised}` | all of the above | per flow and helicity, and summed: the bare and the renormalised interference |
| Provider | `oneloop/amplitude/provider` | a `LoopModel` | `VirtualProvider` |

`scalar`, `tensor`, `amplitude` and the `Laurent` type are public; the other modules
are internal to the crate, with their refusal types re-exported.

## Oracles

Each row names what its oracle cannot see, which a later row must cover. The tests of
each row and the layer they run in are in
[the close-out](../sprints/one-loop-engine/closeout.md#oracle-coverage). The measured
agreement is in [the integrals](../validation/one-loop-integrals-against-collier.md),
[the amplitudes](../validation/one-loop-amplitudes-against-madloop.md) and
[the NLO integrand](../validation/one-loop-virtual-in-the-nlo-integrand.md), the cost in
[time per point](../performance/one-loop-time-per-point.md).

| # | Piece | Oracle | Blind to |
|---|---|---|---|
| 1 | Scalar integrals | Numerical Feynman-parameter integration; the finite six-dimensional box; pole closed forms; then the COLLIER table, itself checked against OneLOop. | The conventions shared with the amplitude. |
| 2 | Tensor reduction | Numerical integration of every coefficient with massive lines; shift covariance; then COLLIER tables, with measured error near small Gram determinants. | The same. |
| 3 | Loop UFO | Counts and named values of `loop_sm` against closed forms from the `R2` paper and against the executed UFO; the tree part of the model equal to the interned one. | Whether the vertices are used with the right sign and factor. |
| 4 | Loop diagrams | Machine-checked censuses against MadLoop's diagram counts per process, with the counting conventions stated; symmetry factors and loop signs on cases with a known answer. | Anything a count cannot: routing, orientation. |
| 5 | Numerators | The polynomial against the opened loop evaluated at numerical `q`; the opened loop with the cut line on shell against the validated tree evaluator's per-diagram amplitude of the process with two more legs. | The closing trace and the closed-loop sign. |
| 6 | One-loop amplitude | Bare poles against the insertion operator and `γ_g`, per flow and helicity; the Ward identity of an external gluon on the full renormalised amplitude, finite part included. | An error proportional to the Born. |
| 7 | Provider | The analytic provider on its own class (finite part, both crossings); poles against the insertion operator on ten processes, two scales. | A finite error on processes outside the analytic class that respects the Ward identity. |
| 8 | Provider against MadLoop | Finite parts and poles per helicity on seven processes at four flavours and four of them at five, with the heavy-quark loops excluded on both sides. | An imaginary part; a phase shared with the Born; a configuration without a Born; the counterterm files both read. |

## Refused

Electroweak corrections; loop-induced processes; massive loop lines and
massive coloured legs; five or more loop propagators; complex masses in the
loop; any scheme but the one above; a Born with mixed coupling orders or a decay chain;
a model evaluation that is not the loop model's own.
