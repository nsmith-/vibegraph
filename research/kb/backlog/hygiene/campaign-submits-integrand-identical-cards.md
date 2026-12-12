---
type: Backlog Item
title: "Campaign batches submit cards whose integrand is identical, running the same job twice"
description: "v0.4.1's 14-job batch held two duplicate pairs (706/764, 703/761): same proc, param and model, run cards differing only in MG-only fields or line order. 706 cost 31.6 h to repeat 764."
area: hygiene
state: open
priority: low
closes_when: "Campaign submission keys each card on the inputs vibegraph reads (proc, param, model tree, and the run card's parsed fields it uses) and submits one job per key, recording the other card ids against it."
blocked_by: []
opened: 2026-12-13
tags: [campaign, batch, cms, gpdb]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-13}
---
Found by `vg-validator` in campaign `v041-1009-s1g` (v0.4.1).

- **706 and 764** (VBS_ssWW_M7Int): proc, param and model sha256 are equal,
  and the run cards differ (f0553f38 vs 6d911967) in a field vibegraph does
  not read. Both were refused with character-identical text after 113 917 s
  and 111 068 s, at the same point counts.
- **703 and 761** (VBS_ssWW_M0Int, el8 and el9 gridpacks): proc and param
  are byte-identical, the model trees hash identically, and the run cards
  differ only in the order of the `hidden_parameter` lines. Parsed as sorted
  key=value sets, they are equal. A point-for-point match is expected, not
  yet confirmed.

CMS publishes the same physics for several OS builds, so gpdb holds such
pairs by design. The batch should collapse them before submission.
