---
type: Session Report
title: "R0 report: what aMC@NLO's runs cost on this host, and the reference setup"
description: "F2 runs as written, with a fetched four-flavour set; FxFx 0+1 costs half an hour of CPU a sample, 0+1+2 about two CPU days for its grids alone."
status: draft
tags: [nlo, fxfx, amcatnlo, pythia, reference, cost, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: cards, resource: "https://github.com/nsmith-/vibegraph/commit/bab2413", title: "test(nlo): aMC@NLO cards and drivers for four-flavour Drell-Yan plus jets"}
---
Brief: [R0](R0.md). No Rust, so no cargo gate was run. Nothing is banked.

**F2 holds.** aMC@NLO 3.7.1 runs its setup at fixed order, in event mode and
with `ickkw = 3`, and its own pole check passes in every directory built. Two
additions: the shower and the FxFx gluon Sudakov are *not* four-flavour (below).

| What | Where |
|---|---|
| Generator | `validation/madgraph/gen_fxfx_samples.sh` (`generate`, `run`) |
| Process scripts, run cards, mass cut, event summary | `validation/nlo/fxfx/` |
| Pythia 8 driver and settings | `validation/pythia/nlo_shower.cc`, `amcatnlo_shower.cmnd`, `amcatnlo_fxfx.cmnd` |

## The setup

- **Four flavours, three times:** `import model loop_sm` (its `p`, `j` are `g u d
  s c`), `/ b t`, and `maxjetflavor = 4` (read back in `Source/run_card.inc`).
  `grep` for `MDL_MB`/`MDL_MT` in the loop code (`V*/*.f`) finds none in 72
  files (0 jets), 216 (1 jet), 828 (2 jets), 1116 (0+1+2).
- **PDF:** no pinned set is four-flavour. NNPDF30_nlo_as_0118_nf_4, lhaid
  260400, DataVersion 2, 101 members, 66 MB, fetched with the manager's leave by
  `VIBEGRAPH_FETCH_CONSENT=1 bash validation/pdf/fetch.sh NNPDF30_nlo_as_0118_nf_4`
  (4 s). αs(91.188) = 0.11227; the table follows two-loop running with four
  flavours to 0.3 %, and its `b` is zero. Member 0's sha256 begins `4f1b505e`.
- **Mass window:** `mll_sf = 60` in the card, 120 GeV from `m60_120_cuts.f`. Read
  back from the events: 60.02 to 119.99 GeV in 20 000.
- **Jets at fixed order:** `jetalgo = -1`, `jetradius = 0.4`, `ptj = 30`,
  `etaj = 4.5`. With `ickkw = 3` MadGraph insists on kT, R = 1 and unfixed scales;
  `ptj = 10` is the generation cut.

**Pole check.** 20 points of 20 at 1e-5 in all 4 (0 jets), 12 (1 jet), 46
(2 jets), 16 (0+1) and 62 (0+1+2) directories. It can fail: with `NF = 5` on the FKS side of a
copy of `P0_ddx_emepg`, 0 of 20 pass; the untouched copy passes 20. It is
**blind** to heavy loops being present (they decouple; R2 found this), which is
what the `grep` is for.

## Costs

4 cores, 15 GB, **shared with other sessions** (load 4 to 10), so wall times are
up to three times what an idle host would need. CPU is the sum of MadGraph's own
"Time spent in Total" over the jobs of `log_MINT*.txt`; use it to extrapolate.

| Run | Generate | Build | Run (wall) | Run (CPU) | Result | Disk |
|---|---|---|---|---|---|---|
| 0 jets, 2000 events | 6 s, 4 dirs | 1m57 | 28 s | 31 s | 1800 ± 3.5 pb | 194M |
| 1 jet, fixed order, `req_acc_FO` 0.01 | 53 s, 12 dirs | 5m33 | 2m32 | | 308.95 ± 1.59 pb (0.51 %) | 356M |
| the same, 0.003 | | 1m10 (again) | 10m20 | 13 min | 308.0 ± 0.64 pb (0.21 %) | 364M |
| 2 jets, fixed order, 0.01 | 18m32, 46 dirs | about 17 min, in two parts | stopped | grids 2.6 h, *estimated* | none | 1.2G |
| FxFx 0+1, 2000 events | 65 s, 16 dirs | 5m22 | 13m56 | 30 min | 2685 ± 7.6 pb | 467M |
| 20 000 more on the same grids (`-x -o`) | | | 2m22 | 2.5 min | | 497M |
| FxFx 0+1+2 | 20 min, 62 dirs | 21m17 | stopped | grids ~47 h, *estimated* | none | 1.6G |

