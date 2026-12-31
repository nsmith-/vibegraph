---
type: Design
title: "A general one-loop provider: loop diagrams, four-dimensional numerators, tensor integrals, counterterms from the loop UFO"
description: "Binding design of the one-loop-engine sprint: how a one-loop amplitude is assembled from loop diagrams, numerators polynomial in the loop momentum, in-tree tensor integrals and the loop UFO's R2 and UV vertices, and the oracle each piece meets."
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
The manager's design; unreviewed (`status: draft`). It binds the
[one-loop-engine](../sprints/one-loop-engine/sprint.md) sprint and plugs into
the `VirtualProvider` of the [subtraction design](nlo-subtraction-design.md).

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
```

## Decisions

1. **Diagrammatic, with numerators polynomial in the loop momentum.** Each
   loop diagram is cut at one loop propagator; walking the loop from the cut,
   every step (a vertex with its attached tree current, then a propagator
   numerator) is at most linear in `q`, so the numerator is built as a
   polynomial `N(q) = Σ_r N_{μ1…μr} q^{μ1}…q^{μr}` of rank at most the number
   of loop propagators, per helicity, by the evaluator's existing bare kernels.
   The trees attached to the loop are ordinary off-shell currents. Closing the
   cut is a trace over the cut line's index. The polynomial is contracted with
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
   `K_i`). This is a **hypothesis until a test pins it**: the engine must
   reproduce the analytic provider's finite parts (`−8 + π²` time-like, `−8`
   space-like), which a dimensional-reduction value would miss by a constant.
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
   name.
6. **Renormalisation.** MS-bar for `αs` with the light flavours, from the UFO's
   `UV` vertices and wavefunction counterterms. Massless external legs have no
   wavefunction correction in dimensional regularisation (the self-energy is
   scaleless), so loop diagrams that are self-energies on external legs are
   not generated, and tadpoles are not either.

## Pieces and seams

| Piece | Where | Reads | Hands on |
|---|---|---|---|
| Scalar integrals, tensor reduction | `oneloop/scalar`, `oneloop/tensor` | invariants, masses, offset momenta, a numerator's coefficient tensors | Laurent series |
| Loop UFO content | `ufo/` (additive) | `CT_vertices.py`, `CT_couplings.py`, `CT_parameters.py`, `counterterm`, `loop_particles`, `MU_R`, `lhv` | counterterm vertices with type, loop content and Laurent-valued couplings |
| Loop diagrams | `oneloop/diagrams` | the model with ghosts, a Born process, the loop orders | loop diagrams: cycle, attached trees, symmetry factor, closed-loop sign, coupling orders |
| Numerators | `oneloop/numerator` | a loop diagram, external momenta, helicities, the bound model | per helicity and colour structure, the numerator's coefficient tensors with the propagators' offset momenta and masses |
| Counterterm diagrams | `oneloop/counterterms` | Born diagrams, counterterm vertices | tree amplitudes with one `R2` or `UV` insertion, two-point insertions included |
| Colour | `helas/color` (additive) | loop and counterterm colour structures, the Born basis | the rectangular matrix `⟨loop structure \| Born flow⟩` |
| Provider | `oneloop/provider` | all of the above | `VirtualProvider` |

## Oracles, in the order they are built

Each row names what its oracle cannot see, which a later row must cover.

| # | Piece | Oracle | Blind to |
|---|---|---|---|
| 1 | Scalar integrals | Numerical Feynman-parameter integration; the finite six-dimensional box; pole closed forms; then COLLIER and OneLOop tables. | The conventions shared with the amplitude. |
| 2 | Tensor reduction | Numerical integration of every coefficient with massive lines; shift covariance; then COLLIER tables, with measured error near small Gram determinants. | The same. |
| 3 | Loop UFO | Counts and named values of `loop_sm` against closed forms from the `R2` paper; the tree part of the model unchanged. | Whether the vertices are used with the right sign and factor. |
| 4 | Loop diagrams | Machine-checked censuses against MadLoop's diagram counts per process, with the counting conventions stated; symmetry factors and loop signs on cases with a known answer. | Anything a count cannot: routing, orientation. |
| 5 | Numerators | The polynomial against the opened loop evaluated at numerical `q`; the opened loop with the cut line on shell against the validated tree evaluator's per-diagram amplitude of the process with two more legs. | The closing trace and the closed-loop sign. |
| 6 | One-loop amplitude, bare | Ultraviolet poles against the known renormalisation constants; the Ward identity of an external gluon on the full renormalised amplitude, finite part included. | An error proportional to the Born. |
| 7 | Provider | The analytic provider on its own class (finite part, both crossings); poles against the insertion operator on every process, two scales. | A finite error on processes outside the analytic class that respects the Ward identity. |
| 8 | Provider against MadLoop | Finite parts and poles on `u u~ > g g`, `u g > u g`, `g g > g g`, `u u~ > z g`, with the heavy-quark loops excluded on both sides. | Recorded in the gate's note. |

## Refused

Electroweak corrections; loop-induced processes; massive loop lines and
massive coloured legs; five or more loop propagators; complex masses in the
loop; any scheme but the one above.
