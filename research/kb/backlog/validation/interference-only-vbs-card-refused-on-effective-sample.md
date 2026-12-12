---
type: Backlog Item
title: "Interference-only VBS cards 709 and 764 are refused by the effective-sample guard after their whole budget"
description: "On v0.4.1, 709 (ssWW_T1Int, 13.4 effective points, 9.8 h) and 764 (ssWW_M7Int, 8.1, 30.9 h) were refused below the 20 accepted, with no σ. Signed cancellation or a sampler miss: not known."
area: validation
state: open
priority: high
closes_when: "The refusals of 709 and 764 are diagnosed as either a signed, near-zero σ that the guard should report differently, or a missed region with its channel or map recorded; and a run that will be refused stops before spending the full budget, or the cost is recorded as accepted."
blocked_by: []
opened: 2026-12-12
tags: [vbs, interference, signed-weights, effective-sample, campaign, cms]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-12}
sources:
  - {id: held, resource: "../performance/vbs-signed-cards-held-after-vegas.md", title: "Signed-σ VBS cards held after VEGAS"}
  - {id: ttz, resource: "../performance/ttz2b-sigma-carried-by-one-point.md", title: "TTZ2b_5f_LO carried by one point"}
---
Reported by `vg-validator` from campaign `v041-1009-s1f` (v0.4.1, job
30d8fb5a, fixed budget, 16000 MB). The run finished as refused, error_kind
`support`, after 35 412 s, with no artifact:

> the cross section is carried by an effective 13.4 points, below the 20 it is
> accepted on: 72261715 of the 116957119 points it is averaged over have
> nonzero weight … (74643102 of the 123051791 points the integration evaluated
> passed the cuts)

RSS was flat throughout (peak 9.8 GB), so this is not the memory hold of
[held](../performance/vbs-signed-cards-held-after-vegas.md).

T1Int keeps only the interference term, so the weights change sign and σ may
be near zero. A sum of cancelling weights has a small effective sample even
when every region is sampled, so the guard may be reading cancellation as
missing support. That is the validator's reading, not a measurement. The other
reading is a missed region, as on [ttz](../performance/ttz2b-sigma-carried-by-one-point.md).
Separately, the guard runs only after the whole budget: 9.8 h of batch time to
report a refusal.

Open questions: MadGraph's σ and its error on this card; whether the effective
sample should be counted on |w| for signed cards; whether the guard can be read
at a kept iteration.

**764** (`v041-1009-s1g`, VBS_ssWW_M7Int: 864 subprocesses, 354 528 diagrams)
was refused the same way, exit 2, after 111 068 s wall (404k CPU-s) at a flat
9.8 GB peak. v0.4.0 had errored at 24.2 GB on it. The refusal reads: effective
8.1 points; 231578069 of the 394221909 points averaged have nonzero weight
(233581780 of 399411201 evaluated passed the cuts). MadGraph's survey gives
2.194e-4 ± 1.0e-6 pb. About 58% of points carry weight, so the weight is
concentrated, not cut away. Two such cards, one at 31 h, raise the cost of
refusing only at the end.
