---
type: Design Decision
title: "P14: a negative coupling-order value under == or > is refused"
description: "QED==-1 and QED>-1 end in an error that names the constraint. MadGraph refuses the first, and reads the second as a squared constraint relative to the lowest order, which vibegraph already refuses."
decided: 2027-01-02
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: draft
tags: [sprint-p, coupling-orders, diagrams, refusal]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: g2b, resource: "../sessions/G2b-report.md", title: "G2b report, part B"}
---
Turns cards that ran into refusals. **To be confirmed by the user.**

**Question.** Both forms were accepted and compared literally, without a warning. On a model with
negative orders `QED>-1` then kept 28 diagrams where MadGraph keeps 16. What should they do?

**Options.**
- **Refuse both by name (chosen).**
- **Reproduce `>`.** MadGraph turns `ORDER>v` into `ORDER^2>2v` and counts from the lowest order
  present. vibegraph refuses that squared form already, because its target cannot be derived again from the
  recorded diagrams. That refusal would have to go first. Matching only the number of diagrams could still
  give a wrong |M|².
- **Keep the literal comparison.** It is silent, and different from MadGraph.

**Precedent.** `NegativeSquaredOrder` refuses the squared forms, and a MadGraph reading that is not
reproduced is refused
([policy for MadGraph defects](../../../validation/madgraph-defect-policy.md)).

**What users will notice.** An error for `ORDER==v` and `ORDER>v` with a negative `v`. `ORDER<=v` and `ORDER=v`
still work with a negative value. On a model without negative orders the constraint `ORDER>v` does
nothing and can be left out. The refusal is slightly too wide: in a decay line, or beside an explicit squared
constraint on the same order, the literal comparison would be right.

**To undo.** Revert 2cca548f alone.
