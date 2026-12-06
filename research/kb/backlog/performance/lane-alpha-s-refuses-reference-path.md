---
type: Backlog Item
title: "Per-lane αs refuses amplitudes on the rescale reference path"
description: "When a coupling is not a monomial in √αs (RescaleFallback), the lane amplitude refuses at construction; supporting it needs N model evaluations per batch, then a pack."
area: performance
state: open
priority: low
closes_when: "A process on the reference path runs lane-batched with per-lane αs, bit-exact per lane against scalar set_alpha_s, or a measurement shows no supported card reaches the reference path and the refusal is recorded as final."
blocked_by: []
opened: 2026-12-06
tags: [simd, lanes, alpha-s, rescale]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-06}
---
Found by `vg-sprint-N-chain` in sprint N's P2 (`lane-eval-shares-one-alpha-s`).
`ScaleAwareAmplitude` (`vibegraph-lib/src/helas/eval/rescale.rs`) moves an
amplitude to a new αs by scaling its constants by rⁿ, with r = √(αs/αs_ref).
Where that form does not hold, `plan.fallback` names why: `ComplexEntry`,
`RealEntry`, `CouplingExponent`, `NoReferenceCoupling` or `ExponentSpan`. The
scalar path then re-evaluates the model. P2's lane path refuses those
amplitudes with a typed error, because the equivalent is one model evaluation
per lane followed by a pack, which is slow. No MadGraph-validated process is
known to hit the reference path, so this matters only once C4's lane driver
meets a card that does.
