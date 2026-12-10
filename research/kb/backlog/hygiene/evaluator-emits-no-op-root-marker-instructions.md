---
type: Backlog Item
title: "The evaluator emits the Flows/Hels/Configs root markers as no-op instructions"
description: "Program::build lowers the root marker nodes to Instr::Flows/Hels/Configs, which run.rs dispatches to an empty arm. Liveness and read-out already handle them at compile time."
area: hygiene
state: open
priority: low
closes_when: "Compiled programs carry no Flows/Hels/Configs instructions, with the root nodes kept in the AST for read-out and liveness, |M|² unchanged under the extended-validation gates, and any instruction census or N_KINDS assertion updated."
blocked_by: []
opened: 2026-12-10
tags: [evaluator, layout, program, cleanup]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-10}
---
Reported by a local session that dumped compiled programs for a VM explainer
animation, on main 453489c5. Checked here only by grep: `layout.rs:1094–1095`
lowers `Op::Hels`/`Op::Configs` to instructions, `run.rs:1585` gives
`Instr::Flows | Instr::Hels | Instr::Configs` an empty arm, and
`roofline.rs:403` filters them out of its accounting.

Reported counts, not checked here: for `e+ e- > mu+ mu-` the pruned
4-helicity program has 49 instructions, 5 of them no-ops (4 Configs, 1 Hels).
The single-helicity program has 1 Configs out of 25. An expanded program
carries one Configs per surviving helicity combination.

Why they can go: `layout.rs::liveness` (around line 601) walks
`readout_combinations` and pins every amplitude and configuration slot via
`live_end`. The read-out locates values through `RootKind` and
`amp_locs`/`amp_weights`, and `arena_reads` already returns `&[]` for these ops.

Suggested shape: keep the root nodes in the AST and skip them when emitting
`instrs`/`dest`. `InstrKind::Flows/Hels/Configs` and their `kind()` slots may
then go. Before renumbering, check the `kind()`-is-identity-on-the-tag
constraint in
[evaluator-program-layout](../../performance/evaluator-program-layout.md).

The payoff is a clearer program listing. The speed gain is expected to be
negligible (one dispatch per helicity combination) and is unmeasured.
