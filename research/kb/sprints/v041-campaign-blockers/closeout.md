---
type: Sprint Record
title: "Sprint O: v0.4.1 campaign blockers, then v0.5.0"
description: "v0.4.1 fixed the stop, signed-σ, memory and narrow-window blockers; v0.5.0 adds the two-stage stop, faster clustered and PDF rows, pairing-weighted reweighting and MadGraph's single pairing on request."
closed: 2026-12-24
status: stable
tags: [release, v0.4.1, v0.5.0, campaign, stop, clustering, pdf, reweight, decay-chains, sprint-o, sprint-record]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-24}
sources:
  - {id: plan, resource: "sprint.md", title: "Sprint O plan and per-item outcomes"}
  - {id: n041, resource: "../../../../docs/release-notes/v0.4.1.md", title: "v0.4.1 release notes"}
  - {id: n050, resource: "../../../../docs/release-notes/v0.5.0.md", title: "v0.5.0 release notes"}
  - {id: mlm, resource: "../../performance/mlm-integration-cost-vs-madevent.md", title: "MLM integration cost against MadEvent"}
  - {id: pairs, resource: "../../process/identical-particles-across-decays.md", title: "Identical particles across decays"}
---
Three sprint sessions did the work:
- **`vg-sprint-O-blockers`:** B1 and B2.
- **`vg-sprint-O-speed`:** B3, S1–S4, the jet memo, the VEGAS memory fixes and
  V1.
- **`vg-sprint-O-physics`:** P1–P4, B4, card 986 and the single-pairing option.

`vg-validator` did three things, each run with the user's approval of the
batch time:
- the x86 timings;
- the gates against MadGraph;
- the campaign reruns, with `vg-batch`.

An M3 session replayed the MLM dumps. The planner filed findings, merged on
green CI, and trial-merged every code PR onto `main` before merging it. Each
item's measured outcome is in [the plan](sprint.md), under its heading.

## What landed

### v0.4.1 (tagged; [notes](../../../../docs/release-notes/v0.4.1.md))

| PR | What it established |
|---|---|
| #303 | A stop request skips or abandons the maxima scan; `--no-maxima-scan`. |
| #304 | The relative target is measured against Σ\|w\|; artifact format 30. |
| #306, #324 | Helicity expansion and VEGAS share sums in bounded memory: card 986 at -j 4 from 17.5 to 11.0 GiB RSS. |
| #309 | Polarised VBS WZ's excess is the MadGraph 2.9.18 reference; vibegraph agrees with 3.7.1. |
| #311 | The Apple Silicon asset defaults to `--lanes 4`. |
| #320, #323 | Configuration groups formed once per flavour group; symmetry factor counted once per subprocess. |
| #321 | Decay-chain windows in the resonance's own width (card 653: 1.019 → 0.992). |

### v0.5.0

| PR | Squash | Item | What it established |
|---|---|---|---|
| #328 | 64ab21d5 | S1 | Cluster once per point where the inputs are the same; byte-identical. |
| #336 | 574acc6a | S3 | `wide`'s packed exp/ln/exp_m1/ln_1p/powf on the lane path; lane-vs-scalar gates at measured tolerances. |
| #341, #342, #343 | e76346c2, 9cf73d55, 1ad612a1 | card 66 memory | VEGAS waves bounded; share sums folded as blocks close; card 66 ran at 17.3 GB. |
| #335 | 53032721 | P3 | The two-stage target stop; ldjson schema 3; `target_forecast`. |
| #345 | 3e1b0d4d | S4 | The all-flavour PDF read with vector knot loads, bitwise the scalar read. |
| #351 | 8ca7e0cc | jet memo | The remembered jet count carried through a tile, block, scan and survey chunk, as MadEvent's `njetstore`. |
| #349 | aa6edc90 | P4 | Reweighting the whole pairing-weighted weight. |
| #354 | 05b458ed | V1 | `rewgt`'s walk reused, allocation-free; no event record for value-only points. |
| #362 | 7a2315fd | user request | `identical_decay_pairing = single`; enumeration version 5. |

