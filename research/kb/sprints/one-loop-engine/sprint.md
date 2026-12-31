---
type: Sprint
title: "one-loop-engine: one-loop amplitudes for the virtual provider"
description: "A general one-loop provider behind VirtualProvider: an in-tree tensor-integral library first (scalar integrals, reduction), then loop diagrams, numerators, counterterms and rational terms, gated on pole cancellation and MadLoop."
status: draft
active: false
tags: [nlo, one-loop, virtual, feature, sprint-one-loop-engine]
generated: {by: claude-code/claude-fable-5-2, at: 2026-12-31}
sources:
  - {id: d2, resource: "../nlo-fixed-order/decisions/D2-virtuals-behind-a-provider.md", title: "D2: virtuals behind a provider"}
  - {id: e1, resource: "decisions/E1-in-tree-tensor-integrals.md", title: "E1: tensor integrals in tree, existing libraries as oracles"}
---
## Goal and exit criteria

The user's instructions of 2026-12-31: once the
[nlo-fixed-order](../nlo-fixed-order/sprint.md) scope is done, "start work on a
general engine, building a tensor integral reduction library or using an
existing one"; and, because long validation runs bottleneck that sprint, to
make progress on new features in parallel, farming work out to other sessions.
So this sprint's first stage runs beside nlo-fixed-order's last sessions, in
code that sprint does not touch.

The sprint is staged. Stage A was planned first; stage B follows [the audit](audit.md) and
[the design](../../pipeline/one-loop-engine-design.md). N1, C1, P1 and V1 are
briefed when the sessions they depend on report.

**Stage A: the integral library** (`vibegraph-lib/src/oneloop/`). Exit:

1. Scalar integrals `A_0`, `B_0`, `C_0`, `D_0` for the configurations stage B's
   first target needs (massless internal lines, any external virtualities), as
   Laurent series in `ε` in the convention of the module's rustdoc.
2. Tensor integrals up to four propagators and rank four, reduced to the scalar
   ones, with rational terms from the `D`-dimensional algebra.
3. Both gated hermetically (numerical Feynman-parameter integration, dimension
   shifts, closed forms) and then against a banked table from COLLIER.

**Stage B: the engine**, by [the design](../../pipeline/one-loop-engine-design.md). A `VirtualProvider` for QCD corrections to processes
with massless coloured partons, first for four-leg amplitudes. Exit criteria in
outline (fixed when stage B is planned): the provider's poles cancel the
insertion operator's on processes outside the analytic provider's class
(`u u~ > g g`, `u g > u g`, `g g > g g`, `u u~ > z g`), and its finite part
agrees with the MadLoop table the nlo-fixed-order sprint banks.

## Sessions

| ID | Session | Agent | Where | Depends on |
|---|---|---|---|---|
| L1 | Scalar one-loop integrals | feature-dev (Opus) | its own cloud session | — |
| L2 | Tensor reduction | feature-dev (Opus) | its own cloud session | — (a test double stands in for L1) |
| R1 | COLLIER reference tables | validation-dev (Opus) | the manager's host | — |
| L3 | L1 + L2 joined, gated on R1's tables | validation-dev (Opus) | its own cloud session | L1, L2, R1 |
| L4 | The reduction chooses its first propagator | feature-dev (Opus) | its own cloud session | L3 |
| U1 | The loop UFO's counterterm content | feature-dev (Opus) | its own cloud session | — |
| G1 | One-loop diagram enumeration | feature-dev (Opus) | its own cloud session | — |
| N1 | Numerators polynomial in the loop momentum | feature-dev (Opus) | its own cloud session | G1, L1, L2 |
| Q1 | Colour of loop and counterterm diagrams against the Born basis | feature-dev (Opus) | its own cloud session | G1, U1 |
| C1 | Counterterm and rational-term amplitudes | feature-dev (Opus) | its own cloud session | U1, N1, Q1 |
| P1 | Assembly and the provider: infrared poles against the insertion operator, then counterterms, the analytic provider's finite parts, a Ward identity | feature-dev (Opus) | its own cloud session | L4, N1, Q1; C1 for its second stage |
| R2 | MadLoop reference points without heavy-quark loops, summed and per helicity | validation-dev (Opus) | the manager's host | — |
| F1 | The numerator walk's cost | performance-dev (Opus) | its own cloud session | P1 |
| W1 | The engine as the virtual of the NLO integrand, on rows the analytic provider covers | validation-dev (Opus) | its own cloud session | P1 |
| H1 | Hygiene | hygiene-dev (Opus) | its own cloud session | F1, W1 |

## Rules for every session

- [E1](decisions/E1-in-tree-tensor-integrals.md) and the conventions in the
  rustdoc of `vibegraph-lib/src/oneloop/mod.rs` bind. A deviation stops the
  session.
- Formulae come from a paper's source, and the rustdoc of the function that
  implements one names the paper and the equation.
- New code is additive and stays inside the session's own files. Nothing the
  existing gates measure may move.
- Each test states, in its doc comment, what error it would catch; each session
  reports one mutation per new oracle (the change made, the test that failed).
- Tolerances are set at the scale of the method's own error, measured, never
  at the last bit.
- A session running in its own cloud session follows [the dispatch
  notes](sessions/dispatch.md).