Shower: 0.31 ms an event at 0 jets, 0.34 with hadronisation, 0.32 for FxFx.
Fixed-order cost goes as one over the accuracy squared. The figures are in
`<proc>.<tag>.log`, `Events/<tag>/summary.txt` and, where there are events,
`events.lhe.gz`; I read them for each finished run. They are kept under
`/home/user/wt/R0-work/` (`keep/<proc>/Events/`); the process directories are
deleted.

**Fixed order, two jets.** Not asked for, but criterion 1 needs its cost. The
grid step has 68 jobs of 98 304 points each. I stopped it after 21, in 24 min of
wall time under load 6 to 9. The others are estimated from their mirror images
(`dg` from `gd`, and so on), and the 40 four-quark jobs from three of them. That
gives σ of roughly 104 pb with a 1.6 pb error after the grids; it is **not a
measured σ**. The refinement cost is `(Σ e √t)² / E²`, with `e` and `t` each job's
error and time: 2.4 CPU h for 1 %, 9.8 for 0.5 %. Applied to the finished one-jet
run the same formula predicts 18 CPU min against 13 spent, so it errs high.
The jobs' errors (pb) and CPU seconds, channel groups 1 and 2: `gu` 0.19/132,
0.54/159; `ug` 0.11/160, 0.84/188; `gd` 0.12/160, 0.69/219; `gdx` 0.044/143,
0.29/174; `gux` 0.038/161, 0.19/186; `gg` 0.034 to 0.072/117 to 132; `uux → gg`
0.025/163, 0.035/143; `uc` 0.038/77; `ud` 0.12/145; `uu` 0.053/156.

**FxFx 0+1+2.** 62 directories: 4, 12, and **46** with two jets (116 Born
processes). The two-jet ones took 15:28:18 to 15:45:29, **17 min** (88 s each
on average, four at a time). The grid step has 600 jobs, 544 with two jets. The
56 others finished in 2m40. I stopped the run after six two-jet jobs, whose mean
of 96 s already gave 3.6 h, then ran twelve further channels from other
directories by hand with the same `ajob1 N F 0 0`:

| Two-jet channel (`ajob1 N F 0 0`) | σ_abs of the channel | CPU |
|---|---|---|
| `uu` 2 | 0.10 pb | 877 s |
| `gu` 9 | 5.5 | 467 |
| `ud` 2 | 0.055 | 444 |
| `dsx` 5 | 0.011 | 408 |
| `uux → uux` 9 | 0.080 | 357 |
| `dxg` 6 | 27 | 248 |
| `ddx → gg` 9 | 0.022 | 177 |
| `uux → gg` 2 | 11.6 | 127 |
| `gu` 2 | 5.1 | 120 |
| `uux → ccx` 5 | 0.015 | 39 |
| `ug` 14 | about 116 | over 547, stopped unfinished |
| seven `gg` channels | 0.004 to 3.6 | 69 to 135, mean 92 |

The ten finished channels that are not `gg` average 326 ± 77 s; with 512 of
those and 32 `gg` that is **about 47 CPU hours (36 to 58)**, 12 h of wall time
on four free cores. The channels were picked by hand, not at random, and the
heaviest is left out, so read it as an order of magnitude.

The cost is not the matrix elements but the request: MadGraph hard-codes 3 % per
channel for this step (`amcatnlo_run_interface.py:2150`), however small the
channel, and doubles the points until it is met. `uu` channel 2 took 877 s for
0.10 pb. `req_acc` and `nevents` do not change it. For 0+1 the upper-envelope
step cost 1.4 times the grid step; if that carries over, a sample needs about
110 CPU hours, over a day on four free cores. **That factor is an inference; the
envelope step of 0+1+2 has not run.** Later samples on the same grids are cheap.

