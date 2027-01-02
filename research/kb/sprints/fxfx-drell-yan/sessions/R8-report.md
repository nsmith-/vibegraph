---
type: Session Report
title: "R8 report: aMC@NLO's FxFx 0+1+2 jet sample"
description: "Two independent integrations with ten runs of 100 000 events each, showered and banked; the patches behind them, their controls, and the weight aMC@NLO's unweighting loses with two jets."
status: draft
tags: [nlo, fxfx, matching, pythia, validation, reference, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-01}
sources:
  - {id: patches, resource: "https://github.com/nsmith-/vibegraph/commit/b95c4130", title: "The two patches and the resumable channel job"}
  - {id: driver, resource: "https://github.com/nsmith-/vibegraph/commit/76eef6ce", title: "Events on finished grids; keeping the grids"}
  - {id: shared, resource: "https://github.com/nsmith-/vibegraph/commit/aef9ef27", title: "Banking runs that share one integration"}
  - {id: bank, resource: "https://github.com/nsmith-/vibegraph/commit/bf6735be", title: "The first ten runs, and the lost weight put back"}
  - {id: integrations, resource: "https://github.com/nsmith-/vibegraph/commit/30bda713", title: "A bank with several integrations"}
---
Brief: [R8](R8.md). No Rust, no vibegraph file. MadGraph5_aMC@NLO 3.7.1 at `b7687064`;
the patches go to a generated process directory, never to the pinned tree. PDF set
member 0 sha256 `4f1b505e…b964d`.

# Result

- The sample is banked in `validation/nlo/fxfx/bank/dy4f_fxfx012/`: two independent
  integrations (`s501`, `s502`), ten event runs of 100 000 on each (601–610, 611–620).
- Merged σ: **1893.6 ± 4.6 pb** at `qCut` 20, **1895.1 ± 3.5 pb** at 30.
- The two integrations agree in everything the tool tests (next section).
- **Compare vibegraph with `qcut20_restored` and `qcut30_restored`.** aMC@NLO's
  unweighting loses 9 % of the absolute weight of the two-jet events. These two choices
  hold the same events with that weight put back; only they come near the integral.
- MadGraph's absolute cross section, which normalises the events, is 4 % low for two jets.
  The signed one, which normalises the bank, is right within its error (third section).
- **The Born entry of the S-events equals vibegraph's within 0.4 % at every multiplicity**:
  421.5 ± 1.0 pb against 420.4 ± 1.0 with two jets (fifth section).
