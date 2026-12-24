---
type: Sprint
title: "Sprint O: campaign blockers for v0.4.1, clustered-row cost, physics deviations"
description: "Fix the three faults that keep 56 campaign cards from finishing and ship them as v0.4.1; cluster once per point and pack the clustered rows' PDFs; trace the polarised WZ excess and the VBF deficit; re-measure against MadEvent."
status: stable
active: false
tags: [v0.4.1, v0.5, campaign, stop, interference, memory, clustering, pdf, libm, polarization, vbf, sprint-o]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
sources:
  - {id: n, resource: "../v04-lane-batching/closeout.md", title: "Sprint N record"}
  - {id: attr, resource: "../../tooling/stage-attribution-callgrind-perf.md", title: "Stage attribution with callgrind and perf"}
  - {id: mlm, resource: "../../performance/mlm-integration-cost-vs-madevent.md", title: "MLM integration cost against MadEvent"}
---
## Goal and scope

v0.4.0 is released. On 2026-12-09 the user set this sprint's scope to four
parts:

1. **Campaign blockers** (they ship first, as v0.4.1).
   - Job kills: 39 stopped batch jobs were killed in the maxima scan.
   - Signed σ: 15 interference cards never meet a relative target.
   - Memory: 17 multi-jet cards were held at about 24 GB.
2. **Clustered-row speed.** Clustering runs twice per point, and PDFs are
   looked up one point at a time on the clustered rows; lane code calls scalar
   libm.
3. **Physics deviations.** The polarised VBS WZ cards read 6–15% high, and the
   VBF heavy-resonance cards read 3–5% low.
4. **MadEvent cost re-measure.** The clustering and PDF cost per call against
   MadEvent's, at v0.4.0 and again after part 2.

Claimed items:

| part | item | PR |
|---|---|---|
| 1 | `integrate-maxima-scan-runs-after-a-stop` | B1 |
| 1 | `sign-changing-interference-cannot-meet-relative-target` | B2 |
| 1 | `helicity-expansion-exceeds-memory-on-seven-gluon-sets` | B3 |
| 1 | `vbf-wprime-wh-chain-reads-2-percent-high` | B4 |
| 2 | `clustered-points-cluster-twice`, `jet-memo-rebuilt-per-point` | S1 |
| 2 | `clustered-group-terms-scalar-pdf` | S2 |
| 2 | `scalar-libm-in-lane-path` | S3 |
| 2 | `pdf-read-not-vectorised-across-flavors` | S4 |
| 3 | `polarized-vbs-wz-reads-high` | P1 |
| 3 | `vbf-heavy-resonance-low-at-campaign-budget` | P2 |
| 3 | `target-stop-biased-low-on-heavy-tails` | P3 |
| 3 | `reweight-refused-with-pairing-weighted-cut-decays` | P4 |
| 4 | `matched-mixture-reclustering-per-point-cost` | V1 |

Out of scope: `lane-draw-glue` (low), `jet-clustering-f64-only` (the lane port
the user declined in sprint N), and any campaign re-run beyond the cards these
items name.

## Design decisions in force

The user decided on 2026-12-09:
- **Release split.** v0.4.1 ships B1–B3 (and B4, below) together, from `main`, as
  soon as all four merge. The rest ships as v0.5.0 at the sprint's end.
- **Signed σ stop rule (B2).** The relative-error target is measured against
  Σ|w| instead of |σ|. No per-card number is needed. On an integrand with no
  negative weights Σ|w| = σ, so those runs stop where they do today.
- **Sessions.** Three sprint sessions, started by `vg-planner`, plus
  `vg-validator`.
- **Card 653 gates v0.4.1** (decided later the same day). Card 653's 1.9%
  excess is vibegraph's own: an MG 3.7.1 refine agrees with the reference.
  The user held v0.4.1 for it, as B4, and gave it to `vg-sprint-O-physics`.

