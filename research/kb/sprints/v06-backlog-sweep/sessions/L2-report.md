---
type: Session Report
title: "L2 report: the aQGC card 195 excess is its MadGraph 2.6.5 survey reading low"
description: "vibegraph reads 6.163(7) pb on card 195 and its integrand equals MadGraph's. The record's 4.454 pb is a 2.6.5 survey with no refine: on ud and uu that survey reads 0.60-0.62 of ours, and a refine takes it to 0.96."
status: draft
tags: [aqgc, vbs, eft, sigma, survey, madevent-reference, sprint-p, report, validation]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Branch `sprint-p/L2`, brief [L2](L2.md). No source code changes.

**Cause.** The record's 4.454(82) pb is the survey of MadGraph 2.6.5, with no refine. This card's dimension-8 operator puts its weight
where that survey samples badly, so it reads low. vibegraph has no excess: its integrand equals MadGraph's at our own points, and an
estimate that uses neither program's sampler agrees with ours.

## Versions

| name here | what it is |
|---|---|
| head | vibegraph `55a0c86`, release build |
| v0.3.0 | the validator's five seeds on record |
| 3.7.1 | the pinned submodule `b7687064` |
| 2.6.5 | upstream commit `bae17d6cb` (2019-02-03). There is no 2.6.5 tag; its `VERSION` and banner date are those of the card |

- **Build fixes for 2.6.5**, neither in physics code: Boost replaced by the standard library in its LHAPDF wrapper, and a comma in
  `symmetry.f`'s format string.
- **Same run card, param card and PDF set** (325300) on all sides. The run card differs from the gridpack's in `gridpack`, `nevents`,
  `iseed` and `use_syst`, plus the `√ŝ` window or the fixed scale where a table says so.
- **2.6.5 has no `√ŝ` cut.** For the slices its scratch copy got `smin = max(smin, floor²)` in `setcuts.f`, as 3.7.1 has, and the
  window test in `dummy_cuts`.
- `ud` is `u d > z z u d` with the `u` from beam 1 only; `uu` is `u u > z z u u`. Both carry the card's orders and cuts.

## The full card

| reading | σ (pb) |
|---|---|
| 2.6.5, record, survey | 4.454(82) |
| 3.7.1, seed 1, survey | 6.05(12) |
| 3.7.1, seed 1, refined | 6.017(47) |
| v0.3.0, five seeds | 6.163(22) |
| head, five seeds | 6.163(7), χ²/dof 0.05 |

One seed of 3.7.1 only. The five seeds of head scatter far less than their quoted 0.04 to 0.08 pb, so take about 1%, not 0.1%, as
the error of that row. Their effective samples are 10417, 21289, 9452, 6597 and 6886. On this card the automatic rule already draws `τ`
on the `log` map, so this is head's `log` reading; four seeds with `--map-tau log` reproduce it digit for digit.

## What is excluded

1. **Diagram selection.** 255 subprocesses and 21456 diagrams in vibegraph and in 3.7.1, equal process by process. 2.6.5 agrees on the
   two it was asked for: `uu` 232, `ud` 167.
2. **Parameters.** Only `FT0` (6.5e-12) is non-zero on the card. The other operators are 0.
3. **The matrix element.** MadGraph standalone, 3 RAMBO points, 144 helicities, both flows, all widths zero. `G` is the fitted constant.

