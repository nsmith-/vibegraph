---
type: Backlog Item
title: "Card messages around NLO runs name the wrong cause"
description: "Four places where a card of one kind meets a process of the other and the message does not say so: run-card inspection, no run card, an aMC@NLO card on a tree process, a doubled warning."
area: feature
state: open
priority: low
closes_when: "Each of the four cases prints one message that names the mismatch between the card's kind and the process, pinned by a test per case."
blocked_by: []
opened: 2027-01-02
tags: [nlo, cards, cli, messages]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-02}
---
Found by the session that made `vibegraph integrate` read aMC@NLO's run card and
choose its mode from the cards.

- `vibegraph run-card` reads every card as a leading-order one and reports the
  names of aMC@NLO's as unknown.
- A `[QCD]` process without a run card gets MadGraph's leading-order default card
  and is refused for its settings.
- A leading-order process with aMC@NLO's card is told "unknown run-card
  parameter", not that the card is for another kind of process.
- Where the loops are chosen without an option, the param card is bound to two
  models in turn and a warning about it appears twice.
