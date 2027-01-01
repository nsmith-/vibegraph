---
type: Session Report
title: "R7 report: aMC@NLO's matched and FxFx 0+1 jet samples, banked"
description: "Ten matched and five FxFx runs of 100 000 events banked as moments per run; what a comparison sees at three sigma, the proposed gate, and what a vibegraph sample must match."
status: draft
tags: [nlo, fxfx, matching, pythia, validation, reference, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: tool, resource: "https://github.com/nsmith-/vibegraph/commit/1f55552", title: "The bank tool"}
  - {id: matched, resource: "https://github.com/nsmith-/vibegraph/commit/5bd705c", title: "The ten matched runs"}
  - {id: format2, resource: "https://github.com/nsmith-/vibegraph/commit/d1fa2b5", title: "Format 2: normalisation per multiplicity"}
  - {id: fxfx, resource: "https://github.com/nsmith-/vibegraph/commit/2b8ae56", title: "The five FxFx runs"}
  - {id: folded, resource: "https://github.com/nsmith-/vibegraph/commit/e0efddd", title: "The folded matched runs"}
  - {id: folded-fxfx, resource: "https://github.com/nsmith-/vibegraph/commit/ca62525", title: "The folded FxFx runs"}
---
Brief: [R7](R7.md). No Rust, no vibegraph file. MadGraph5_aMC@NLO 3.7.1 at
`b7687064`, Pythia 8.312, PDF set member 0 sha256 `4f1b505e…b964d`.

# What is there

| File | What it is |
|---|---|
| `validation/nlo/fxfx/bank/dy4f_0j/s101..s110.json` | ten matched runs, shower `qed_off`; `s101` also `qed_on` |
| `validation/nlo/fxfx/bank/dy4f_fxfx01/s101..s105.json` | five FxFx runs, showers `qcut20` and `qcut30` |
| `validation/nlo/fxfx/bank/*/combined.<shower>.json` | the runs against each other: every number below |
| `validation/pythia/nlo_bank.py` | `add` (one event file to a summary), `null`, `compare` (new files against a bank) |
| `validation/madgraph/bank_fxfx_samples.sh` | `PROC SEED...`: generate, shower, bank; time limits and terminal markers |
| `validation/pythia/nlo_shower.py` | new `--qed`; its statistics take moments as well as events |

A summary keeps the number of events and the mean and covariance of the signed
per-event contributions to every rate and histogram bin, per Born multiplicity.
Any error, merged bin, normalised shape or χ² the driver forms from the events
follows from these: comparing two banked files gives the driver's own result
on the files (tested). A run with two showers is about 60 kB; the event files are not kept.

```
bash validation/madgraph/bank_fxfx_samples.sh dy4f_0j 101 102 103 104 105 106 107 108 109 110
bash validation/madgraph/bank_fxfx_samples.sh dy4f_fxfx01 101 102 103 104 105
B=validation/nlo/fxfx/bank; N="pixi run -e pythia python validation/pythia/nlo_bank.py"
$N null --bank $B/dy4f_0j --shower qed_off --out $B/dy4f_0j/combined.qed_off.json
$N null --bank $B/dy4f_fxfx01 --shower qcut20 --out $B/dy4f_fxfx01/combined.qcut20.json     # and qcut30
$N compare --bank $B/dy4f_0j --shower qed_off --b RUN1.lhe.gz ... --pdf validation/pdf/NNPDF30_nlo_as_0118_nf_4
```

# Matched, no jet: ten runs

pb; "error" is propagated, "spread" is the scatter of the runs over √10; the
last column is the smallest relative difference seen at 3σ against a sample as
large as the bank. A jet is anti-kT 0.4, pT > 20 GeV, |y| < 4.5, on the
shower's partons.

| | mean | error | spread | χ²/dof | seen at 3σ |
|---|---|---|---|---|---|
| σ integrated | 1802.4 | 1.11 | 1.17 | 10.1/9 | 0.27 % |
| S | 1354.9 | 1.24 | 1.35 | 10.6/9 | 0.42 % |
| H | 447.5 | 0.96 | 1.11 | 12.0/9 | 1.05 % |
| 0 jets | 1419.2 | 1.12 | 0.86 | 5.3/9 | 0.33 % |
| 1 jet | 315.6 | 0.62 | 0.90 | 18.7/9 (p 0.028) | 1.20 % |
| 2 jets | 58.08 | 0.21 | 0.20 | 7.9/9 | 1.55 % |
| ≥ 3 jets | 9.51 | 0.076 | 0.060 | 5.6/9 | 3.40 % |
| Σ\|w\| | 2138.7 | | 1.1 | | not gated |
| negative fraction | 0.0780 | 0.0003 | 0.0003 | 10.8/9 | not gated |

The one-jet rate's 18.7/9 comes from one run (3.2σ). It is one of nine
correlated rows, and the gate uses the scatter where it is larger.

**An independent check.** The closed-form NLO Drell–Yan cross section of
`validation/nlo/dy_closed_form.py` with these parameters, scale and PDF set is
1802.46 ± 0.01 pb (LO 1591.07): the bank's mean is 0.04σ away. This is the one
number here that does not come from MadGraph.

**The QED shower** (one run, the same events with it off and on; relative
change of dσ/dpT(ee), error at most 1.1 %):

| pT(ee), GeV | <2 | 2–4 | 4–6 | 6–8 | 8–10 | 10–12 | 12–15 | 15–20 | 20–25 | 25–30 | 30–40 | 40–50 | 50–70 | 70–100 | 100–150 | 150–250 | >250 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| % | −17.9 | −4.3 | −2.2 | +2.2 | +1.8 | +5.3 | +7.1 | +8.8 | +7.9 | +9.4 | +7.8 | +3.0 | −1.3 | −4.2 | −7.2 | −9.6 | −5.3 |

⟨pT(ee)⟩ goes from 16.73 to 17.24 GeV and ⟨m(ee)⟩ from 90.57 to 86.95, because
the leptons are bare: photons are not added back. The jet observables do not
move (njet 5.9/4, ptj1 14.3/12, d01 12.5/12). A sample showered with the wrong
QED setting fails the pT(ee) shape at any useful size.

# FxFx, zero and one jet: five runs