| channel | operator | √ŝ (TeV) | against | worst flow | worst \|M\|² |
|---|---|---|---|---|---|
| uu | FT0 | 1.5 | 3.7.1 | 3.8e-14 | 2.5e-14 |
| uu | none (SM) | 1.5 | 3.7.1 | 6.2e-13 | 3.7e-13 |
| uu | FT0 | 6 | 3.7.1 | 5.7e-14 | 1.5e-15 |
| ud | FT0 | 1.5 | 3.7.1 | 8.2e-13 | 4.9e-14 |
| ud | none (SM) | 1.5 | 3.7.1 | 1.0e-12 | 7.5e-14 |
| uu~ | FT0 | 1.5 | 3.7.1 | 1.6e-13 | 3.8e-14 |
| ud~ | FT0 | 1.5 | 3.7.1 | 4.4e-12 | 2.5e-13 |
| uu | FT0 | 1.5 and 6 | 2.6.5 | 5.7e-14 | 2.5e-14 |
| ud | FT0 | 1.5 | 2.6.5 | 8.2e-13 | 4.9e-14 |

   `|G|` = 1 on every row. Blind to: a global phase, and the couplings of the operators that are zero on this card.
4. **The hadronic integrand at our own points.** `ud`, 3 to 6 TeV, 3000 accepted points drawn by vibegraph's own channels. Our
   |M|² × PDF × PDF against 3.7.1's standalone |M|² times LHAPDF 6.5.6:

