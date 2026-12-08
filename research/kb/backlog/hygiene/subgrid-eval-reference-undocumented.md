---
type: Backlog Item
title: "Subgrid::eval survives only as a test reference, and its doc comment doesn't say so"
description: "Since P4, pdf::alphas::Subgrid::eval and interval_below are #[cfg(test)], reached only through GridAlphaS::at_q2_by_subgrid; Subgrid::eval has no doc comment naming it as the reference."
area: hygiene
state: open
priority: low
closes_when: "Subgrid::eval's doc comment states that it is the per-subgrid reading the flattened Intervals table is tested against, or the pair is removed and the tests compare against another reference."
blocked_by: []
opened: 2026-12-08
tags: [docs, pdf, alphas, tests]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-08}
---
Found by `vg-sprint-N-chain` in sprint N's P3c census regeneration and again in
C4 (ii-c). Production αs reads `pdf::alphas::Intervals::eval`. The test
reference `GridAlphaS::at_q2_by_subgrid` is documented as the reading the
flattened table replaces, but `Subgrid::eval` itself is not.