## The event files

`python3 validation/nlo/fxfx/summarise_events.py FILE`. Weights are `± Σ|σ|`
(`IDWTUP = -4`), averaging to σ.

| File | S | H | Negative: S, H, all |
|---|---|---|---|
| 0 jets, 2000 | 1367 ± 28 pb | 451 ± 21 | 7.9 %, 6.0 %, 7.4 % |
| FxFx 0+1, 20 000: `@0` | 1368 ± 17 | 443 ± 10 | 9.0 %, 7.5 %, 8.7 % |
| `@1` | 871 ± 18 | 70 ± 13 | 23 %, 45 %, 30 % |

Before the shower the two multiplicities carry **1811.5 ± 18** and **941 ± 22
pb**. From the integration (`res_1.txt`, summed by directory) they are 1791 ± 4
and 904 ± 6: the sum, 2696 ± 7.6, is the better number for a gate.

- Each event ends with an `#aMCatNLO` line whose first integer is 1 for S and 2
  for H. A plain run has a bare `<event>`; FxFx writes
  `<event npLO=' -1 ' npNLO=' 1 '>` and a `<scales pt_clust_4=... >` line.
- `SCALUP` is the shower's starting scale: at 0 jets 10 to 57 GeV (median 30)
  for S, 30 to 60 for H.
- Quarks and leptons are written with Pythia's masses (`u d` 0.33, `s` 0.5, `c`
  1.5 GeV), and the `Z` is written as an intermediate particle.

**Shower.** Pythia 8.312 in both environments, with `doFxFx`. All 2000 0-jet
events are kept and σ is unchanged. FxFx with `qCut = 20`, `qCutME = 10`,
`nJetMax = 1`, 20 000 events: 7364 of 9661 `@0` and 5173 of 10339 `@1` kept,
merged σ = 1883 ± 22 pb (0-jet run: 1800). No error from Pythia. `qCut` is my
choice, not a tuned value; one point does not test its independence.

## Corrections to F2 and to the setup

1. **The FxFx Sudakov is not four-flavour.** `SubProcesses/cluster.f` adds
   `g → Q Q~` for every flavour above `maxjetflavor`, with the parameter card's
   masses (`b` 4.7, `t` 173 GeV), whatever `/ b t` says. vibegraph must copy it.
2. **Nor is the shower.** aMC@NLO's Pythia settings use αs(MZ) = 0.118 at one
   loop with Pythia's thresholds, and `g → b b~`. Harmless with one driver for
   both sides, but it must be said.
3. **QED shower is on** in aMC@NLO's default shower card, leptons included, and
   in `amcatnlo_shower.cmnd`. It changes `pT(ee)` on both sides alike. Its
   hadronisation is also on by default; ours is off.
4. **The four-flavour set has to be added** to the pins.

## Recommendation for the banked rows

Costs are CPU on this host; divide by four for an idle one.

| Criterion | Row | Expected cost |
|---|---|---|
| 1 | `e+ e- j`: 5 seeds at `req_acc_FO = 0.003` | 65 min, plus one 5 min build |
| 1 | `e+ e- j j`: 5 seeds at `req_acc_FO = 0.01`, so 0.45 % on the mean | 25 h, *estimated*, plus a 17 min build |
| 1 | the same at 0.005 | 62 h, *estimated* |
| 2 | `e+ e-`: 10 seeds of 100 000 events | 5 min of grids, 10 min of events, 5 min of shower, *extrapolated* |
| 3 | FxFx 0+1: 5 seeds, own grids, 100 000 events each | 3.6 h, *extrapolated* |
| 3 | FxFx 0+1+2: one set of grids, then event seeds | 110 h or more, *inferred* |

Bank 0+1 first and make it the working gate of criterion 3. Start 0+1+2 on its
own machine, or once nothing else needs this one. Event seeds that share grids
cannot show a region the grids missed, so that row's seed test is weaker than
the others'; say so in the gate.

## Commands

In the worktree, `W=/home/user/wt/R0-work`:

```sh
pixi install -e madgraph; pixi install -e pythia
export VG_FXFX_WORK=$W
G="pixi run -e madgraph bash validation/madgraph/gen_fxfx_samples.sh"
$G generate dy4f_0j dy4f_1j dy4f_2j dy4f_fxfx01 dy4f_fxfx012
$G run dy4f_0j MC dy4f_0j ev_s101
$G run dy4f_1j NLO dy4f_1j fo_p010_s101
$G run dy4f_1j NLO dy4f_1j fo_p003_s101 req_acc_FO=0.003
$G run dy4f_2j NLO dy4f_1j fo_p010_s101     # stopped in the grid step
$G run dy4f_fxfx01 MC dy4f_fxfx ev_s101
$G run dy4f_fxfx012 MC dy4f_fxfx ev_s101    # stopped in the grid step
# more events on the same grids, after setting nevents in Cards/run_card.dat:
(cd $W/dy4f_fxfx01 && ./bin/generate_events aMC@NLO -p -f -x -o -n ev20k)
P=.pixi/envs/madgraph    # build line in the header of nlo_shower.cc
cat validation/pythia/amcatnlo_{shower,fxfx}.cmnd > $W/fxfx.cmnd
PYTHIA8DATA=$P/share/Pythia8/xmldoc LHAPDF_DATA_PATH=$W/lhapdf LD_LIBRARY_PATH=$P/lib \
  $W/nlo_shower_madgraph $W/fxfx.cmnd $W/dy4f_fxfx01/Events/ev20k/events.lhe.gz
```

The generations were made by a scratch copy of the same steps, except
`dy4f_2j`, which used the committed script. MadGraph resets `iseed` to 0 in the
card after a run and counts on from the last seed: `ev20k` ran with 103.

## What failed

| Failure | What was done |
|---|---|
| `fetch.sh` refuses without consent | asked; the manager allowed the one command |
| the `pythia` environment has no C++ compiler and no LHAPDF | system `c++`, linked with the `madgraph` environment's Pythia, also 8.312; or `PDF:pSet = LHAGrid1:<file>.dat`, which also ran |
| the shared disk filled during the two-jet fixed-order build | deleted my finished directories, cleared the 19 unfinished ones of objects, removed the stale `RunWeb` lock and built on |
| Pythia finds XML version 0.000 | set `PYTHIA8DATA` |
| MadGraph's own shower step demands a byte-identical `JetMatching.h` (`amcatnlo_run_interface.py:4018`) | not tried; from reading, 8.312's copy differs in comments and layout, so it would refuse. Own driver used |

## The manager's list of facts

Confirmed by running: the mass window needs `cuts.f`; `maxjetflavor = 4`; the
jet settings; four flavours are consistent in event mode with `ickkw = 3`;
Pythia is 8.312. By reading only: the refused `JetMatching.h` and the QED
default. Not tested: equal `muF1` and `muF2` (ours are equal). `njmax` is a
field of the *shower* card and plays no part in making events; our driver sets
`nJetMax = 1` itself, so the automatic value never entered.

## Found

- **The set's `.info` gives a wrong `AlphaS_MZ`, 0.2228**, the coupling at the
  `b` threshold; the table is right (0.11227). vibegraph interpolates the table,
  but anything using the label would be wrong by two; `systematics/plan.rs` calls
  `alpha_s_info` and I did not trace it. *Closes:* a check of that path on this
  set.
- **The four-flavour set is neither pinned nor ignored by git.** *Closes:* a
  fetch entry with its checksum, and a `.gitignore` line.
- **The `pythia` environment cannot read an LHAPDF set.** *Closes:* `lhapdf` in
  its dependencies in `pixi.toml`, or a rule to use `LHAGrid1:`.
- **The 3 % per channel request makes the 0+1+2 grids expensive.** Six of
  the ten channels timed above are below 0.2 pb and took 70 % of the time. *Closes:* a decision whether to
  patch line 2150 in a working copy, with 0+1 run both ways as the control.

## Errors in the brief

None that changed the work. F2's hope that a pinned set would fit was wrong, and
"four-flavour running" cannot be said of the shower or the FxFx Sudakov.
