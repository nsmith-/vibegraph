---
type: Session Report
title: "R6 report: aMC@NLO's fixed-order rows for Drell–Yan with one and two jets"
description: "LO and NLO over seeds for p p > e+ e- j and j j in four flavours, and the jet-cut e+ e- row gated. aMC@NLO's totals move with the requested accuracy by more than their errors say; the two-jet NLO (84.00 ± 0.32 pb) is the exposed one."
status: draft
tags: [nlo, fxfx, amcatnlo, reference, seed-sweep, cost, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: machinery, resource: "https://github.com/nsmith-/vibegraph/commit/b1ff1f0", title: "test(nlo): pin the four-flavour PDF set, rows for Drell-Yan plus jets"}
  - {id: eejj, resource: "https://github.com/nsmith-/vibegraph/commit/4f8eb1a", title: "test(nlo): bank and gate e+ e- to two jets with a jet cut against aMC@NLO"}
  - {id: onejet, resource: "https://github.com/nsmith-/vibegraph/commit/84516c4", title: "test(nlo): bank p p > e+ e- j at NLO QCD in four flavours from aMC@NLO"}
  - {id: twojet, resource: "https://github.com/nsmith-/vibegraph/commit/9af7c1e", title: "test(nlo): bank the two-jet Drell-Yan LO at 0.001, drop the raw seed records"}
---
Branch `claude/fxfx-R6`, from `9ebdef3`. Cloud container, 4 cores, 15 GB, MadGraph5_aMC@NLO 3.7.1 (the pinned submodule).

# Result

Cross sections in pb, five seeds (ten for `e+ e-`), unweighted means. The error is the
larger of the quoted errors in quadrature and the spread of the seeds over √n. αs(M_Z) is what the runs printed.

| Row | LO | NLO | K | αs(M_Z) |
|---|---|---|---|---|
| `ee500_jj_ptj100_etaj15` | 1.87773 ± 0.00017 | 1.81344 ± 0.00022 | 0.96576 ± 0.00015 | 0.1180004 |
| `dy13_4f_j_ptj30` | 224.88 ± 0.11 | 308.10 ± 0.30 | 1.3701 ± 0.0015 | 0.1122735 |
| `dy13_4f_jj_ptj30` | 77.850 ± 0.022 | 84.00 ± 0.32 | 1.0791 ± 0.0041 | 0.1122735 |

