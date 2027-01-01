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
holds only because vibegraph takes MC@NLO's Pythia 8 counterterms; if it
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
