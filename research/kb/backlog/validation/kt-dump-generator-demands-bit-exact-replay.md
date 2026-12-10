---
type: Backlog Item
title: "Three kT dump rows replay differently off the banking host and are excluded there"
description: "#317 compares replays to within 4 print units, but bbx_to_ccx_emmm_qcd0, uux_to_ccx_emmm_qcd0 and pp_to_bb_qcd2 still differ on Linux and are excluded off the bank host. Low priority."
area: validation
state: open
priority: low
closes_when: "The three rows excluded off the bank host replay within the comparison rule on Linux, or each difference is traced to a named cause in MadEvent and the exclusion kept with that cause."
blocked_by: []
opened: 2026-11-09
tags: [validation, kt-clustering, reproducibility, long-tier]
generated: {by: claude-code/claude-opus-5-5, at: 2026-11-09}
sources:
  - {id: iz2, resource: "../../sprints/v02-last-refusals/sessions/I-Z2-report.md", title: "I-Z2 report"}
---
#317 replaced the byte-identity check with a numeric comparison: structure
exact, |δy| ≤ 1e-4, boosted energies within 4 printed units of the event's
largest energy, other numbers within max(4 units, 1e-10 relative). On Linux,
5 of 8 rows pass. The other three are listed in `OFF_HOST_EXCLUDED` in
`gen_kt_cluster_dumps.py`, and off the bank host they report in full and exit 0:

- `bbx_to_ccx_emmm_qcd0`: Linux draws a different event sample.
- `uux_to_ccx_emmm_qcd0`: an energy differs by 6.24e-10 of E, 15.6 units.
- `pp_to_bb_qcd2`: boosts differ by |δy| up to 1.69e-3, the small-x branch of
  MadEvent's `get_betaz` cancellation (`research/upstream/madgraph-get-betaz-cancellation/`,
  #325), with scale-variation weights moving up to 6e-6.

The measurements behind each reason are in
[kt-cluster-dump-oracle](../../validation/kt-cluster-dump-oracle.md).

The user set this to low priority on 2026-12-10: the differences are a few
ulps of cross-platform floating point, amplified by MadEvent, and not worth
diagnosis time while the backlog holds physics and speed work. The two
`ccx` rows were not diagnosed.
