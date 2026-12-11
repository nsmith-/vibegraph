---
type: Backlog Item
title: "Keeping every pairing of identical particles across decays is not a configurable choice"
description: "vibegraph always keeps every pairing, where MadGraph keeps one with identical_decay_chain_factor. A flag for the single pairing would let a user probe the effect, likely negligible on many cards."
area: feature
state: open
priority: medium
closes_when: "A run card option selects MadGraph's single pairing (its legs, its identical_decay_chain_factor, its cut_decays exemption) or the every-pairing default, the artifact records the mode and refuses reuse across modes; the single-pairing mode matches MadEvent's σ on the decay_chain reference rows over ≥5 seeds, and the two modes' σ difference is recorded on g g > z u u~, z > u u~ and one CMS card."
blocked_by: []
opened: 2026-12-11
tags: [decay-chains, identical-particles, madgraph-parity, cut-decays, reweighting]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-11}
sources:
  - {id: concept, resource: "../../process/identical-particles-across-decays.md", title: "Keep every pairing of identical particles across decays"}
  - {id: rw, resource: "reweight-refused-with-pairing-weighted-cut-decays.md", title: "The reweight refusal on pairing-weighted cards"}
  - {id: veto, resource: "onshell-veto-with-pairing-weighted-cut-refused.md", title: "The '$' veto refusal on pairing-weighted cards"}
---
Raised by the user on 2026-12-11, while placing the reweight refusal in v0.5.0.
The every-pairing treatment is a registered deviation from MadGraph
([identical particles across decays](../../process/identical-particles-across-decays.md)),
and on `g g > z u u~, z > u u~` it reads +0.60% above MadGraph. The user expects
the difference to be negligible on many cards, and wants a switch to measure
it rather than infer it.

A single-pairing mode would also sidestep both pairing-weighted refusals:
with one pairing there is no per-pairing share, so a reweight card is a plain
\|M\|² ratio ([reweight](reweight-refused-with-pairing-weighted-cut-decays.md))
and a `$` veto applies to the one amplitude
([veto](onshell-veto-with-pairing-weighted-cut-refused.md)).

Decided by the user on 2026-12-11:
- The option lives in the run card.
- The default stays every-pairing, because it is the more complete physics.
- The grid artifact records the mode, so a grid cannot be reused across modes.
