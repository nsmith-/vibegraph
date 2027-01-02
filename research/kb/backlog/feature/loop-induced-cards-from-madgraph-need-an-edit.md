---
type: Backlog Item
title: "MadGraph's cards for a loop-induced process do not run unchanged"
description: "MadGraph writes nhel = 1 into the run card of a loop-induced process, which the reader refuses; no run-card value means the scale sqrt(m_H² + pT²); more than two outgoing particles are not mapped."
area: feature
state: open
priority: medium
closes_when: "A run card as MadGraph writes it for a loop-induced process is accepted (nhel = 1 read as helicity sampling or summed with a note), and what is still refused is refused by name with a test."
blocked_by: []
opened: 2027-01-02
tags: [loop-induced, cards, run-card]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-02}
---
Found by the session that built loop-induced leading order. `nhel = 1` asks
MadEvent to sample helicities; here every helicity is summed at each point, so the
value changes nothing in the result and can be accepted with a note. The command
supports two outgoing particles; with massive quarks in the loop an s-channel
resonance would need a mapped channel.
