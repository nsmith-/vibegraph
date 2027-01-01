---
type: Backlog Item
title: "Which σ an aMC@NLO gridpack prints, and how biased it is, is not pinned for a survey"
description: "The survey would compare against the σ a gridpack's log prints after event collection; aMC@NLO's combination reads low at loose accuracy and its event step drops overweights: up to 4% with two jets."
area: validation
state: open
priority: medium
closes_when: "For one FxFx gridpack log the printed σ is traced to the step and the combination that made it, its bias is bounded from the sprint's two integrations, and the survey's pass rule for NLO rows says which reading it uses."
blocked_by: []
opened: 2027-01-01
tags: [nlo, fxfx, gridpacks, reference, amcatnlo]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: record, resource: "../../sprints/fxfx-drell-yan/closeout.md", title: "fxfx-drell-yan record, What the references taught"}
  - {id: r8, resource: "../../sprints/fxfx-drell-yan/sessions/R8-report.md", title: "fxfx-drell-yan R8 report"}
---
The survey's rule is five seeds, each within three of the reference's errors, against
the gridpack's own printed cross section. For an aMC@NLO gridpack that is "the last
final σ printed after event collection"
([log](../../sprints/fxfx-drell-yan/log.md)).

The sprint found that number to be a biased estimator
([record](../../sprints/fxfx-drell-yan/closeout.md)): iterations are combined with
weights 1/error, which reads low where an iteration misses a peak (the two-jet
absolute integral of the merged run 4% low as quoted; the normalisation of the first
step 403.7 pb against 417.8 at the event step), and the event step drops the weight
above the unweighting bound ([R8](../../sprints/fxfx-drell-yan/sessions/R8-report.md)).
Which of these enters the printed total of a gridpack's log is not traced. A CMS
gridpack is made at a looser accuracy than the sprint's reference, so the bias may be
larger there, and a pull rule would then fail rows on the reference's account.

vibegraph's number is the sum of S and H over the multiplicities before the shower's
veto, the same definition.
