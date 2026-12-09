---
type: Backlog Item
title: "Reweighting evaluates one event at a time in f64, outside the lane-batched matrix element"
description: "Reweighter::ratios runs eval_m2 per event for the card point and each exact hypothesis, and node evaluations on the polynomial path, all scalar. Lanes gave the ME 3.3–3.6×."
area: performance
state: open
priority: medium
closes_when: "Events of one subprocess are reweighted in lane packs on the exact and polynomial paths, per-lane ratios match scalar within the reweight tests' tolerances, and the 45-hypothesis e+ e- > t t~ and a proton benchmark are re-timed at --lanes 1 and 4."
blocked_by: []
opened: 2026-12-09
tags: [reweighting, lanes, simd, generate, eft]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
Raised by the user on 2026-12-09. Sprint N lane-batched `integrate` only.
`generate`'s per-event work stayed scalar by design, and reweighting with it.

`Reweighter::ratios` (`vibegraph-lib/src/reweight/engine.rs`) runs per event:
- `eval_m2` at the card point;
- one `eval_m2` per hypothesis on the exact path (`exact_ratios`);
- the node evaluations behind `node_gram` on the polynomial path.

All of it is `f64`, one event at a time. That work is nearly all matrix
element, the part where lane evaluation measured 3.3–3.6× in sprint N, so the
ceiling here is much higher than on the clustered integration rows.

**What exists.**
- `BoundAmplitude::broadcast_lanes` and `eval_m2_lanes` already hold one
  card's couplings across lanes, as an exact hypothesis needs.
- Per-lane αs is in place from sprint N; the per-event αs set by
  `set_alpha_s` needs it.
- Accepted events of one subprocess can be packed the way the integrand
  buckets points by drawn group.

**What is new.** A lane version of the node Gram on the polynomial path, and
handling for the per-event helicity mode (`HelicityRatio::Event`), whose
combination differs per event. Related:
[reweight-k-evaluations-per-event](reweight-k-evaluations-per-event.md), which
changes the polynomial path's evaluation count. Do one first and record the
order.
