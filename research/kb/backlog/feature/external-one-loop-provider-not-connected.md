---
type: Backlog Item
title: "No external one-loop library can be used as a virtual provider"
description: "The VirtualProvider trait was shaped so that OpenLoops, GoSam or MadLoop could sit behind it through the Binoth Les Houches interface; none is connected, and choosing one is the user's call."
area: feature
state: open
priority: low
closes_when: "The user decides against an external provider, or one is connected behind VirtualProvider and reproduces validation/nlo/madloop_poles.json within its stated accuracy."
blocked_by: []
opened: 2026-12-31
tags: [nlo, virtual, one-loop, interface]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: d2, resource: "../../sprints/nlo-fixed-order/decisions/D2-virtuals-behind-a-provider.md", title: "nlo-fixed-order D2"}
  - {id: v1, resource: "../../sprints/nlo-fixed-order/sessions/V1-report.md", title: "nlo-fixed-order V1 report, Deviations"}
---
Decision [D2](../../sprints/nlo-fixed-order/decisions/D2-virtuals-behind-a-provider.md) puts virtuals behind a
trait and leaves the choice of an external provider to the user. It would add a
Fortran toolchain and downloaded process libraries to a from-scratch Rust generator.

The seam is one line of `vibegraph-cli/src/integrate/nlo.rs`, which names
`QuarkLineProvider` ([P1](../../sprints/nlo-fixed-order/sessions/P1-report.md)). The returned numbers have to be in the convention of
the [design](../../pipeline/nlo-subtraction-design.md): conventional dimensional regularisation, `μR` inside the coefficients.

2026-12-31: an in-tree provider exists in the library, `OneLoopProvider`
([design](../../pipeline/one-loop-engine-design.md)), for massless QCD loops of up to four
propagators. The case for an external one is now what that refuses:
[massive loops](one-loop-massive-quark-loops-missing.md),
[five propagators](one-loop-five-propagators-refused.md), electroweak loops.
