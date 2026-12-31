---
type: Backlog Item
title: "The quoted K error of the W row is about 25% small at 400k × 6"
description: "wp13_mlnu50's K scatters with χ²/dof 1.59 over 80 seeds at 400k × 6 points, one seed at −4.5σ; it is 0.60 over 20 seeds at 1.6M × 6. The mean shows no shift."
area: validation
state: open
priority: low
closes_when: "The heavy-tailed piece is identified and its error widened or its sampling improved, so that 80 seeds of wp13_mlnu50 at 400k × 6 scatter with χ²/dof within 1.0 ± 0.32 for K; or the cause is recorded as a known property of the row."
blocked_by: []
opened: 2026-12-31
tags: [nlo, statistics, quoted-error, heavy-tail]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: m2, resource: "../../sprints/nlo-fixed-order/sessions/M2-report.md", title: "nlo-fixed-order M2 report, Found 2"}
---
Seeds 8201–8220 and 11001–11060, pooled ([M2](../../sprints/nlo-fixed-order/sessions/M2-report.md)). No single part stands out:
virtual 1.23, real 1.20, collinear 1.24, Born 0.85. The Z window at the same budget
reads 0.90.

The gate's five seeds read χ²/dof 3.86 for this K against a limit of 5, so it runs
nearer its bound than the other rows. The gate takes the seed spread where it is
larger than the quoted error. The leading-order analogue is
[fixed-budget-sigma-err-is-unwidened](fixed-budget-sigma-err-is-unwidened.md).
