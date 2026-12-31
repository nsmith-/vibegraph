---
type: Design Decision
title: "Tensor integrals are computed in tree, in Rust; existing loop libraries are oracles, not dependencies"
description: "E1: scalar integrals and tensor reduction are written in the library crate (dilogarithms from the polylog crate); COLLIER, OneLOop and MadLoop supply banked reference values and are never linked."
decided: 2026-12-31
decided_by: claude-code/claude-fable-5-2
status: draft
tags: [nlo, one-loop, virtual, scope, sprint-one-loop-engine]
generated: {by: claude-code/claude-fable-5-2, at: 2026-12-31}
sources:
  - {id: d2, resource: "../../nlo-fixed-order/decisions/D2-virtuals-behind-a-provider.md", title: "D2: virtuals behind a provider"}
---
The manager's decision; unreviewed (`status: draft`). The user left the choice
open ("building a tensor integral reduction library or using an existing one").

**Decision.** The one-loop integrals are computed by code in
`vibegraph-lib/src/oneloop/`: closed-form scalar integrals and a reduction of
tensor integrals to them. The only new dependency is a crate for the
dilogarithm (`polylog`). COLLIER, OneLOop, QCDLoop and MadLoop are used the way
MadGraph is used for tree amplitudes: they generate banked reference tables.

**Why not link an existing library.**

- Every candidate is Fortran or C++ (COLLIER, OneLOop, QCDLoop, Ninja,
  CutTools, Golem95). The workspace builds with `cargo build` alone and has no
  foreign linkage; a Fortran runtime in the default build is a cost every user
  pays for a feature few use, and one behind a feature flag would leave the
  default build without virtuals.
- crates.io has no one-loop integral crate (searched 2026-12-31). It has
  polylogarithms, which is the one standard primitive involved and is taken as
  a crate.
- The evaluator is generic over its scalar so that reduced-precision and
  vectorised targets stay open. A Fortran double-precision library closes that
  for the loop part.
- The libraries exist in the validation environment already
  (`libcollier.a`, `libavh_olo.a`, `libqcdloop.a` in the `madgraph` pixi
  environment), so their numbers are available as oracles at no build cost.

**What this costs.** Numerical stability near vanishing Gram determinants is
the hard part of tensor reduction, and the mature libraries have years of
expansions for it. The first reduction is Passarino–Veltman with a reported
conditioning estimate, so that an unstable point is detected, not hidden;
rescue (expansions in the small determinant, or a higher-precision
re-evaluation) is later work, measured against COLLIER on the same points.

**Reopens if** the reduction's unstable fraction on real phase-space points
stays unacceptable after the rescue work: then a linked library behind the
same `ScalarIntegrals`/tensor interface is the fallback, and the interface is
written so that it could be one.

**The dilogarithm crate's licence (owner's decision, 2026-12-31).** `polylog`
is LGPL-3.0-only; the workspace is `MIT OR Apache-2.0`. The owner chose to keep
it and carry the notice: `THIRD-PARTY-NOTICES` names the crate and its version
(2.6.0), says how to relink against a modified copy, and reproduces the LGPL-3
and GPL-3 texts; `vibegraph --version` prints them and a test pins that. A
version bump of the crate must update the notice.
