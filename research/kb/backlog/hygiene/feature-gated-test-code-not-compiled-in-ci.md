---
type: Backlog Item
title: Test code gated on extended-validation is not compiled by CI's default gates
description: "CI's clippy and test build without features, so a struct field added in a PR passes CI and breaks only validate.sh's feature-gated build; #362 hit this on four DiagramSet literals."
area: hygiene
state: needs-user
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

**State, 2027-01-02 (sprint P).** CI's `test` job now runs clippy on every target with
both features. A commit that breaks a gated caller, and one that breaks a gated literal,
fail that step and pass the older ones
([G1 report](../../sprints/v06-backlog-sweep/sessions/G1-report.md)). That was shown on a cloud
machine, not by a pull request that goes red, which the clause above asks for. The
owner decides whether it is enough, or opens such a pull request.
