---
type: Backlog Item
title: "use_syst = T writes 145 inline weights per event, inflating the event file about ninefold"
description: "With MadGraph's default use_syst = T, p p > t t~ writes ~6 KB an event: 618 MB and 12.6 s for 100k events against 66 MB and 3.9 s with use_syst = F; MG7 keeps these weights in a separate file."
area: feature
state: open
priority: low
closes_when: "A measured decision is recorded: either an option writes the systematics weights outside the LHE (a side file keyed by event, with a reader test that reproduces the inline weights), or inline stays the only form with the size and time cost documented in the generate docs."
blocked_by: []
opened: 2026-11-30
tags: [systematics, lhef, generate, output-size, mg7]
generated: {by: claude-code/claude-opus-5-5, at: 2026-11-30}
---
Measured by the user on v0.2.3 (2026-11-30), `p p > t t~` at 13 TeV, 100k
events: with `use_syst = T` (MadGraph's default) `vibegraph generate` writes
145 weights inline per event, about 6 KB an event, 618 MB in 12.6 s; with
`use_syst = F`, 66 MB in 3.9 s. MadGraph7 stores the same weights in a separate
npy file.

Inline `<rwgt>` weights are what MadGraph 5's LHE consumers read, so moving them
is a format option, not a default change. The write time is tracked separately
in `systematics-write-dominates-cheap-generate`.
