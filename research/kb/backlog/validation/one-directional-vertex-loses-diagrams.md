---
type: Backlog Item
title: "A vertex whose conjugate the model lacks gives diagrams to the wrong charge state"
description: "With only [t~, b, V+] in a model, MadGraph has the V+ process and vibegraph the V- one. The lost diagrams are silent when others remain. Found on a toy; two public model families have such a vertex."
area: validation
state: open
priority: high
closes_when: "On a toy with a vertex in one direction only, each process and its conjugate have MadGraph's diagrams, or a process that would lose one is refused by name; and the public models with such a vertex are listed with the outcome."
blocked_by: []
opened: 2027-01-02
tags: [ufo, diagrams, convention, hermiticity, silent]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Found by sprint P's A1. Enumeration reads a vertex's particles all-incoming, and the UFO lists them
all-outgoing. In a Hermitian model the conjugate vertex makes up for it, with
[the partner's coupling](../../sprints/v06-backlog-sweep/decisions/P22-charged-vertices-follow-madgraphs-reading.md). Without one, `u d~ > w+ z` on a toy that has only
`[ut~, dt, wt+]` has no diagrams here and does in MadGraph, and `d u~ > w- z` the reverse.

Sprint P refuses the diagrams that should not be there and warns about the model. The lost ones remain.
Known families: `Vector_Triplet_free_Width` (`t~ b Vc+`) and `RPVMSSM_UFO` (`t~ d~ sd3~`, whose conjugate has
another coupling order).

**A1's proposal (2027-01-02, sprint P):** give feyngraph each vertex with antiparticles in place of its particles. Its incoming reading then matches what MadGraph's outgoing reading matches, which should give MadGraph's graphs for every
model, and make the partner matching with its shares and two refusals unnecessary. It changes the slot order of every vertex: one change of convention, with every row as its test. An argument, not a measurement. Since sprint P
enumeration warns about such a model ([P22](../../sprints/v06-backlog-sweep/decisions/P22-charged-vertices-follow-madgraphs-reading.md)).