| widths | t-channel W, Z, H widths in MadGraph's code | scale | worst | effect on σ |
|---|---|---|---|---|
| zero on both sides | zero | fixed, 500 GeV | 2.3e-11 | 3e-14 |
| the card's | zero, as 3.7.1's MadEvent writes them | fixed, 500 GeV | 2.3e-11 | |
| the card's | zero, as 3.7.1's MadEvent writes them | default | 2.8e-11 | |
| the card's | kept, as the standalone code and 2.6.5 write them | fixed, 500 GeV | 3.4e-2 | 4e-5 |
| the card's | kept, as the standalone code and 2.6.5 write them | default | 4.1e-2 | 3e-5 |

   So head's |M|² × PDF is the function 3.7.1's MadEvent integrates, and the width 2.6.5 keeps is no part of its deficit. The
   default-scale rows give LHAPDF the scale vibegraph chose, so they do not test that choice. The default-scale column of
   [the last table](#the-refine-and-the-last-2-to-4) does.
5. **Cuts and phase space.** At fixed energy, `u u > z z u u`, no PDF, one seed each, and the last column is flat phase space
   over MadGraph's |M|² with the cuts coded separately:

| √ŝ | head | MadEvent 3.7.1, refined | flat |
|---|---|---|---|
| 1 TeV | 0.4880(19) fb | | 0.484(13) fb |
| 3 TeV | 1.1236(38) pb | 1.119(4) pb | 1.09(7) pb |

## ud and uu: vibegraph

Five seeds each, 1% target, unweighted mean with its error from the spread, pb.

| reading | ud | χ²/dof | uu | χ²/dof |
|---|---|---|---|---|
| default, here inverse-square | 1.4021(49) | 0.91 | 1.9794(49) | 0.78 |
| `--map-tau log` | 1.4112(24) | 1.14 | 1.9802(32) | 1.05 |
| three slices in √ŝ, added | 1.4136(12) | | 1.9821(26) | |

`log` needs about 1.1 million evaluations where the default takes 2.5 (ud) and 2.8 (uu), and its effective sample per kept point is
about four times larger (0.22 against 0.05 on ud, 0.21 against 0.06 on uu). The default reads 0.6(4)% below `log` on ud and equals it on uu.

## ud and uu: MadEvent's survey

Unweighted means over five seeds, as a fraction of head's default map (full range) or of head's own slice.

| √ŝ | 3.7.1 ud | 3.7.1 uu | 2.6.5 ud | 2.6.5 uu |
|---|---|---|---|---|
| full range | 0.85 | 0.81 | 0.62 | 0.60 |
| below 3 TeV | 0.881(22) | 0.875(21) | 0.723(17) | 0.788(23) |
| 3 to 6 TeV | 0.977(3) | 0.979(4) | 0.893(22) | 0.894(30) |
| above 6 TeV | 0.998(7) | 0.968(5) | 0.838(29) | 0.805(18) |
| slices added | 0.981 | 0.971 | 0.871 | 0.862 |

- The record's full-card ratio is 0.72, and 2.6.5's survey is as low as 0.60 to 0.62 on these two classes, so it is enough to
  explain the record. The other classes were not run in 2.6.5.
- The 2.6.5 `uu` full-range entry is the median: one seed returned 3.2 ± 35 pb. Its mean is 1.56(42) pb.
- Full range in pb: 3.7.1 `sde_strategy` 2 gives 1.188(18) and 1.60(10), strategy 1 gives 0.967(69) and 1.461(65), and 2.6.5, which
  has only the older strategy, 0.863(63) for ud. The table's 3.7.1 columns are strategy 2. The 2.6.5 values repeat none of 3.7.1's.
- **Missing the top of the range is most of 3.7.1's deficit, and only part of 2.6.5's**, which stays 11 to 20% low in the
  two upper slices.

## The refine, and the last 2 to 4%

`ud`, 3 to 6 TeV, pb. MadEvent's refined rows are one seed with its quoted error.

| estimate | fixed 500 GeV | default scale |
|---|---|---|
| head | 0.7188(22), one seed | 0.9562(9) |
| flat τ, y and phase space, MadGraph's \|M\|² and LHAPDF, 6 million points | 0.7202(68), χ²/dof 0.95 | |
| 3.7.1, survey of fixed points, weighted by points | 0.7190(9), five seeds, χ²/dof 1.88 | 0.9549(14), five seeds, χ²/dof 1.64 |
| 3.7.1, refined | 0.7055(71) | 0.9283(101) |
| 2.6.5, refined | 0.6893(31) | 0.9178(39) |
| 2.6.5, survey, five seeds | | 0.8542(206) |

- The refine lifts 2.6.5 from 0.89 to 0.96 of ours. Its heaviest channel, G48, goes from 0.531 (mean of three survey seeds) to
  0.594(5) pb.
- The flat row shares nothing with either sampler. It agrees with head, excludes refined 2.6.5 by about 4σ, and alone does not
  separate refined 3.7.1 (1.9σ).
- 2.6.5's remainder is 4% at both scales, so its default scale does not make it.
- 3.7.1 agrees with head at both scales once it takes a fixed number of points and no refine (`survey --points=2500
  --iterations=4 --accuracy=0.00001`, the last three iterations of each channel weighted 1 : 2 : 4). So 3.7.1's remainder is
  MadEvent's adaptive sampling. The same is inferred for 2.6.5, where that recipe was not run.

MadEvent's combination of iterations is described in `validation/madevent-iteration-weighting-bias.md`; the numbers for spiking
weights are on branch `sprint-p/I1`.

## Not run, stopped, or changed from the brief

- **2.6.5 on the full card was not run**, nor was a five-seed refined 3.7.1 full card. The reduced classes and the slices replace
  them, as agreed with the orchestrator.
- **Runs stopped by hand before a result:** 2.6.5 refined on ud and uu over the full range, 2.6.5 refined on ud above 6 TeV and on uu
  at fixed scale, and an earlier 3.7.1 refine of ud. No number above comes from them.
- **Every vibegraph number is from `55a0c86`**, before the last merge of the integration branch. None was repeated on the merge.
- No gate of `cargo` was run: this session changes no Rust file. The probes stayed out of the tree.
- **Fetched, in the scratch area only:** PDF set 325300 from LHAPDF, MadGraph 2.6.5, Python 2.7, and pixi 0.84.1 from its GitHub
  release.

## Found

- `--map-tau log` does better than the default on this card: see above. It supports I1's change of the automatic rule.
- CMS records made by a 2.6.x survey on high-energy operators can read tens of per cent low. Any other card of that kind on the
  campaign list should be compared with a 3.7.1 run before it is called a defect.

## Proposed, not done

- A registered deviation under "In older reference versions" of `validation/madgraph-defects.md`: MadGraph 2.6.5's survey on card 195.
- **Files a fix would touch:** none.