Before the shower (from the events, errors from the scatter of the runs):

| | np = 0 | np = 1 |
|---|---|---|
| σ integrated, pb | 1793.4 ± 1.7 (spread 1.1) | 911.6 ± 2.9 (spread 4.4) |
| events of 100 000 | 48 052 ± 85 | 51 948 ± 85 |
| negative fraction | 0.0893 ± 0.0006 | 0.3029 ± 0.0007 |
| S, signed pb (negative fraction) | 1353.5 ± 2.9 (0.094) | 888.7 ± 3.4 (0.233) |
| H, signed pb (negative fraction) | 437.7 ± 1.5 (0.074) | 40.4 ± 1.8 (0.471) |
| light partons left unmatched | 2.93 ± 0.06 % | 1.34 ± 0.02 % |
| events with one | 0.690 ± 0.015 % | 1.730 ± 0.021 % |

σ integrated 2704.9 ± 3.3 pb (spread 5.1); Σ|w| 4538.1 ± 3.8 pb; negative
fraction 0.2003 ± 0.0006.

After it, each multiplicity normalised to its integral:

| pb | `qCut` 20: mean | error | spread | χ²/4 | seen at 3σ | `qCut` 30: mean | error | spread | χ²/4 | seen at 3σ |
|---|---|---|---|---|---|---|---|---|---|---|
| merged σ | 1874.8 | 3.3 | 4.4 | 7.0 | 1.0 % | 1883.7 | 2.9 | 3.4 | 5.4 | 0.8 % |
| from np = 0 | 1319.5 | 2.0 | 2.5 | 6.5 | 0.8 % | 1528.8 | 1.9 | 1.6 | 2.6 | 0.5 % |
| from np = 1 | 555.3 | 2.7 | 4.2 | 9.9 (p 0.042) | 3.2 % | 354.9 | 2.2 | 2.6 | 5.5 | 3.1 % |
| 0 jets | 1404.6 | 2.2 | 2.8 | 6.8 | 0.9 % | 1418.2 | 2.0 | 2.2 | 4.8 | 0.7 % |
| 1 jet | 334.2 | 1.9 | 2.6 | 7.3 | 3.3 % | 331.0 | 1.7 | 1.1 | 1.7 | 2.2 % |
| 2 jets | 97.5 | 0.85 | 0.77 | 3.3 | 3.7 % | 96.4 | 0.84 | 1.14 | 7.5 | 5.0 % |
| ≥ 3 jets | 38.5 | 0.50 | 0.28 | 1.3 | 5.5 % | 38.1 | 0.50 | 0.39 | 2.6 | 5.6 % |
| share of np = 1 | 29.6 % | | 0.17 | | | 18.8 % | | 0.11 | | |

Before the shower, the same reach: σ 0.8 %, np = 0 0.4 %, np = 1 2.0 %, S 1.0 %,
H 2.7 %.

| What Pythia does with the events | np = 0, `qCut` 20 | np = 1 | np = 0, `qCut` 30 | np = 1 |
|---|---|---|---|---|
| accepted | 76.9 % | 50.1 % | 87.6 % | 29.9 % |
| vetoed: more jets than partons | 23.1 % | | 12.4 % | |
| vetoed: fewer jets | | 47.2 % | | 68.8 % |
| vetoed: a jet without its parton | | 2.65 % | | 1.14 % |
| vetoed: an unmatched quark's extra jet | | 0.109 % | | 0.077 % |

At `qCut = 20` the 0-jet multiplicity gives only events without a jet above
20 GeV, as it must with `qCut` equal to the jet threshold. The merged σ is
4.0 % (`qCut` 20) and 4.5 % (30) above the matched 1802.4 pb.

Pythia lost no event in any run; it printed only its end-of-file message and two
notes that it ignores the file's mass and decay tables (the settings give both).

# Shapes

χ²/dof of the runs against their mean; the range of the bins' relative errors;
the 3σ-visible size of a tilt, a change that grows linearly across the ordered
bins from −t to +t.

| | matched, 10 runs | bin errors, tilt | FxFx `qCut` 20, 5 runs | bin errors, tilt | `qCut` 30 | tilt |
|---|---|---|---|---|---|---|
| pT(ee) | 128.5/135 | 0.16–1.8 %, 0.72 % | 62.1/60 | 0.34–4.0 %, 1.5 % | 41.3/60 | 1.5 % |
| y(ee) | 159.6/153 | 0.39–1.1 %, 1.0 % | 72.5/68 | 0.87–2.3 %, 2.1 % | 71.0/68 | 2.1 % |
| ptj1 | 127.2/108 | 0.13–1.9 %, 0.95 % | 47.1/48 | 0.29–3.5 %, 2.0 % | 40.7/48 | 1.9 % |
| njet | 32.5/36 | 0.05–2.1 %, 1.4 % | 14.3/16 | 0.14–2.0 %, 2.7 % | 15.7/16 | 2.7 % |
| log10 d01 | 96.4/108 | 0.16–2.0 %, 0.76 % | 64.9/48 (p 0.052) | 0.34–3.5 %, 1.6 % | 49.7/48 | 1.6 % |
| log10 d12 | 73.6/81 | 0.14–0.95 %, 0.66 % | 44.9/44 | 0.32–3.8 %, 1.7 % | 57.9/44 (p 0.078) | 1.7 % |
| log10 d23 | 72.7/72 | 0.12–0.88 %, 0.66 % | 32.7/40 | 0.27–4.2 %, 1.8 % | 50.8/40 | 1.7 % |

The lowest is 41.3/60 (p 0.97), so no χ² is suspiciously small. Half against half:
largest bin pull 2.82 (matched), 2.70 and 2.80 (FxFx), limit about 4.03; all pass.

# aMC@NLO's events are not a fair sample of its integrand

Per multiplicity, the signed weight of the events over the integral:
matched 1.0015 ± 0.0008; FxFx np = 0 0.9988 ± 0.0020, np = 1 1.019 ± 0.007. I followed the excess in work
copies of the process with counters added to `mint_module.f90` (the pinned tree
is untouched). A point whose integrand is above the unweighting bound is
accepted as one event of the usual weight, so its excess is lost.