- Twenty vibegraph integrations (seven of them the manager's) give 425.6 ± 4.1 pb with two jets,
  +1.3σ from aMC@NLO's 417.4 ± 4.8; seeds 8, 9 and 10 are banked in `runs/fxfx012/`.
- The limit is the integral of the two-jet multiplicity, 414.6 ± 5.8 pb (1.4 %). More
  events would help little; more integration would.
- The patches pass the 0+1 control. Two jets needed one more repair, described below.

# The second integration

Asked for by the manager after the first was merged, because one set of grids cannot show
a region it misses. `s502` has its own seed (502) and grids, no floor in any of its 600
channels, and the other two patches as before. **All later sections are about `s501`**
unless they say otherwise; this one has the numbers to compare with.

| signed pb | `s501` | `s502` | pull | mean |
|---|---|---|---|---|
| σ, np = 0 | 1795.7 ± 3.8 | 1799.1 ± 3.7 | +0.7 | 1797.4 ± 2.6 |
| σ, np = 1 | 909.0 ± 7.2 | 914.2 ± 6.6 | +0.5 | 911.6 ± 4.9 |
| σ, np = 2 | 417.4 ± 8.1 | 411.8 ± 8.3 | −0.5 | 414.6 ± 5.8 |
| σ, all | 3122.0 ± 11.5 | 3125.1 ± 11.3 | +0.2 | 3123.6 ± 8.0 |

After the shower, lost weight put back, and the gate of `nlo_bank.py compare
--integration s502` (20 runs; "reach" is R7's, 3σ against a sample as good as the bank):

| pb | `qCut` 20: `s501` | `s502` | pull | bank | reach | `qCut` 30: `s501` | `s502` | pull | bank | reach |
|---|---|---|---|---|---|---|---|---|---|---|
| merged σ | 1890.7 | 1896.6 | +0.6 | 1893.6 ± 4.6 | 1.0 % | 1892.4 | 1897.7 | +0.8 | 1895.1 ± 3.5 | 0.8 % |
| from np = 0 | 1321.2 | 1323.6 | +0.6 | 1322.4 ± 2.2 | 0.7 % | 1529.3 | 1531.6 | +0.5 | 1530.4 ± 2.4 | 0.7 % |
| from np = 1 | 374.4 | 376.7 | +0.5 | 375.5 ± 2.3 | 2.6 % | 262.3 | 263.3 | +0.3 | 262.8 ± 1.8 | 2.8 % |
| from np = 2 | 195.0 | 196.3 | +0.2 | 195.6 ± 3.4 | 7.4 % | 100.9 | 102.8 | +0.5 | 101.8 ± 1.9 | 7.9 % |
| 0 jets | 1407.4 | 1410.5 | +0.7 | 1409.0 ± 2.3 | 0.7 % | 1416.7 | 1420.2 | +0.8 | 1418.5 ± 2.3 | 0.7 % |
| 1 jet | 333.4 | 334.2 | +0.2 | 333.8 ± 2.1 | 2.6 % | 332.3 | 332.2 | 0.0 | 332.3 ± 1.5 | 2.0 % |
| 2 jets | 105.3 | 107.7 | +0.6 | 106.5 ± 1.9 | 7.5 % | 102.6 | 103.1 | +0.2 | 102.8 ± 1.2 | 4.9 % |
| ≥ 3 jets | 44.5 | 44.2 | −0.2 | 44.3 ± 0.9 | 8.5 % | 40.8 | 42.2 | +0.9 | 41.5 ± 0.8 | 8.1 % |

The gate passes at both `qCut`. Shapes, χ²/dof (p), in the order pT(ee), y(ee), ptj1,
njet, d01, d12, d23: 24.5/16 (0.08), 15.3/17, 9.2/13, 2.4/4, 7.0/13, 4.0/12, 8.0/11 at
`qCut` 20, and 9.1/16, 10.9/17, 13.1/13, 1.7/4, 15.9/13, 13.0/12, 17.4/11 (0.10) at 30.
The largest bin pull is 2.8, limit 4.0.

**What this excludes:** a region that one set of grids misses and the other does not,
if it holds more than about 8 % of σ(np = 2) (3σ of the difference, 11.6 pb at 1σ). Not a region both miss: the
two share the program, the channels and the starting grids.

**The floor, measured.** The 389 two-jet channels that kept the floor in `s501` are
180.4 ± 0.4 pb there and 182.9 ± 0.4 pb in `s502` in absolute cross section, so they are low
by 1.3 % at 4σ. Signed they are 39.0 ± 0.4 and 40.0 ± 0.4 pb: 0.9 ± 0.6 pb, 0.2 % of
σ(np = 2). The 66 retrained channels agree (82.2 ± 0.3 and 81.8 ± 0.3). I kept `s501`.

**The lost weight** is the same: 0.1, 2.6 and 8.4 % of Σ|w| for np = 0, 1, 2. Put back, the
events of `s502` sum to 1790.3 ± 3.4, 900.6 ± 4.1 and 403.5 ± 6.1 pb, 1.8, 1.7 and 0.8σ
below its integrals. Over both integrations np = 0 is 2.3σ low, as it is without the
factors (−1.9σ), and np = 2 1.5σ; the next section has the reason. Over both, putting it back moves the merged σ by +0.38 ± 0.06 %
(`qCut` 20) and +0.16 ± 0.03 % (30), one jet by +1.2 and +0.6 %, two jets by +1.7 ± 0.6 and
+1.1 ± 0.4 %.

**Cost of `s502`:** grid step 16.2 CPU-hours (4 h 4 min), envelope step 5.2 (1 h 18 min),
ten event runs with showers 2 h. So the floor saved nothing. I made ten event runs, not the
five asked for, so that the plain mean weighs the two integrations alike.

`nlo_bank.py` tests runs within their integration, takes the two integrations as the halves
of the bank's null, and counts each one's error once. A toy with two integrations
checks the combined error, the runs' χ² and the calibration of the comparison.

# Three readings of the integrals

Asked by the manager: MINT averages its iterations with weights of 1/error, which reads low
where the weights have a long tail. `validation/madgraph/fxfx_readings.py` redoes that
average (it reproduces `res_1.dat` in all 1200 channels), averages the same iterations by
their number of points, and reads the integral from the event step: volume of the envelope
times the accepted events' factors over the points tried, all ten runs of a set. The third
averages no iterations and uses other points, on the same grids and envelope.

Mean of `s501` and `s502`, pb. The quoted numbers are those of the envelope step.

| | signed: quoted | by points | event step | absolute: quoted | by points | event step |
|---|---|---|---|---|---|---|
| np = 0 | 1797.4 ± 2.6 | 1797.2 ± 2.6 | 1796.3 ± 2.7 | 2178.7 ± 2.5 | 2181.1 ± 2.6 | 2186.3 ± 2.7 |
| np = 1 | 911.6 ± 4.9 | 921.9 ± 7.7 | 916.6 ± 3.0 | 2356.0 ± 5.8 | 2382.2 ± 8.4 | 2378.3 ± 3.0 |
| np = 2 | 414.6 ± 5.8 | 420.5 ± 9.2 | 417.4 ± 4.8 | 2286.0 ± 6.4 | 2368.7 ± 10.5 | 2380.0 ± 4.8 |
| np = 2, qg | 304.5 ± 5.7 | 308.3 ± 8.9 | 308.6 ± 4.4 | 1742.0 ± 6.3 | 1805.0 ± 10.2 | 1815.5 ± 4.4 |
| gg | 31.9 ± 0.6 | 31.6 ± 0.8 | 31.8 ± 0.8 | 148.9 ± 0.8 | 150.7 ± 0.9 | 152.1 ± 0.8 |
| q q̄ | 59.8 ± 0.5 | 60.4 ± 1.0 | 60.6 ± 1.3 | 216.1 ± 0.6 | 223.5 ± 1.1 | 223.3 ± 1.3 |
| q q̄′ | 8.1 ± 0.2 | 8.1 ± 0.4 | 7.5 ± 0.6 | 63.4 ± 0.2 | 66.4 ± 0.4 | 65.8 ± 0.6 |
| qq, q̄q̄ | 10.3 ± 0.4 | 12.2 ± 1.9 | 9.0 ± 1.1 | 115.6 ± 0.4 | 123.2 ± 1.9 | 123.2 ± 1.1 |

- **Signed σ(np = 2) does not move**: no class shifts by more than 1.2σ of the difference.
  For np = 1, q q̄ goes up by 5.9 ± 1.9 pb by points; the event step (339.9 ± 1.8 against
  340.1 quoted) does not confirm it.
- **Absolute σ(np = 2) is quoted 4 % low**, 82.7 ± 6.6 pb by points and 94 by the event
  step; np = 1 by 1 %. It happens in both sets, so their agreement above does not show it.
- It sets the events' weights, so the restored events sum low. Scaled to the event step's
  absolute value their sums are about 1796 (np = 0) and 420 pb (np = 2), and the tensions of
  the last section are gone.
- The bank scales each np to the quoted signed integral; to the event step would be +0.5 % for
  np = 1 and +0.7 % for np = 2, within its errors. Inside one np the channels keep the low
  absolute weights (np = 2: qq 6 %, qg 4 %, gg 2 % low); the next section measures what
  that does.
- Errors quoted for the 1/error reading are too small for the absolute values. The comparisons
  of absolute σ in this report (the floor, the retrained channels) use that reading on both sides.

# The channels at their event-step integrals

`qcut20_restored_channels` and `qcut30_restored_channels` are in every file of the bank:
the events of `*_restored`, each channel scaled to its event-step integral
(`fxfx_readings.py --restore`). **Informational; nothing should gate on them.** Each np is
still normalised to the quoted signed integral, so only the mixture inside an np changes.

`validation/pythia/fxfx_channel_shift.py` compares the two choices on the same showered
events. χ² of the shape's shift, over both integrations: "samples" has the error of events
and points tried; "integrals" adds the error MadGraph gives each channel's quoted integral;
"bank" is the same shift under the covariance of the bank's own mean.

| shape | dof | `qCut` 20: samples (p) | integrals (p) | bank | `qCut` 30: samples (p) | integrals (p) | bank |
|---|---|---|---|---|---|---|---|
| pT(ee) | 16 | 15.6 (0.48) | 13.0 (0.67) | 0.05 | 21.4 (0.17) | 17.9 (0.33) | 0.04 |
| y(ee) | 17 | 21.0 (0.23) | 16.4 (0.50) | 0.19 | 12.6 (0.76) | 9.4 (0.93) | 0.16 |
| ptj1 | 13 | 12.2 (0.51) | 10.5 (0.65) | 0.11 | 11.8 (0.54) | 9.9 (0.70) | 0.09 |
| njet | 4 | 2.1 (0.71) | 2.0 (0.74) | 0.03 | 4.6 (0.34) | 3.5 (0.48) | 0.04 |
| d01 | 14 | 8.1 (0.88) | 6.6 (0.95) | 0.05 | 10.7 (0.71) | 7.9 (0.89) | 0.04 |
| d12 | 12 | 10.1 (0.61) | 7.4 (0.83) | 0.11 | 8.0 (0.78) | 5.2 (0.95) | 0.06 |
| d23 | 11 | 8.2 (0.69) | 6.5 (0.84) | 0.05 | 5.2 (0.92) | 4.1 (0.97) | 0.06 |

- **No shape moves by more than its error.**
- **The size does not matter for the gate**, whatever the errors: no bin moves by more than
  0.83 %, nor by more than 0.27 of the bank's error on it. Merged σ moves by +0.02 %,
  its np = 2 part by +0.2 % (`qCut` 20) and +0.4 % (30), the rates of two and more jets by
  0.2 to 0.4 %, at most 0.21 of their errors. The H part moves by −0.3 %, 0.3 of its error.
- **The errors of the shift are too large**, so a real shift below them could be there: the
  shifts of `s501` and `s502` agree with a χ² of 39 and 47 for 87 degrees of freedom (the
  seven shapes added, which are correlated). A channel's own noise enters the square of its
  total, which makes channels with few events too wide; I did not correct it. By that
  scatter the "integrals" χ² would be up to twice as large.

aMC@NLO writes no event twice: `draw_numbers` finds 2 000 000 draws in the 2 000 000
records of the 20 files.

# The Born entry of the S-events

Asked by the manager, to find where vibegraph's larger S part with two jets comes from.

**From the logs it is too coarse.** Each iteration of MINT's envelope step prints a `Born`.
By the source it counts only points that evaluated the virtual and is not divided by
`virtual_fraction`, which is frozen in that step. Divided by it, by points, s501 and s502
give 1584.6 ± 14.1, 674.8 ± 14.6 and 420.4 ± 10.9 pb (np = 0, 1, 2). Adding iterations of
the grid step gives smaller errors, but at np = 2 the value then moves from 399 to 411 pb with
the first iteration used, each quoted ± 5, so I dropped that.

**MadGraph's `born` mode gives it at every point.** `validation/madgraph/fxfx_born.py` runs
the envelope step again in that mode, on the finished grids, with the unmodified program:
virtual, counterterms and real emission are off. In the source the Born still gets the FxFx
factor, scales, densities and channel weight. All 600 channels of each set, by points, pb:

| | `s501` grids | `s502` grids | mean | vibegraph |
|---|---|---|---|---|
| np = 0, rerun | 1589.03 ± 0.85 | 1588.24 ± 0.84 | 1588.6 ± 0.6 | 1589.0 ± 0.6 |
| np = 0, first pass | 1582.1 ± 4.2 | 1581.8 ± 4.5 | 1582.0 ± 3.1 | |
| np = 1 | 693.8 ± 1.6 | 689.1 ± 1.5 | 691.4 ± 1.1 | 691.7 ± 0.5 |
| qg | 439.0 ± 1.3 | 434.7 ± 1.2 | 436.9 ± 0.9 | |
| q q̄ | 254.8 ± 0.9 | 254.4 ± 0.9 | 254.6 ± 0.6 | |
| np = 2 | 421.9 ± 1.1 | 421.0 ± 1.6 | **421.5 ± 1.0** | **420.4 ± 1.0** |
| qg | 309.3 ± 1.0 | 308.7 ± 1.5 | 309.0 ± 0.9 | |
| gg | 25.62 ± 0.20 | 25.80 ± 0.24 | 25.71 ± 0.16 | |
| q q̄ → gg | 39.67 ± 0.25 | 39.21 ± 0.23 | 39.44 ± 0.17 | |
| four quarks, same flavour | 14.62 ± 0.07 | 14.69 ± 0.06 | 14.66 ± 0.05 | |
| four quarks, different | 32.74 ± 0.11 | 32.60 ± 0.13 | 32.67 ± 0.09 | |

- vibegraph's column is the manager's, from six of their integrations; I did not compute it.
- np = 0 was rerun after I had seen vibegraph's number, because the first pass was 2.3σ below
  it: the same 8 channels with 18 times the points and new seeds. The rest was run once.
- MINT's own 1/error average of the same iterations is 1 % lower at np = 2 (418.6, 416.8).
- Not seen by this test: the other rows of S, and a region that the grids of both sets miss.

The S part by class, from the events of both sets at their channels' event-step integrals
(`restored_channels`), np = 2, pb. Classes are of the event's own initial state, which for
H-events is that of the real emission:

| | S + H | S | H |
|---|---|---|---|
| all | 417.8 ± 4.8 | 493.2 ± 3.6 | −75.4 ± 3.1 |
| gg | 34.7 ± 0.9 | 33.9 ± 0.7 | 0.8 ± 0.6 |
| qg | 291.3 ± 4.2 | 361.0 ± 3.3 | −69.7 ± 2.6 |
| q q̄ | 50.4 ± 1.4 | 62.8 ± 1.0 | −12.4 ± 1.0 |
| q q̄′ | 16.1 ± 0.9 | 13.6 ± 0.5 | 2.5 ± 0.7 |
| qq, same flavour | 7.0 ± 0.8 | 6.6 ± 0.7 | 0.4 ± 0.4 |
| qq, different | 18.3 ± 0.9 | 15.4 ± 0.6 | 2.9 ± 0.6 |

# vibegraph runs

Build `a6ef691`, 6 iterations of 4 million points, on this container's 4 cores. Seeds 8, 9
and 10 have 50 000 events each (generate seed 100 + N), banked at both `qCut`s in
`runs/fxfx012/`. I did not compare them with the MadGraph bank: the manager reads that gate.
Integrals in pb:

| seed | 8 | 9 | 10 |
|---|---|---|---|
| S, 0 jets | 1352.2 ± 2.0 | 1352.2 ± 1.9 | 1355.1 ± 1.9 |
| H, 0 jets | 436.8 ± 1.3 | 439.9 ± 1.2 | 440.4 ± 1.2 |
| S, 1 jet | 851.0 ± 6.2 | 858.9 ± 3.5 | 855.6 ± 3.5 |
| H, 1 jet | 59.1 ± 3.2 | 51.9 ± 2.7 | 48.3 ± 2.7 |
| S, 2 jets | 518.0 ± 10.0 | 501.1 ± 9.5 | 480.1 ± 12.2 |
| H, 2 jets | −78.7 ± 10.1 | −89.1 ± 11.7 | −70.1 ± 8.3 |
| total | 3138.4 ± 16.0 | 3115.0 ± 15.9 | 3109.4 ± 15.6 |
| absolute | 6819.1 | 6753.5 | 6773.1 |
| χ²/dof of the iterations | 2.75 | 0.54 | 1.69 |
| negative events, expected | 26.99 % | 26.94 % | 27.05 % |
| negative events, found | 26.94 % | 26.94 % | 26.99 % |
| one-loop points without two digits | 518 of 130 004 | 502 of 140 243 | 519 of 138 712 |
| their share of the leading order | 3.7e-4 | 1.9e-5 | 1.6e-4 |
| sampling efficiency | 3.21e-3 | 2.82e-3 | 3.15e-3 |
| records / draws | 50 004 / 48 578 | 50 000 / 48 700 | 50 000 / 48 557 |
| largest draw, records | 38 | 46 | 86 |
| integrate / events, s | 3068 / 3031 | 2690 / 3358 | 3000 / 3545 |

Seeds 11 to 20 are integrations only, asked for to measure the spread of the two-jet part:

| seed | 11 | 12 | 13 | 14 | 15 |
|---|---|---|---|---|---|
| S, 0 jets | 1356.6 ± 1.9 | 1352.1 ± 1.9 | 1351.6 ± 1.9 | 1351.9 ± 2.0 | 1353.8 ± 2.1 |
| H, 0 jets | 441.1 ± 1.2 | 439.1 ± 1.2 | 439.7 ± 1.2 | 441.4 ± 1.3 | 440.1 ± 1.3 |
| S, 1 jet | 853.9 ± 5.1 | 856.6 ± 3.3 | 862.5 ± 3.3 | 849.3 ± 11.9 | 855.3 ± 3.8 |
| H, 1 jet | 60.2 ± 3.4 | 56.0 ± 3.0 | 57.0 ± 3.0 | 52.9 ± 3.0 | 54.0 ± 3.1 |
| S, 2 jets | 513.1 ± 7.6 | 502.6 ± 8.8 | 484.4 ± 7.6 | 497.2 ± 12.1 | 457.1 ± 36.2 |
| H, 2 jets | −78.8 ± 8.5 | −68.8 ± 8.5 | −79.7 ± 8.6 | −58.6 ± 11.6 | −74.3 ± 9.3 |
| total | 3146.2 ± 13.1 | 3137.5 ± 13.2 | 3115.4 ± 12.5 | 3134.1 ± 21.0 | 3085.9 ± 37.8 |
| absolute | 6775.0 | 6769.3 | 6769.1 | 6809.2 | 6832.6 |
| χ²/dof of the iterations | 1.67 | 0.90 | 0.59 | 1.53 | 5.67 |
| negative events, expected | 26.78 % | 26.83 % | 26.99 % | 26.99 % | 27.42 % |
| one-loop points without two digits, share of LO | 611 of 141 434, 8.5e-05 | 463 of 139 166, 2.1e-05 | 549 of 140 034, 1.6e-05 | 474 of 140 417, 2.3e-04 | 596 of 144 880, 3.1e-05 |
| integrate, s | 2864 | 2687 | 2460 | 3027 | 2419 |

| seed | 16 | 17 | 18 | 19 | 20 |
|---|---|---|---|---|---|
| S, 0 jets | 1353.5 ± 2.0 | 1353.3 ± 2.0 | 1353.9 ± 2.0 | 1355.2 ± 1.9 | 1353.6 ± 1.9 |
| H, 0 jets | 439.0 ± 1.3 | 440.8 ± 1.3 | 440.5 ± 1.3 | 440.2 ± 1.2 | 440.6 ± 1.3 |
| S, 1 jet | 854.1 ± 6.1 | 860.1 ± 4.2 | 857.1 ± 3.6 | 860.9 ± 3.7 | 865.8 ± 3.2 |
| H, 1 jet | 59.1 ± 3.1 | 52.2 ± 2.9 | 45.0 ± 3.1 | 54.4 ± 2.9 | 55.4 ± 2.7 |
| S, 2 jets | 495.9 ± 10.2 | 492.1 ± 10.0 | 492.5 ± 12.6 | 491.7 ± 9.8 | 481.4 ± 9.5 |
| H, 2 jets | −80.4 ± 10.1 | −76.6 ± 10.5 | −68.7 ± 12.7 | −53.4 ± 20.9 | −81.5 ± 12.0 |
| total | 3121.2 ± 16.0 | 3122.0 ± 15.6 | 3120.3 ± 18.7 | 3149.0 ± 23.7 | 3115.4 ± 16.1 |
| absolute | 6793.7 | 6827.3 | 6805.9 | 6799.3 | 6779.4 |
| χ²/dof of the iterations | 0.15 | 2.51 | 0.09 | 2.06 | 0.12 |
| negative events, expected | 27.03 % | 27.14 % | 27.08 % | 26.84 % | 27.02 % |
| one-loop points without two digits, share of LO | 548 of 141 137, 3.0e-04 | 511 of 138 310, 5.2e-05 | 526 of 142 961, 1.2e-04 | 463 of 141 332, 1.0e-04 | 484 of 138 720, 2.1e-05 |
| integrate, s | 2793 | 2891 | 2371 | 2366 | 2450 |

**The twenty seeds.** Seeds 1 to 7 are the manager's, run on their machine with the same build,
cards and budget; the numbers are their two-jet parts, as sent (S, then H, pb): 504.67 ± 10.7, −67.25 ± 8.72;
503.01 ± 8.91, −66.81 ± 14.3; 494.22 ± 13.7, −44.82 ± 33.4; 509.81 ± 9.57, −57.21 ± 11.4; 504.68 ± 10.1,
−94.46 ± 22.3; 499.08 ± 10.3, −55.72 ± 10.3; 499.16 ± 12.6, −64.48 ± 10.4.

Unweighted means, pb, with the error from the seeds' spread; the χ² is about the error-weighted mean:

| two jets | mean, 20 seeds | spread of one seed | rms of the runs' errors | χ²/dof | aMC@NLO | difference |
|---|---|---|---|---|---|---|
| S | 496.1 ± 3.0 | 13.4 | 13.0 | 21.8/19 | 493.2 ± 3.6 | +0.6σ |
| H | −70.5 ± 2.8 | 12.5 | 14.0 | 14.8/19 | −75.4 ± 3.1 | +1.2σ |
| S + H | **425.6 ± 4.1** | 18.4 | 19.1 | 20.2/19 | **417.4 ± 4.8** | **+1.3σ** |

| | seeds 1 to 7 | seeds 8 to 20 | aMC@NLO |
|---|---|---|---|
| S, 2 jets | 502.1 ± 1.9 | 492.9 ± 4.3 | 493.2 ± 3.6 |
| H, 2 jets | −64.4 ± 5.8 | −73.8 ± 2.7 | −75.4 ± 3.1 |
| np = 2 | 437.7 ± 5.2 | 419.1 ± 4.9 | 417.4 ± 4.8 |
| np = 1 | | 911.3 ± 1.7 | 916.6 ± 3.0 |
| np = 0 | | 1793.4 ± 0.6 | 1796.3 ± 2.7 |

- **The two-jet part agrees with aMC@NLO within 1.3σ.** The difference is +2.0 ± 1.5 %.
- **The excess of the first seven seeds does not come back** in the thirteen run after it was
  seen: +0.3σ.
- **The two groups differ by 2.6σ, and not because the runs differ.** I ran the manager's seeds 1 and 5
  here with my binary, cards and options. Both give the manager's numbers to every digit sent: S 504.67 ± 10.7
  and 504.68 ± 10.1, H −67.25 ± 8.72 and −94.46 ± 22.3. I did not repeat the other five.
  What is left is chance. The repeats are not counted again in the means.
- **The runs' own errors are right on average**: they match the spread for S, H and the sum. One
  run's error is not: where S is low its error is large (correlation −0.71), because the large weights
  are negative. So the error-weighted mean reads S 2.5 pb higher (498.6).
- **Seed 15 stays in.** Without it S is 498.1 ± 2.3 and np = 2 427.9 ± 3.6, +1.7σ.
- H with one jet scatters more than its errors over seeds 8 to 20 (χ² 24.5 for 12, p = 0.02); it
  is one of ten such numbers, and I did not follow it up.
- aMC@NLO's np = 2 and its errors are from two integrations, so its own spread is not measured
  the way vibegraph's now is.

# The point behind seed 15

I ran seed 15 again with a build of `a6ef691` that only prints: every point of the kept iterations
3 to 6 worth more than 0.5 pb in its iteration. Iterations and parts are the original's. Each of the
970 points, evaluated again alone, gives its weight back.

**One point of the sixth iteration is worth −135.9 pb**, 2.0 % of the run's modulus. Without it the
iteration gives 3087 pb. If the four iterations count equally it moved the seed by −34 pb
(an estimate; I did not integrate without it).

- S with two jets, Born u u → e+ e− u u (or its charm copy), jets at 10.05 and 12.17 GeV, cut at 10.
- A gluon of pT 0.30 GeV near beam 0: ξ = 0.0066, 1 − y = 0.0012.
- Terms: soft −136.4, collinear −117.5, soft-collinear +118.3, Born 0.0008, virtual (its stand-in) 0.003 pb.
- The event's jets pass (10.11 and 12.17 GeV), but its lowest clustering scale is 9.992 GeV:
  the merging cut drops the event by 0.008 GeV. At this hardness Π = 0, so the event would be in S
  and cancel the counterterms.

The same point with another emission:

| | event | weight, pb |
|---|---|---|
| ξ 0.0066 → 0.0032 | passes | −1.3 |
| ξ down to 1.7e-5 (six more steps) | passes | −0.4 to +0.14 |
| 1 − y down to 1.0e-6 (five steps) | passes | −1.0 to −0.02 |
| 24 azimuths | fails at 18 | −111 to −143; else −1.3 to −6.6 |

**The cancellation returns in both limits, so this is a sampling tail, not a fault in the
subtraction.** That is one point; it does not show that every such point behaves.

All 883 points of the two-jet parts above 0.5 pb (iterations 3 to 6):

| | points | sum, pb | share of Σw² | negative |
|---|---|---|---|---|
| S: Born passes, event fails | 108 | −251 | 95 % (about half without the one point) | 93 |
| S: shower vetoed (radiation hardest) | 115 | +52 | 2.5 % | 37 |
| S: both pass | 267 | −18 | 2.6 % | 133 |
| H: both pass | 228 | −189 | 69 % | 183 |
| H: Born fails, event passes | 122 | +158 | 27 % | 0 |
| H: event fails | 27 | −24 | 2 % | 27 |
| H: vetoed | 16 | +14 | 1 % | 0 |

- In S the largest weights are mostly negative. A seed without one should then read S a little
  high, with a small error. This is inferred from one traced run.
- In H most of the large weights are the shower's counterterm.
- Not done: `from_a_beam` draws y denser towards a beam because of this mismatch; nothing of the
  kind protects small ξ. Whether that would help is not tested.

# The patches

| `validation/madgraph/patches/` | What it does | What it can change |
|---|---|---|
| `fxfx-sudakov.patch` (`cluster.f`) | the exponent of the FxFx Sudakov factors with 16 Gauss points in log q, not an adaptive rule at 1e-7 | the sixth digit |
| `grid-floor.patch` (`mint_module.f90`) | with `VG_GRID_FLOOR=<pb>` the grid step asks max(3 %, min(floor/σ, 10 %)) of a channel, not 3 % | how good a small channel's grids are |
| `overflow-record.patch` (`mint_module.f90`) | writes max(1, integrand/bound) for each event | nothing: seed 601 is byte-identical with and without it |

**The Sudakov exponent** took five sixths of the clustering, which was 29–69 % of a
two-jet channel's time. Over 40 000 calls the factor moved by at most 2e-5 (2e-6 for
lower scales above 2 GeV). From the same grids and seed, 33 280 points:

| | σ_abs, pb | σ, pb | CPU |
|---|---|---|---|
| `uu` 7, unpatched | 2.42369565 ± 0.063 | 0.44130119 | 120 s |
| patched | 2.42369529 | 0.44130103 | 52 s |
| `uu` 3, unpatched | 2.97744945 ± 0.075 | −0.43013611 | 111 s |
| patched | 2.97744855 | −0.43013578 | 48 s |

When the grids adapt, the same seed agrees for two iterations and then drifts apart
within the statistical error.

**The floor** acts on the grid step alone; the envelope step, whose integrals normalise
the events, keeps MadGraph's own request. So it should only make grids worse, not σ.
That holds for 0+1. It fails for some two-jet channels, whose tails are so heavy that an
integral on poor grids misses them.

# The 0+1 control

Three seeds with a floor of 5 pb (48 of the 56 channels are asked less than 3 %, holding
633–637 of 2700 pb) against seven without: R7's five banked runs and two of mine. 50 000
events a run, R7's 100 000. The patched runs have both patches.

| pb | unpatched, 7 runs | patched, 3 runs | pull |
|---|---|---|---|
| σ, np = 0 | 1793.9 ± 1.4 | 1794.8 ± 2.2 | +0.4 |
| σ, np = 1 | 911.0 ± 3.1 | 907.5 ± 3.9 | −0.7 |
| negative fraction | 0.1996 ± 0.0006 | 0.1994 ± 0.0013 | −0.1 |
| merged, `qCut` 20 | 1874 ± 3.3 | 1875 ± 5.5 | +0.1 |
| 0, 1, 2, ≥ 3 jets | 1407, 332.8, 96.6, 38.1 | 1404, 336.4, 95.5, 39.3 | −0.7, +0.9, −0.7, +1.2 |
| merged, `qCut` 30 | 1882 ± 2.7 | 1881 ± 4.8 | −0.1 |
| 0, 1, 2, ≥ 3 jets | 1419, 329.8, 95.2, 38.1 | 1413, 332.4, 98.4, 37.3 | −1.6, +0.8, +1.6, −0.8 |

It passes R7's gate at both `qCut`. The worst shape is y(ee), χ² 37.5/17 (p 0.003), from
one bin, 2.0–2.5, at +3.4σ; its mirror bin is at −2.1σ, and the beams are symmetric: in
|y| the χ² is 7.5/8 (`qCut` 20) and 9.4/8 (30).

Worse grids would show first in the envelopes. They do not (means of the runs; the
second and third line from MadGraph's logs, three runs each way):

| np = 1 (np = 0) | unpatched | patched |
|---|---|---|
| signed events over the integral | 1.023 ± 0.004 (1.002 ± 0.002), 8 runs | 1.023 ± 0.009 (1.006 ± 0.004) |
| points above the bound, per event | 0.0251 (0.0039) | 0.0249 (0.0032) |
| integrand calls per event | 25.5 (4.8) | 25.9 (4.9) |

**Its blind spot is two jets.** 53 of the 56 channels stop at MadGraph's minimum of four
iterations with or without a floor.

# The two-jet control

I ran channels of the two-jet directories without the floor and compared them with the
main run's.

1. *First sample.* In eight channels, chosen because their floored grid step looked low,
   the envelope step on floored grids was about 7 % low in absolute cross section (`uu`
   4: 2.44 ± 0.12 against 2.94 ± 0.08; `gux` 9: 1.20 ± 0.04 against 1.33 ± 0.03).
2. *Repair.* MadGraph combines iterations with weights 1/error, which is low for a heavy
   tail. I trained 66 channels again without the floor: those with a points-weighted
   mean more than 1.1 times MadGraph's, and above 0.2 pb. They hold 75 of about 2280 pb
   absolute and 11 of 417 pb signed.
3. *Fresh sample.* The rule was found on the first sample, so 24 further channels were
   drawn at random to test the result:

| envelope step, pb | channels | without the floor | main run | χ² |
|---|---|---|---|---|
| floored, signed | 16 | 1.338 ± 0.083 | 1.402 ± 0.082 | 20 |
| floored, absolute | 16 | 6.60 ± 0.10 | 6.30 ± 0.09 | 79 |
| asked 3 %, signed | 8 | 26.3 ± 1.7 | 29.5 ± 1.4 | 11 |
| asked 3 %, absolute | 8 | 164.0 ± 1.9 | 160.3 ± 1.6 | 13 |

**The absolute row does not pass**, because of two channels: `dxux` 2 (0.036 against
0.048 pb) and `dd` 5 (0.010 against 0.013 pb). I accepted it. Floored channels whose
envelope integral is 10 % or more (2.5σ) above their grid step number 115 and hold 41 pb
absolute and 5.4 pb signed. Were all of them still 10 % low, σ(np = 2) would be 0.5 pb
low, against its error of 8 pb. This was a bound by argument; `s502` has since measured 0.9 ± 0.6 pb.

**A control of the whole run:** its np = 0 and 1 integrals, 1795.7 ± 3.8 and 909.0 ± 7.2
pb, against R7's 1793.4 ± 1.7 and 911.6 ± 2.9. σ(np = 2) as a whole is tested by `s502` only.

# Before the shower

| | np = 0 | np = 1 | np = 2 |
|---|---|---|---|
| σ integrated, pb | 1795.7 ± 3.8 | 909.0 ± 7.2 | 417.4 ± 8.1 |
| events of 100 000 | 31 948 ± 30 | 34 617 ± 52 | 33 435 ± 62 |
| negative fraction | 0.0892 ± 0.0004 | 0.3004 ± 0.0005 | 0.4040 ± 0.0009 |
| S, signed pb (negative fraction) | 1350.1 ± 1.8 (0.094) | 900.0 ± 2.0 (0.229) | 532.3 ± 3.2 (0.332) |
| H, signed pb (negative fraction) | 439.7 ± 1.7 (0.073) | 42.4 ± 2.3 (0.470) | −94.6 ± 2.0 (0.568) |
| light partons left unmatched | 2.94 ± 0.05 % | 1.37 ± 0.02 % | 1.44 ± 0.02 % |
| events with one | 0.694 ± 0.011 % | 1.76 ± 0.02 % | 3.28 ± 0.04 % |

σ integrated 3122.0 ± 11.5 pb; Σ|w| 6818 pb; negative fraction 0.2675 ± 0.0004. Except
in the first line the errors are the scatter of the event runs, and S and H are
aMC@NLO's events as written.

# The weight the unweighting loses

A point above the unweighting bound becomes one event of the usual weight
([R7](R7-report.md) found this). Signed sums in pb, ten runs; "put back" divides by the
mean factor of the event's channel, so each channel keeps its integral:

| np | of Σ\|w\| lost | events as written | put back | integral |
|---|---|---|---|---|
| 0 | 0.09 % | 1789.7 ± 3.4 | 1788.3 ± 3.4 | 1795.7 ± 3.8 |
| 1 | 2.6 % | 942.4 ± 3.9 | 916.1 ± 4.2 | 909.0 ± 7.2 |
| 2 | 8.7 % | 437.7 ± 3.9 | 403.8 ± 6.4 | 417.4 ± 8.1 |

As written, np = 1 is 4.1σ above its integral. Put back, all agree within 1.5σ. The
shower does not read a weight, so the same showered events serve both. Every rate is
normalised to the integral per multiplicity in both, and still moves (paired):

| put back against as written, % | `qCut` 20 | `qCut` 30 |
|---|---|---|
| merged σ | +0.34 ± 0.08 | +0.13 ± 0.03 |
| from np = 0, 1, 2 | −0.03, +0.88 ± 0.09, +1.9 ± 0.8 | −0.01, +0.79 ± 0.12, +0.6 ± 0.6 |
| 0, 1 jets | +0.10 ± 0.02, +1.22 ± 0.15 | −0.02, +0.58 ± 0.09 |
| 2, ≥ 3 jets | +1.0 ± 0.7, 0.0 ± 0.7 | +0.7 ± 0.3, +0.2 ± 0.6 |
| S, H before the shower | −1.1 ± 0.1, +7.9 ± 0.9 | the same |
| largest shift of a shape's bin | +2.0 ± 0.5 (d12) | +1.0 ± 0.4 (d12) |

All are below what the bank resolves, but they are real and have a known sign, hence the
recommendation. R7's 0+1 bank has the same bias, +0.24 % on the merged σ.

**A few restored events carry much of the error.** Of a million events 2.9 % are above
the bound and 0.42 % by more than a factor 3; the largest factor is 430 (371 relative to
its channel's mean), and each of the ten runs has a two-jet event above 59. Share of the
variance that comes from the choice of events:

| | `qCut` 20: factor above 3 | the largest single event | `qCut` 30: factor above 3 | the largest |
|---|---|---|---|---|
| merged σ | 49 % | 12 % | 29 % | 6 % |
| from np = 2 | 70 % | 18 % | 53 % | 12 % |
| 0 jets | 7 % | 4 % | 0 % | 0 % |
| 1 jet | 26 % | 2.5 % | 8 % | 0.3 % |
| 2 jets | 60 % | 14 % | 43 % | 10 % |
| ≥ 3 jets | 42 % | 9 % | 34 % | 6 % |

So the errors of two and more jets are themselves uncertain, and not Gaussian at 3σ. The
scatter of the ten runs is *smaller* than the propagated error (merged σ at `qCut` 20: 1.6
against 3.6 pb), and it cannot contain the shared integration (5.5 pb). The
tables and `compare` therefore use the larger of the scatter and the full propagated error,
not the scatter alone.

# After the shower, lost weight put back

Hadronisation, MPI and QED shower off, `nJetMax` = 2, four Pythia seeds. "Error" is the
events' and the integration's; "scatter" is that of the event runs, which leaves the
integration out. The last column is R7's 3σ reach.

| pb | `qCut` 20 | error | scatter | χ²/9 | reach | `qCut` 30 | error | scatter | χ²/9 | reach |
|---|---|---|---|---|---|---|---|---|---|---|
| merged σ | 1890.7 | 6.6 | 1.6 | 1.8 | 1.5 % | 1892.4 | 5.0 | 1.6 | 3.6 | 1.1 % |
| from np = 0 | 1321.2 | 3.1 | 1.2 | 7.4 | 1.0 % | 1529.3 | 3.4 | 0.9 | 6.3 | 0.9 % |
| from np = 1 | 374.4 | 3.4 | 1.0 | 3.9 | 3.8 % | 262.3 | 2.5 | 0.6 | 1.8 | 4.1 % |
| from np = 2 | 195.0 | 4.7 | 1.6 | 3.0 | 10 % | 100.9 | 2.7 | 0.9 | 2.3 | 11 % |
| 0 jets | 1407.4 | 3.3 | 1.5 | 8.8 | 1.0 % | 1416.7 | 3.2 | 1.2 | 7.1 | 1.0 % |
| 1 jet | 333.4 | 3.0 | 1.1 | 4.1 | 3.8 % | 332.3 | 2.2 | 0.9 | 4.0 | 2.8 % |
| 2 jets | 105.3 | 2.6 | 0.9 | 2.5 | 10 % | 102.6 | 1.7 | 0.7 | 2.4 | 6.9 % |
| ≥ 3 jets | 44.5 | 1.3 | 0.7 | 5.9 | 12 % | 40.8 | 1.1 | 0.9 | 9.0 | 11 % |

Shares of np = 0, 1, 2: 69.9, 19.8, 10.3 % at `qCut` 20 and 80.8, 13.9, 5.3 % at
30. R7's 0+1 sample gives 1874.8, 334.2, 97.5 and 38.5 pb for the merged σ and 1, 2 and
    ≥ 3 jets at `qCut` 20, without the weight put back: the second jet's matrix element
    raises the last two by 8 and 16 %.

| What Pythia does, % | np = 0, `qCut` 20 | 1 | 2 | np = 0, `qCut` 30 | 1 | 2 |
|---|---|---|---|---|---|---|
| accepted | 76.9 | 35.8 | 32.7 | 87.5 | 23.5 | 15.7 |
| vetoed: more jets than partons | 23.1 | 15.7 | | 12.5 | 6.8 | |
| vetoed: fewer jets | | 47.1 | 61.6 | | 69.0 | 82.1 |
| vetoed: a jet without its parton | | 1.28 | 5.65 | | 0.63 | 2.10 |
| vetoed: an unmatched quark's extra jet | | 0.11 | 0.10 | | 0.10 | 0.07 |

Pythia lost no event. Shapes, lost weight put back (χ² of the runs against their mean;
errors of the bins; tilt seen at 3σ):

| | `qCut` 20 | bin errors, tilt | `qCut` 30 | bin errors, tilt |
|---|---|---|---|---|
| pT(ee) | 149.3/126 (p 0.08) | 0.4–2.6 %, 2.0 % | 108.7/126 | 0.3–2.4 %, 1.5 % |
| y(ee) | 136.2/153 | 0.8–2.1 %, 2.0 % | 143.7/153 | 0.7–2.0 %, 1.9 % |
| ptj1 | 81.6/99 | 0.4–2.6 %, 2.6 % | 90.0/108 | 0.3–3.9 %, 2.2 % |
| njet | 22.2/36 | 0.3–3.3 %, 5.6 % | 33.5/36 | 0.2–3.6 %, 4.6 % |
| log10 d01 | 108.8/108 | 0.4–3.9 %, 1.7 % | 91.7/108 | 0.3–3.9 %, 1.5 % |
| log10 d12 | 76.8/90 | 0.4–3.1 %, 1.9 % | 85.9/90 | 0.3–3.3 %, 1.6 % |
| log10 d23 | 88.6/81 | 0.3–3.4 %, 2.2 % | 68.1/81 | 0.3–3.8 %, 1.7 % |

# What the null means

The ten runs share the grids, the envelopes and the integrals. Their scatter measures
the choice of events, their signs, and the shower. It does **not** measure the
integrals' error (5.5 of the merged σ's 6.6 pb at `qCut` 20, and the larger part of
every rate but the highest), a region the grids miss, or the lost weight, which is the
same in every run. A flat null here is not evidence about these.

`nlo_bank.py` now knows this: a summary names its integration (`generator.grids`), and
runs with the same name count its error once and in full, and their χ² leaves it out.
R7's two banks give byte-identical results. Ignoring it would have given the merged σ an
error 1.7 times too small.

A second grid set cost 21 CPU-hours, 5 h 23 min on four cores (above). Repeating only the
envelope step on these grids costs 5.4 CPU-hours and would cut the error of σ(np = 2) by
√2; it would not test the grids.

# Costs, as measured (4 cores)

| Stage | CPU | wall |
|---|---|---|
| grid step, 600 channels | 17.1 h kept, and 1.8 h of floored channels thrown away | 6.1 h with restart and side runs |
| envelope step | 5.4 h | 1 h 35 min |
| 100 000 events | 37 min | 9.4 min |
| showers, both `qCut` | | about 1 min |
| one 0+1 run (R7) | 0.7 h | 12–25 min |

R0 expected 47 CPU-hours for the grids. The saving is mostly the Sudakov exponent. On
the 55 channels run both ways (both with that patch) the grid step cost 11 800 s without
the floor and 8 600 s with it, the retrained ones at their full price: with the floored channels thrown away, I estimated a fifth saved. That was wrong: the whole step without the floor cost 16.2 CPU-hours (`s502`), less than the 18.9 with it. **I would not use the floor again**, and the
README's commands leave it out.

# Checkpoint

`fxfx_grids.sh save|restore` keeps what MadGraph needs to make events from finished
grids: per channel `mint_grids`, `grid.MC_integer` and the results, and the job record.
For 600 channels that is 4.5 MB (sha256 `3fd198f5…ac11f`). On 0+1 a restored directory
gave byte-identical events. It is not on the branch; I sent it to the session's owner as a file (`grids012.tar.xz`; for `s502` `grids012_s502.tar.xz`, sha256 `7bf01cbd…b7f65`). It needs a process directory generated and built by the same
MadGraph. The container restarted once, while channels were being trained again: every
finished channel was on disk, kept by `fxfx_channel_job.sh` or the retraining itself,
and only the four running ones were lost.

# What a vibegraph sample must match

Everything in [R7's list](R7-report.md) for FxFx, and for two jets:

- `nJetMax = 2`, `npNLO` up to 2, one `<init>` line per multiplicity 0, 1, 2; `ptj = 10`
  GeV, `jetradius = 1`.
- The shower choices `qcut20_restored` and `qcut30_restored`: `nlo_bank.py compare
  --bank validation/nlo/fxfx/bank/dy4f_fxfx012 --shower qcut20_restored --b ...` showers
  new files at the same settings. Vibegraph must check its own unweighting for the same
  loss.
- At least five independent integrations, as `compare` counts independent files. The
  bank itself has two.
- What it can see, with both integrations: 1 % on the merged σ, 2–3 % on one jet, 5–9 %
  on two and more. A
  disagreement in the two-jet rate below that is not resolved, and a common scale of np
  = 2 is the first thing to suspect.

# Commands

```
G=validation/madgraph/gen_fxfx_samples.sh; W=validation/madgraph/work/fxfx
VIBEGRAPH_FETCH_CONSENT=1 bash validation/pdf/fetch.sh NNPDF30_nlo_as_0118_nf_4
bash $G generate dy4f_fxfx012; bash $G patch dy4f_fxfx012          # in the madgraph environment
bash validation/madgraph/fxfx_channel_job.sh install $W/dy4f_fxfx012
VG_CHANNEL_CACHE=$W/keep/cache VG_GRID_FLOOR=0.1 VG_FXFX_REUSE=1 \
  bash $G run dy4f_fxfx012 MC dy4f_fxfx grids_s501 iseed=501 nevents=0 req_acc=0.005
python3 validation/madgraph/fxfx_grid_check.py $W/dy4f_fxfx012 --out grids012.json
bash validation/madgraph/fxfx_grids.sh save $W/dy4f_fxfx012 grids012.tar.xz
GRIDS=s501 VG_FXFX_REUSE=1 bash validation/madgraph/bank_fxfx_samples.sh dy4f_fxfx012 601   # then 602..610, each followed by
python3 validation/madgraph/fxfx_overflow.py collect $W/dy4f_fxfx012 s601
python3 validation/madgraph/fxfx_overflow.py restore $W/dy4f_fxfx012/Events/s6??
pixi run -e pythia python validation/pythia/nlo_bank.py add --reweight RUN/restored.npy --shower qcut20_restored ...
LHAPDF_DATA_PATH=$W/two/lhapdf python3 validation/madgraph/fxfx_born.py $W/dy4f_fxfx012 $W/born/s501 --seed 9501
LHAPDF_DATA_PATH=$W/two/lhapdf python3 validation/madgraph/fxfx_born.py $W/two/dy4f_fxfx012 $W/born/s502 --seed 9502
python3 validation/madgraph/fxfx_born.py --read $W/born/s501 $W/born/s502   # np = 0 rerun: --accuracy 0.0006, seeds 9601, 9602
pixi run -e pythia python validation/pythia/nlo_bank.py null --bank validation/nlo/fxfx/bank/dy4f_fxfx012 --shower qcut20_restored
```

The retraining of 66 channels was done with scripts of my work area, which are not
committed: the rule is above, and a run without the floor does not need it.

# Decisions where the brief is silent

- Ten event runs, not one or five: they are cheap beside the grids.
- `req_acc = 0.005` of the total for the envelope step.
- Both forms are banked; the recommendation is the restored one.
- Two integrations in one bank directory, not two directories: `compare` then uses both.
- R7's check of the committed banks allowed the signed sum 8 % from the integral, and
  seed 601's two-jet events are 8.6 % away. It is now 5 % and three of the run's own
  errors, and for the restored choices the mean of the runs must agree with the integral
  within 3.5σ.

# Errors in the brief

- It expects an accuracy floor to bring the time to where the cross section is. Most
  small channels already stop at MadGraph's minimum of four iterations, which no request
  shortens; the time was in the Sudakov integral.
- "It should move errors, not central values" is false for heavy-tailed channels.
- The 0+1 control cannot see that failure.

# Oracles

| Test (`test_nlo_bank.py`) | Compares against | Cannot see |
|---|---|---|
| runs on one integration share its error | toy runs with one integral; by hand | grids that miss a region |
| two integrations are independent and tested against each other | toys with two integrals | a region both miss |
| a restored weight removes the shift within a multiplicity | a toy that holds the events thrice | wrong factors from MadGraph |
| the restored events add up to the integral | MadGraph's own envelope step | a loss common to both; the low absolute normalisation |
| the error of the paired shift | toys with four channels (`test_nlo_channel_shift.py`); without the points-tried term it fails | channels with few events, where it is too wide |
| Born entry in `born` mode | vibegraph's Born entry; the other set of grids | the other rows of S; a region both sets of grids miss |
| class of a Born process from its directory name | names written by hand (`test_nlo_channel_shift.py`) | a class the table does not name |
| integrals by points and from the event step | each other, np = 0 | the grids and envelope, which they share |

# Gate

```
$ pixi run -e pythia test-nlo-pythia
Ran 62 tests in 89.682s
OK
$ pixi run -e pythia test-mlm-pythia        # shares mlm_match.py
Ran 30 tests in 0.011s
OK
$ python3 scripts/kb.py lint
1703 concepts, 613 backlog items; 0 errors, 11 warnings
```

No Rust was written, so no cargo gate was run.

# Found

- **R7's 0+1 bank has the same bias** (R7 measured +0.24 % on the merged σ at `qCut`
  20). Its events are not kept, so restoring the weight means running it again with
  `overflow-record.patch` (five runs, 4 CPU-hours).
- **σ(np = 2) still limits this bank** (1.4 %). Another integration costs 21 CPU-hours.
- MadGraph's combination of iterations with weights 1/error is low for heavy-tailed
  channels. It is also in the unpatched program: the points-weighted mean of the 3 %
  channels' grid step is 3 to 5 % higher (two samples), and in the envelope step there
  is no such difference.
- `cluster.f` keeps Sudakov factors in a cache of 64 and uses 20 slots.
- On conda's toolchain `FFLAGS` replaces MadGraph's `-O`; `-O3 -march=native` gives the
  same numbers 9 % faster.
