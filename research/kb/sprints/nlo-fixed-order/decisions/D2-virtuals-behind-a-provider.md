---
type: Design Decision
title: "Virtual amplitudes sit behind a provider trait; the first provider is the analytic single-quark-line form factor"
description: "D2: the NLO integrand reads virtuals through a VirtualProvider trait; this sprint ships one analytic provider (a massless quark line coupled once to a colourless vector current) and no general one-loop engine."
decided: 2026-12-30
decided_by: claude-code/claude-fable-5-2
status: draft
tags: [nlo, virtual, one-loop, scope, sprint-nlo-fixed-order]
generated: {by: claude-code/claude-fable-5-2, at: 2026-12-30}
sources:
  - {id: bundle, resource: "../../../pipeline/beyond-leading-order.md", title: "What NLO and beyond would add to an LO pipeline"}
  - {id: loop, resource: "../../../backlog/feature/loop-level-ufo-models-unsupported.md", title: "loop-level-ufo-models-unsupported"}
---
The manager's decision; unreviewed (`status: draft`).

**Decision.** The integrand asks a `VirtualProvider` for the interference
`2 Re⟨M⁰|M¹⟩` at a Born point, as the coefficients of `1/ε²`, `1/ε` and the
finite part in the convention of
[the design](../../../pipeline/nlo-subtraction-design.md#conventions). This
follows the separation the bundle records from POWHEG-BOX: matrix elements on
one side of an interface, integration on the other.

The sprint ships **one** provider. It covers a Born process whose only coloured
external legs are one massless quark and antiquark, joined in every diagram at
a single vertex to a colourless spin-1 current with a `γ^μ` (vector or chiral)
structure. There the one-loop QCD correction is the vertex form factor, a
universal multiple of the Born. That class holds `e+ e- > j j`, neutral- and
charged-current Drell–Yan, and associated `V H` production.

A process outside the class is refused, naming the missing provider.

**Why not a general one-loop engine now.** It is at least as large as the rest
of the NLO machinery together: loop-diagram generation, integrand or tensor
reduction, a scalar-integral library, and the rational and ultraviolet
counterterms from the loop UFO's `CT_*` files, which the parser does not read.
Its correctness could only be judged against MadLoop, point by point. Landing
the subtraction first, with oracles that need no virtual, gives that later work
a tested frame to slot into and a pole oracle (`−I⊗B`) for every process.

**Why not an external provider now** (OpenLoops, GoSam or MadLoop through the
Binoth Les Houches interface): it adds a Fortran toolchain and downloaded
process libraries to a generator whose charter is Rust from scratch. The trait
is the place such a provider would plug in; choosing one is left to the user.

**Follow-ups filed at close-out:** an in-house one-loop provider; an external
provider behind the same trait.
