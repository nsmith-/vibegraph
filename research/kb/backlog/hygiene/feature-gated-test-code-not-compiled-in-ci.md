---
type: Backlog Item
title: Test code gated on extended-validation is not compiled by CI's default gates
description: "CI's clippy and test build without features, so a struct field added in a PR passes CI and breaks only validate.sh's feature-gated build; #362 hit this on four DiagramSet literals."
area: hygiene
state: open
priority: medium
closes_when: "CI compiles every target with the extended-validation features (a cargo check or clippy with --features vibegraph/extended-validation,vibegraph-lib/extended-validation, which needs no banked data), and a PR that breaks a feature-gated literal fails CI."
blocked_by: []
opened: 2026-12-24
tags: [ci, extended-validation, features, clippy]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-24}
sources:
  - {id: pr362, resource: "https://github.com/nsmith-/vibegraph/pull/362", title: "PR #362, Found 2"}
---
`helas/eval/rooting_soundness.rs` builds four `DiagramSet` literals under
`cfg(feature = "extended-validation")`. #362 added a field to `DiagramSet`;
its CI was green, and its first `validate.sh` run failed at compile (rc 101)
before any gate ran. That cost a run of about an hour.

The monthly toolchain-bump workflow already runs clippy with both
`extended-validation` features (`toolchain-bump.yml:102`). The per-PR `ci.yml`
does not. A compile-only step needs no reference data, since banked inputs are
read at run time. Its cost on CI is one more feature-set build; measure it
before choosing between `check` and `clippy`.

2026-12-31: 44 library tests of the one-loop engine and its loop model joined the gated code
([H1](../../sprints/one-loop-engine/sessions/H1-report.md)), so more of a refactor of `oneloop/` or `ufo/loop_model/` can break
unseen by the per-PR lint.
