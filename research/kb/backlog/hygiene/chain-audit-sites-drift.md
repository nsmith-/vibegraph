---
type: Backlog Item
title: "The per-point chain audit's site column drifts, and nothing checks it"
description: "per-point-chain-audit.tsv records a path:line per function. Edits move lines without a rewrite: on main at 027a2f2 hadronic.rs sites were already stale, and PR 292's --write moved 153 rows."
area: hygiene
state: open
priority: low
closes_when: "Either CI runs census_signatures --audit with a site check, so a stale site fails, or the site column is dropped or made line-free (path and function only). The choice is recorded in the audit concept."
blocked_by: []
opened: 2026-12-08
tags: [audit, census, ci, kb]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-08}
---
Found by `vg-sprint-N-chain` in sprint N's C4 (ii-c) (PR 292). At main
027a2f2, `Channels::input` sat at `hadronic.rs:301`, but the audit TSV said 298.
`scripts/census_signatures.py --audit` checks that every census function has
a verdict. It does not check sites, and neither does `kb-lint`.
