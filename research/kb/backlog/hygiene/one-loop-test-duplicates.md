---
type: Backlog Item
title: "Test constants and the loop_sm path are repeated across modules"
description: "N_F is defined in three test modules of nlo/, and the path of loop_sm in six test files."
area: hygiene
state: open
priority: low
closes_when: "One test helper gives the loop_sm path to the library tests and one to the integration tests, and nlo/'s test modules share N_F or name it for what each needs."
blocked_by: []
opened: 2026-12-31
tags: [nlo, one-loop, testing, duplication]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: h1, resource: "../../sprints/one-loop-engine/sessions/H1-report.md", title: "one-loop-engine H1 report, Found 5"}
---
[H1](../../sprints/one-loop-engine/sessions/H1-report.md): `const N_F` is in `nlo/dipole_cut_tests.rs`, `nlo/insertion/tests.rs` (4) and
`nlo/virtuals/tests.rs` (5). The path of `loop_sm` is in `oneloop/testing.rs`, three test
modules of `oneloop/`, `nlo/integrand/loop_accuracy_tests.rs` and
`tests/common/loop_provider.rs`; the last two cannot see a `cfg(test)` item of the engine.
[Bundling the loop model](../feature/loop-model-not-bundled.md) would remove most of the
second kind.
