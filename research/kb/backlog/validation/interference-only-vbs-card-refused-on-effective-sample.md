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

**Siblings that integrated** (`v041-1009-s1g`, all max_evals, flat 9.4–9.9 GB
peaks, 116–124k s wall): the first ok results for these cards. σ in pb,
quoted error in parentheses, against MadGraph:

| card | vibegraph | χ²/dof | MG | ratio |
|---|---|---|---|---|
| 708 ssWW T0Int | −5.253e-4 ± 1.43e-4 (27.3%) | 5.13 | −5.087e-4 | 1.033 |
| 707 ssWW M1Int | −4.108e-4 ± 4.77e-5 (11.6%) | 2.43 | −3.747e-4 | 1.096 |
| 703 ssWW M0Int | 2.8374e-4 ± 2.44e-5 (8.6%) | 1.11 | 3.043e-4 | 0.932 |
| 760 ssWW T1Int | −9.771e-4 ± 1.27e-4 (13.0%) | 8.79 | −1.284e-3 | 0.761 |

761 is bit-identical to 703 (a duplicate card). The signs are right, but the
errors are 8–27% against a 1% target, and 708's and 760's χ²/dof say the
quoted errors are understated. 760 sits 2.4σ toward zero. The same family
splits into cards that integrate (M0, M1, T0, T1) and cards refused on the
effective sample (M7, and T1 in 709's run card), so the refusal is a
threshold on one continuum of cancellation, not a separate failure.

**136 and 726** (WZ T7Int and WZ M4Int, `v041-1009-s1g`, target 0.01) ran to
about 71 h, just inside the 3-day wall, and were refused the same way: 16.5
and 0.3 effective points. So five interference cards are refused (709, 764,
706 = 764, 136, 726) and five integrate (703 = 761, 707, 708, 728, 760). The
refusals cost 9.8–71 h each.

**709 and 760 are the same card** (validator, 2027-01-02: run, proc and param cards equal by value, one model;
MadGraph gives -1.284e-3 pb for both). "709's run card" above is wrong: one was refused and the other accepted because of the run
(fixed budget against a target of 0.01), not the card.

**Diagnosed from the iteration tables (sprint P's I1, 2027-01-02): a missed region, not cancellation.** On 709, 764, 136 and 726
one iteration holds most of the variance, with a value equal to its error: one point. On three of the
four the other iterations lie below MadGraph in size. Which channel it is, is being looked for on a reduced 709.

**The cause on a reduced 709 is the τ map** (I1, 2027-01-02): `u u > d d e+ mu+ ve vm` with `T1^2==1`, 1M points × 10. The automatic
inverse-square draw passes 0.1% of its first points through the cuts, 121 of 124 channels never collect the 64 accepted points they need to train, and
the heaviest iteration is set by one point at √ŝ of 1.3 to 6.5 TeV. It reads −125(37), refused, −162(44) and −161(23) ab. With `--map-tau log` two seeds
read −189.64(60) and −189.65(43), with 10⁵ effective points. No MadGraph number for it yet, and no full card was run. 764 is the same process.
136 and 726 are WZ, where the rule may already choose `log`: being checked.

**The gap to MadGraph is MadGraph's estimator (sprint P, I1, 2027-01-02).** One subprocess with 709's operator, slices in √ŝ summed, Σ|w| in ab: ours with the logarithmic map 298.7 ± 0.4 (five seeds); MadGraph 3.5.7 as reported
292.4 ± 0.4; its survey alone with fixed points, combined by points, 299.2 ± 0.3 (one seed a slice; more are running). MadGraph weights each iteration by (mean/error)², in 3.7.1 too (`dsample.f:303`), which favours iterations that
missed a spike. Unsliced, it reads 4% low in σ at 2000 events with a quoted error of 0.6%. So the references of the signed cards at low statistics may be low by more than their errors.