S2 (#332) closed as a measurement and was not merged: a packed PDF read
was byte-identical but slower on x86 at `--lanes 4`. S4 replaced it.

## How the reading changed

- **References were wrong three times, and vibegraph was right each time.**
  - P1's polarised WZ excess was MadGraph 2.9.18 (#309).
  - P4's gluon-initial reweight residual was MadGraph's reweight module, which
    keeps Γt on t-channel tops that MadEvent's generation zeroes.
  - Card 986's 1.35× was MadGraph 2.4.0–2.6.0 dropping MLM's PDF
    compensation, a bug fixed in 2.6.1. A 4-line patch to MadGraph 2.4.3
    reproduced the campaign's ratios
    ([concept](../../validation/madgraph-24-mlm-pdfwgt-dropped.md)).
  - In each case the bit-exact oracle method found it: parameter provenance,
    then per-helicity dumps on both sides.
- **Optional stopping was a real bias, not noise.** The first-hit target stop
  favoured iterations that happened to read low. On card 665, corr(log
  iterations, ratio) was +0.81 over 20 seeds. The two-stage stop removed it
  (−0.13). A share floor proposed for the same card's deficit could not reach
  the starved channels, and was dropped on a 60-run sweep.
- **The "about 1e-4" expectation for TT01j2lBSMRef was an overestimate.**
  - The b-initiated piece measured −0.12% ± 0.44%, which is −4e-6 ± 1.6e-5 of
    the full card.
  - A full-card run at a 0.5% target would have taken over 30 hours, with
    spiking errors. The restricted card took 24 minutes.
  - So a difference is measured where it lives: the full card gives only a
    bound.
- **Clustering cost fell, but its share did not.** On the MLM Drell–Yan card,
  clustering went from 37% to 32% of the VEGAS phase after #354. The largest
  remaining piece is the group-draw prior's clustering (16–21%), which needs a
  statistical decision. A seed is now 5.3× faster than MadEvent's on the same
  host.

## What it leaves

| item | why open |
|---|---|
| `vbf-double-peripheral-channel-starved` | Card 667 reads 0.975 ± 0.008; the user closed P2 and moved the fix here. |
| `two-stage-pilot-exhausts-iteration-cap` | One seed of 667 ran 500 reported iterations; cause unknown. |
| `group-draw-prior-clusters-every-point` | 16–21% of the MLM VEGAS phase; needs the user's choice of prior. |
| `group-proposal-clusters-away-from-drawn-term`, `kept-clustering-serves-one-point-per-lane-window` | S1's remaining duplicate clustering. |
| `onshell-veto-with-pairing-weighted-cut-refused` | Open for `all` mode; `single` is a workaround, untested on the two Wto2Q HT cards. |
| `madgraph-reweight-defects-undrafted` | Now three MadGraph reweight defects to report upstream; the user files. |
| `vbs-signed-cards-held-after-vegas`, `interference-only-vbs-card-refused-on-effective-sample` | From the v0.4.1 reruns. |
| `feature-gated-test-code-not-compiled-in-ci` | Cost #362 a validation run. |

## Exit criteria

- **Claimed items:** each closed in its PR or a kb PR, with its oracle measured
  on the PR head. There are three exceptions:
  - S2 closed as a measurement.
  - P2 closed by the user's decision with 667's fix moved to its own item.
  - V1 closed by the user's decision, although clustering remains the largest
    share.
- **v0.4.1** is tagged with B1–B4.
- **The held-card reruns** ran on v0.4.1, in campaigns `v041-1009-s1c`,
  `v041-1009-s1f` and `v041-1009-s1g`. Their outcomes are recorded per card in
  the items above, not as a tally. Card 66 later finished on `main` after #342.
- **Release:** this record and the v0.5.0 notes merge, then `vg-validator` tags
  v0.5.0 on `main`.
