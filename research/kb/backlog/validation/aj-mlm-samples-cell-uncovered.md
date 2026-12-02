---
type: Backlog Item
title: "The γ+jets MLM sample is not compared with MadEvent in distributions"
description: "pp_to_aj_0j2j_mlm's samples cell is declared uncovered: validate_mlm_records replays cuts and the event record, but nothing compares vibegraph's generated γ+jets events with the banked ones."
area: validation
state: open
priority: low
closes_when: "A samples gate compares generated pp_to_aj_0j2j_mlm events with the banked refdata-15 run (photon pT and η, jet pT, ΔR(γ,j), HT and the clustering scales, as binned χ²), writes the row's samples cell, and the manifest tier moves from uncovered to banked."
blocked_by: []
opened: 2026-12-02
tags: [mlm, photon, samples, distributions]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-02}
sources:
  - {id: ttx, resource: "ttx-mlm-sample-untested-in-distributions.md", title: "The ttx MLM row's same gap"}
  - {id: replay, resource: "aj-mlm-record-replay-misses-tie-and-permutation.md", title: "The aj record replay gap"}
---
Sprint M's O6 banked `pp_to_aj_0j2j_mlm` in refdata-15. `validate_mlm_records`
gates its cuts (with per-cut mutations), the QCD power, the stale heads and a
compared-event floor. That gate checks the record of each event MadEvent wrote,
not vibegraph's own sample, so the row's `samples` cell is declared
`uncovered` in the manifest. Card 252's photon + jets production is the use
case the row exists for, so a distribution comparison through `generate` is
the oracle that row still lacks.

Before shapes are compared, check the banked run's survey setting: the
[ttx row](ttx-mlm-sample-untested-in-distributions.md) found that a
default-survey MadEvent sample can be under-integrated in one channel.