| | Σ\|w\| lost | signed events | signed with the loss restored | integrated |
|---|---|---|---|---|
| matched | 2.2 of 2137 pb | 1802.9 | 1801.0 | 1800.7 |
| FxFx np = 0 | 2.3 of 2182 | 1790.8 | 1789.7 | 1791.9 |
| FxFx np = 1 | 56.9 of 2361 (2.4 %) | 929.5 | 900.4 | 911.4 |

One run each; the error of the last row is about 9 pb. More than half of the
lost weight is negative, against 30 % of the events. The size depends on the
run's own grids, so the ratio scatters more from run to run than its statistics.

[R0](R0-report.md)'s one-jet events were 941 ± 22 pb against 904 ± 6 integrated:
1.7σ there, and the same sign and size as this loss. It is why the bank normalises each multiplicity to its `<init>` line. What that
leaves was measured by carrying each event's overflow factor into the event
file, showering 100 000 events and comparing the same events with and without
the factor (each channel renormalised, as aMC@NLO does):

| shift when restored | `qCut` 20 | `qCut` 30 |
|---|---|---|
| merged σ | +0.24 % | +0.12 % |
| 0, 1, 2, 3, ≥ 4 jets | +0.07, +0.73, +0.70, +0.70, +0.92 (± 0.03, 0.29, 0.32, 0.36, 0.42) | −0.02, +0.48, +0.67, +0.81, +0.91 (± 0.01, 0.21, 0.30, 0.36, 0.39) |
| pT(ee), ptj1, y(ee), d01, d12, d23 | at most 1.2 % in a bin measured to 0.5 % | the same |

So the FxFx bank is low by this much, where the one-jet multiplicity dominates.
It is below what the gate sees; I banked aMC@NLO unmodified and did not
regenerate. It is a real floor: more runs would not make the bank better than
about 0.25 % on the merged σ or 0.7 % on a jet rate.

# The proposed gate

`nlo_bank.py compare` implements it; exit status 0 is a pass. The vibegraph
sample passes when all of these hold:

1. **It can fail.** At least five independent runs (own grids, own seed), and no
   scalar's own error above 1.5 times the bank's. In practice: ten matched and
   five FxFx runs of 100 000 events, if vibegraph's negative fraction is similar.
2. **Scalars.** |pull| < 3 for the integrated σ (per multiplicity too), S, H, the
   merged σ and its share per npNLO, and each jet rate; each side the unweighted
   mean of its runs, its error the larger of propagated and scatter.
3. **Shapes.** For each of the seven histograms, normalised, the χ² and the largest
   bin pull, at 0.5 % each after the look-elsewhere correction the driver uses.
   They count while the bank's first half against its second passes; it does.
4. **Same settings.** Every Pythia setting, seed and jet definition equal; the
   tool refuses otherwise.

Why 3σ and no added systematic: matched, the bank agrees with a closed form and
its nulls are flat, so any 3σ difference is a difference. For FxFx the known
floor is at most a quarter of the 3σ reach. **If an FxFx comparison fails by less
than 1.5 % with vibegraph high in the regions of one and more jets, suspect the
loss above before vibegraph.** S against H is specific to the subtraction: it
holds only because vibegraph takes MC@NLO's Pythia 8 counterterms (**and for FxFx
not at all: see the addendum's correction**); if it
legitimately uses another shower-scale choice, drop these two rows, not σ.

False failures: 400 pairs of toy samples (five runs a side, two multiplicities)
gave 7, 1.8 %.

What it sees, on real files: five matched files with `SCALUP` raised by 10 %
fail against five bank runs (0 jets −7.2σ, 1 jet +3.2, 2 jets +14.5, ≥ 3 jets
+19; d12 χ² 712/10, pT(ee) 226/16). σ, S, H and y(ee) do not move: they cannot
see the shower scale.

# What a vibegraph sample must match

- **Physics.** √s = 13 TeV, `p p > e+ e-` through γ and Z in four flavours (no
  b, no t in loops), the parameter card `validation/nlo/amcatnlo/param_card.dat`,
  60 < m(ee) < 120 GeV and no other cut on the leptons.
- **PDF and αs.** `NNPDF30_nlo_as_0118_nf_4` member 0 and its own αs,
  αs(m_Z) = 0.11227, not 0.118. The set's `.info` calls 4.18 GeV `MZ`, so its
  `AlphaS_MZ: 0.2228` is αs(m_b); interpolate `AlphaS_Vals`.
