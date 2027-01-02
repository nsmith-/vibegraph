---
type: Backlog Item
title: "Events lose every resonance line where a diquark is on shell"
description: "Where an on-shell triplet or sextet has daughters whose colour lines do not fit, the event is written without any status-2 particle, the Ws included: 1237 of 2000 events on CMS card 555."
area: feature
state: open
priority: high
closes_when: "An event with an on-shell diquark carries the status-2 lines MadEvent writes, its colour lines included, for a triplet at an epsilon vertex and for a sextet; the joint distribution of the mother records agrees with MadEvent on the public toy; and a resonance that cannot be written does not remove the others."
blocked_by: []
opened: 2027-01-02
tags: [lhef, resonances, diquark, epsilon, sextet, colour-flow]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: d1, resource: "../../sprints/v06-backlog-sweep/sessions/D1-report.md", title: "D1 report, sprint P, 'The 38 CMS cards' and 'Found in the last part'"}
---
MadEvent writes a triplet at an epsilon vertex with a new colour line (`0 503` over daughters `501 0` and `502 0`), and a sextet with two (`502 -501`). `lhef/resonance.rs` finds that
the daughters' lines do not fit and drops all intermediates of the event. On the toy these are all 2000 `d3` and `d6` events, and 243 of 2000 suu events. σ and the final state are right.
A shower that reads such an event does not know the W's mass constraint.
