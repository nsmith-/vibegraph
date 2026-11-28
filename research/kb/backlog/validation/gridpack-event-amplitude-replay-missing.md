---
type: Backlog Item
title: "No gate compares |M|² against MadGraph standalone at a gridpack's own event momenta"
description: "The 4-jet investigation's scratch |M|² replay matched to 1e-7 on real γ+4j kinematics under the CKM-no-b-mass restriction and caught a wrong param card; the committed |M|² gates use synthetic points."
area: validation
state: open
priority: low
closes_when: "A gate evaluates |M|² for one subprocess per class at a committed gridpack sample's momenta, against MadGraph standalone run with the gridpack's restriction and param card, to 1e-6; and running MadGraph on its default param card makes the gate fail."
blocked_by: [gridpack-event-replay-gate-missing]
opened: 2026-11-29
tags: [validation, amplitudes, madgraph-parity, cms, gridpack, per-event]
generated: {by: claude-code/claude-opus-5-5, at: 2026-11-29}
---
Recommended by `vg-validator` after the 4-jet investigation, as moderate value:
the committed MadGraph |M|² gates already cover the amplitudes, so what this
adds is real-event kinematics, the `restrict_ckm_no_b_mass` restriction, and
param-card provenance.

The scratch replay ran MadGraph 3.7.1 standalone (`check_sa.f` reading points
from a file) against vibegraph's `eval_m2` × initial average / Π n_k! on cards
232 and 252, five γ+4j subprocesses each, and matched to 1e-7–1e-6. Left on its
default param card, MadGraph read every event at 1.0285790 = 132.507 /
128.8253, the aEWM1 ratio, which is the failure the gate's negative control
pins. It reuses the sample committed for `gridpack-event-replay-gate-missing`.

The diagram counts differ at identical |M|² (e.g. vibegraph 428, MadGraph 516),
likely a four-gluon-vertex counting convention.
