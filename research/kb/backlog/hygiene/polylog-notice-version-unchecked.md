---
type: Backlog Item
title: "Nothing compares the polylog version in the notices with Cargo.lock"
description: "THIRD-PARTY-NOTICES names polylog 2.6.0, an LGPL dependency, in two places; a dependency bump leaves it wrong silently."
area: hygiene
state: open
priority: medium
closes_when: "A hermetic test reads polylog's version from Cargo.lock and fails when THIRD-PARTY-NOTICES names another."
blocked_by: []
opened: 2026-12-31
tags: [licensing, lgpl, dependencies, release]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: h1, resource: "../../sprints/one-loop-engine/sessions/H1-report.md", title: "one-loop-engine H1 report, Found 2"}
  - {id: l1, resource: "../../sprints/one-loop-engine/sessions/L1-report.md", title: "one-loop-engine L1 report, Found 1"}
---
The notice tells a recipient which source to modify and relink, so the version is part of
what the LGPL asks for ([licensing](../../tooling/licensing.md)).
`long_version_carries_every_required_notice` (`vibegraph-cli/src/main.rs`) checks that the
notice is there, not that its version is the linked one ([H1](../../sprints/one-loop-engine/sessions/H1-report.md)).