These are aMC@NLO's own totals, in `validation/nlo/amcatnlo_sigma_reference.json`. The gates read the
[by-points numbers](#the-by-points-numbers-banked-and-gated) beside them, which are free of the bias below.
The `e+ e-` row is gated and passes. The other two have no vibegraph number yet.

**Read the errors as lower bounds.** aMC@NLO's totals move with the accuracy asked for, by more than
the quoted error or the seed spread shows; see [the budget bias](#the-budget-bias).
The one-jet and two-jet LO runs therefore ask for more accuracy than the brief said.
The two-jet NLO was not repeated at a tighter request; its saved iterations show no bias, to 0.4%.

# The PDF set (item 1)

`pixi run fetch-pdf-4f` fetches `NNPDF30_nlo_as_0118_nf_4` (lhaid 260400) through
`validation/fetch_common.sh`. The archive's SHA-256 is
`24133e84c213491e8c51ed84c3d693543facdb59ad44ca117c5078fc27fe2460`, pinned in
`validation/manifest.toml` (`[pdf_sets]`) and in `vibegraph-lib/src/cache/pinned.rs`;
a test requires the two to agree, and fails when one digit of either differs. A wrong
archive is refused and removed. Two downloads gave the same bytes. The task is *not* in `validate`'s dependencies.
The consent variable was used for this set only.

**The wrong `AlphaS_MZ` label is read but not used.** The `.info` has `MZ: 4.18` and
`AlphaS_MZ: 0.2228`, so the label is αs at 4.18 GeV. The reader stores it
(`GridAlphaS.mz`, `AlphaSInfo::mz()`). No production path evaluates with it:
`systematics/plan.rs` takes αs from the set's table (`GridAlphaS::from_info`), and a run gave αs = 0.112273 at
the Z mass, as aMC@NLO does (0.11227348553523188).

# The tables (item 5)

"Scatter / quoted" is the standard deviation of the seeds over aMC@NLO's own mean
error for one seed: above 1, aMC@NLO understates its error. With five seeds it is uncertain by about 35%.

| Row, order | Request | Quoted, one seed | Scatter | Scatter / quoted | χ²/dof |
|---|---|---|---|---|---|
| `ee500…` LO | 0.0003 | 0.00055 | 0.00047 | 0.85 | 0.70 |
| `ee500…` NLO | 0.0003 | 0.00060 | 0.00068 | 1.13 | 1.48 |
| `dy13_4f_j` LO | 0.0007 | 0.12 | 0.24 | 1.96 | 3.70 |
| `dy13_4f_j` NLO | 0.003 | 0.62 | 0.68 | 1.09 | 1.19 |
| `dy13_4f_jj` LO | 0.001 | 0.050 | 0.043 | 0.88 | 0.77 |
| `dy13_4f_jj` NLO | 0.01 | 0.72 | 0.55 | 0.77 | 0.54 |

## `ee500_jj_ptj100_etaj15`, per seed

| seed | LO | NLO | K |
|---|---|---|---|
| 101 | 1.87759 ± 0.00057 | 1.81449 ± 0.00063 | 0.96639 |
| 102 | 1.87767 ± 0.00057 | 1.81383 ± 0.00063 | 0.96600 |
| 103 | 1.8775 ± 0.00057 | 1.81303 ± 0.00064 | 0.96566 |
| 104 | 1.87745 ± 0.00045 | 1.81373 ± 0.0006 | 0.96606 |
| 105 | 1.87772 ± 0.00057 | 1.81308 ± 0.00059 | 0.96558 |
| 106 | 1.87845 ± 0.00057 | 1.81339 ± 0.0006 | 0.96536 |
| 107 | 1.87767 ± 0.00046 | 1.81378 ± 0.0006 | 0.96598 |
| 108 | 1.8769 ± 0.00056 | 1.81349 ± 0.00058 | 0.96622 |
| 109 | 1.87847 ± 0.00057 | 1.81191 ± 0.00052 | 0.96457 |
| 110 | 1.87793 ± 0.00057 | 1.81369 ± 0.00062 | 0.96580 |

## `dy13_4f_j_ptj30`, per seed

| seed | LO | NLO | K |
|---|---|---|---|
| 101 | 224.654 ± 0.12 | 307.994 ± 0.64 | 1.37097 |
| 102 | 225.196 ± 0.13 | 308.839 ± 0.64 | 1.37142 |
| 103 | 224.852 ± 0.12 | 308.095 ± 0.59 | 1.37022 |
| 104 | 224.656 ± 0.12 | 307.045 ± 0.62 | 1.36674 |
| 105 | 225.021 ± 0.11 | 308.527 ± 0.62 | 1.37110 |

## `dy13_4f_jj_ptj30`, per seed

| seed | LO | NLO | K |
|---|---|---|---|
| 101 | 77.8163 ± 0.049 | 83.9533 ± 0.52 | 1.07886 |
| 102 | 77.8504 ± 0.049 | 84.8362 ± 0.69 | 1.08973 |
| 103 | 77.8824 ± 0.049 | 83.6681 ± 0.78 | 1.07429 |
| 104 | 77.9029 ± 0.051 | 84.1702 ± 0.55 | 1.08045 |
| 105 | 77.7993 ± 0.049 | 83.3923 ± 0.95 | 1.07189 |

# The budget bias

MINT weights its iterations by one over their error, and an iteration that misses a peak is low *and* quotes a
small error, so the combined total is biased ([traced in the addendum](#addendum-whose-is-the-two-jet-lo-difference)).
Every seed is off the same way, so neither the spread nor χ²/dof shows it. Measured:

| Run | Loose | Tight | Independent value |
|---|---|---|---|
| `dy13_4f_jj` LO | 77.62 ± 0.10 (0.01) | 77.850 ± 0.022 (0.001) | 78.01 ± 0.04, vibegraph's tree level |
| `dy13_4f_j` LO | 224.56 ± 0.16 (0.003) | 224.88 ± 0.11 (0.0007) | 224.80 ± 0.07, vibegraph's tree level |
| `ee500…` NLO | 1.81344 ± 0.00022 (0.0003) | 1.81258 ± 0.00013 (0.0001) | 1.81236 ± 0.00008, a separate Catani–Seymour integral |
| `dy13_4f_j` NLO | 308.10 ± 0.30 (0.003) | 307.94 ± 0.35 (0.001, one seed) | none |

At 0.001 the two-jet LO is still 0.2% (3.9σ) below vibegraph's tree level, so its error of 0.022 is too small by several
times: a LO gate at this row needs a tolerance of about 0.3%. The tight `ee500…` value is two seeds. vibegraph's values are
informal runs of `integrate` on the tree-level process with `drjj = 0.4`, not banked anywhere.

**The `e+ e-` gate.** The gate's five vibegraph seeds (11–15) pass: pulls −0.10 (LO), −1.35 (NLO),
−1.55 (K). Twenty other seeds give NLO 1.81176 ± 0.00035, 4.1σ below the banked 1.81344, or 0.09%.
The separate integral (a throwaway script, which reproduces the inclusive K = 1 + αs/π to 5·10⁻⁶) gives 1.81236, and tighter
aMC@NLO runs give 1.81258, 1.4σ from it and 3.4σ below the banked value. So the disagreement is mostly aMC@NLO's request: vibegraph is 1.7σ below the separate
integral. The gate's tolerance is 0.3%, and it passes either way.

**The two-jet NLO is the exposed number.** It was run at 0.01, where LO is 0.5% low.
Recombining its iterations without the weights gives 83.97 ± 0.37, so no bias is visible at that precision (addendum).
Five seeds at 0.005 would sharpen it; by R0's scaling that is about 62 CPU-hours here. It was not done.

What was checked on two-jet seed 101: all 920 pole checks pass at 1e-5, αs is right and no unstable
phase-space point was left unrescued. Directories that are mirror images under exchange of the beams agree
over the five seeds: χ² 12.1/16 at LO and 26.0/16 at NLO, where two `u u~` pairs are off by 2.6σ and 2.8σ.

# Costs

CPU and wall time per seed on 4 cores, compilation apart.

| Row, order | Seeds | CPU per seed | Wall per seed |
|---|---|---|---|
| `ee500…` LO | 10 | 290 s (176–449) | 75 s |
| `ee500…` NLO | 10 | 639 s (420–650, one seed 1565) | 248 s |
| `dy13_4f_j` LO at 0.0007 | 5 | not separated | 23–67 s |
| `dy13_4f_j` NLO | 5 | 624 s (554–758) | 187 s |
| `dy13_4f_jj` LO at 0.001 | 5 | not separated | 11 min |
| `dy13_4f_jj` NLO | 5 | 5.3 h (4.9–5.6) | 87 min (78–105) |

Generation: 2 min 20 s (`ee500…`), 50 s (one jet), 17 min (two jets, 46 directories), and about 8 min for the first
two-jet compilation. The five two-jet NLO seeds cost 26.4 CPU-hours; R0 estimated 25.

# What a comparing session must reproduce

- **Cards.** vibegraph's side is committed: `validation/nlo/dy13_4f_{j,jj}_nlo_proc_card.dat` and one run
  card for both rows, `validation/nlo/dy13_4f_jets_ptj30_run_card.dat`. Both parse; a run stops at "no one-loop amplitude".
- **Flavours.** Four, in the protons, in the jets and in αs. aMC@NLO's process has `/ b t`, which keeps heavy
  quarks out of the loops. vibegraph refuses `/ b t` on a `[QCD]` line, so its card does not have it, and
  the one-loop amplitude must leave them out itself.
- **Lepton pair.** 60 < m(ll) < 120 GeV. The upper edge is a Fortran cut on aMC@NLO's side (`dy13_4f_{j,jj}_ptj30_cuts.f`),
  because its card has no field for it.
- **Jets.** Anti-kT, R = 0.4, pT > 30 GeV, |η| < 4.5 in *pseudorapidity*, and at least as many jets as
  Born partons. At tree level this equals `drjj = 0.4`.
- **Scales** fixed at 91.188 GeV. αs(M_Z) = 0.11227348553523188 from the PDF set, not the parameter card.
- **The gate is one line**: `gate("dy13_4f_j_ptj30", "dy13_4f_j_nlo_proc_card.dat")`. Two things come with it.
  `MAX_REL = 0.003` is tighter than the two-jet reference (0.38%), so that row needs its own
  tolerance; and `fetch-pdf-4f` must join `validate`'s dependencies and CI.

# Commands

```
VIBEGRAPH_FETCH_CONSENT=1 pixi run fetch-pdf-4f
bash validation/madgraph/gen_nlo_sigma.sh generate <row>   # MadGraph output only
bash validation/madgraph/gen_nlo_sigma.sh run <row>        # seeds; finished ones are read back
bash validation/madgraph/gen_nlo_sigma.sh extract          # writes the banked JSON
```

`VG_NLO_CORES` sets the cores, `VG_NLO_TIMEOUT` and `VG_NLO_GENERATE_TIMEOUT` the limits (8 h a two-jet run, 2 h otherwise).

# Gate

| Command | At | Result |
|---|---|---|
| `pixi run kb-lint` | the last commit | 0 errors, 11 warnings, none from this report |
| the `ee500_jj_ptj100_etaj15` gate (`validate_nlo_amcatnlo two_central`) | `b60227a`, the final JSON | 1 passed |
| `cargo fmt --all --check` | `84516c4` | clean |
| `cargo clippy --workspace --all-targets -- -D warnings`, and on the extended test | `84516c4` | clean |
| `cargo test --locked --workspace --no-fail-fast`, in a worktree without the submodule | `84516c4` | 2983 passed, 0 failed, 38 ignored |
| the same in the full checkout | `84516c4` | 2982 passed, **1 failed** (the intermittent test under Found) |

No Rust changed after `84516c4`; only the generator script, the extractor and the JSON did.

Not run: everything that needs NNPDF23 or the reference-data bundle, which the consent did not cover.

# Decisions, where the brief was silent or I departed from it

- **LO asks for more than the brief's accuracy**: 0.0007 (one jet) and 0.001 (two jets), for the bias above. NLO is
  as the brief says. The JSON records both as `req_acc_FO`.
- **Ten seeds for `ee500…`**, the number the script already had for `e+ e-` rows.
- **The extractor keeps banked rows** that are not in the work area; before, it would have dropped them.
- **MadGraph generation has a time limit** too, not only the runs.
- **Two-jet seeds were committed one by one** as raw records, now removed: the JSON holds them.

# Found

1. aMC@NLO's totals are biased at loose requests (above). The other five banked rows cannot be checked: their logs were not kept.
2. `cli_batch_stop::a_second_signal_takes_the_default_action` is intermittent: it failed in the workspace run and in 1 of
   6 repeats on the loaded machine, 0 of 6 at low priority. This branch does not touch that code. It sends two SIGTERMs
   100 ms apart, so the kernel merging them is a possible cause; that is untested.
3. The NNPDF31 set has no checksum in the manifest. Pinning it needs a download the consent did not cover.
4. R0's estimate of about 104 pb for the two-jet NLO does not hold: it is 84.
5. The container restarted once, during the two-jet compilation, and left empty object files. Anyone
   resuming a MadGraph directory after that should clear the objects first. The cause is unknown.
6. `extract_sigma.py` and `madevent_seeds.sh` read the first field of MadEvent's `results.dat`, the integral of |w|. The signed
   cross section is the tenth. They differ for a PDF set that goes negative: by 0.11% on the two-jet row.
7. One jet, MadEvent's 10 000-event runs read 0.11% below tighter ones (224.62 ± 0.08 against 224.88 ± 0.06). This is evidence for
   `llj-family-reads-high-vs-seed-records`, at another PDF set, other cuts and another MadGraph version than that item's.

# Addendum: whose is the two-jet LO difference?

**It is aMC@NLO's.** vibegraph read 0.2% to 0.3% above the banked two-jet LO, 77.850 ± 0.022 pb. MadEvent agrees
with vibegraph, and so does aMC@NLO when its own iterations are averaged without MINT's weights. Two-jet LO, in pb:

| Source | Seeds | σ |
|---|---|---|
| aMC@NLO, banked | 5 | 77.850 ± 0.022 |
| aMC@NLO, the same iterations averaged by points | 5 | 77.963 ± 0.027 |
| MadEvent, signed | 6 | 77.980 ± 0.024 |
| vibegraph, sum of 28 class runs | 5 | 78.011 ± 0.026 |
| vibegraph, one card (informal, above) | 8 | 78.01 ± 0.04 |
| vibegraph, K4's sector run (as the manager quoted it) | 4 | 78.070 ± 0.037 |

What remains between vibegraph and MadEvent is 0.04 ± 0.05% (my runs), or 0.06 ± 0.04% with K4's. A difference below 0.1% is not excluded.
Step 4 (fixed phase-space points) was therefore not needed, and was not done.

## The mechanism

`combine_iterations` in MINT (`mint_module.f90`) averages iterations with weights 1/error, and a run may also stop once its
error is small enough. Low iterations quote small errors, so both favour them. aMC@NLO keeps
every iteration in `alllogs_*.html`. Applying MINT's weights to those reproduces every banked seed to 2·10⁻⁴
(the logs print four digits); weighting by the number of points instead gives:

| Row | Banked | By points | Change (%) |
|---|---|---|---|
| `dy13_4f_jj_ptj30` LO | 77.850 | 77.963 ± 0.027 | +0.14 |
| `dy13_4f_jj_ptj30` NLO | 84.00 | 83.97 ± 0.37 | -0.04 |
| `dy13_4f_j_ptj30` LO | 224.88 | 224.93 ± 0.094 | +0.02 |
| `dy13_4f_j_ptj30` NLO | 308.10 | 308.13 ± 0.39 | +0.01 |
| `ee500_jj_ptj100_etaj15` LO | 1.87773 | 1.87781 ± 0.00017 | +0.00 |
| `ee500_jj_ptj100_etaj15` NLO | 1.81344 | 1.81263 ± 0.00023 | -0.04 |

The `ee500…` NLO moves the other way, onto the separate Catani–Seymour integral (1.81236 ± 0.00008). Its
weights have both signs, so a low iteration there is a missed negative region; that reading is a guess. The NLO of the Drell–Yan rows does not move beyond its error.

Per seed, by points:

| Row, order | 101 | 102 | 103 | 104 | 105 |
|---|---|---|---|---|---|
| `dy13_4f_jj_ptj30` LO | 77.906 | 77.956 | 78.018 | 78.006 | 77.929 |
| `dy13_4f_jj_ptj30` NLO | 83.69 | 84.67 | 83.55 | 84.45 | 83.48 |
| `dy13_4f_j_ptj30` LO | 224.69 | 225.15 | 224.93 | 224.74 | 225.12 |
| `dy13_4f_j_ptj30` NLO | 308.00 | 309.19 | 308.70 | 306.93 | 307.84 |

## Per class (step 1)

The subprocess sets are the same. aMC@NLO's 46 directories hold 116 subprocesses (ordered initial state, final state),
read from `born_leshouche.inc`; vibegraph's `enumerate` gives 116 with its beam mirrors, and the multisets are
equal. Directories that are beam mirrors are joined, which leaves 28 classes. vibegraph ran each class as its own card, five seeds of 8 × 10⁶ points.

| Class group | Subprocesses | aMC@NLO, banked | By points | MadEvent | vibegraph | Banked / vibegraph − 1 (%) |
|---|---|---|---|---|---|---|
| q g | 16 | 57.179 | 57.248 ± 0.027 | 57.219 ± 0.017 | 57.235 ± 0.017 | −0.10 |
| four quarks | 88 | 13.142 | 13.183 ± 0.013 | 13.205 ± 0.009 | 13.219 ± 0.004 | −0.58 |
| g g | 4 | 3.820 | 3.821 ± 0.005 | 3.825 ± 0.002 | 3.826 ± 0.001 | −0.14 |
| q q̄ → g g | 8 | 3.709 | 3.711 ± 0.004 | 3.7313 ± 0.0007 | 3.7322 ± 0.0010 | −0.63 |

The difference is not uniform, so it is no common factor (coupling, flux, cut). MadEvent and vibegraph agree in every group.

q q̄ → g g stays 0.56 ± 0.11% low even by points. To test that, its four directories were run alone with fixed points (`req_acc_FO = -1`,
6 × 300 000 a channel, no stopping rule), 16 seeds: **3.7311 ± 0.0016** by points, against vibegraph's 3.7322 ± 0.0010; MINT's own combination
of the same runs gives 3.7277 ± 0.0011. So that remainder was the run's budget too. Within those runs the first iteration after the grids is low
(3.713 ± 0.004 against about 3.735 for the other five); why is not known.

All 28 classes, in pb:

| Class | Subprocesses | aMC@NLO, banked | by points | vibegraph | banked/vg − 1 (%) | by points/vg − 1 (%) | pull |
|---|---|---|---|---|---|---|---|
| `gu_uemepg` | 4 | 23.778 | 23.811 ± 0.018 | 23.813 ± 0.015 | -0.15 | -0.01 ± 0.10 | -0.1 |
| `dg_demepg` | 4 | 18.657 | 18.672 ± 0.019 | 18.656 ± 0.008 | +0.01 | +0.09 ± 0.11 | +0.8 |
| `dxg_dxemepg` | 4 | 8.7795 | 8.7903 ± 0.0067 | 8.791 ± 0.0035 | -0.13 | -0.01 ± 0.09 | -0.1 |
| `gux_uxemepg` | 4 | 5.9647 | 5.9738 ± 0.0063 | 5.9743 ± 0.0029 | -0.16 | -0.01 ± 0.12 | -0.1 |
| `du_duemep` | 8 | 3.185 | 3.1962 ± 0.0083 | 3.2099 ± 0.0029 | -0.78 | -0.43 ± 0.27 | -1.6 |
| `gg_emddxep` | 2 | 2.1159 | 2.1161 ± 0.0037 | 2.1178 ± 0.00063 | -0.09 | -0.08 ± 0.18 | -0.5 |
| `uux_emepgg` | 4 | 1.9339 | 1.936 ± 0.0029 | 1.9463 ± 0.00079 | -0.64 | -0.53 ± 0.16 | -3.4 |
| `dxu_dxuemep` | 8 | 1.7952 | 1.8008 ± 0.004 | 1.8064 ± 0.0012 | -0.62 | -0.31 ± 0.23 | -1.3 |
| `ddx_emepgg` | 4 | 1.7748 | 1.7752 ± 0.0027 | 1.7858 ± 0.00069 | -0.62 | -0.59 ± 0.16 | -3.7 |
| `gg_emuuxep` | 2 | 1.7044 | 1.7053 ± 0.0029 | 1.7078 ± 0.00054 | -0.20 | -0.14 ± 0.17 | -0.8 |
| `uu_uuemep` | 2 | 1.232 | 1.2336 ± 0.0051 | 1.2395 ± 0.00093 | -0.61 | -0.47 ± 0.42 | -1.1 |
| `dux_duxemep` | 8 | 0.99358 | 0.99781 ± 0.0033 | 0.99688 ± 0.00048 | -0.33 | +0.09 ± 0.33 | +0.3 |
| `uux_uuxemep` | 4 | 0.96852 | 0.97312 ± 0.0025 | 0.9758 ± 0.00062 | -0.75 | -0.27 ± 0.26 | -1.1 |
| `ddx_ddxemep` | 4 | 0.86952 | 0.87253 ± 0.0027 | 0.87313 ± 0.00043 | -0.41 | -0.07 ± 0.32 | -0.2 |
| `dd_ddemep` | 2 | 0.63088 | 0.63285 ± 0.0021 | 0.63423 ± 0.00034 | -0.53 | -0.22 ± 0.33 | -0.7 |
| `dsx_dsxemep` | 4 | 0.5969 | 0.60054 ± 0.0022 | 0.599 ± 0.00028 | -0.35 | +0.26 ± 0.38 | +0.7 |
| `ucx_ucxemep` | 4 | 0.55594 | 0.5583 ± 0.0016 | 0.56096 ± 0.00039 | -0.89 | -0.47 ± 0.29 | -1.7 |
| `dxux_dxuxemep` | 8 | 0.52272 | 0.52298 ± 0.0018 | 0.52303 ± 0.00022 | -0.06 | -0.01 ± 0.36 | -0.0 |
| `uc_ucemep` | 2 | 0.44222 | 0.44381 ± 0.0016 | 0.44465 ± 0.00029 | -0.55 | -0.19 ± 0.36 | -0.5 |
| `ds_dsemep` | 2 | 0.39344 | 0.3936 ± 0.0018 | 0.39511 ± 0.00019 | -0.42 | -0.38 ± 0.46 | -0.8 |
| `uux_emddxep` | 8 | 0.19018 | 0.19028 ± 0.00042 | 0.18983 ± 0.00014 | +0.18 | +0.24 ± 0.23 | +1.0 |
| `ddx_emuuxep` | 8 | 0.16875 | 0.16882 ± 0.00031 | 0.16889 ± 9.2e-05 | -0.08 | -0.04 ± 0.19 | -0.2 |
| `dxdx_dxdxemep` | 2 | 0.14097 | 0.14124 ± 0.00057 | 0.14199 ± 6.4e-05 | -0.72 | -0.53 ± 0.41 | -1.3 |
| `dxsx_dxsxemep` | 2 | 0.12874 | 0.12869 ± 0.00068 | 0.13027 ± 5.8e-05 | -1.17 | -1.21 ± 0.53 | -2.3 |
| `uux_emccxep` | 4 | 0.087944 | 0.087953 ± 0.00015 | 0.088196 ± 0.00011 | -0.29 | -0.28 ± 0.22 | -1.3 |
| `uxux_uxuxemep` | 2 | 0.08524 | 0.085349 ± 0.00042 | 0.086124 ± 3.9e-05 | -1.03 | -0.90 ± 0.49 | -1.8 |
| `ddx_emssxep` | 4 | 0.081598 | 0.081614 ± 0.00013 | 0.081641 ± 5.5e-05 | -0.05 | -0.03 ± 0.18 | -0.2 |
| `uxcx_uxcxemep` | 2 | 0.072546 | 0.072608 ± 0.00041 | 0.073339 ± 3.5e-05 | -1.08 | -1.00 ± 0.56 | -1.8 |

## MadEvent (step 2)

The pinned 3.7.1, `p p > e+ e- j j QCD=2 QED=2`, aMC@NLO's parameter card, `survey` then `refine 0.002`, six seeds.
Lines of MadEvent's default run card that were changed:

| Setting | Value | In aMC@NLO's card |
|---|---|---|
| `pdlabel`, `lhaid` | `lhapdf`, 260400 | the same |
| `fixed_ren_scale`, `fixed_fac_scale` | `True` | the same |
| `scale`, `dsqrt_q2fact1`, `dsqrt_q2fact2` | 91.188 | `muR_ref_fixed`, `muF_ref_fixed` |
| `ptj`, `etaj` | 30, 4.5 | the same, on jets |
| `drjj` | 0.4 | `jetalgo = -1`, `jetradius = 0.4` |
| `mmll`, `mmllmax` | 60, 120 | `mll_sf`, and `custom_fcts` for the upper edge |
| `ptl`, `drll`, `drjl` | 0 | `ptl`, `drll`: 0; no `drjl` |
| `etal` | -1 | the same |
| `maxjetflavor` | 4 | set by the process |
| `use_syst` | `False` | `reweight_scale`, `reweight_PDF`: `False` |

**MadEvent's first column is the wrong one for this PDF set.** `results.dat` starts with the integral of |w|, and the signed
cross section is the tenth number. NNPDF30 NLO goes negative in places, so they differ: 78.062 against 77.980 here (0.11%), and 225.01 against 224.88 with one jet. `extract_sigma.py` and `madevent_seeds.sh` read the first
column. For a positive set that is harmless; a reference with an NLO set must read the tenth.

## What this says about `llj-family-reads-high-vs-seed-records`

One jet, this card, signed MadEvent in pb:

| Source | Seeds | σ |
|---|---|---|
| MadEvent, `generate_events` with 10 000 events, as the seed records are made | 40 | 224.62 ± 0.08 |
| MadEvent, `refine 0.0007` | 6 | 224.88 ± 0.06 |
| aMC@NLO LO, by points | 5 | 224.93 ± 0.09 |
| vibegraph (informal) | 5 | 224.80 ± 0.07 |

With a real budget all three codes agree. MadEvent's 10 000-event runs are low by 0.11% (2.6σ by quoted errors, 4.1σ by seed spread), and its
`sample_result` also weights iterations by relative error. So part of that item's +0.2% is likely the
reference's budget. It does not prove the item: this is another PDF set, other cuts and another MadGraph version than the records, and 0.11% is
about half of 0.2%. The test is the item's own card: a few seeds of `refine 0.0005` against the records. That needs NNPDF23, which I may not fetch.

## Step 3, and the two-jet NLO

The ladder step at 0.0003 was not run. The recombination and the fixed-point runs separate the bias from the statistics, which a
smaller request would not. 77.85 is not converged: the same logs give 77.96.

- The by-points numbers are banked and the gates read them; see [below](#the-by-points-numbers-banked-and-gated).
- For the two-jet NLO the 62 CPU-hours at 0.005 would now buy statistics, not remove a known bias. I would not spend them unless a gate needs better than 0.4%.

## Costs

vibegraph's classes: about 40 min wall for five seeds of 28. MadEvent two jets: about 8 min wall a seed. Fixed-point q q̄ → g g: 90 s a seed. Whole-process
fixed-point runs: 11.5 min each (two, by points 77.92 ± 0.09). One-jet MadEvent: 20 s (10 000 events) and about 85 s (tight).

Two failures were caught and their output discarded. MadGraph's parallel `make` raced on `libmodel.a` when a parameter card was copied again, and the runs after it read back
the previous `results.dat` with exit status 0. Building serially first, and requiring a fresh `results.dat`, fixed it.

## The by-points numbers, banked and gated

Each of the three rows now has `by_points` beside aMC@NLO's own numbers, which are unchanged: LO, NLO and K, the seeds, and every directory.
`gate_reads` names the reading a gate compares with. It is `by_points` for these three rows, and `amcatnlo` for the five older rows,
whose logs were not kept. `extract_nlo_sigma.py` writes both, and stops if MINT's weights applied to
the logged iterations do not give the banked total to 2·10⁻⁴.

| Row | LO | NLO | K |
|---|---|---|---|
| `ee500_jj_ptj100_etaj15` | 1.87781 ± 0.00017 | 1.81263 ± 0.00023 | 0.96529 ± 0.00015 |
| `dy13_4f_j_ptj30` | 224.93 ± 0.09 | 308.13 ± 0.39 | 1.3699 ± 0.0018 |
| `dy13_4f_jj_ptj30` | 77.963 ± 0.027 | 83.97 ± 0.37 | 1.0770 ± 0.0048 |

**J1's row passes against the new numbers**, and closer: pulls −0.28 (LO), −0.03 (NLO), +0.19 (K), from −0.10, −1.35 and −1.55. vibegraph's
twenty other seeds read −2.25σ (LO), −2.09σ (NLO) and −0.80σ (K), from −1.97, −4.08 and −3.18. K agrees with the separate integral's 0.96528 ± 0.00004.
The two other `e+ e-` rows were run again through the changed reader and pass.

Limits: the points of an iteration are the number per pass, as printed. MINT repeats the pass until enough points are non-zero, which the
logs do not say, so the relative weights within a doubling step are approximate. Where a step had a fixed number of points they are equal.

## The formal jet gate

`pixi run validate-nlo-jets` on the sprint tip `2dbbbe0`, unedited: seeds 11 to 15, the test's own budgets, `gate_reads` = by points for both rows.
Four cores, detached, one command. A watcher kept each seed's `nlo.json`, which the test deletes and which holds the error of K.

**Verdict: both tests pass.** `test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out; finished in 13146.73s`, exit code 0.
The whole command took 3 h 39 min wall and 13.7 CPU-hours.

**This overlaps with the manager's earlier run** (the fixed-order table of the log), whose seeds are also 11 to 15 at these budgets, so the two must not
be combined. One jet is a reproduction: the means agree to every digit given, and so does the number of one-loop points, 229 417. With two jets
seeds 11 and 12 agree to the digits logged. The other three do not: the log has LO 78.080 and 78.091 and NLO 84.86 and 84.13 for its third and fourth seed,
and no seed here reads that. I did not look for the cause (the code between the two runs changed, or those were other seeds).

### One jet, `dy13_4f_j_ptj30`: all readings inside the limits

8 × 2 000 000 points a seed.

| Seed | LO (pb) | NLO (pb) | K | One-loop points | Without a value |
|---|---|---|---|---|---|
| 11 | 224.877 ± 0.132 | 309.004 ± 0.535 | 1.37411 ± 0.00232 | 45 660 | 0 |
| 12 | 225.029 ± 0.125 | 307.890 ± 0.493 | 1.36822 ± 0.00213 | 45 621 | 0 |
| 13 | 224.783 ± 0.128 | 308.486 ± 0.531 | 1.37238 ± 0.00230 | 46 158 | 0 |
| 14 | 224.835 ± 0.126 | 308.382 ± 0.516 | 1.37159 ± 0.00224 | 46 171 | 0 |
| 15 | 224.896 ± 0.137 | 309.269 ± 0.827 | 1.37517 ± 0.00363 | 45 807 | 0 |

| | Mean | Quoted | Spread | χ²/dof | Reference | Pull | Relative |
|---|---|---|---|---|---|---|---|
| LO | 224.884 ± 0.058 | 0.058 | 0.041 | 0.53 | 224.926 ± 0.094 | −0.38 | −0.02% |
| NLO | 308.61 ± 0.27 | 0.265 | 0.243 | 0.89 | 308.13 ± 0.39 | +1.01 | +0.15% |
| K | 1.3723 ± 0.0012 | 0.00116 | 0.00120 | 1.25 | 1.3699 ± 0.0018 | +1.09 | +0.17% |

Limits: pull 3, relative 0.3%, error 0.15%, χ²/dof 5. About 10.5 min wall and 0.67 CPU-hours.

### Two jets, `dy13_4f_jj_ptj30`: all readings inside the limits

8 × 6 000 000 points a seed.

| Seed | LO (pb) | NLO (pb) | K | One-loop points | Without a value |
|---|---|---|---|---|---|
| 11 | 78.022 ± 0.073 | 84.338 ± 0.394 | 1.08095 ± 0.00500 | 57 656 | 85 |
| 12 | 78.087 ± 0.078 | 84.919 ± 0.548 | 1.08749 ± 0.00697 | 57 604 | 65 |
| 13 | 78.057 ± 0.069 | 84.315 ± 0.506 | 1.08017 ± 0.00648 | 56 955 | 83 |
| 14 | 78.103 ± 0.073 | 84.465 ± 0.515 | 1.08146 ± 0.00657 | 57 185 | 61 |
| 15 | 77.981 ± 0.068 | 84.615 ± 0.468 | 1.08507 ± 0.00597 | 56 551 | 61 |

| | Mean | Quoted | Spread | χ²/dof | Reference | Pull | Relative |
|---|---|---|---|---|---|---|---|
| LO | 78.050 ± 0.032 | 0.032 | 0.022 | 0.48 | 77.963 ± 0.027 | +2.06 | +0.11% |
| NLO | 84.53 ± 0.22 | 0.219 | 0.111 | 0.24 | 83.97 ± 0.37 | +1.30 | +0.67% |
| K | 1.0830 ± 0.0028 | 0.00279 | 0.00140 | 0.24 | 1.0770 ± 0.0048 | +1.08 | +0.56% |

Limits: pull 3, relative 3%, error 1%, χ²/dof 5. About 3 h 29 min wall and 13.1 CPU-hours. 355 of 285 951 one-loop points had no value (0.12%).

What the pass does not say:

- **The LO is still 2σ high.** It is 2.5σ above vibegraph's ordinary tree level as the manager quotes it (77.949 ± 0.023), and 0.9σ above my sum
  over classes (78.011 ± 0.026). The gate does not close K4's question about the Born part of the sector run.
- **Against aMC@NLO's own LO, 77.850 ± 0.022, the row would fail** with a pull of +5.1. It passes because the reference is the by-points reading.
- **The NLO reference is good to 0.44%.** The row tests the 8% correction, not effects of a few per mille.

### The two-jet row by class of Born

The `by_born` records of the same five seeds (`R6-jj-seed11.json` to `R6-jj-seed15.json` beside this report), read with K4's `compare_by_directory.py` (`574f98e6`) against the by-points directories. pb:

| Class | LO | Reference | Pull | NLO | Reference | Pull | NLO − LO | Reference |
|---|---|---|---|---|---|---|---|---|
| g g → q q̄ | 3.825 ± 0.010 | 3.821 ± 0.005 | +0.37 | 5.423 ± 0.032 | 5.438 ± 0.028 | −0.36 | +1.598 | +1.617 |
| q g | 57.247 ± 0.024 | 57.248 ± 0.027 | −0.02 | 63.05 ± 0.19 | 62.20 ± 0.35 | +2.12 | +5.80 | +4.95 |
| four quarks, one flavour | 3.969 ± 0.013 | 3.939 ± 0.007 | +1.99 | 3.200 ± 0.043 | 3.258 ± 0.038 | −1.02 | −0.77 | −0.68 |
| four quarks, two flavours | 9.258 ± 0.013 | 9.244 ± 0.008 | +0.86 | 8.558 ± 0.065 | 8.708 ± 0.115 | −1.14 | −0.70 | −0.54 |
| q q̄ → g g | 3.751 ± 0.012 | 3.711 ± 0.004 | +3.20 | 4.300 ± 0.069 | 4.365 ± 0.031 | −0.85 | +0.55 | +0.65 |

No directory is beyond 2.5σ, at LO or NLO. The pulls of the 46 have χ² 47.9 (LO) and 45.7 (NLO).

- **The NLO excess sits in q g**: +0.85 ± 0.40 pb (+1.4%, 2.1σ). The other four classes are all low and sum to −0.29 ± 0.17 pb. Opposite signs are
  what an unlike split of the real emission among Borns would give, so this does not say that q g is wrong.
- **The q q̄ → g g pull at LO is half the reference's.** The reference of that class is 0.56% low from its run's budget (the
  class table of the addendum); against vibegraph's tree level of the class, 3.7322 ± 0.0010, the sector run is 1.6σ high.

## aMC@NLO's q g at NLO, sharpened

Asked by the manager: does the q g reference move towards vibegraph, or stay at 62.20 and sharpen? **It moved up by 0.6 pb, 1.3σ, and vibegraph's excess is
no longer significant.** The target of 0.12 pb was not reached: 2.5 hours ended first, at 0.30.

**Method.** The `madevent_mintFO` executable of the banked runs with the same cards and cuts, in a copy outside the banked work area, and new seeds. Every job
is 4 iterations of 294 912 points on a frozen grid with no stopping rule, and all are averaged by points. Three things differ from the banked runs. The jobs were
started directly, so that channel G2, which carries the error, got most of the points. The grids of G2 in `gu` and `ug` were trained for 6 iterations instead of 4 or 5.
The other grids are those of the banked seed 105, so they are shared, but no points are. 81 jobs, 95 million points, 9.5 CPU-hours. Errors are the larger of
quoted and spread. The iterations are in `R6-qg-nlo-iterations.json` beside this report. `amcatnlo_sigma_reference.json` is unchanged.

| Directory | Banked (pb) | New (pb) | New − banked | vibegraph (pb) |
|---|---|---|---|---|
| `P0_gu_uemepg` | 12.882 ± 0.253 | 12.990 ± 0.179 | +0.3σ | 13.231 ± 0.096 |
| `P0_ug_uemepg` | 13.075 ± 0.108 | 13.271 ± 0.133 | +1.1σ | 13.288 ± 0.070 |
| `P0_gd_demepg` | 10.118 ± 0.085 | 10.352 ± 0.157 | +1.3σ | 10.351 ± 0.096 |
| `P0_dg_demepg` | 10.136 ± 0.146 | 10.254 ± 0.079 | +0.7σ | 10.213 ± 0.054 |
| `P0_gux_uxemepg` | 3.274 ± 0.099 | 3.222 ± 0.050 | −0.5σ | 3.176 ± 0.087 |
| `P0_uxg_uxemepg` | 3.213 ± 0.056 | 3.222 ± 0.034 | +0.1σ | 3.236 ± 0.055 |
| `P0_gdx_dxemepg` | 4.775 ± 0.061 | 4.753 ± 0.048 | −0.3σ | 4.795 ± 0.064 |
| `P0_dxg_dxemepg` | 4.727 ± 0.061 | 4.725 ± 0.057 | −0.0σ | 4.761 ± 0.038 |
| **q g** | **62.20 ± 0.35** | **62.79 ± 0.30** | **+1.3σ** | **63.05 ± 0.19** |

vibegraph's q g is 0.26 pb above the new value alone (+0.7σ) and 0.50 ± 0.30 pb above both together, 62.55 ± 0.23 (+1.7σ). With that q g the
two-jet reference would be 84.32 ± 0.26, and the gate's 84.53 ± 0.22 would be 0.6σ above it.

**Rare large weights decide this class.** Of the iterations whose error is above 2.5 times their channel's median, 14 lie above the median value and 3 below.
Leaving them out gives 62.34, and weighting by one over the error 62.36, against 62.79. So a run without such a weight reads about 0.4 pb low and quotes
a small error. That is the direction of the banked value, and it means that 62.20 ± 0.35 understates its own uncertainty. The same holds for 62.79 ± 0.30 to some degree.

This does not exclude a real excess of 1%. Reaching 0.12 pb on the combination would take about 40 more CPU-hours by the usual scaling, and vibegraph's own 0.19 pb would then dominate.
