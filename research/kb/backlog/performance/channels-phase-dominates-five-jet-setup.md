---
type: Backlog Item
title: "integrate's channels phase takes 578 s on p p > 5j before any sampling"
description: "On main fd414a1, p p > 5j (945 channels, 355 subprocesses) spends 578 s in the channels phase, 24× the configurations phase and the largest fixed cost before VEGAS. It is unattributed."
area: performance
state: open
priority: medium
closes_when: "The channels phase on p p > 5j is attributed with the stage tool to named functions, and either cut by a measured factor with the artifact byte-identical, or its cost is shown to be inherent and recorded."
blocked_by: []
opened: 2026-12-09
tags: [integrate, channels, multijet, cost, campaign]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
Found by `vg-sprint-O-blockers` while scoping
the configurations-phase fix that merged as #320 (config groups formed once per flavour group).
Reported, not checked here. One run on main fd414a1, a release-debug build,
`-j 4 --fixed-budget --neval 2000 --no-maxima-scan`, with phase times from the
phase log:

| phase | p p > 5j |
|---|---|
| amplitude_probe | 99 s |
| channels | 578 s |
| configurations | 24.0 s |
| vegas (3 iterations, 4.35 M points) | 1976 s |
| bank | 36 s |

The card has 92 687 diagrams in 355 subprocesses and 945 channels. On card 986
(MLM DY 0–4 j, 4274 channels) the same phase raised RSS from 4.3 to 8.4 GiB on
the M3. Sprint O's B3b is measuring that memory, which may share a cause with
this time.

Stand-in split from `vg-sprint-O-speed`, reported and not checked here: on the
card 986 stand-in (release-debug, cloud host, `-j 4`), the channels phase took
365 s, of which 345 s was `use_run_card_scales` on the two 4-jet parts (125 s
and 219 s). Integrand builds and vetoes took under 1 s. Cloud wall times are
not timing evidence; the next step is the stage tool on 5j to confirm the split.
