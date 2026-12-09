---
type: Backlog Item
title: "bench_reweight.py reports reweighting cost as a wall-time difference, which mixes in generate's own parallelism"
description: "The reweight cost is generate's wall with reweighting minus wall without. When the no-reweight run's thread use changes, the cost moves though reweighting's CPU does not (v0.4.0, x86)."
area: hygiene
state: open
priority: low
closes_when: "validation/madgraph/bench_reweight.py reports reweighting cost from CPU time (user+sys) next to the wall difference, and the README and reweighting-cost-vs-madgraph quote the CPU figure or say which one they quote."
blocked_by: []
opened: 2026-12-09
tags: [bench, reweighting, measurement, tooling]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
Found by `vg-validator` in the README re-measure at v0.4.0 (2026-12-09).
Reweighting's CPU cost over the no-reweight run is unchanged from v0.2.1:
- `ee_ttx_smeft` joint: 32.7 µs/event at both versions;
- the 45-point basis, plain build: exact 289 against 293, joint 92 against
  96 µs/event.

The no-reweight `generate` run became more parallel on the e+e− rows. For
`ee_tth_ymt` its wall went from 0.93 s to 0.73 s at equal CPU. The wall
difference the tool reports therefore grew, from 5.3 to 7.8 µs/event, with no
change in reweighting.

The M3 Max finding in
[reweighting-lost-parallel-overlap](../performance/reweighting-lost-parallel-overlap.md)
is read through the same tool, and may be partly this artefact.