On 2026-12-11 the user added P4 to v0.5.0, after P3's first PR: the reweight
refusal on pairing-weighted `cut_decays = F` decay chains, which blocks CMS's
TT01j2lBSMRef sample. The same day the user asked for the every-pairing
treatment of identical particles across decays to become a configurable choice,
filed as `identical-decay-pairings-not-configurable`; it is not claimed here (closed later in sprint O by `identical_decay_pairing = single`, with the CMS row in the [concept](../../process/identical-particles-across-decays.md#madgraphs-single-pairing-on-request)).

## Contract

- **Until v0.4.1 is tagged, `main` takes only B1–B4 and PRs that are
  byte-identical at `f64`** (grid bytes at `-j 1` and `-j 4`, a fixed-seed
  `generate` LHE, an empty `pixi run --skip-deps validate` report diff; the
  [no-change claim](../../validation/no-change-claims.md) rules apply). A PR
  that moves a σ bit waits, ready, until the tag.
- **B1 and B2 leave every banked σ line bit for bit.** B2 shows this with a
  test that a positive-weight run stops at the same iteration under the new
  rule, on top of the banked layer.
- **B3 keeps |M|² within 1e-12 on the amplitude oracle and every banked σ
  line unchanged.** It reports peak RSS before and after, measured, on the
  three cases its item names.
- **Clustering and PDF changes (S1, S2) are byte-identical at N = 1, and per
  lane bitwise at N = 4,** unless S1 finds that MadEvent keeps the remembered
  jet count longer than one point. Then the scales change on purpose, and S1
  carries a per-event replay against MadEvent and the ≥5-seed σ gate on every
  clustered and MLM row, after v0.4.1.
- **S3 moves lane-vs-scalar gates from bitwise to a tolerance** at the vector
  routine's measured error, on the sites it changes. Banked lines it moves are
  re-recorded in the same PR with old and new values, after the ≥5-seed σ
  gate on the affected rows.
- **Every cost claim names its tool and build** as
  [the attribution procedure](../../tooling/stage-attribution-callgrind-perf.md)
  says. Callgrind Ir may come from the session's host. Timing comes from
  `vg-validator`.
- **Physics findings follow the bit-exact oracle method**
  ([bit-exact debugging](../../validation/bit-exact-amplitude-debugging.md)):
  parameter provenance first, then per-diagram × per-helicity complex dumps.

## Sessions

- **`vg-sprint-O-blockers`** (feature-dev, Opus): B1, then B2.
- **`vg-sprint-O-speed`** (performance-dev, Opus): B3 first, because v0.4.1
  waits for it; then S1, S2, S3, then S4.
- **`vg-sprint-O-physics`** (validation-dev, Opus): P1, and P2's ladder
  specification and reading; then B4, then P3, then P4 after P3's first PR.
- **`vg-validator`**: V1; the timing and RSS measurements the PRs request; P2's
  ladder runs; the v0.4.1 and v0.5.0 tags (asking the user first); the rerun of
  the 17 held cards on v0.4.1, with `vg-batch`. The 39 killed cards are
  already rerunning on v0.4.0 (campaign `v040-1009-s1t`, submitted
  2026-12-09; the 15 interference cards at a fixed budget). Those that come
  back as deadline stops are rerun on v0.4.1 if B1 or B2 would change them.

Requests to `vg-validator` go through `vg-planner`, naming branch, head SHA,
rows, seeds and the expected answer. The user approves batch time.

Every PR is based on the latest `main`, and none is stacked. `vg-planner`
merges on green CI and tells the sessions. Each session's report (what was
measured, with the command; a "Found" section for new work) goes in its PR
description. Sessions do not create or edit backlog items.

| Wave | blockers | speed | physics | validator |
|---|---|---|---|---|
| 1 | B1, B2 | B3 | P1; P2's ladder spec | V1 at v0.4.0 |
| 2 | review B3 | S1 (after v0.4.1 if it moves σ), S2 | P1 fix; P2 reading | B3's RSS on 986; the reruns on v0.4.1; P2's ladder |
| 3 | | S3 | | V1 after S1, S2; S3's timing |

## Blocker PRs (v0.4.1)

### B1: a stop skips the maxima scan (`sprinto-stop-skips-scan`)

Item: `integrate-maxima-scan-runs-after-a-stop`.
- A stop request before or during `bank` writes the artifact and the result
  line without the scan, or the scan checks the stop between chunks. The
  session picks one and says why.
- A flag skips or bounds the scan for runs that will not generate. `generate`
  already scans an artifact with no stored maxima; a test pins that path.
- A test with the stop requested before `bank` pins that the result line is
  written.
- `configurations` (about 240 s on job 204) gets the same treatment if it
  doesn't check the stop either. The session reports what it found.

### B2: the signed-σ stop rule (`sprinto-signed-target`)

Item: `sign-changing-interference-cannot-meet-relative-target`.
- The relative target compares the error with Σ|w|, the integral of |weight|,
  accumulated per iteration the same way σ is.
- The result line and artifact record which denominator the run used, and
  Σ|w| next to σ.
- Tests: a signed integrand with σ near 0 stops on the target; a
  positive-weight run stops at the same iteration as before.
- The session checks the item's cards against MadGraph's reference values: is
  the target, at the campaign's 1%, reachable in the campaign's time? The
  reruns on v0.4.1 confirm it.

### B3: helicity expansion in bounded memory (`sprinto-helicity-memory`)

Item: `helicity-expansion-exceeds-memory-on-seven-gluon-sets`.
- `integrate --check` on `g g > g g g g g` peaks below 2 GB, measured.
- The compile phase's memory on a `p p > 5j` card, with every set held, is
  measured.
- Card 986's peak through `amplitude_probe` is measured, by `vg-validator` if
  the session's host cannot hold it. The campaign's request is 12 GB.
- The design (helicity chunks, an unexpanded arena, or another) is the
  session's. It reports it to `vg-planner` before building, with a measured
  estimate of the peak and the per-point cost.

### B4: card 653's excess (`sprinto-653-chain`)

Item: `vbf-wprime-wh-chain-reads-2-percent-high`. Card 653 is
`p p > vc j j $$z /exc QCD=0, (vc > h vw, vw > q q)`.
- Parameter provenance first. Then |M|² per subprocess at fixed points against
  a MadGraph 3.7.1 standalone of the full chain, and σ of the bare production
  with vc stable, to place the excess in production or in the chain.
- The excess is traced to a named cause (Breit–Wigner window or widths, the
  `$$z` and `/exc` diagram selection, or spin correlation across the chain) and
  fixed. Banked σ lines it moves are re-recorded with old and new values.
- `vg-validator` runs ≥10 seeds at a fixed-in-advance iteration count on the
  PR head.

## Speed PRs (v0.5.0)

### S1: cluster once per point (`sprinto-cluster-once`)

Items: `clustered-points-cluster-twice`, `jet-memo-rebuilt-per-point`.
- First, read MadEvent's `setclscales` (its saved state per channel), and
  decide from it which clusterings can share a result. That reading also
  answers the jet memo's lifetime. See [setclscales](../../scales-pdf/setclscales.md).
- If sharing keeps the scales, it is byte-identical at N = 1. A test pins reuse
  in the matching case only.
- The change in clustered-row Ir is measured on llj_mlm, llj_dyn, jj_default
  and ttx_decay_chain_dyn with the stage tool.

**Jet memo outcome (#351, merged 8ca7e0cc; item closed 2026-12-23).** The
remembered jet count is carried through a share tile, a generation block, a
scan, a survey chunk and calibration, as MadEvent's `njetstore` carries through
a job. The user chose that design directly with `vg-sprint-O-speed`. The
result is byte-identical on the 18 rows.

x86 VEGAS ns/eval (`vg-validator`; base 55a0830a against head 2709b447, 7
shuffled repeats, x86-64-v3):

| row | `--lanes 1` | `--lanes 4` |
|---|---|---|
| ttx_decay_chain_dyn | −19.9% | −26.9% |
| jj_default | −9.9% | −15.0% |
| llj_dyn | −10.5% | −14.9% |
| llj_mlm_merged | −7.9% | −10.2% |
| dy_mmll | +0.3% | +1.4% |

σ is bit-identical at both widths. The closing replay is
`validate_mlm_dumps` on main 56fbf1b7 (M3 session, 2026-12-23). It ran the
task's cargo command directly, because the M3's pixi predates the pin. Result:
rc 0, 3 of 3 tests, 16.85 s with the binary built.
- **Coverage:** 5 rows × 10 000 events.
- **Memo:** MadEvent's memo steps, restricted re-clusters, first-call
  `njetstore` stores and memo-equals-`njetstore` counts all agree, n/n.
- **Scales:** every gated field agrees n/n (muR, q2fact, vertex scales,
  Q2OVR, q2bck, mgrwt, rewgt).
- **Info only:** two documented blocks print, neither gated: H1's moved first
  call, and the permuted-P1 mgrwt class.

### S2: pack the clustered rows' PDFs (`sprinto-clustered-pdf-packs`)

Item: `clustered-group-terms-scalar-pdf`.
- The drawn group terms gather the clustered scales of a pack's points, then
  look the pack up. Bucketing by drawn group (#293) already groups points that
  share a subprocess.
- Per lane, the values are bitwise equal to the scalar lookup.
- VEGAS ns/eval at `--lanes 4` is re-measured by `vg-validator` on jj_default,
  llj_dyn, llj_mlm_merged and ttx_decay_chain_dyn.

**Outcome (2026-12-11): closed as a measurement, #332 not merged.** The packed
read was byte-identical (18 cases) but slower in time on x86 (vg-validator,
Icelake, x86-64-v3, 7 paired repeats, Δ the median of head/base − 1):

| row | `--lanes 1` | `--lanes 4` |
|---|---|---|
| jj_default | +0.03% | +6.63% |
| llj_dyn | −0.46% | +3.27% |
| llj_mlm_merged | +0.56% | +16.91% |
| ttx_decay_chain_dyn | +0.47% | +4.59% |

A 4-lane read retires 1.52× (llj_mlm 1.94×) the instructions of four scalar
reads, mostly knot gathers; libm is 4–10% of the excess, so S3 cannot rescue
it. Follow-ups: `pdf-read-not-vectorised-across-flavors`,
`llj-mlm-matrix-element-stage-gains-nothing-from-lanes`.

### S3: vector libm on the lane path (`sprinto-vector-libm`)

Item: `scalar-libm-in-lane-path`.
- The vector-math crate is proposed to `vg-planner` first, with its measured
  error and its pin, per the AGENTS.md rule on standard primitives. The user
  approves the dependency.
- Each site in the item's table gets a lane-vs-scalar test with a tolerance at
  the routine's measured error, or is recorded as not worth it from a
  measurement.

Outcome (2026-12-12): merged as #336 (574acc6a). `LaneField`'s `exp`, `ln`,
`exp_m1`, `ln_1p` and `powf` use `wide`'s packed routines (1.7.1, already a
dependency): worst error against glibc 1 ulp (`ln`, `exp`), 2 (`ln_1p`),
5 (`exp_m1`), 2 (`powf` with FMA, 11 without). Every site in the item's table
was swapped except VEGAS `Damp`, kept on glibc per lane so that `--lanes 1`
stays byte-identical. 29 lane-vs-scalar tests moved from bitwise to per-module
tolerances. `vg-validator` timed head 3e49e00d against base e02555cb on x86
(196 runs, all rc 0), VEGAS ns/eval:

| row | `--lanes 4` |
|---|---|
| top_decay | −14.4% |
| ee_mumu | −2.2% |
| dy_mmll | −2.5% |
| jj_default | −1.0% |
| llj_dyn | −5.1% |
| llj_mlm_merged | −1.2% |
| ttx_decay_chain_dyn | −5.4% |

The base's own spread was at most ±0.5% per row. At `--lanes 1` σ is
bit-identical on all seven rows and time is within ±0.75%, mixed in sign. The
llj_dyn and ttx gains are unprofiled; log and exp outside clustering are the
likely source.

### S4: the PDF read vectorised across flavors (`sprinto-pdf-flavor-lanes`)

Item: `pdf-read-not-vectorised-across-flavors`. Added on 2026-12-11 by the user,
after S2 closed as a measurement.
- One point's `xfx_all` reads each knot's contiguous flavors with vector loads,
  with no per-lane gather, and shares the cell geometry across flavors. Scalar
  routes gain too.
- Values within a stated tolerance of today's read, or bitwise if the
  arithmetic order allows; the 18-case byte identity holds where it is bitwise.
- `vg-validator` measures VEGAS ns/eval at `--lanes 1` and `--lanes 4` on x86 on
  Drell–Yan and the four clustered rows.

Outcome (2026-12-17): merged as #345 (3e1b0d4d). Each band stores its
knots in flavor-slot order (stride 16, absent flavors as zeros); one point's
all-flavor read locates once and loads each knot as four `LaneField<4>`,
through the same interpolation helpers as the single-flavor read, so the
values are bitwise the scalar read's. Lane packs read each lane's point that
way, so lane all-flavor values are now bitwise too (they were within 1e-11).
Repeated flavor codes in one subgrid are refused (`GridError::DuplicateFlavor`).
Knot memory grows ×16/nf; `pdf_member_bytes` now counts stored slots.
Byte identity: `--lanes 1` 9/9, `--lanes 4` 8/9 (llj_fixed moves by ulps
that were the old lane read's error).

Callgrind (`-j 1`, neval 4000 × 4): the all-flavor PDF read −55 to −62% Ir,
totals −6 to −21%. `vg-validator` timed head a22ae76b against its merge base
1ad612a1 on x86 (x86-64-v3, 7 shuffled repeats, 140 runs, rc 0), median VEGAS
ns/eval:

| row | `--lanes 1` | `--lanes 4` |
|---|---|---|
| dy_mmll | −10.6% | −37.1% |
| jj_default | −9.2% | −12.5% |
| llj_dyn | −5.9% | −7.6% |
| llj_mlm_merged | −10.7% | −11.3% |
| ttx_decay_chain_dyn | −5.5% | −6.1% |

Base repeat noise was within ±0.5% (llj_dyn lanes 1 ±1%). σ is bit-identical
at `--lanes 1` on all five rows and at `--lanes 4` on four; dy_mmll lanes 4
moves by 3e-16 relative.

### VEGAS memory on the Z→qq̄ cards (`sprinto-vegas-wave-memory`, `sprinto-vegas-share-fold`)

Item: `vegas-memory-grows-within-iteration-on-zqq-cards`, added on 2026-12-11
from card 66 (35.8 GB in the first kept iteration on v0.4.1). The user put it
before S4.

Outcome (2026-12-13): two causes, two PRs.
- #341 bounds every VEGAS wave by the chunk output it holds (256 MiB). Before,
  an iteration with no shares summed was one wave, holding 8 + 2·ndim bytes
  per point to its end. The bug is at least as old as v0.3.0, and accounts
  for the warm-up drift (about 0.45 GB/h on card 66). 18 of 18 rows are
  byte-identical.
- #342 folds the configuration share sums across channels as blocks close,
  instead of holding them per channel for the whole run: on card 66, about
  15–19 GB by extrapolation, against 206 192 entries (3 MB) measured.
  Production combines iterations unweighted, so the fold is exact up to
  rounding order. Only the banked configuration σ and σ_err change, by at
  most 1.1e-15 relative on the 18 rows (tolerance 1e-14); grids, σ and
  events are byte-identical.
- The merge of #342 left a stale info line that broke main's build; #343
  removed it.

`vg-validator` ran card 66 on main 1ad612a1 (dev template, fixed budget,
neval 120000, niter 4, 8 CPUs; job ab76e0f7): exit 0, wall 9761 s, peak RSS
17.3 GB under the 24 GB pool default, through 76M points over four
iterations, the maxima scan and the bank. σ 33785 ± 1043 pb, 1.028× MG
(pull +0.88). The dev template records no RSS series, so the peak's phase
is not known.

## Physics PRs (v0.5.0)

### P1: the polarised WZ excess (`sprinto-polarized-wz`)

Item: `polarized-vbs-wz-reads-high`.
- Card 715 (WminusZ LL): first parameter provenance, then |M|² per subprocess
  and per diagram × helicity against a MadGraph 3.7.1 standalone on the same
  parameters and phase-space points.
- The excess is traced to the polarised propagator numerator, the decay
  projection, or the reference. It is then fixed, or explained.
- `vg-validator` runs the polarised cards over 5 seeds once a fix lands.

### P2: the VBF budget ladder (`sprinto-vbf-ladder`)

Item: `vbf-heavy-resonance-low-at-campaign-budget`.
- The session writes the ladder's specification for `vg-validator`. Rungs are
  1×, 4× and the 1% target on 665, 653 and 667. Seeds: 5 or more per rung, and
  20 on the two rungs compared. The answer expected is whether the deficit
  closes with budget.
- If it does not close, the session names the missed region, from the
  per-channel weights. If it does, the item records the budget the cards need.

**Outcome (closed 2026-12-23, by the user's decision to close and fix later).**
The deficit does not close with budget. 665 was the stop rule's bias, removed by
P3 (20 seeds 0.9934 ± 0.0036). 653's excess was the decay-chain window floor,
fixed by #321 (10 seeds 0.9923 ± 0.0046). 667's deficit is a missed region,
named by `vg-sprint-O-physics`:
- **The region:** ch17 (group 159, `u u~ > u d~ ta- vt~ d d~`, diagram 0), the
  double-peripheral VBF corner with both W exchanges at |t| ≲ m_W².
- **σ share:** about 3.7% of MG.
- **The cause:** the unadapted map samples |t| ~ 1/(m_W² − t), so at about 640
  points per iteration the channel is starved at α ≈ 1e-4.
- **Two-stage stop, 10 seeds** (`vg-validator`, main 59df3434):
  - 0.9747 ± 0.0080 overall;
  - ch17 found on 6 of 10: 0.9906;
  - missed on 4: 0.9509.

The fix moved to
[vbf-double-peripheral-channel-starved](../../backlog/validation/vbf-double-peripheral-channel-starved.md),
and the run's pilot-at-cap behaviour to
[two-stage-pilot-exhausts-iteration-cap](../../backlog/performance/two-stage-pilot-exhausts-iteration-cap.md).

### P3: an unbiased target stop (`sprinto-two-stage-stop`)

Item: `target-stop-biased-low-on-heavy-tails`. Added on 2026-12-09, when P2
traced most of 665's deficit to optional stopping. The user placed it in this
sprint, after v0.4.1. It waits for B2 (#304), which changes the same stop code.
- The design goes to `vg-planner` before building: a two-stage stop (a pilot
  fixes k, then k fresh iterations are reported) or another rule, with the
  toy's bias and point cost for each.
- Gate: no bias on the toy; no corr(log iterations, ratio) on 665 over 20
  seeds (`vg-validator`); the point cost measured; banked σ lines re-recorded
  with old and new values after the ≥5-seed gate.

Outcome (2026-12-17): merged as #335 (53032721). A target run is a pilot
(the existing rule) that fixes the reported stage's iteration count
k_B = ceil(v_late / (target·Σ|w|_A)²) from its last five kept iterations
(the user's 1a), then k_B fresh iterations on the pilot's grids and Neyman
allocation, combined by unweighted mean. `--max-points` bounds the whole run,
half to the pilot (2a). A reported error above the target stops as
`target_forecast`, not `target_met`, and warns (the user's ruling); the
ldjson schema moves to version 3. The first push restarted the allocation
from α in the reported stage, which `vg-validator`'s gate caught (quoted
errors up to 26%); carrying the pilot's allocation fixed it.

`vg-validator`'s gate, card 665 at `--target-rel 0.01`, seeds 1–20, against
MG 54.27 ± 0.16 pb:

| build | mean ratio | seed sd | χ²/dof | corr(log iterations, ratio) | mean quoted | points |
|---|---|---|---|---|---|---|
| main 78e9309c | 0.9828 ± 0.0030 | 0.0134 | 1.99 | +0.81 | 0.95% | 6.16e6 |
| ef522d1e | 0.9934 ± 0.0036 | 0.0162 | 1.23 | −0.13 | 1.65% | 8.01e6 |

The bias and its correlation with run length are gone; the mean matches the
0.3% rung (0.9922). Quoted errors are calibrated on average (1.65% quoted
against a 1.62% spread), but 12 of 20 seeds quote above 1.05%: the target
holds in expectation, not per run. Banked σ gates run fixed-budget and do not
move. `cli_stored_maxima`'s σ-pull bound became |t| < 3.83 (p = 0.005 at
8 dof), the user's ruling.

PR 1, the share floor (c·αⱼ·N points per channel), was dropped on
2026-12-17 by the user's ruling, on physics's reading of `vg-validator`'s
sweep (cards 665, 667 and aj × c ∈ {0, 0.25, 0.5} × 5 seeds, 60 runs):

| card | c = 0 | c = 0.25 | c = 0.5 |
|---|---|---|---|
| 665 | 0.9785 ± 0.0069 | 0.9867 ± 0.0074 | 0.9807 ± 0.0079 (4 runs) |
| 667 | 0.976 ± 0.015 | 0.974 ± 0.015 (4) | 1.002 ± 0.030 (3) |
| aj | 1.0077 ± 0.0034 | identical | 1.0004 ± 0.0084 |

The floor scales with α, so it cannot reach the channels the survey starved:
on 665, 14 of 26 channels sit at α = 1e-4, and c = 0.5 gives them 6 points,
below the existing 512-point floor. On aj, c = 0.5 bound, saved about 25% of
points, and raised seed sd over quoted error from 0.78 to 1.90 (F(4,4)
p ≈ 0.06). An α-independent floor would first need a ≥20-seed signal; the
α-floor knob showed none at 5–10 seeds. The 4 capped runs were not rerun.

### P4: reweighting a pairing-weighted decay chain (`sprinto-pairing-reweight`)

Item: `reweight-refused-with-pairing-weighted-cut-decays`. Added on 2026-12-11.
- `generate` refuses a reweight card where `cut_decays = F` weights each
  pairing by its share of \|M\|², because the reweight ratio is taken on the
  whole \|M\|² while the shares move with the parameters.
- The design goes to `vg-planner` before building. The expected design
  recomputes the whole weight, shares included, at the new parameter point;
  the cuts do not depend on the parameters. MadGraph keeps one pairing, so it
  has no share to recompute; confirm that from its reweight source.
- Gate: on a small pairing-weighted card, σ reweighted to a second parameter
  point agrees with σ integrated directly there over ≥5 seeds a side; then
  TT01j2lBSMRef's reweight card runs.

**Outcome (#349, merged aa6edc90 on 2026-12-22).**
- **Design:** the reweight ratio is [\|M\|² ratio]·[F(θ′)/F(θ)], where F = Σ_p Θ_p\|M_p\|²/Σ_q\|M_q\|²
  is the pairing-weighted share that passes the cuts. Each pairing gets its own node Grams.
  One-pairing subprocesses are no longer refused; a hypothesis that revives a
  pairing the card zeroes is refused (`PairingRevived`).
- **Gate 1:** per-event tests.
- **Gate 2:** σ reweighted against σ integrated directly, 20 seeds:
  1.00002 ± 0.00161. The known-wrong \|M\|²-only ratio reads +1.52%.
- **Gate 3, TT01j2lBSMRef against MadGraph 2.9.18** (CMS's version, measured by
  `vg-validator`):
  - 2.9.18 has no `get_all_momenta` and no flip-off; the refusal messages and
    docs were corrected to cite it.
  - qq̄ events agree with MadGraph's weights to 1e-8 on all 354 hypotheses.
  - Gluon-initial events differ by 1e-4 to 1e-2, already at ctG = 0, where P4's
    share is exactly 1.
  - MG 2.9.18 and 3.7.1 agree on `g g > t t~` with the patched model to 1e-15.
- **Merged without the gluon diagnosis,** by the user's decision of
  2026-12-22. The gluon residual and the 4 ambiguous-b events (the only ones
  where the share is not 1) moved to their own item, closed the same day:

**Gate 3's gluon-initial residual, resolved 2026-12-22.** The measurements are
`vg-validator`'s, from user-approved runs; the reading is `vg-sprint-O-physics`'s.
- **Ruled out:**
  - the model (byte-identical UFO);
  - MadGraph's helicity filter;
  - vibegraph's polynomial path;
  - the MadGraph version: 2.9.18 and 3.7.1 agree on `g g > t t~` to 1e-15;
  - vibegraph's reading of CMS's ctG patch (`Gstrong = G` on the chromo-dipole
    couplings): `standalone_jamps gg_to_ttx_ctg` passes on the patched UFO to
    9e-16;
  - αs: every diagram is G², so r is αs-independent;
  - the param cards: identical, 72 entries, widths included.
- **Cause:** MadGraph's `output madevent` zeroes Γt on every top propagator
  whose momentum contains exactly one incoming leg (`zerowidth_tchannel`, the
  default since 2.8.0, and set in CMS's proc card). `output standalone`, which
  the reweight module's `rw_me` is built from, keeps `MDL_WT` there; this was
  confirmed on a fresh 2.9.18 generation from the gridpack's proc card.
  vibegraph follows MadEvent.
  - On `g g > t t~` with both decays, MG with those calls zeroed matches
    vibegraph to 1e-15 per helicity and flow. As generated, it misses by 1e-4.
  - At event 1246 (`g g > t t~ g`), MG's width-on/zeroed ratio predicts the
    observed weight difference: +8.2433e-4 against +8.2439e-4.
  - 0j gg medians (5–6e-5) match (Γt/mt)² ≈ 7e-5.
  - qq̄ has no t-channel top and agrees to 1e-8.
- **Recorded as a MadGraph defect** in
  [madgraph-reweight-defects-undrafted](../../backlog/validation/madgraph-reweight-defects-undrafted.md).
  vibegraph's ratio is the consistent one, and no option copies `rw_me`.
- **The 4 ambiguous-b events** (344, 456, 1149, 1476): MadGraph takes the
  recorded pairing's ratio, vibegraph the every-pairing ratio, so weights are
  not compared directly. On 344:
  - (i) the recorded-pairing ratio matches MG width-zeroed to 1.9e-5;
  - (ii) the observed +1.2129e-2 is reproduced as +1.2103e-2, from the other
    pairing and the interference (+1.26e-2) and the width (−0.05%).

  The same checks on all four (`vg-sprint-O-physics`, from MG tables that
  `vg-validator` produced in a user-approved run):

  | event | (i) ratio diff | (ii) predicted | (ii) observed |
  |---|---|---|---|
  | 344 | +1.9e-5 | +1.2103e-2 | +1.2129e-2 |
  | 456 | −1.3e-5 | −1.7955e-3 | −1.7596e-3 |
  | 1149 | +1.3e-5 | −2.47e-5 | −4.96e-5 |
  | 1476 | +1.5e-5 | −5.2375e-4 | −5.2791e-4 |

  The ≤4e-5 floor is set by the 8-digit weights and physics's hand-rebuilt
  card. On 456 the other pairing dominates: the width alone predicts +1.6e-4.
  The remaining difference is by design and is the question of
  `reweight-mg29-recorded-pairing-mode` (closed by `identical_decay_pairing = single`).

### Card 986 (added 2026-12-23, `vg-sprint-O-physics`)

Item `dy-ht-bin-card-986-high-rising-with-multiplicity` (DYJets_HT-70to100,
1.35× MG, rising with multiplicity) was traced to the reference: MadGraph
2.4.0–2.6.0 drops MLM's PDF compensation
([the defect](../../validation/madgraph-24-mlm-pdfwgt-dropped.md)). On the
card reduced to e+e-, vibegraph matches MG 3.7.1 at @1–@2. A 4-line patch
moves 2.4.3 onto 3.7.1, and patched/unpatched reproduces the campaign's
ratios at @1–@3.

The user chose to explain rather than emulate, and closed the item on this
diagnosis without the ≥5-seed gate against a corrected reference. The
gridpack ships no Fortran, its survey took CMS 49 h on a cluster, and
vibegraph's batch run took 15.85 GB and 13.8 h per seed (`vg-validator`).

## Validator work

### V1: clustering and PDF cost against MadEvent

Concept: [MLM integration cost against MadEvent](../../performance/mlm-integration-cost-vs-madevent.md).
- At v0.4.0, on the MLM and llj rows: clustering cost per call against
  `setclscales`, and PDF cost per call against `lh_polint`, on the same host.
- The concept is updated with these, and again after S1 and S2. Then
  `matched-mixture-reclustering-per-point-cost` closes, or records what
  remains.

**Outcome (#354, merged 05b458ed on 2026-12-23; `vg-sprint-O-speed`).** The
change reuses `rewgt`'s walk in the second `setclscales` call, makes `rewgt`
allocation-free (thread-local tables; integration takes the weight alone),
keeps only the accepted clustering attempt's walk, and builds no matched event
record for value-only points. It is byte-identical on the 18 rows at both
widths. Callgrind on mlm02: allocator share of the VEGAS phase 10.4% → 5.2%,
clustering 37% → 32%. The item's "28 groups × 2" premise no longer held: there
were 4.8 clusterings per @2 point at v0.4.0.

x86 VEGAS ns/eval (`vg-validator`; base 59df3434 against head 02ca14a5, #351's
harness, 7 shuffled repeats, x86-64-v3; median Δ):

| row | `--lanes 1` | `--lanes 4` |
|---|---|---|
| pp_to_ll_0j2j_mlm | −9.30% | −12.66% |
| llj_mlm_merged | −16.03% | −20.15% |
| llj_dyn | −2.37% | −1.75% |
| jj_default | −0.60% | −1.28% |
| ttx_decay_chain_dyn | −0.20% | +0.38% |

The jj row is at the edge of base's spread, and ttx is within noise. σ is
bit-identical on all 5 rows at both widths.

**Seed time, pp_to_ll_0j2j_mlm** (`generate_mlm_samples.sh`'s protocol, `-j 2`,
same host):

| | integrate + generate | σ |
|---|---|---|
| base | 18.8 s | 1066.03 ± 2.55 pb |
| head | 16.8 s | 1066.03 ± 2.55 pb |
| MadEvent 3.7.1, 3 seeds | 89–103 s | 1063.5–1067.9 pb |

So a vibegraph seed is about 5.3× faster than MadEvent's, and the item's
"about seven minutes" was stale.

The user closed the item on 2026-12-23, although clustering is still the
largest share. What remains is the group-draw prior's clustering (16–21%),
filed as `group-draw-prior-clusters-every-point`.
`mlm-walk-tree-pdg-table-rebuilt-per-point` closed on speed's base profile
(8ca7e0cc): `walk_tree` has no BTreeMap frames at any depth, and the PDG lookup
is a cached row copy.

## Exit criteria

- Every claimed item's `closes_when` holds, with its oracle measured on the PR
  head.
- v0.4.1 is tagged with B1–B4. The 17 held cards, and any of the 39 that
  `v040-1009-s1t` leaves as deadline stops, are rerun on it.
- A close-out record and v0.5.0 release notes merge, then `vg-validator` tags
  v0.5.0.
