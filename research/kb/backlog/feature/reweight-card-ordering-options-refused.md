---
type: Backlog Item
title: "The reweight-card parser refuses change keep_ordering and change identical_particle_in_prod_and_decay"
description: "MadGraph's reweight card can set keep_ordering and identical_particle_in_prod_and_decay (average, max, crash). vibegraph refuses both. CMS's TT01j2lBSMRef card sets neither."
area: feature
state: open
priority: low
closes_when: "Both options parse, and either change the pairing-weighted ratio to MadGraph's rule for that setting with a per-event test, or are refused with a message naming the option and what vibegraph computes instead."
blocked_by: []
opened: 2026-12-18
tags: [reweighting, decay-chains, identical-particles, madgraph-compat]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-18}
---
Found by `vg-sprint-O-physics` in P4 (#349). MadGraph's reweight module
(`reweight_interface.py`) permutes identical final-state particles that have
different mothers, and combines the permutations by
`identical_particle_in_prod_and_decay` (default `average`; also `max`,
`crash`). `keep_ordering` turns the permutation off. vibegraph's parser
refuses both `change` lines today.

vibegraph's own ratio is the whole pairing-weighted weight, not MadGraph's
average over permutations, so a card that sets either option asks for a rule
vibegraph does not compute. A refusal that names this is the small fix.
