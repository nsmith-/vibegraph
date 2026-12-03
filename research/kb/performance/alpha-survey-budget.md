---
type: Measurement
title: "The α-survey budget on multi-part cards: the per-part split, measured and dropped"
description: "Splitting one α survey's points across a card's parts cut card 636's survey 3.9×, but the survey is now under 2% of a campaign run, and on card 655 the narrower survey of a 108-channel part preceded a run that never met its target. Every part keeps the full survey."
status: draft
tags: [performance, alpha-survey, multichannel, vbf, mlm, cms-gridpacks]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-03}
sources:
  - {id: pr252, resource: "https://github.com/nsmith-/vibegraph/pull/252", title: "#252: the survey split, its measurement and its revert"}
  - {id: pr251, resource: "https://github.com/nsmith-/vibegraph/pull/251", title: "#251: a part the survey finds empty takes no budget share"}
measured:
  - {commit: 2b136c7, host: "vg-validator's Linux host, -j 4", command: "vibegraph integrate <card 636 | 655> --param-card <gridpack's> --target-rel 0.01 --seed 1..5 -j 4 --parallel-diagrams --no-network --output-ldjson"}
  - {commit: 1d28df8, host: "vg-validator's Linux host, -j 4", command: "the same, on the per-part survey split"}
  - {commit: a976af8, host: "4-core cloud container", command: "vibegraph integrate pp_to_ll_0j2j_mlm --target-rel 0.01 --seed 1..5 -j 4; validate-mlm-sigma and sigma_mixed_outgoing_masses_vs_mg"}
---
# The α-survey budget on multi-part cards

`MultiplicitySum::adapt_alphas` surveys every part of a card (its
multiplicities, or its mass splits) at the full `n_survey =
clamp(neval, 10 000, 40 000)`, over six iterations. A card of P parts therefore
spends P surveys before VEGAS starts. On v0.2.2 that was 340–910 s on the VBF
and VBS mass-split cards, and about 2 h of an 8 h slot on simshop's
e+e- + 4j MLM run (2 CPUs).

Sprint M S4 split one survey's points across the parts instead. Part `k` of
`cₖ` channels took `max(round(n_survey · cₖ/C), min(Fₖ, n_survey))`, with `Fₖ`
40 000 from 500 channels and 10 000 otherwise, so a single part was unchanged.
It was measured and **dropped**: every part keeps the full survey.

## What the split bought

| card | parts / channels | survey wall, main | survey wall, split |
|---|---|---|---|
| 636 VBFRadionTo2W M1800 | 15 / 236 (all parts under 100) | 20.42 s | 5.27 s (3.9×) |
| 655 VBFWprimeToWZ M1200 | 6 / 178 (108, 30, 12, 4, 12, 12) | 21.0–22.7 s | 9.8–10.7 s |
| pp_to_ll_0j2j_mlm | 3 | 1.79 s | 0.92 s |

On current main the survey is under 2% of a campaign run's wall: 655's runs
took 1324–2081 s on main. The 11.5 s saved per run is swamped by the
46–221-iteration spread both builds show at `--target-rel 0.01`. Earlier
work had already removed most of the v0.2.2 cost.

## What it cost: card 655, five seeds a side

MadGraph's σ is 38.85 ± 0.077 pb (gridpack survey).

| build | mean σ | seed sd | χ²/dof about the mean | runs that met the target |
|---|---|---|---|---|
| main 2b136c7 | 38.626 | 0.328 | 0.73 | 5 of 5 (70–131 iterations) |
| split 1d28df8 | 39.059 | 1.119 | 2.46 | 4 of 5 |

The split's seed 1 never met the target. One iteration read 334.6 ± 298.0 pb,
and the run stopped at its 1 h cap at 4.17%. Its other four seeds read a mean
of 38.571 with sd 0.29, like main's.

- **The spike's channel was not starved by the split.** It is channel 45 of
  the 108-channel part, and its α sat at the floor on both builds.
- **What the split did change:** the 108-channel part surveyed 24 270 points
  per iteration, about 225 per channel against main's 370. Its survey opened
  with a 145.8 ± 133.4 pb iteration and drove two of its channels (6 and 41) to
  an iteration-1 share of 0.006, against main's 0.139 and 0.115, with a final
  α of 0.001 against 0.05–0.24 on every other seed of both builds.
- **A hypothesis, untested:** a channel-45 point landing where channels 6 and
  41 carry the density gets a weight `f/Σαᵢgᵢ` inflated by their lost α. The
  records hold neither the spike's point nor the per-channel `gᵢ`.
- **The small parts paid too.** On the split, the 10 000-point small parts'
  survey σ read more than 2σ below the trained σ far more often: all five on
  seed 1, three or four on seeds 4 and 5, against about one in five seeds on
  main. A part's budget share comes from its survey spread, so a noisier small
  survey misallocates the part split for the whole run.

The multi-part banked σ lines (`pp_to_ll_0j2j_mlm`, `pp_to_ttx_0j1j_mlm`,
`pp_to_ll_etau`) passed on the split. Gates that pass do not see a
once-in-five cap-out on a VBF card.

## Why not keep the split for small parts only

Keeping the full survey for parts of 100 channels or more would have left the
108-channel part's survey identical to main's by construction. But the
survey's cost lives in the wide parts: 655's 108-channel part, the 945-channel
γ+4j part of cards 32 and 232, and simshop's 4-jet part. That option would
have saved about 10 s a run on 655 and 15 s on 636, and the small-part shares
would still pay.

## The principle this follows

Start conservative and let kept iterations earn confidence. Cutting a survey,
a part or a channel early, on little evidence, risks losing a region outright.
The lever for speed is better phase-space maps. See
[the multichannel estimator](../phase-space/multichannel.md), where the
principle and its other instances (S2's defensive share, S3's rejected early
stop) are recorded.

The survey's point bounds are measured at 579–615 channels on a single part
(note 34, Wave 1 S1 Part B, recorded on the CLI's `MIN_ADAPT_SURVEY`). That
closes the survey-bounds item. A 1068-channel hadronic part is not yet
measured.
