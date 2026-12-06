---
type: Backlog Item
title: "CI's fast clippy step never compiles the extended-validation suites"
description: "ci.yml lints without the extended-validation feature, so a PR that breaks only feature-gated tests passes every fast gate and fails only in banked, about 90 minutes later."
area: hygiene
state: open
priority: low
closes_when: "CI's clippy step (or a second fast step) lints with vibegraph/extended-validation and vibegraph-lib/extended-validation, as toolchain-bump.yml's gate already does, and AGENTS.md's lint gate names the same command."
blocked_by: []
opened: 2026-12-06
tags: [ci, clippy, extended-validation, lints]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-06}
---
Found by `vg-sprint-N-core` in sprint N's C2. C2 removed a VEGAS draw that only
the feature-gated `validate_*` suites still called. `fmt`, `clippy` and the
hermetic suite all passed, and the break surfaced only when `pixi run
--skip-deps validate` compiled the gated tests. In CI that compile happens in
the `banked` job, which waits on `test` and runs for about 90 minutes.

`ci.yml`'s clippy step is
`cargo clippy --workspace --all-targets --locked -- -D warnings`.
`toolchain-bump.yml` already runs a second gate with
`--features vibegraph/extended-validation,vibegraph-lib/extended-validation`.
Adding that line to `ci.yml` moves the failure to the fast lane. The dev
sessions now lint with `--all-features` by hand.
