---
type: Backlog Item
title: "The α-survey disagreement warning explains only a trained σ below the survey"
description: "integrate warns when a part's trained σ and α-survey differ beyond their errors, on either sign, but its text explains only a trained σ below the survey. Card 986 printed it for a pull of +1.64."
area: hygiene
state: open
priority: low
closes_when: "The warning's explanation depends on the pull's sign, or is phrased for both, and a test pins the text for a positive and a negative pull."
blocked_by: []
opened: 2026-12-09
tags: [cli, diagnostics, survey]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
`compare_surveys` in `vibegraph-cli/src/integrate.rs` warns with "a trained σ
below its survey can be grids that adapted away from a region the survey
sampled" whenever `disagrees_with` holds, whatever the pull's sign.

On card 986's τ-mass 2-jet part (the M3 session's run on main fd414a11), the
survey read 119.5 ± 3.6 pb, training read 128.4 ± 4.1 pb, and the pull was
+1.64, yet the warning gave only the "below" explanation. A trained σ above
its survey has its own reading: the survey's untrained grids under-sampled a
region that training found.
