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

They are in `validation/nlo/amcatnlo_sigma_reference.json`, which the gates read.
The `e+ e-` row is gated and passes. The other two have no vibegraph number yet.

**Read the errors as lower bounds.** aMC@NLO's totals move with the accuracy asked for, by more than
the quoted error or the seed spread shows; see [the budget bias](#the-budget-bias).
The one-jet and two-jet LO runs therefore ask for more accuracy than the brief said.
The two-jet NLO was not repeated at a tighter request, and could be off by about half a
percent beyond its error.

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

MINT adapts its grids on the points it integrates, and a coarse grid can bias the total: low at LO, high in the `e+ e-` NLO.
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

The explanation in the first sentence is an inference from how the totals move, not something traced in MINT's code.

**The `e+ e-` gate.** The gate's five vibegraph seeds (11–15) pass: pulls −0.10 (LO), −1.35 (NLO),
−1.55 (K). Twenty other seeds give NLO 1.81176 ± 0.00035, 4.1σ below the banked 1.81344, or 0.09%.
The separate integral (a throwaway script, which reproduces the inclusive K = 1 + αs/π to 5·10⁻⁶) gives 1.81236, and tighter
aMC@NLO runs give 1.81258, 1.4σ from it and 3.4σ below the banked value. So the disagreement is mostly aMC@NLO's request: vibegraph is 1.7σ below the separate
integral. The gate's tolerance is 0.3%, and it passes either way.

**The two-jet NLO is the exposed number.** It was run at 0.01, where LO is 0.5% low.
Five seeds at 0.005 would test it; by R0's scaling that is about 62 CPU-hours here. It was not done.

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

1. aMC@NLO's totals are biased at loose requests (above). The other banked rows were not checked for it.
2. `cli_batch_stop::a_second_signal_takes_the_default_action` is intermittent: it failed in the workspace run and in 1 of
   6 repeats on the loaded machine, 0 of 6 at low priority. This branch does not touch that code. It sends two SIGTERMs
   100 ms apart, so the kernel merging them is a possible cause; that is untested.
3. The NNPDF31 set has no checksum in the manifest. Pinning it needs a download the consent did not cover.
4. R0's estimate of about 104 pb for the two-jet NLO does not hold: it is 84.
5. The container restarted once, during the two-jet compilation, and left empty object files. Anyone
   resuming a MadGraph directory after that should clear the objects first. The cause is unknown.