- **Scales.** Matched: μR = μF = 91.188 GeV. FxFx: `ickkw = 3`, the scales by
  clustering, `ptj = 10` GeV, `jetradius = 1`, both factors 1, and the gluon
  Sudakov exponent with the massive b and t (the README's note).
- **Shower scale.** `shower_scale_factor = 1`, aMC@NLO's own `SCALUP`
  distribution; the quantiles per multiplicity and type are in each summary's
  `before_shower`. `MCatNLO-Δ` off.
- **File.** `IDWTUP = -4`, weights averaging to σ, at most four distinct
  |XWGTUP|; one `<init>` line per multiplicity with `LPRUP = npNLO` and a
  positive `XERRUP`; the `#aMCatNLO` line's first number 1 for S, 2 for H;
  for FxFx `npNLO` and `<scales>` with the light partons' clustering scales
  ([D1](D1-report.md) has the contract).
- **Shower.** Nothing to choose: `compare` takes QED off, hadronisation and MPI off,
  `qCut` 20 or 30, `nJetMax = 1` and the four Pythia seeds from the bank.

# Costs, as measured (4 cores, shared)

| | wall | CPU |
|---|---|---|
| matched, one run | 67–89 s on 2 cores | 75–82 s |
| matched, showering at four seeds | | 100 s |
| FxFx, one run | 12–25 min | 2550–2800 s |
| process generation | 143 s (with CutTools' build), 56 s | |

R0 extrapolated 20 CPU-minutes and 3.6 CPU-hours: it was 13 CPU-minutes and
3.7 CPU-hours. In an FxFx run writing the events costs 790 CPU-seconds
per 100 000; the rest is grids and does not grow with the events.

# Gate

```
$ pixi run -e pythia test-nlo-pythia
Ran 38 tests in 10.412s
OK
$ pixi run -e pythia test-mlm-pythia        # shares mlm_match.py
Ran 30 tests in 0.019s
OK
$ python3 scripts/kb.py lint
1702 concepts, 613 backlog items; 0 errors, 11 warnings
```

No Rust was written, so no cargo gate was run.

# Oracles

| Test (`test_nlo_bank.py`) | Compares against | Cannot see | Mutation caught |
|---|---|---|---|
| a summary compares as its event files do | the driver on the events | an error the two share | covariance's lower triangle dropped; order reversed; last jet bin dropped; between-multiplicity covariance left out |
| a multiplicity is normalised to its integral | a toy that loses half of its negative events | loss that differs within a multiplicity (measured above) | events not normalised |
| the spread of runs is calibrated | scatter of toy runs with integration errors | a non-Gaussian tail | integration error left out; sign fluctuation not cancelled; a degree of freedom too many |
| the scatter replaces a smaller quoted error | by hand | | scatter ignored; error not reduced by √runs |
| the gate passes the same, fails a shape, a rate, a coarse sample | toys | effects below the quoted reach | coarse accepted; test reversed |
| a tilt of the quoted size is 3σ | the χ² of that tilt | other shapes | formula inverted |
| runs that differ in setup are refused | | a setting neither file records | check removed |
| the integration needs a line for each multiplicity | | | two lines accepted |
| rates split by type and jets | by hand | S and H exchanged in the file itself | S and H exchanged |
| the QED switch restores aMC@NLO's five lines | the pinned script | | `--qed` turns hadronisation on |
| the committed runs are whole and consistent | the banked files | a wrong physics input: the closed form is for that | last jet bin dropped |

All 18 mutations fail a test. Two more checks: the same seed on two
and on four cores gives byte-identical events; every banked file's own run
card holds the seed its summary states.

# Deviations from the brief

- The reader is in `nlo_bank.py`, not `nlo_shower.py`: it needs the summary
  format, and the driver stays usable without a bank.
- "Share of unmatched quarks" is the share of the events' light partons that
  Pythia leaves unmatched, as the driver counts them.
- Added: the closed-form check, and the study of the lost weight.
- Format 1 went out first and was replaced within the session; no format 1 file
  remains.
- The study used randomly seeded runs: my edit of the seed in the diagnostic copy
  did not take. It is paired, so its result does not depend on the seed.

# For downstream sessions

- **R8**: add the process to the `case` in `bank_fxfx_samples.sh` with
  `--njetmax 2`; the format takes any number of multiplicities. Look at
  `events_over_integrated_2` first: the loss grew from 0.1 % to 2.4 % with
  one jet and nothing says it stops there. If it is large, normalising per
  multiplicity will not be enough.
- `null` is cheap and prints everything; run it after each new run.
- `compare` showers the new files (about 100 CPU-seconds a file).

# Errors in the brief

None that mattered.

# Found

- aMC@NLO's unweighting accepts points above the bound with unit weight, without
  a warning in the summary. Remedies, not tried: a wider bound at the price of
  efficiency, or a second unweighting that keeps the factor as a weight.
- vibegraph's own unweighting needs the same check: per multiplicity, events
  against integral, which one ratio in the log would show.

# Addendum: folded S events

Asked for afterwards, as the reference at equal folding for the negative-weight
stage. Same cards, scripts and shower; the run card's `folding` is set by a
suffix of the sample's name:

```
bash validation/madgraph/bank_fxfx_samples.sh dy4f_0j_fold441 201 202 203 204 205
bash validation/madgraph/bank_fxfx_samples.sh dy4f_0j_fold221 301 302 303 304 305
bash validation/madgraph/bank_fxfx_samples.sh dy4f_fxfx01_fold441 201
bash validation/madgraph/bank_fxfx_samples.sh dy4f_fxfx01_fold221 301 302 303 304 305
$N compare --bank $B/dy4f_0j --shower qed_off --b-bank $B/dy4f_0j_fold441     # two banks, new
```

The seeds are new because the grid step always runs unfolded: seed 101 would
repeat the unfolded bank's.

## How the folds are laid out

Lines of `Template/NLO/SubProcesses/` in the pinned source.

- `folding = a, b, c` is ξ_i, y_ij, φ_i, the last three dimensions
  (`driver_mintMC.f:195-200`); all a·b·c combinations, φ fastest
  (`mint_module.f90:1289`).
- Strata are groups of intervals of the adapted grid, not of x: 32 intervals in
  `ifold` groups. One cell number and one position in the cell are drawn per
  dimension (`:1660-1671`); fold k is the same position in cell + (k−1)·32/`ifold`
  (`:841-843`).
- All folds share the Born variables, those numbers and the FKS group
  (`driver_mintMC.f:786-787`). Each fold's volume carries the average
  (`mint_module.f90:842`).
- S terms are summed over FKS configurations and folds before the absolute value
  (`fks_singular.f:3320-3327`, `3656`); H terms are separate events per fold.
- The virtual is computed once, at the first fold (`fks_singular.f:7079-7120`).
- Folding applies to the envelope and the events, not to the grids
  (`amcatnlo_run_interface.py:2235-2239`).

## What the S event carries

The scale of one fold, not an average (`update_shower_scale_Sevents_v2`,
`fks_singular.f:3469-3625`): a fold is picked by the modulus of its whole S weight;
in it an FKS configuration by the modulus of its weight without the Born and n-body
terms, unless there are no others; `SCALUP` is that configuration's scale. Each
fold and configuration draws its scale with a new random number
(`montecarlocounter.f:4558-4563`), between 0.1 and 1 times half the Born `Σ m_T`, the
same for every fold. So the radiation point enters only when its own scale is
above the upper end, through the hard-emission switch and the partner, and through
the weights of the pick. Per-leg scales matter only with MC@NLO-Δ; the FxFx
`<scales>` repeat `SCALUP` (`add_write_info.f:631-650`).

## Matched: negative weights and cost

From the event files, errors from the scatter of the runs:

| | unfolded, 10 runs | 2, 2, 1, 5 runs | 4, 4, 1, 5 runs |
|---|---|---|---|
| negative, S | 7.99 ± 0.04 % | 0.97 ± 0.03 % | 0.21 ± 0.01 % |
| negative, H | 7.21 ± 0.04 % | 7.24 ± 0.07 % | 7.10 ± 0.08 % |
| negative, all | 7.80 ± 0.03 % | 2.69 ± 0.04 % | 2.12 ± 0.02 % |
| (1 − σ/Σ\|w\|)/2, integration | 7.86 ± 0.02 % | 2.70 ± 0.01 % | 2.17 ± 0.01 % |
| Σ\|w\|, pb | 2138.7 ± 1.1 | 1905.9 ± 0.3 | 1882.3 ± 1.5 |
| (Σ\|w\|/σ)², events needed for one precision | 1.408 | 1.117 | 1.093 |
| σ integrated, pb | 1802.4 ± 1.2 | 1803.0 ± 1.1 | 1800.8 ± 1.5 |
| S, pb | 1354.9 ± 1.3 | 1356.2 ± 1.5 | 1351.6 ± 1.4 |
| H, pb | 447.5 ± 1.1 | 446.9 ± 1.2 | 449.2 ± 1.2 |
| CPU, one run | 78 s | 195 s | 760 s |
| wall, 4 cores | 68 s | 64 s | 199–247 s |

aMC@NLO prints no negative fraction by class; the fourth row is what its
integration says of both together. H events cannot gain, and they are most of
what is left. 4, 4, 1 costs four times 2, 2, 1 and saves another 2 % of the events.

## The shower sees the folding

| against the unfolded bank | 2, 2, 1 | 4, 4, 1 |
|---|---|---|
| gate | pass (largest bin pull 3.81) | **fail** (4.35, limit 4.03) |
| pT(ee) | 36.6/16, p 0.002 | 48.9/16, p 3·10⁻⁵ |
| ptj1 | 28.6/13, p 0.007 | 42.3/13, p 6·10⁻⁵ |
| njet | 13.8/4 | 17.9/4 |
| y(ee) | 17.5/17 | 13.0/17 |
| 0, 1, 2, ≥ 3 jets, pulls | +1.5, −1.6, −1.6, +2.3 | +0.9, −2.6, −1.1, +2.6 |
| mean `SCALUP` of S, GeV (30.37 unfolded) | 29.96 ± 0.01 | 29.77 ± 0.02 |
| mean `SCALUP` of H (36.77) | 36.77 ± 0.02 | 36.80 ± 0.04 |

2, 2, 1 against 4, 4, 1 passes (ptj1 10.2/13). Both nulls pass. In ptj1 the 4, 4, 1
sample is 0.4–0.9 % high below 5 GeV and 0.9–1.9 % low between 10 and 25 GeV. The bins of
`SCALUP` move by up to +12 % at 15–24 GeV and −10 % at 30.

Cause: unfolded, a negative S event subtracts at its scale; folded, the point that
made it is picked by |w| and adds at its scale. I tested this on the unfolded
files by giving their S events |w| (rescaled to the same S cross section):

| rms of the bins' pulls, 4, 4, 1 against | unfolded | unfolded, \|w\| for S |
|---|---|---|
| `SCALUP` of S | 11.9 | 5.3 (overshoots) |
| ptj1 | 2.2 | 1.3 |
| pT(ee) | 2.1 | 1.6 |
| njet | 2.8 | 2.5 |
| d12 | 1.7 | 1.9 |

So this gives the direction and much of the size, and the folded sample lies
between the two; it is not the whole account. The excess at three and more jets is
not explained by it and is 2.6σ. I take the shift to be beyond NLO accuracy; I
have not shown it.

**Consequence**: a folded vibegraph sample is compared with the bank of the same
folding, and a folded and an unfolded sample of one generator need not pass
against each other. The manager reports (not checked here) that vibegraph's own 4, 4, 1
sample does the same: it passes against `dy4f_0j_fold441` and fails against `dy4f_0j` on
pT(ee), ptj1 and d01, with 2.24 % negative events. Two programs making the same
shift is better evidence that it belongs to the rule than my test above.

## FxFx, zero and one jet

Five runs at 2, 2, 1 and one at 4, 4, 1 (its errors are one run's, about 0.2 to 0.5 %
on the fractions). Before the shower:

| | unfolded, 5 runs | 2, 2, 1, 5 runs | 4, 4, 1, 1 run |
|---|---|---|---|
| negative, np = 0, S | 9.41 ± 0.06 % | 2.95 ± 0.02 % | 2.0 % |
| negative, np = 0, H | 7.35 ± 0.19 % | 7.33 ± 0.14 % | 7.5 % |
| negative, np = 0 | 8.93 ± 0.06 % | 4.11 ± 0.04 % | 3.5 % |
| negative, np = 1, S | 23.26 ± 0.04 % | 13.02 ± 0.09 % | 9.5 % |
| negative, np = 1, H | 47.10 ± 0.13 % | 46.47 ± 0.20 % | 46.8 % |
| negative, np = 1 | 30.29 ± 0.07 % | 25.57 ± 0.12 % | 24.4 % |
| negative, all | 20.03 ± 0.04 % | 14.63 ± 0.03 % | 13.5 % |
| Σ\|w\|, pb | 4538.1 ± 3.8 | 3841.2 ± 3.4 | 3707.8 |
| (Σ\|w\|/σ)² | 2.81 | 2.01 | 1.88 |
| σ integrated, pb | 2704.9 ± 5.1 | 2707.1 ± 2.5 | 2702.0 ± 4.2 |
| CPU, one run | 2630 s | 5950 s | 19 990 s |
| wall, 4 cores | 12–25 min | 25–27 min | 87 min |

The H events of np = 1 cannot gain; folded, they are over half of its negative events.

After the shower, 2, 2, 1 against the unfolded bank **passes** at both `qCut`:

| pb | `qCut` 20: unfolded | 2, 2, 1 | pull | `qCut` 30: unfolded | 2, 2, 1 | pull |
|---|---|---|---|---|---|---|
| merged σ | 1874.8 ± 4.4 | 1882.2 ± 2.6 | +1.4 | 1883.7 ± 3.4 | 1883.7 ± 2.4 | 0.0 |
| 0 jets | 1404.6 ± 2.8 | 1408.7 ± 2.0 | +1.2 | 1418.2 ± 2.2 | 1418.9 ± 1.8 | +0.2 |
| 1 jet | 334.2 ± 2.6 | 336.8 ± 2.0 | +0.8 | 331.0 ± 1.7 | 330.9 ± 1.6 | 0.0 |
| 2 jets | 97.5 ± 0.9 | 98.2 ± 1.0 | +0.5 | 96.4 ± 1.1 | 96.5 ± 1.1 | 0.0 |
| ≥ 3 jets | 38.5 ± 0.5 | 38.6 ± 0.4 | +0.1 | 38.1 ± 0.5 | 37.4 ± 0.4 | −1.1 |
| largest bin pull | | 2.68 | | | 2.76 | limit 4.04 |
| ptj1, pT(ee) | | 12.7/13, 13.2/16 | | | 16.0/13, 15.6/16 | |

Both nulls pass; the merged σ's χ² is 0.4/4 and 0.8/4, low but p = 0.99 and 0.94 in a
table of fourteen correlated rows.

**Does folding move the shapes as in the matched sample? Not visibly.** The scale
of the np = 0 S events moves exactly as there (30.37 → 29.95 GeV at 2, 2, 1, 29.71 at
4, 4, 1; matched 29.96, 29.77). That of np = 1 does not at 2, 2, 1 (27.03 ± 0.04 → 27.10 ±
0.06) and rises at 4, 4, 1 (27.52 ± 0.09). In the observables nothing exceeds the
errors, 0.4–1.2 % a bin below 30 GeV. At `qCut` 30 the 10–15 GeV bin of ptj1 is low in both samples
(−1.6 ± 0.6 % and −3.2 ± 1.0 %), the matched direction; at `qCut` 20 it is not. An effect of
the matched size would be 1 to 1.5 % in a few bins and is not excluded.

## A correction: S against H in the unfolded FxFx bank

H is 477.8 ± 3.1 pb unfolded and 491.4 ± 3.5 at 2, 2, 1 (+2.9σ), though folding
leaves H alone. The cause is the weight aMC@NLO loses above its bound. My study of it
did not split S from H. Done now on the same 100 000 events, one-jet multiplicity,
normalised to the integral:

| np = 1 | S, pb | H, pb | mean `SCALUP` of H (capped at 100 GeV) |
|---|---|---|---|
| as written | 879.1 | 32.3 | 60.0 |
| loss restored | 867.1 | 44.3 | 48.3 |

The shift is 12.0 ± 1.6 pb from S to H; np = 0 moves by 0.4. So the unfolded FxFx
bank's **H is low by about 2.5 %, four times its quoted error, and S high by 0.5 %**. That
is one run's loss, and it varies with the grids. Normalising per multiplicity cannot
repair it. Folded, less is lost (events over integral for np = 1: 1.009 ± 0.008
against 1.019 ± 0.007). Merged σ, jet rates and shapes keep the bounds given above.

**The FxFx gate**: S and H are printed by `compare` as "not gated" and do not count in
the verdict (test: `test_s_and_h_count_in_the_matched_mode_and_are_only_reported_in_fxfx`).
The matched gate still counts them: it is unaffected (0.1 % lost).

## Addendum's gate

```
$ pixi run -e pythia test-nlo-pythia
Ran 39 tests in 9.925s
OK
$ pixi run -e pythia test-mlm-pythia
Ran 30 tests in 0.017s
OK
$ python3 scripts/kb.py lint
1702 concepts, 613 backlog items; 0 errors, 11 warnings
```

New tests: a list in the run card is read; a bank refuses mixed folding and a
repeated seed. Their three mutations are caught. The summaries made before this
have no `folding` entry; the reader had dropped it.

# Addendum: events written as several records

vibegraph writes an event above its unweighting bound as that many records of unit
weight. `nlo_shower.py` and `nlo_bank.py` now take such records as one draw
(`draw_numbers`, `NloFile.per_draw`): their seed-averaged rows are added and scaled by
draws / records, and the covariance is that of the draws. No threshold changed.

* **What is one draw**: the same momenta and masses of all legs, as written, anywhere in
  the file. That is wider than adjacent identical records: shuffled copies, and copies
  given another flavour or colour, are found too. `split` counts draws not in one piece;
  records of one draw with both signs are refused.
* **aMC@NLO**: no momenta occur twice in any of the 27 matched and FxFx 0+1 files (100 000
  events each) that I have. The 0+1+2 files were not here to check.
* **Banked numbers**: `dy4f_0j` s101, `dy4f_fxfx01` s101 (`qcut20`) and
  `dy4f_fxfx01_fold221` s301 (`qcut30`), showered again from their event files, give all
  5353 banked means and covariances exactly.
* **Other ways in**: a second bank (`--b-bank`) and a second integration of one bank
  (`--integration`) read the stored moments and number of draws; a test runs the command
  both ways on runs with copies and on the same events written once, with the same report.
  On every committed bank the tool's output is the same, byte for byte, as before the
  change. The `combined` files of the FxFx banks were written again: S and H moved to
  `reported` in them, nothing else.
* **Tests**: 59 with those merged from the sprint, eight new; eight mutations, all caught, among them ignoring the draws
  and leaving out draws / records. In 300 toy pairs with one draw in fifty written thirty
  times, chi2/dof is 1 over the draws and above 3 over the records.
* **Limit 1**: a rate that is not normalised to its multiplicity's integral (all of
  `nlo_shower.py`'s cross sections, `events_over_integrated`) gets an error somewhat too
  large, because the number of copies also enters the number of records it is divided by.
  Shapes and rates normalised per multiplicity do not have this.
* **Limit 2**: when one draw dominates a bin, the bin's error is itself estimated from
  that one draw, and is no more certain than it.

# Addendum: vibegraph's folded FxFx 0+1 sample against the folded bank

**PASS at `qCut` 20 and at `qCut` 30**: five independent runs at `2, 2, 1` against
`dy4f_fxfx01_fold221`; no failed pull, nothing too coarse, largest bin pull 2.96 and 2.13 against
4.04. The smallest shape p-value is 0.047, `pT(ee)` at `qCut` 20; at 30 it is 0.92. Tool, bank and
thresholds unchanged. Full results: `R7-fxfx01-fold221-qcut20.json`, `R7-fxfx01-fold221-qcut30.json`.

Build: release, `2dbbbe0b`. The run card is `dy13_4f_fxfx_run_card.dat` plus the folding, as
in E1's recipe; the request named `dy13_4f_matched_run_card.dat`, which has no merging.
Budget as the unfolded gate's.

```
(cat validation/nlo/dy13_4f_fxfx_run_card.dat; echo " 2, 2, 1 = folding") > run221.dat
for s in 21 22 23 24 25; do
  vibegraph integrate validation/nlo/dy13_fxfx01_proc_card.dat --run-card run221.dat \
    --param-card validation/nlo/amcatnlo/param_card.dat --matched pythia8 --virtual loops \
    --fixed-budget --neval 2000000 --niter 6 --seed $s --out m221_$s
  vibegraph generate m221_$s/matched.bin.zst --nevents 100000 --seed $((100+s)) --out m221_$s/events.lhe
done
pixi run -e pythia python validation/pythia/nlo_bank.py compare \
  --bank validation/nlo/fxfx/bank/dy4f_fxfx01_fold221 --shower qcut20 --b fold221_s2?.lhe \
  --pdf validation/pdf/NNPDF30_nlo_as_0118_nf_4 --out ...    # and qcut30
```

## The runs before the shower

σ in pb with the quoted error; in brackets the negative share of the modulus. "Above" is the modulus
above the maxima, written as copies.

| seed | S, 0 jets | H, 0 jets | S, 1 jet | H, 1 jet | total | negative | above | records / draws / largest | integrate, generate |
|---|---|---|---|---|---|---|---|---|---|
| 21 | 1351.7 ± 1.0 (0.79%) | 439.4 ± 0.7 (7.28%) | 858.4 ± 1.7 (13.36%) | 57.2 ± 1.6 (45.95%) | 2706.7 ± 2.7 | 14.06% | 0.45% | 100000 / 99479 / 28 | 667 s, 650 s |
| 22 | 1354.4 ± 1.0 (0.81%) | 440.1 ± 0.7 (7.27%) | 855.1 ± 2.0 (13.85%) | 55.0 ± 1.6 (46.12%) | 2704.5 ± 2.9 | 14.26% | 0.41% | 100000 / 99540 / 19 | 573 s, 414 s |
| 23 | 1355.1 ± 1.1 (0.85%) | 441.4 ± 0.8 (7.24%) | 855.2 ± 1.7 (13.79%) | 55.1 ± 1.8 (46.12%) | 2706.8 ± 2.8 | 14.24% | 0.45% | 100000 / 99447 / 11 | 649 s, 680 s |
| 24 | 1353.8 ± 1.0 (0.79%) | 438.3 ± 0.7 (7.37%) | 858.4 ± 1.7 (13.59%) | 54.3 ± 1.7 (46.17%) | 2704.8 ± 2.7 | 14.20% | 0.37% | 100000 / 99587 / 48 | 625 s, 987 s |
| 25 | 1353.7 ± 1.0 (0.79%) | 440.3 ± 0.7 (7.35%) | 858.1 ± 1.8 (13.59%) | 53.1 ± 1.6 (46.27%) | 2705.2 ± 2.7 | 14.23% | 0.43% | 100000 / 99499 / 16 | 590 s, 504 s |

Times are wall time on four cores. Means, errors from the spread, beside the bank (its fractions
are of events):

| | σ, pb | bank | negative | bank |
|---|---|---|---|---|
| S, 0 jets | 1353.8 ± 0.6 | 1354.3 ± 3.8 | **0.81 ± 0.01%** | **2.95 ± 0.02%** |
| H, 0 jets | 439.9 ± 0.5 | 442.5 ± 4.2 | 7.30 ± 0.02% | 7.33 ± 0.14% |
| S, 1 jet | 857.0 ± 0.8 | 870.5 ± 4.2 | 13.64 ± 0.09% | 13.02 ± 0.09% |
| H, 1 jet | 54.9 ± 0.7 | 49.9 ± 2.9 | 46.13 ± 0.05% | 46.47 ± 0.20% |
| all | 2705.6 ± 0.5 | 2707.1 ± 2.5 | 14.20 ± 0.04% | 14.63 ± 0.03% |

* The bank's S and H columns are its events', not normalised to the integral: S with one jet
  carries aMC@NLO's lost overweight and is not a test. They are not gated.
* **S without a jet has 0.8% negative here and 2.9% in aMC@NLO**, the one fraction that
  differs by a factor. The generators train their folds differently (E1, section 3). Whether that is all of it I did not test.
* The runs' χ² against their mean is 6.1/4, 9.7/4, 3.9/4 and 3.6/4 in the order of the table. H
  without a jet has p = 0.05, as the unfolded runs' no-jet part had (1.98 a degree of freedom): its
  quoted error may be low there. The total scatters less than quoted, 0.6/4.

## What this pass does not show

It does not tell folded from unfolded. The same five runs also pass against the **unfolded**
bank at `qCut` 20 (shapes p 0.31 to 0.84, largest bin pull 2.36), as aMC@NLO's own folded sample does. In the matched
sample folding moved shapes by 1 to 2%; here the samples do not resolve such a shift. So this
cell says that the folded sample is right to the errors, not that its starting scales are aMC@NLO's.

## The comparison as printed

```
--shower qcut20
new files against the bank:
  sigma integrated: 2707 +- 2.5 against 2706 +- 1.2 pb, pull -0.53
  sigma integrated_0: 1795 +- 1.3 against 1794 +- 0.95 pb, pull -0.59
  sigma integrated_1: 912.5 +- 1.8 against 912 +- 1.1 pb, pull -0.24
  sigma merged: 1882 +- 2.6 against 1882 +- 2.3 pb, pull -0.05
  sigma merged_0: 1324 +- 1.7 against 1324 +- 1.4 pb, pull +0.17
  sigma merged_1: 558.5 +- 2 against 558 +- 1.8 pb, pull -0.21
  sigma jets_0: 1409 +- 2 against 1410 +- 1.6 pb, pull +0.49
  sigma jets_1: 336.8 +- 2 against 337.2 +- 1.4 pb, pull +0.18
  sigma jets_2: 98.16 +- 0.95 against 96.86 +- 0.7 pb, pull -1.11
  sigma jets_3_or_more: 38.59 +- 0.43 against 38.02 +- 0.43 pb, pull -0.93
  not gated, events_over_integrated_0: 1.001 +- 0.0029 against 1.002 +- 0.0016, pull +0.23
  not gated, events_over_integrated_1: 1.009 +- 0.0078 against 0.9997 +- 0.004, pull -1.03
  not gated, negative_fraction: 0.1463 +- 0.0005 against 0.1416 +- 0.0005, pull -6.68
  ptll: chi2 26.5 / 16, p = 0.0471
  yll: chi2 10.0 / 17, p = 0.902
  ptj1: chi2 7.6 / 13, p = 0.871
  njet: chi2 3.0 / 4, p = 0.566
  log10_d01: chi2 5.4 / 13, p = 0.966
  log10_d12: chi2 10.3 / 12, p = 0.586
  log10_d23: chi2 18.4 / 11, p = 0.0731
  legs: min p x 7 = 0.329 [pass], max |pull| 2.96 against 4.04 at 93 bins [pass]
records / draws / largest draw: fold221_s21.lhe 100000 / 99479 / 28; fold221_s22.lhe 100000 / 99540 / 19; fold221_s23.lhe 100000 / 99447 / 11; fold221_s24.lhe 100000 / 99587 / 48; fold221_s25.lhe 100000 / 99499 / 16
verdict: PASS {'mode': 'gate', 'verdict': 'pass'}, failed pulls [], too coarse [], 5 runs

--shower qcut30
new files against the bank:
  sigma integrated: 2707 +- 2.5 against 2706 +- 1.2 pb, pull -0.53
  sigma integrated_0: 1795 +- 1.3 against 1794 +- 0.95 pb, pull -0.59
  sigma integrated_1: 912.5 +- 1.8 against 912 +- 1.1 pb, pull -0.24
  sigma merged: 1884 +- 2.4 against 1884 +- 2.1 pb, pull -0.03
  sigma merged_0: 1529 +- 1.6 against 1530 +- 1.3 pb, pull +0.47
  sigma merged_1: 354.5 +- 1.7 against 353.4 +- 1.7 pb, pull -0.43
  sigma jets_0: 1419 +- 1.8 against 1420 +- 1.4 pb, pull +0.47
  sigma jets_1: 330.9 +- 1.6 against 330.3 +- 1.3 pb, pull -0.30
  sigma jets_2: 96.53 +- 1.1 against 95.99 +- 0.75 pb, pull -0.42
  sigma jets_3_or_more: 37.41 +- 0.43 against 37.42 +- 0.43 pb, pull +0.03
  not gated, events_over_integrated_0: 1.001 +- 0.0029 against 1.002 +- 0.0016, pull +0.23
  not gated, events_over_integrated_1: 1.009 +- 0.0078 against 0.9997 +- 0.004, pull -1.03
  not gated, negative_fraction: 0.1463 +- 0.0005 against 0.1416 +- 0.0005, pull -6.68
  ptll: chi2 8.9 / 16, p = 0.917
  yll: chi2 16.1 / 17, p = 0.514
  ptj1: chi2 7.6 / 13, p = 0.871
  njet: chi2 1.4 / 4, p = 0.845
  log10_d01: chi2 3.7 / 13, p = 0.994
  log10_d12: chi2 2.8 / 12, p = 0.997
  log10_d23: chi2 8.7 / 11, p = 0.648
  legs: min p x 7 = 3.6 [pass], max |pull| 2.13 against 4.04 at 93 bins [pass]
records / draws / largest draw: fold221_s21.lhe 100000 / 99479 / 28; fold221_s22.lhe 100000 / 99540 / 19; fold221_s23.lhe 100000 / 99447 / 11; fold221_s24.lhe 100000 / 99587 / 48; fold221_s25.lhe 100000 / 99499 / 16
verdict: PASS {'mode': 'gate', 'verdict': 'pass'}, failed pulls [], too coarse [], 5 runs
```

## With every emitting leg summed, for information

Two runs with ` True = folding_over_legs` added, integrated with seeds 31 and 32, generated with 131
and 132, all else as above. aMC@NLO has no such option.

| | 2, 2, 1 (five runs) | seed 31 | seed 32 |
|---|---|---|---|
| S, 0 jets | 1353.8 ± 0.6 pb, 0.81% negative | 1353.6 ± 0.9, 0.22% | 1354.1 ± 0.9, 0.17% |
| H, 0 jets | 439.9 ± 0.5, 7.30% | 439.4 ± 0.7, 7.40% | 441.0 ± 0.7, 7.30% |
| S, 1 jet | 857.0 ± 0.8, 13.64% | 857.5 ± 1.6, 7.49% | 859.2 ± 1.3, 7.31% |
| H, 1 jet | 54.9 ± 0.7, 46.13% | 52.4 ± 1.9, 46.31% | 55.4 ± 1.5, 46.08% |
| all | 2705.6 ± 0.5, 14.20% | 2702.8 ± 2.8, 12.38% | 2709.8 ± 2.3, 12.24% |
| cost factor | 1.95 | 1.77 | 1.75 |
| records / draws / largest | above | 100000 / 99498 / 18 | 100003 / 99553 / 10 |
| integrate, generate | 621 s, 647 s (means) | 1055 s, 916 s | 1155 s, 1114 s |

It nearly halves the negative S events with one jet, for 1.8 times the integration time and 1.6 times
the generation time, and moves no cross section. The cost factor falls by a tenth, so it pays only
where an event costs much more after the generator than before it. (Part of seed 31's integration shared
the machine with a shower run.)

Against `dy4f_fxfx01_fold221` no pull reaches 3 and both shape legs pass at both `qCut`
(largest scalar pull −1.34, smallest p 0.196, largest bin pull 2.37). The tool's verdict is FAIL
because two runs are fewer than the five it asks for, and at `qCut` 30 also because three and more
jets are too coarse. It is not a gate result.

My driver stopped after seed 32 on its own check for exactly 100 000 records. The file is whole: its last
draw was several copies, and `generate` writes a draw's copies all, so a file can hold a few records more
than asked for.
