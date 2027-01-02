---
type: Session Report
title: "L2 report: the aQGC card 195 excess is most likely its MadGraph 2.6.5 survey reading low"
description: "DRAFT, runs in progress. vibegraph's matrix element equals MadGraph 2.6.5's and 3.7.1's; 3.7.1's full-card survey reads 6.05(12) pb against vibegraph's 6.16 and the record's 4.45. MadEvent's survey misses a heavy tail of the dimension-8 operator."
status: draft
tags: [aqgc, vbs, eft, sigma, survey, madevent-reference, sprint-p, report, validation]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Branch `sprint-p/L2`, brief [L2](L2.md). **Draft: the seed tables below are incomplete and the item is not closed.** No source
code changes.

## Versions

| name here | what it is |
|---|---|
| head | vibegraph `55a0c86`, release build |
| v0.3.0 | the validator's five seeds on record |
| 3.7.1 | the pinned submodule `b7687064` |
| 2.6.5 | upstream commit `bae17d6cb` (2019-02-03). There is no 2.6.5 tag; its `VERSION` and banner date are those of the card |

Two build fixes were needed for 2.6.5, neither in physics code: Boost replaced by the standard library in its LHAPDF wrapper, and a
comma in `symmetry.f`'s format string. Same run card, param card and PDF set (325300) on all sides; the run card differs from the
gridpack's in `gridpack`, `nevents`, `iseed` and `use_syst` only.

## What is excluded

1. **Diagram selection.** 255 subprocesses and 21456 diagrams in vibegraph and in 3.7.1, equal process by process. 2.6.5 agrees on the
   two it was asked for: `u u > z z u u` 232, `u d > z z u d` 167.
2. **Parameters.** Only `FT0` (6.5e-12) is non-zero on the card. The other 20 operators are 0.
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

   `|G|` = 1 on every row. Blind to: a global phase, t-channel widths (zero here), other kinematics, and the couplings of the
   20 operators that are zero on this card.
4. **Cuts and phase space at fixed energy**, `u u > z z u u`, no PDF, one seed each:

| √ŝ | head | MadEvent 3.7.1 | flat phase space over MadGraph's own \|M\|² |
|---|---|---|---|
| 1 TeV | 0.4880(19) fb | | 0.484(13) fb |
| 3 TeV | 1.1236(38) pb | 1.119(4) pb | 1.09(7) pb |

## The cross sections so far

| reading | σ (pb) |
|---|---|
| 2.6.5, record, survey | 4.454(82) |
| 3.7.1, seed 1, survey | 6.05(12) |
| v0.3.0, five seeds | 6.163(22) |
| head, one cheap seed | 6.37(16) |

The quoted MadEvent errors are not reliable here (next section), so no pull is given.

## The cause, as far as it is shown

The card's operator makes the weight grow steeply with ŝ, and MadEvent's channels do not follow it. In the two channels that carry most of
`u d > z z u d` (3.7.1, seed 1) single iterations jump, for example 0.431(163) and 0.455(97) pb against typical 0.20 to 0.36. The run
was stopped by hand after ten complete refine iterations, before it wrote a result; these are from its logs:

| channel | survey | refine, 1/σ² weights | refine, weighted by points |
|---|---|---|---|
| G23 | 0.166 | 0.199(3) | 0.229(9) |
| G34 | 0.281 | 0.342(5) | 0.368(13) |

Survey only, 3.7.1, with the newer and the older multichannel strategy (2.6.5 has only the older):

| channel | seed | `sde_strategy` 2 | `sde_strategy` 1 |
|---|---|---|---|
| ud | 1 | 1.120(40) | 1.126(31) |
| ud | 2 | 1.183(53) | 0.778(51) |
| uu | 1 | 1.871(41) | 1.659(92) |
| uu | 2 | 1.430(93) | 1.552(137) |

Head reads 1.295(53) on ud (one seed). The seeds of one setting differ by many times their errors, always on the low side so far.

## Still to measure

- head: five seeds on the full card and on ud and uu, to about 1%, with χ²/dof and effective sample;
- 3.7.1: five refined seeds on ud and uu, and a second full-card survey;
- 2.6.5: five survey seeds on ud and uu, and one or two refined.

No cargo gate was run: no Rust file changes.
