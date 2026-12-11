---
type: Backlog Item
title: "The group proposal reads PDFs per point, scalar, as often as the drawn terms do"
description: "On clustered rows group_prior looks up PDFs one point at a time; on jj_default that is 120 992 calls and 525M Ir in a 4000 × 4 run, about the drawn terms' own PDF cost."
area: performance
state: open
priority: medium
closes_when: "group_prior's PDF reads are packed across points (or shared with the drawn term's), or a measurement records why not; grids byte-identical at --lanes 1 and 4, and VEGAS ns/eval at --lanes 4 re-measured on jj_default, llj_dyn, llj_mlm_merged and ttx_decay_chain_dyn."
blocked_by: []
opened: 2026-12-11
tags: [pdf, lanes, clustering, proton, cost]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-11}
---
Found by `vg-sprint-O-speed` in S2's callgrind (`--lanes 4`, `--fixed-budget
--neval 4000 --niter 4`, release-debug x86-64-v3, cloud). On jj_default the
group proposal's scalar PDF reads are 120 992 calls and 525M Ir, about the
same as the drawn terms' reads that S2 packs.

Whether packing pays depends on the lane PDF read being cheaper than four
scalar ones. In S2's measurement it retired 1.5–1.9× the instructions
([llj-mlm-lane-pdf-read-costs-more](llj-mlm-lane-pdf-read-costs-more.md),
[scalar-libm-in-lane-path](scalar-libm-in-lane-path.md)), so this waits on
that answer in time, not Ir.
