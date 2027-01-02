---
type: Backlog Item
title: "CI never compiles the extended-validation test targets"
description: "CI's clippy and test steps run without features, so a signature change can break a required-features validate_* target silently until someone runs the banked layer."
area: hygiene
state: needs-user
priority: medium
closes_when: "A CI job compiles every test target with --features extended-validation (cargo check or clippy, no banked data needed) and fails on a compile error there, shown by a PR that breaks one such caller and goes red."
blocked_by: []
opened: 2026-11-30
tags: [ci, extended-validation, tests]
generated: {by: claude-code/claude-opus-5-5, at: 2026-11-30}
---
`.github/workflows/ci.yml` runs `cargo clippy --workspace --all-targets` and
`cargo test --workspace` without features. The banked `validate_*` targets carry
`required-features = ["extended-validation"]`, so CI never builds them.

On 2026-11-30 sprint M's S1 changed `part_results`' signature. Its PR passed fmt,
clippy, the hermetic suite and CI, but `validate_hadronic.rs` no longer compiled
(two callers, lines 1104 and 5767). `vg-validator` found the break only when it
ran the banked layer.

Compiling these targets needs no reference data, so the fix is cheap: a CI step
with `cargo check --workspace --tests --features extended-validation`, or the same
features on the clippy step. Until a CI step does this, sprint briefs ask sessions
to run that check themselves before marking a PR ready.

**State, 2027-01-02 (sprint P).** CI's `test` job now runs clippy on every target with
both features. A commit that breaks a gated caller, and one that breaks a gated literal,
fail that step and pass the older ones
([G1 report](../../sprints/v06-backlog-sweep/sessions/G1-report.md)). That was shown on a cloud
machine, not by a pull request that goes red, which the clause above asks for. The
owner decides whether it is enough, or opens such a pull request.
