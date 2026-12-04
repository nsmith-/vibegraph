---
type: Backlog Item
title: "The unweighting pass reads the DY 0-jet part 0.6–0.9% below its integration"
description: "On p p > e+ e- plus e+ e- j at ptj 80, the generate pass's own @0 estimate sits 0.6–0.9% under the integration over 20 seeds, for buffer and quota alike. Which side is biased is open."
area: validation
state: open
priority: medium
closes_when: "A budget ladder (integration budget against scan maxima) shows which estimate moves. The biased side is fixed, or the offset is shown to shrink with budget and the gate tolerance records it."
blocked_by: []
opened: 2026-12-04
tags: [unweighting, statistics, budget-ladder, generate]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-04}
---
**What was seen.** These numbers come from sprint M's O7 evidence on #254 at
8bf5a41. The card was the tenfold-split `p p > e+ e-` + `e+ e- j` card at
ptj = 80, and the check was each part's own unweighting pass against its
integration.

- **Five seeds:** @0 pulled −1.82 under quota and −1.85 under buffer. Both
  are inside the gates.
- **20-seed probe on a fresh integration:**
  - @0 read −0.88% under quota and −0.57% under buffer.
  - Pulls, including the integration error, were −2.58 and −1.76.
  - Quota minus buffer was −0.7σ at @0 and +0.5σ at @1.

The offset is shared with buffer, so it predates the quota strategy. @1 shows
no matching offset.

**Candidates.**
- The integration's @0 is high.
- The pass's per-event weights are low against the scan maxima.
- Truncation at 0.003 is the wrong size for @0's tail.

A budget ladder separates them. Raise the integration budget and the
scan-maxima sample separately, and see which estimate moves. Read it against
the measured seed spread, not a fixed-seed pull.
