---
type: Session Report
title: "R8 report: aMC@NLO's FxFx 0+1+2 jet sample"
description: "Two patches that make the 0+1+2 grids affordable, their controls, and the state of the run."
status: draft
tags: [nlo, fxfx, matching, pythia, validation, reference, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: patches, resource: "https://github.com/nsmith-/vibegraph/commit/b95c4130", title: "The two patches and the resumable channel job"}
  - {id: driver, resource: "https://github.com/nsmith-/vibegraph/commit/76eef6ce", title: "Events on finished grids; keeping the grids"}
---
Brief: [R8](R8.md). No Rust, no vibegraph file. MadGraph5_aMC@NLO 3.7.1 at
`b7687064`; the patches are applied to a copy and to the generated process
directories, never to the pinned tree. PDF set member 0 sha256 `4f1b505e…b964d`.

**State: the grids of the 0+1+2 run are being made; nothing of it is banked.**

# Two patches

| Patch (`validation/madgraph/patches/`) | What it does | What it can change |
|---|---|---|
| `fxfx-sudakov.patch` (`cluster.f`) | the exponent of the FxFx Sudakov factors with 16 Gauss points in log q instead of an adaptive rule in q at 1e-7 | the sixth digit |
| `grid-floor.patch` (`mint_module.f90`) | with `VG_GRID_FLOOR=<pb>` the grid step asks max(3 %, min(floor/σ, 10 %)) of a channel instead of 3 %; without it nothing changes | how good a small channel's grids are |

**The Sudakov exponent.** The clustering took 29-69 % of a two-jet channel's
time, five sixths of it this integral. At 40 000 calls in one channel the factor moved by at most 2e-5, and by at most 2e-6 for
lower scales above 2 GeV. Control: from the same grids with the same seed,
33 280 points each:

| | σ_abs, pb | σ, pb | CPU |
|---|---|---|---|
| `uu` 7, unpatched | 2.42369565 ± 0.063 | 0.44130119 | 120 s |
| patched | 2.42369529 | 0.44130103 | 52 s |
| `uu` 3, unpatched | 2.97744945 ± 0.075 | −0.43013611 | 111 s |
| patched | 2.97744855 | −0.43013578 | 48 s |

When the grids adapt, the same seed agrees for two iterations and then drifts
apart by up to the statistical error: the adaptation amplifies the seventh digit.

**The floor.** An absolute floor alone is not safe. Some two-jet channels have
heavy tails: `uu` 2 climbs from 0.02 to 0.10 pb over eight iterations. Stopped at
0.1 pb absolute it ends its grids with a 15 % error on 0.053 pb, and the envelope
step, which normalises the events, then had not finished after 830 CPU-seconds
(174 with good grids) and started out near 0.05 pb where the unpatched run gives 0.120 ± 0.004. Hence the
10 %. The envelope step itself is MadGraph's own.

# The 0+1 control

Three seeds with a floor of 5 pb (48 or 49 of the 56 channels are asked less than
3 %, holding 635-718 of 2700 pb) against seven without: R7's five banked runs and
two of mine. 50 000 events a run, R7's 100 000. The patched runs have both patches.

| pb | unpatched, 7 runs | patched, 3 runs | pull |
|---|---|---|---|
| σ, np = 0 | 1793.9 ± 1.4 | 1794.8 ± 2.2 | +0.4 |
| σ, np = 1 | 911.0 ± 3.1 | 907.5 ± 3.9 | −0.7 |
| negative fraction | 0.1996 ± 0.0006 | 0.1994 ± 0.0013 | −0.1 |
| merged, `qCut` 20 | 1874 ± 3.3 | 1875 ± 5.5 | +0.1 |
| 0, 1, 2, ≥ 3 jets | 1407, 332.8, 96.6, 38.1 | 1404, 336.4, 95.5, 39.3 | −0.7, +0.9, −0.7, +1.2 |
| merged, `qCut` 30 | 1882 ± 2.7 | 1881 ± 4.8 | −0.1 |
| 0, 1, 2, ≥ 3 jets | 1419, 329.8, 95.2, 38.1 | 1413, 332.4, 98.4, 37.3 | −1.6, +0.8, +1.6, −0.8 |

It passes R7's gate at both `qCut`. The worst shape is y(ee), χ² 37.5/17 (p 0.003),
from one bin, 2.0-2.5, at +3.4σ. Its mirror bin is at −2.1σ, and the beams are
symmetric: in |y| the χ² is 7.5/8 (`qCut` 20) and 9.4/8 (30).

This control says little about two jets: 53 of the 56 channels stop at
MadGraph's minimum of four iterations with or without a floor.
