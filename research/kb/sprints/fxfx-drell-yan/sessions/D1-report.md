---
type: Session Report
title: "D1 report: the Pythia 8 driver for NLO event files"
description: "nlo_shower.py showers aMC@NLO-style files, matched and FxFx, with aMC@NLO's settings; class counts equal the file's, controls act, nulls pass; what a vibegraph file must contain."
status: draft
tags: [nlo, fxfx, matching, pythia, validation, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: driver, resource: "https://github.com/nsmith-/vibegraph/commit/09b9839", title: "test(pythia): shower driver for NLO event files, matched and FxFx"}
  - {id: pins, resource: "https://github.com/nsmith-/vibegraph/commit/676a2cea673d52bddf6f81d04b34ab52069182fe", title: "test(pythia): pin the shape covariance, compare masses to a card's digits"}
---
Brief: [D1](D1.md). No Rust. MadGraph5_aMC@NLO 3.7.1 at `b7687064`, Pythia
8.312 (`pixi.lock`'s environments, both installed with pixi 0.84.1).

| File in `validation/pythia/` | What it is |
|---|---|
| `nlo_shower.cc` | one Pythia run: attaches the FxFx hook (or none), one record per event |
| `nlo_shower.py` | settings table, reader, checks of each run, statistics, comparison |
| `test_nlo_shower.py` | 27 tests, 6 s, no Pythia: `pixi run -e pythia test-nlo-pythia` |
| `generate_nlo_samples.sh` | the small aMC@NLO samples below |
| `mlm_match.py` | `build_driver` and `run_one` take their source file and line prefix as arguments; nothing else changed |

Also `pixi.toml` (one task) and `.gitignore` (the fetched PDF set).

# Commands

```
bash validation/pdf/fetch.sh NNPDF30_nlo_as_0118_nf_4          # 24 MB, asks for consent
SEEDS="101 102 103 104 105 106 107 108" pixi run -e madgraph bash validation/pythia/generate_nlo_samples.sh matched
pixi run -e madgraph bash validation/pythia/generate_nlo_samples.sh fxfx
S=target/nlo-pythia-samples; P="--pdf validation/pdf/NNPDF30_nlo_as_0118_nf_4"
pixi run -e pythia python validation/pythia/nlo_shower.py $P --a $S/matched-s10[1-4].lhe.gz --b $S/matched-s10[5-8].lhe.gz
pixi run -e pythia python validation/pythia/nlo_shower.py $P --a $S/fxfx-s101.lhe.gz --b $S/fxfx-s102.lhe.gz --qcut 20 --njetmax 1
#   ... --no-leg-scales      negative control        ... --njetmax 2      one too high
```

`ickkw` in the file's own run card selects matched or FxFx. `--njetmax` and
`--qcut` have no default. With `--a` only, one sample is described. The JSON
(`--out`) holds the settings with sources, both sides, nulls, comparison, gate.

# The settings

`settings_table` in `nlo_shower.py` holds one row per line of the command file,
with aMC@NLO's value and its line in `MCatNLO_MadFKS_PYTHIA8.Script`. A test
reads the pinned script and requires that every cited line sets that key to that
value, that the shower card's defaults are the cited ones, and that every other
line the script can write there is named in `NOT_WRITTEN` with a reason. So the
table is not repeated here; what departs from aMC@NLO's default card is:

| Key | aMC@NLO | Here | Why |
|---|---|---|---|
| `HadronLevel:Hadronize` | on (`hadronize = T`) | off | F2 |
| `TimeShower:QEDshowerByQ`, `ByL`, `ByGamma`; `SpaceShower:QEDshowerByQ`, `ByL` | on (`qed_shower = T`) | off | F2 |
| `PDF:pSet` | `LHAPDF6:<set>` | `LHAGrid1:<set>_0000.dat` | the `pythia` environment has no `libLHAPDF`; Pythia interpolates the same grid itself |

**Not departures**, although F2 lists them: MPI off (`ue_enabled = F`) and
primordial kT off (`primordialkt = F`) are aMC@NLO's defaults. `qCut = 20` is
its automatic `2 ptj`; another `--qcut` is marked as a departure.
`nQmatch` is not written by aMC@NLO; Pythia's default 5 holds.

# What is recorded and compared

Per event: signed weight; `npNLO`; partons per class (matched, heavy, weak) as
Pythia assigns them; veto stage and return code; accepted; Pythia's own `DJR`;
and for accepted events the pair's `m`, `pT`, `y`, the leading jet's `pT` and the
number of jets (anti-kT 0.4, `|y| < 4.5`, 20 GeV), and the kT `R = 1` scales
`d01, d12, d23` of the final coloured partons. The compared rates use these last
ones, which exist in both modes; `DJR` leaves out what descends from a weak quark.

Every run is checked against its file, and a failure stops the program: number
of records, weight and `npNLO` event by event, class counts event by event, and
events lost to Pythia errors (at most 0.1%).

**Cross section:** `Σ w (accepted) / N showered`, in total and per `npNLO`. The
error is the spread of the signed per-event contributions, plus the file's
`XERRUP` as an error common to its events. **Shapes:** normalised to the
accepted total, with a chi2 over the full covariance. Bins are merged until each
has 50 effective entries `(Σw)²/Σw²` on both sides.

**Tolerance, fixed in the code before any two-file result was read:** each cross
section's |pull| < 3; the seven histograms pass the MLM gate's two legs (chi2 and
per bin, 0.5% each after look-elsewhere), which count only while side A's own
split passes them. Without two files on side A the shapes are information.

# Evidence

These runs show that the driver takes its paths. **They are not rates**: 80 000
matched events, 4 000 FxFx events, one Born multiplicity short of the sprint's.

Setup: 13 TeV, four flavours, no `b`, `t` in loops, NNPDF3.0 nf = 4, 60–120 GeV
pair mass, `ptj = 10`, `Qcut = 20`, four Pythia seeds.

**FxFx, `e+ e- + 0, 1 j`, file s101** (2000 events, 21% negative; `npNLO` 955 / 1045):

| | Baseline | Leg scales off | `nJetMax = 2` |
|---|---|---|---|
| matched / weak partons (file: 1528 / 21) | 1528 / 21 | 1549 / 0 | 1528 / 21 |
| events whose classes differ from the file | 0 | 21 | 0 |
| vetoes among the 1045 with `npNLO = 1`, by seed | 530, 525, 527, 521 | 530, 530, 516, 521 | 663, 664, 651, 681 |
| σ accepted (pb) | 1841 ± 65 | 1850 ± 64 | 1683 ± 60 |
| of it `npNLO = 1` | 555 ± 46 | 561 ± 46 | 374 ± 37 |

- **Class counts** equal the file's in every event at every seed.
- **Negative control:** all 21 weak quarks become matched. **It does not visibly
  change the vetoes**: these quarks are hard and mostly match a jet anyway, and
  weak quarks carry 1.7% of the `|w|` with `npNLO = 1`. A wrong `<scales>` would
  pass a cross-section comparison of this size. Only the class check sees it.
- **`nJetMax` one too high:** `npNLO = 1` vetoes rise from 50% to 64%, as S3 saw
  (50% to 62%), with a new reason, "more jets". The driver warns.
- Vetoes at the first seed: `npNLO = 0`: 209 more jets; `npNLO = 1`: 492 fewer
  jets, 38 a jet without a parton.
- **The observer changes nothing:** the same command file through
  `CombineMatchingInput`, as MadGraph's `Pythia83.cc` attaches it, accepts the
  same 1261 events with the same `Σw` = 3624403.905.

**Null, FxFx, two event files** (s101 against s102):

| | s101 against s102 | s101, seeds halved | s102, seeds halved |
|---|---|---|---|
| σ (pb) | 1841 ± 65, 1756 ± 65, pull −0.92 | pull −0.46 | pull +1.09 |
| `npNLO = 0` | 1285 ± 52, 1263 ± 51, pull −0.31 | −0.52 | +1.51 |
| `npNLO = 1` | 555 ± 46, 494 ± 47, pull −0.92 | −0.15 | +0.15 |
| chi2/dof `pT_ll`, `y_ll`, `pT_j1`, `n_jet` | 7.8/9, 11.1/6, 7.1/5, 0.8/2 | 7.4/9, 4.7/7, 2.2/6, 0.7/2 | 5.5/8, 6.0/7, 4.1/5, 0.0/1 |
| chi2/dof `d01`, `d12`, `d23` | 10.2/8, 3.5/7, 9.1/6 | 1.7/7, 2.8/8, 6.9/6 | 14.2/7, 5.3/7, 2.9/5 |
| smallest p × 7; largest \|pull\| | 0.59; 2.18 of 3.89 allowed | 2.3; 1.87 of 3.90 | 0.33; 2.93 of 3.88 |

The three cross-section pulls gate and pass. The shapes pass both legs too, but
with one file on side A they are information. The classes equal the file's in s102
as well (1609 matched, 27 weak). At 3.6% on σ and 9% on `npNLO = 1`, a comparison
of this size can only find gross errors.

**Null, matched, two sets of four event files** (40 000 events a side; negative
fractions 6.98 ± 0.13% and 7.17 ± 0.13%):

| | Files 101–104 against 105–108 | Same files, seeds halved |
|---|---|---|
| σ (pb) | 1729.0 ± 5.4, 1724.4 ± 5.4, pull −0.60 | identical (nothing is vetoed) |
| chi2/dof `pT_ll`, `y_ll`, `pT_j1`, `n_jet` | 9.6/15, 11.0/17, 11.9/12, 3.4/4 | 13.0/15, 24.2/17, 10.6/12, 0.3/3 |
| chi2/dof `d01`, `d12`, `d23` | 9.1/12, 8.2/9, 5.7/8 | 12.8/12, 6.9/9, 7.5/8 |
| smallest p × 7; largest \|pull\| | 3.2; 2.25 of 4.01 allowed | 0.80; 2.52 of 4.01 |
| verdict | pass | (information) |

Fraction of events with a jet above 20 GeV: 0.2181 ± 0.0019 and 0.2204 ± 0.0020.
So at this size the comparison resolves about 1% on the jet rate and 0.3% on σ
per side. **Sensitivity:** `SCALUP` doubled in files 105–108 fails it, `pT_ll`
chi2 751/15, largest |pull| 39, while σ keeps its pull of −0.60. Without a veto
σ is blind to everything the shower does.

# Costs

| | Time |
|---|---|
| Pythia, matched | 0.21 s CPU per 1000 events |
| Pythia, FxFx 0 + 1 j | 0.37 s CPU per 1000 events |
| aMC@NLO matched, 10 000 events, `req_acc = 0.01` | 41–53 s a seed on 2 cores after the build |
| aMC@NLO FxFx, 2000 events, `req_acc = 0.05` | 896 s with the build, 631 s without, on 3 cores |
| Disk | process directories 0.23 GB (matched), 0.46 GB (FxFx) |

The host was shared by both generators, so the wall times are upper bounds.
Showering costs nothing beside generation: many Pythia seeds are cheap, but the
event sample sets the error.

# What a vibegraph event file must contain

1. **`<init>`**: `IDWTUP = ±4` (at ±3 Pythia replaces the weight);
   `XSECUP`, `XERRUP` filled, since `XERRUP` enters the errors.
2. **`XWGTUP`** in pb with its sign, **averaging** to `Σ XSECUP`, not summing.
3. **`<MGRunCard>`** with `ickkw` (0 or 3) and, for 3, `ptj` (one value across
   both sides). Plain lines `value = name`.
4. **`<slha>`** with masses and widths of 6, 23, 24, 25, equal to the other
   side's to six digits. vibegraph writes the element today.
5. FxFx only: **`npNLO='<i>'` on every `<event>`**, the *Born* multiplicity, the
   same for S and H. With `ickkw = 0`, aMC@NLO writes none, and Pythia then gives
   H events the global recoil too: vibegraph must also write none.
6. FxFx only: **`<scales pt_clust_N="…">` for every final particle, leptons
   included**, `N` its 1-based position in the event. Value: the event's
   `SCALUP`; an unmatched ("weak") quark `SCALUP − 0.001`. Write **five decimals
   or more**: Pythia compares `trunc(1000 · scale)`, and with three
   decimals rounding makes the two indistinguishable at 0.65% of the values
   (scanned from 1 GeV to 3 TeV). Pythia resets `SCALUP` to the largest entry, so without the
   leptons' entries an event with only weak quarks has them matched.
7. **`SCALUP`** the shower's starting scale.
8. aMC@NLO also writes the `Z` as a status 2 line and shower masses on the
   partons (`u d` 0.33, `s` 0.5, `c` 1.5 GeV). The driver needs neither; it was not
   tested what massless partons change.

The driver refuses a file that breaks 1 to 5 (a zero `XERRUP` passes). It cannot tell a wrong but
consistent `<scales>`.

# Oracles

| Test or check | Compares with | Cannot see |
|---|---|---|
| settings against the script | the pinned script and card defaults | Pythia's meaning of a key |
| reader | hand-written events in the file's format | a format no file of ours shows |
| run checks | the file, event by event | an error the file itself has |
| error of a signed sum | the binomial closed form | correlated events |
| chi2, pulls | 400 pairs of toy samples (mean chi2/dof, width, tail) | tails beyond p of about 0.1 |
| chi2 covariance | must not depend on the bin left out | — |
| gate | toys with a shape, a rate, or lost signs changed | a shift below the sample's error |

**Mutations**, 15, one line each on a copy, all caught: sign dropped; `XERRUP`
dropped; diagonal covariance; paired null treated as independent; effective
entries from `|w|`; a tolerance for `trunc`; `SCALUP` not reset; class mismatch
or weight misalignment let through; `qCut = ptj`; one setting changed; one left
out; null ignored; missing pull passes; sum-normalised weights accepted. The
diagonal covariance was missed at first and got its own test.

# Gate

```
$ pixi run -e pythia test-nlo-pythia      Ran 27 tests in 5.596s   OK
$ pixi run -e pythia test-mlm-pythia      Ran 30 tests in 0.025s   OK
$ python3 scripts/kb.py lint              0 errors, 11 warnings (all in older items)
```

No Rust was touched, so no cargo gate ran. The MLM comparison itself was not
re-run: its MadEvent files are in the reference bundle, not here. Instead, only
`build_driver` and `run_one` differ from before; the MLM driver was built through
the new code, and the old and new `run_one` returned identical data on 2000
events.

# Deviations from the brief

- **Card of S3 §6:** `mll_sf = 60` with an upper edge of 120 GeV, from the cut
  function the fixed-order rows use. Accuracies and event counts are mine.
- **Several event files** instead of one of each: the brief's null needs them.
- The shapes of the FxFx sample are compared too, not only the matched one's.
- pixi was not installed here; the pinned 0.84.1 was fetched into a scratch area.

# Corrections and warnings for the sprint

- **The four-flavour PDF set runs with `α_s(m_Z)` ≈ 0.112, not 0.118.** The
  `0118` in `NNPDF30_nlo_as_0118_nf_4` is the five-flavour value; its table has
  0.11220 at 91.57 GeV. aMC@NLO's script sets the shower's to 0.118 whatever the
  set. S3 (section 6) read the name. It is the same for both programs, so the
  comparison is unharmed, but F2 should say it.
- S3's list for the driver has `limitPTmaxGlobal` and the rest right; nothing in
  S2 §7 or S3 §3.2 disagreed with the script.
- `Beams:setProductionScalesFromLHEF = on` changes SCALUP in the last digits
  (five decimals against eight), so runs with and without it are not comparable
  event by event.
- **Two aMC@NLO outputs must not start at once from one MadGraph tree** the first
  time: both compile CutTools in the tree, and one fails. The generator locks.

# For downstream sessions

- For an unvetoed sample, compare σ through `XSECUP` (±3.3 pb a file here), not
  through `Σw/N` (±10 pb: the fluctuation of the signs). Both are in the output.
- For 0 + 1 + 2 jets pass `--njetmax 2`.
- Give side A several files; one file has no null and the shapes do not gate.
- Nothing calls the driver from a gate yet, and it has no row in
  `validation/manifest.toml`: there is no vibegraph file to compare.

# Found

- **A weak-quark error is invisible in rates at these sizes** (above). To close:
  an exact comparison of the per-event classes with aMC@NLO's rule on R3's dump,
  before events are showered.
- **`mlm_match.py`'s jet-rate chi2 uses the bins' diagonal errors** for
  normalised shapes, which ignores their correlation. Not changed: it is an
  enforced gate with recorded results. To close: use `compare_histogram`'s
  covariance and re-record.
- **The `pythia` environment lacks LHAPDF**, though its `libpythia8lhapdf6.so`
  wants it. To close: add `lhapdf` to the feature if `LHAPDF6:` is wanted.
