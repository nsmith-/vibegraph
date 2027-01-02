---
type: Backlog Item
title: "The logarithmic τ map costs some multi-leg QCD processes up to 1.5 times the time"
description: "auto draws τ logarithmically from three legs on, which cures the operator terms. g g > t t~ g g pays 1.5 times the time, and three operators were only compared with the other map."
area: performance
state: open
priority: low
closes_when: "auto takes a map that reaches the top on dimension-6 and dimension-8 interference and on a positive squared term, five seeds each against a reference that does not share the map, and no Standard Model card's error at equal cost gets worse."
blocked_by: []
opened: 2027-01-02
tags: [tau-map, eft, interference, vbs, auto]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: src, resource: "../../sprints/v06-backlog-sweep/sessions/I1-report.md", title: "I1 report, sprint P, section 3"}
---
**The defect is fixed** ([P24](../../sprints/v06-backlog-sweep/decisions/P24-log-tau-from-three-legs-on.md), sprint P): `auto` takes the logarithmic map from three final-state legs on, and the cards that were refused run.

Two parts of `closes_when` are not met:

- **Equal cost.** To one error, `g g > t t~ g g` takes about 1.5 times as long as on `1/τ²`, and `g g > t t~ g` and `u u~ > w+ w- g` about 1.25 (read before the pair-mass bound). A map that mixes both draws was measured and is not better.
- **References.** Only the quartic operator `T1` has one that does not share the map (σ̂ folded with the PDFs, −188.0(7) ab, and MadGraph's survey). `M7`, `cW` and the positive term were compared with the other map alone.

If P24 is confirmed with its price, the first part falls away.
