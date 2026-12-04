---
type: Backlog Item
title: "A dead part's survey-vs-trained log line prints about a hundred zeros"
description: "For a part whose survey and trained σ are both 0, integrate logs \"α-survey 0 ± 0 b over 1 iterations, trained 0.0000…\" with about 100 zeros, instead of a short dead-part line."
area: hygiene
state: open
priority: low
closes_when: "A part whose survey and trained σ are both exactly 0 logs a short line naming it as dead, pinned by a test on a toy with one dead part."
blocked_by: []
opened: 2026-12-04
tags: [logging, multiplicity, alpha-survey]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-04}
---
Seen on card 232's γ+1j part, which is exactly dead, in sprint M's S5 baseline
at main d78dacf4. The line comes from the per-part survey-against-trained
report in `vibegraph-cli/src/integrate.rs` (about line 2019). It formats a
zero σ at a precision chosen for a nonzero error.
