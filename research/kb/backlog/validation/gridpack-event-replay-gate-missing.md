---
type: Backlog Item
title: "No gate replays a CMS gridpack's own MadGraph events through vibegraph's cuts, MLM records and αs/PDF factor"
description: "The 4-jet investigation's scratch replay found zero disagreements on cards 232 and 252 in seconds and each cut mutation was caught; no committed gate keeps that oracle running."
area: validation
state: open
priority: medium
closes_when: "A gate replays a committed small LHE (about 2000 events) from at least one MLM-matched CMS gridpack, with its run and param cards, through the production cuts, the MLM clustering veto and the <totfact> path, reporting the best-matching candidate configuration per event; it passes on the committed sample, and a cut mutation (e.g. htjmax) and a reverted scale fix each make it fail."
blocked_by: []
opened: 2026-11-29
tags: [validation, mlm, cuts, scales, cms, gridpack, per-event, oracle]
generated: {by: claude-code/claude-opus-5-5, at: 2026-11-29}
---
Recommended by `vg-validator` after the 4-jet investigation
(`four-jet-photon-cards-confidently-low-at-campaign-budget`), as the most
valuable of its scratch harnesses to keep.

The harness was `validate_mlm_records` adapted to a gridpack: the gridpack's
restriction, param card and PDF set, and vibegraph's own forests. On card 252
(2000 and 20000 events) and card 232 (2000), vibegraph's cuts accepted every
MadGraph event, the clustering vetoed none, and `<totfact>` matched to about
2e-7 on every event with a reproducing candidate. It costs seconds and needs no
sampling, and each mutated cut (htjmin, htjmax, pta, draj, xqcut) rejected
events and was named as the rejector.

Two things to settle when it is built:
- **Best candidate.** An event can have several candidate configurations. The
  scratch harness reported a field as off when any one disagreed (card 252's
  20000-event sample had one event with an exact candidate and a 14%-off one).
  The gate takes the best candidate.
- **The sample.** Commit about 2000 events per card, or more at γ+4j, which is
  145 of 2000 on card 252. Running the gridpack (runcmsgrid) took 6 minutes for
  2000 events on 2 cores, so the sample is generated once and committed.

The saved harness is in `vg-validator`'s scratchpad (`harness-4jet/`).
