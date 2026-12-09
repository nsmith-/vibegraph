---
type: Backlog Item
title: "Clustered rows look up PDFs one point at a time per drawn group term"
description: "On clustered and MLM rows at --lanes 4, each drawn flavour-group term looks up its PDFs scalar per point. PDFs are 17–52% of those rows' VEGAS time at N = 4 (p p > j j 51.6%)."
area: performance
state: open
priority: medium
closes_when: "The drawn group terms on the clustered route look up PDFs for a pack of points, or a measurement records why they cannot; per-lane values are bitwise equal to the scalar lookup (or within the stated tolerance, if scalar-libm-in-lane-path has moved the lookup off bitwise), and VEGAS ns/eval at --lanes 4 is re-measured on jj_default, llj_dyn, llj_mlm_merged and ttx_decay_chain_dyn."
blocked_by: []
opened: 2026-12-09
tags: [lanes, simd, pdf, clustering, mlm]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
At `--lanes 4` Drell–Yan and Z + jet look up PDFs with `try_xfx_all_lanes` on
packs that are about 99% full. On the clustered rows the PDF work sits in
`drawn_group_term` → `pack_xfx_all`, per point, after scalar clustering has set
that point's scale. perf time shares at N = 4 (vg-validator, main 13242fd):
p p > j j 51.6%, p p > l+ l- j 26.5%, MLM 25.0%, t t~ 17.5%.

The term's factorisation scale comes from that point's clustering, so a pack
needs the clustered scales of its points first: the term stage would gather
four clustered scales, then look up the pack. Bucketing by drawn group
(#293) already groups points that share a subprocess.

Sources: core's close-out callgrind frame reads; perf breakdown in
`nsmith-/vibegraph-valdb` `steering/c4iii-lanes` @ 40afbe9.
