---
type: Backlog Item
title: "No banked row replays a photon + jets MLM sample through vibegraph's cuts, and the MLM record replay gates no matched row"
description: "validate_mlm_records rebuilds MLM records on DY and tt̄ rows only, never checks cut acceptance, and fails a field when any candidate disagrees; the 4-jet replay showed all three matter."
area: validation
state: open
priority: medium
closes_when: "A banked MadEvent 3.7.1 row of p p > a j + 0–2 jets, MLM-matched with card 252's cuts and use_syst = T, is in a published refdata bundle; validate_mlm_records checks every banked MLM event against vibegraph's compiled cuts, with one mutation per cut that rejects events and is named; and a field passes on the best-matching candidate configuration, with the matched rows that then agree gated."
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

## Scope set by the user (2026-11-30)

The committed sample is a banked reference row, not a gridpack's events:
`validate_mlm_records` already replays the banked MLM rows (`pp_to_llj_mlm`,
`pp_to_ll_0j2j_mlm`, `pp_to_ttx_0j1j_mlm`, `pp_to_llj_xqcut_only`), and the
bundle holds MadGraph 3.7.1 runs only. The new row is γ + 0–2 jets, which
covers every cut and the matching path on a photon card at the cost of the
existing 0–2-jet rows. Sprint M's PR O6.
