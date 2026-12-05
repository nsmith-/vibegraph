---
type: Sprint Record
title: "Sprint M: v0.3.0, wide-split sampling and CMS production output"
description: "The refinement guard plus an HT-bound log-τ rule close the γ+4j deficit. generate defaults to unit weights at per-part integrated σ, with stored maxima. v0.2.4 carried three backports."
closed: 2026-12-05
status: stable
tags: [release, v0.3.0, v0.2.4, sampling, multichannel, mlm, unweighting, cms-gridpacks, sprint-m, sprint-record]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-05}
sources:
  - {id: plan, resource: "sprint.md", title: "Sprint M plan"}
  - {id: guard, resource: "../../phase-space/grid-refinement-guard.md", title: "Grid refinement guard and the HT τ rule"}
  - {id: weights, resource: "../../events/lhef-weight-strategy.md", title: "LHEF weight strategy"}
  - {id: multichannel, resource: "../../phase-space/multichannel.md", title: "Multichannel sampling"}
---
Two sprint sessions did the work, `vg-sprint-M-sampler` (S1–S5) and
`vg-sprint-M-output` (O1–O7). `vg-validator` ran every multi-seed ladder, the
card 232 and 252 gates, the coverage screen and the Pythia read, on the CERN
host, each with the user's approval. The planner filed findings, merged on
green CI and kept `vg-simshop` apart from sprint traffic. Before the v0.3.0 tag
the user decided simshop is told at release.

## What landed

| PR | Squash | Session | What it established |
|---|---|---|---|
| #228 | 0a6b1284 | O1 | Artifacts record the UFO model-reader version and refuse another. Backported to v0.2.4. |
| #233 | 3f39c01e | O2 | Interference defaults skip a squared order the amplitude order implies. Backported to v0.2.4. |
| #231 | a6dd888f | O5 | Scale choice 3 at hadron beams. Backported to v0.2.4. |
| #230 | 7ad4435c | S1 | Run-level χ²/dof from each kept iteration's total, a per-iteration record, and the survey σ beside the trained σ. The meaning of `chi2_per_dof` changed, so the result schema was bumped. |
| #237 | 1e7c8a65 | O3 | `integrate` stores each channel's unweighting maximum, and `generate` reads it. |
| #241 | d93ca1a9 | S2 | One MLM matrix element per point: one flavour group drawn per point, q_g = c_g·L_g, with a 5% defensive share. |
| #243 | a805ed57 | O4 | `generate --strategy unit`: one event weight across parts. |
| #239 | e7a4d990 | O6 | A banked γ + 0–2 jet MLM row and a cut-acceptance replay. |
| #247, #248 | aa94be49, e249f1bf | S3 | Minimum-wall, projected-wall and cap warnings. Measurement rejected the floor-schedule levers. |
| #251, #256 | 2b136c7e, 0f05005d | S4 follow-up | A part the α-survey finds empty first took no budget share (#251). B1 then gave it a 5% defensive share instead (#256), with the argument recorded. |
| #255 | c70702a1 | S2 follow-up | Logs how many flavour groups the calibration leaves to the defensive share. |
| #254 | c5d063c4 | O7 | `quota` is `generate`'s default: unit weight, each part's count by systematic rounding of N·σₖ/σ, parts interleaved, truncation 0.003, duplicates counted and marked. Pythia 8.312 read it cleanly (vg-validator). |
| #259 | c5d7fec5 | S5 | A channel's grid refines only after it accepts 64 points (`--min-refine-accepted`). Artifact format 28. |
| #260 | 1c468b01 | S5 | `Auto` picks log τ when 0 < htjmax < √s on a card with a part of two or more jets. |

S4's survey split was measured and dropped on 2026-12-03 (#252). Card 655's
5+5 seeds showed it saves about 11 s a run and adds a cap-out risk.

## How S5 was solved

| Card 252, 20 seeds unless noted | Total | γ+3j | γ+4j (median) | γ+4j χ²/dof |
|---|---|---|---|---|
| step 0 (5 seeds) | 0.905 | 0.883 | 0.301 | 91.5 |
| guard at 64 | 0.964 (pull −2.2) | 0.931 | 0.851 (0.62) | 15.3 |
| guard + log τ | 1.006 ± 0.016 | 0.999 | 0.997 ± 0.055 (0.99) | 1.58 |

**Mechanism.** The first grid refinement ran on a median of 2 accepted points
and walked the γ+4j grids off the high-√ŝ tail. The coverage screen at
MadGraph's events placed that tail at a median √ŝ of 1228 GeV, against 294 GeV
for the rest. Inverse-square τ reaches it only through rare heavy weights,
which log τ removes.

**How the reading changed.**
- A1–A3 ruled out the bin-width cap and log τ alone (A3 read 0.21).
- A 5-seed read of the guard looked closed. 20 seeds showed it was a lucky
  draw, so AGENTS.md's few-seed rule earned its place here.
- The rule was then checked on:
  - card 32 at 20 seeds: every multiplicity within 2σ, with the gridpack's
    per-P errors included;
  - card 232 at 5 seeds;
  - the banked γ + 0–2j row at 40 seeds: neutral.

**What it leaves**, in the backlog:
- 4-jet parts' quoted σ error does not cover their seed spread at the campaign
  budget. Card 32 under the rule reads γ+4j median 0.935, with 4 of 20 seeds
  beyond 3σ.
- V+jets HT bins are unmeasured under the rule
  (`tau-ht-rule-unmeasured-on-vjets-ht-bins`). Their 0–4j enumeration exceeded
  the host's 4.5 GB, and the user deferred them past the tag.

## Exit criteria

- **Claimed items:** closed on measured oracles. Every number in the tables
  above is a recorded run.
- **Banked σ lines:** #259 and #260 moved none. The guard never fires on the
  banked rows, and on uūg and ll0j2j guard on and off were bit-identical
  (15 pairs). The τ rule changes only `pp_to_aj_0j2j_mlm`, whose tests replay
  MadGraph's events.
- **Cards 232 and 252:** within 2σ per multiplicity. Card 252 at 20 seeds;
  card 232 at 5 seeds under the rule, with guard-on inverse-square 0.966 and
  guard off 0.814.
- **v0.2.4:** tagged on `release/v0.2` with O1, O2 and O5.
- **v0.3.0:** tagged on `main` by `vg-validator` after this record and the
  release notes merge.

## Found and filed during the sprint

- `unweighting-pass-reads-dy-zero-jet-part-low`: the generate pass's @0 reads
  0.6–0.9% under the integration, under both buffer and quota.
- `bank-phase-dominates-short-wide-runs`
- `dead-part-survey-line-prints-hundred-zeros`
- `pdf-refusal-tests-find-sets-on-cvmfs-hosts`
- `mlm-pythia-match-does-not-count-warnings`
- `aj-mlm-record-replay-misses-tie-and-permutation`
- `aj-mlm-samples-cell-uncovered`
- `fixed-budget-sigma-err-is-unwidened`
- `ttx-mlm-record-seeding-scale-unexplained`: the Linux stand-in lead on the
  beam-2 scale.
