---
type: Session Report
title: "M1 report: aMC@NLO and MadLoop references"
description: "Five aMC@NLO fixed-order rows with seed sweeps and seven MadLoop processes, banked; every row agrees with a closed form within 1.4σ and MadLoop's prefactor is the design's own."
status: draft
tags: [nlo, madgraph, amcatnlo, madloop, reference, report, sprint-nlo-fixed-order]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: brief, resource: "M1.md", title: "M1 brief"}
  - {id: commits, resource: "https://github.com/nsmith-/vibegraph/tree/nlo/M1", title: "branch nlo/M1: a00de35 generators, cards and MadLoop points; dc17e02 the five rows"}
---
Worktree `/home/user/wt/nlo-M1`, branch `nlo/M1`, forked at `acd63e6`. No Rust
file changed.

| What | Where |
|---|---|
| Rows | `validation/nlo/amcatnlo_sigma_reference.json` |
| MadLoop points | `validation/nlo/madloop_poles.json` |
| aMC@NLO cards that ran | `validation/nlo/amcatnlo/<row>_run_card.dat`, `<row>_cuts.f`, `param_card.dat` |
| vibegraph cards | `validation/nlo/<row>_run_card.dat`, `ee_jj_proc_card.dat`, `wp13_enu_proc_card.dat` |
| Generators | `validation/madgraph/gen_nlo_sigma.sh`, `extract_nlo_sigma.py`, `gen_madloop_poles.py`, `scripts/nlo_*.mg5` |

## Rows

`μR = μF = 91.188` GeV everywhere, pb. "Quoted" is aMC@NLO's per-seed errors in
quadrature over the number of seeds; "spread" is the standard error from the
seeds' scatter. Neither order's mean is weighted.

| Row | Seeds | Order | σ | Quoted | Spread | χ²/dof | Closed form | Pull |
|---|---|---|---|---|---|---|---|---|
| `ee91_jj` | 20 | LO | 32970.2 | 1.7 | 1.9 | 1.21 | 32970.89 | −0.4 |
| | | NLO | 34205.6 | 2.2 | 2.8 | 1.60 | 34209.30 | −1.3 |
| `ee500_jj` | 10 | LO | 2.17230 | 0.00014 | 0.00012 | 0.70 | 2.172435 | −0.9 |
| | | NLO | 2.25419 | 0.00023 | 0.00017 | 0.55 | 2.254033 | +0.7 |
| `dy13_m60_120_mu_mz` | 10 | LO | 1455.83 | 0.13 | 0.17 | 1.59 | 1455.609 | +1.4 |
| | | NLO | 1652.04 | 0.23 | 0.44 | **3.67** | 1652.045 | 0.0 |
| `dy13_m200_400_mu_mz` | 5 | LO | 1.88520 | 0.00033 | 0.00041 | 1.45 | 1.885218 | 0.0 |
| | | NLO | 2.37879 | 0.00046 | 0.00054 | 1.51 | 2.378272 | +1.0 |
| `wp13_mlnu50` | 5 | LO | 9369.7 | 1.8 | 2.7 | 2.36 | 9371.64 | −0.7 |
| | | NLO | 10443.9 | 3.0 | 1.5 | 0.24 | 10447.2 | −1.1 |

Pulls use the larger of the two errors.

| Row | K = σ_NLO/σ_LO | Closed form | `αs` used |
|---|---|---|---|
| `ee91_jj` | 1.03747 ± 0.00010 | 1.037561 (`1 + αs/π`) | 0.118000446 |
| `ee500_jj` | 1.03770 ± 0.00013 | 1.037561 | 0.118000446 |
| `dy13_m60_120_mu_mz` | 1.13477 ± 0.00033 | 1.134951 | 0.130002711 |
| `dy13_m200_400_mu_mz` | 1.26182 ± 0.00040 | 1.261537 | 0.130002711 |
| `wp13_mlnu50` | 1.11465 ± 0.00046 | 1.114767 | 0.130002711 |

The closed forms: O1's committed reference for Drell–Yan; for `e+ e-` the tree
formula with the card's inputs, times `1 + αs/π`; for the W, O1's coefficient
functions and quadrature with a W Born and the `u d~`, `c s~` luminosities. The
last two are throwaway scripts of mine and are not committed.

**Read the seed spread, not the quoted error.** aMC@NLO understates its NLO error
at the Z peak: χ²/dof is 3.67 over nine degrees of freedom for Drell–Yan, and
2.71 over nineteen for the `u u~` directory of `ee91_jj` (its five-seed value was
9.6). The means are nevertheless right. The JSON holds both errors, and
`k_factor_error` takes the larger. I extended the seed lists after seeing the
five-seed scatter: the first five alone gave LO pulls of −2.2 (`ee91_jj`) and
+2.3 (`dy13_m60_120_mu_mz`) and an NLO χ²/dof of 2.47 and 2.80. All seeds are
kept.

## The inclusive e+ e- setting

`ptj = 0` in the aMC@NLO run card. In `Template/NLO/SubProcesses/cuts.f` the whole
of `passcuts_jets`, FastJet clustering and the `njet ≥ nQCD − 1` requirement
included, sits under `if (ptj.gt.0d0 .and. nQCD.gt.1)`, so zero removes the jet
requirement rather than loosening it. It integrates without trouble, MadGraph's
pole check passes, and `K` meets `1 + αs/π` at both energies: the correction itself
to 0.3 % at the Z.

## Parameters

`loop_sm` with its **default** restriction. `loop_sm-no_b_mass` was not used,
because O1's flavours are u, d, s, c. MadGraph's generation log:

```text
Defined multiparticle p = g u c d s u~ c~ d~ s~
Defined multiparticle j = g u c d s u~ c~ d~ s~
```

So there is no b-initiated or b-final channel (`g b` needs a massless b) and no
photon-initiated one (`[QCD]` perturbs in QCD only, and `a` is not in `p`).

`param_card.dat` is the model's own, unedited, and one file for every row.
Against vibegraph's `sm` defaults (`models/sm/restrict_default.dat`): `1/α =
132.507`, `G_F = 1.16639e-5`, `M_Z = 91.188`, `Γ_Z = 2.441404`, `Γ_W = 2.0476`,
`M_W = 80.419` (derived), `m_b = 4.7`, `m_t = 173`, unit CKM matrix. **There is no
difference**; the only extra is the block holding the loop model's `MU_R`.
Vibegraph needs no parameter card for the comparison.

`αs`: proton rows use the set's, log line `New value of alpha_s from PDF lhapdf :
0.13000271085472234`, as O1 has. The `e+ e-` rows use the parameter card's 0.118 at
`M_Z` with two-loop running, whose Newton iteration returns 0.11800044614252592 at
`M_Z` itself (`alpha_s value used for the virtuals is`). Vibegraph's
`RunningAlphaS` ports the same iteration, so it should return this number and not
0.118.

## Card correspondence

| aMC@NLO | vibegraph |
|---|---|
| `muR_ref_fixed`, `muF_ref_fixed` | `scale`, `dsqrt_q2fact1`, `dsqrt_q2fact2` |
| `fixed_ren_scale`, `fixed_fac_scale` | the same |
| `mll_sf` | `mmll` |
| `custom_fcts` → `<row>_cuts.f`, upper edge | `mmllmax` |
| `custom_fcts` → `wp13_mlnu50_cuts.f` | `mmnl` |
| `ptj = 0`, `etaj = -1` | `ptj = 0`, `etaj = -1`, `drjj = 0`, `mmjj = 0` |
| `req_acc_FO` | `--target-rel` |

The run card names seed 101; a later seed replaces its `iseed` only.
`req_acc_FO` is 3e-4 (`e+ e-`), 4e-4 (Drell–Yan at the Z), 5e-4 (the other two).

## Loop reduction

Ninja and COLLIER are off (`set ninja None`, `set collier None`); CutTools and
IREGI, which the pinned tree carries, do the work. With them a process generates in
about 6 s, and generation, compilation and one LO and one NLO seed of `ee91_jj` at
`req_acc_FO = 1e-3` took 72 s in all, with no download. Virtuals are under 2 % of
the integration time (`Time spent in Virtuals : 3.79E-02` of `Total : 2.79`). I did
not time the same run with Ninja: at 2 % there is nothing left to gain.

## MadLoop

One line: **MadLoop's numbers are already in the design's convention** — CDR, factor
`(αs/2π)(4π)^ε/Γ(1−ε)`, `μR` inside the coefficients — so no conversion is applied.

- `check_sa` prints `finite/(born*ao2pi)`, `1eps/(born*ao2pi)`, `2eps/(born*ao2pi)`.
  Those are `finite`, `single_pole`, `double_pole` in the JSON: ratios to the Born,
  in which averages cancel. Multiply by `born_summed` for `2 Re⟨M₀|M₁⟩` summed over
  colour and helicity.
- They are UV-renormalised, with MS-bar `αs` for four light flavours and massive b
  and t loops decoupled. **For a Born with `αs^n` compare the poles with `−I⊗B` as
  they are.**
- `born_summed = born_averaged × average_and_symmetry_factor`; the factors are
  MadLoop's own `IDEN` (4, 36, 36, 36, 72, 96, 512).
- `check_sa` sets `μR = √s` and draws its own momenta. The generator rewrites both
  lines, so `μR` is 91.188 or 350 GeV at `√s` = 200 and 640 GeV: two points and two
  scales for each of the seven processes. The first few calls of a fresh process
  return no accuracy estimate (return code 130), so the driver evaluates 12 times
  and reports the last.

`e+ e- > u u~`, `√s = 200`, `μR = 91.188`, against
`C_F(−2, −3−2L, −8+π²−3L−L²)`:

```text
e+ e- > u u~ 200.0 91.188 0.01041961328033939 -2.666666666666668 0.1887683043861144 5.486124591981469 2.111e-12 211
```

Columns: `√s`, `μR`, averaged Born, double pole, single pole, finite part, MadLoop's
accuracy, return code. The generator refuses to write the file unless every known
part of every point agrees:

```text
closed forms: worst 3.6e-13; muR shift: worst 9.6e-11
```

| Check | Covers | Bound |
|---|---|---|
| double pole `−Σ C_i` | all seven | 1e-9 |
| single pole, charges fixed by the Casimirs | the four with two or three partons | 1e-9 |
| finite part | the three with one electroweak current | 1e-9 |
| shift of the finite part between the two `μR` from the poles and `nβ₀` | all seven | 1e-9 of the terms |

The last bound is relative to the size of the cancelling terms. I first wrote it
relative to the sum, and `g g > g g` missed it by 1.2e-9 against 1e-9; the terms
there are ten times the sum.

Mutation: `NF = 5` in the checks fails the `μR` shift on all four processes with
`αs` in the Born (`u u~ > z g`: −15.8452 against −16.7419) and leaves the other
three unmoved, as it should.

**Blind spots.** The *single pole* and *finite part* of the three four-parton
processes are not checked here against anything independent except their `μR`
dependence; the single pole there is M2's test of `B_ik`. For `u u~ > z g` the
finite part is likewise checked only through its `μR` shift. 't Hooft–Veltman and
CDR give the same number here, because the Born is four-dimensional; dimensional
reduction is excluded by the finite part of the quark-line processes, and for
gluons only by MadLoop using one scheme throughout.

## For downstream sessions

- **M2, `e+ e- > j j`.** Vibegraph's fixed-beam path refuses the multiparticle line
  today ("fixed-energy beams require every subprocess to share the same external
  particle content"). `by_directory` splits each row: `P0_epem_uux` is `u u~` plus
  `c c~`, `P0_epem_ddx` is `d d~` plus `s s~`, so twice `e+ e- > u u~` compares with
  the first directly.
- **M2, Drell–Yan.** The four directories are the two beam orders of each quark
  class, each including its gluon-initiated real part. `q q̄` and `q g` are *not*
  separated: O1's file remains the finer reference.
- The W row has no counterpart in O1's file, tests a charged current, and is the row
  with least redundancy.
- These rows are inclusive in every QCD parton and in the lepton angles, and
  `μR = μF`: they share those blind spots with O1.
- The cards need `PDF` data at `validation/pdf/`. `gen_nlo_sigma.sh run` is about
  4 hours at 2 cores for everything; finished seeds are kept.

## Deviations

- File name `amcatnlo_sigma_reference.json`, by the manager's instruction.
- The W row has `m(e+ ve) > 50` GeV. aMC@NLO takes the cut-free process, but
  vibegraph refuses it ("has no lower bound on ŝ"), and refuses `mmnl` alone too.
  Its card therefore sets `mmnl = 50` and `dsqrt_shat = 50`, the second implied by
  the first on every configuration. **If X2 or P1 refuses `dsqrt_shat` at NLO this
  row needs another way to bound `ŝ`.**
- MadLoop's `.mg5` scripts are written by `gen_madloop_poles.py` from its table,
  not kept in `scripts/`.
- Between runs I checked that the new vibegraph cards load, with a pre-built binary
  of the main checkout. The W card gave `9.3822 ± 0.0052 nb` at LO for one seed,
  2.0σ above the closed form; it is no more than a card check. The two `e+ e-` run
  cards ran on `e+ e- > u u~` and `e+ e- > d d~`.

## A side effect, undone

The first Drell–Yan attempt downloaded `NNPDF23_lo_as_0130_qed` into the shared
environment, `/home/user/vibegraph/.pixi/envs/madgraph/share/LHAPDF`. The copy was
byte-identical to the pinned set. I stopped the run, deleted the directory and the
tarball it had created, and the directory again holds only `lhapdf.conf` and
`pdfsets.index`. Cause and repair: MadGraph installs a missing set into the first
`LHAPDF_DATA_PATH` entry holding a `pdfsets.index`; the generator now stages the
index beside a link to the pinned set in its own work area. No banked number comes
from the downloaded copy.

## Errors in the inputs

- The audit says Ninja and COLLIER reinstall on every invocation. That holds only
  while they are left on.
- The brief asks for a `mll_sf` window; `mll_sf` is a lower bound only.
- The brief's file name `sigma_reference.json` would sit beside the LO file of the
  same name in another directory; the manager's name avoids that.

## Gate

Each value is the last line of the run's `Events/<ORDER>_s<seed>/res_N.txt`, which
carries nine digits; `extract` requires it to round to `summary.txt`'s `Total cross
section` line. For example:

```text
>>> [ee91_jj] NLO_s101
      Total cross section: 3.421e+04 +- 9.7e+00 pb
                      3.42124827e+04 +- 9.6654e+00  (2.8251e-02%)
>>> [dy13_m60_120_mu_mz] NLO_s101
      Total cross section: 1.650e+03 +- 7.2e-01 pb
                      1.65046996e+03 +- 7.1622e-01  (4.3395e-02%)
```

All 100 runs, `seed: value +- quoted error`:

```text
ee91_jj LO
  101: 32955.688 +- 7.672  102: 32972.6866 +- 7.974  103: 32966.3087 +- 7.688  104: 32958.8861 +- 7.673  105: 32962.5619 +- 7.678
  106: 32975.5749 +- 7.682  107: 32969.5084 +- 7.667  108: 32965.3824 +- 7.668  109: 32974.6548 +- 7.689  110: 32968.7447 +- 7.677
  111: 32976.8091 +- 7.675  112: 32954.6664 +- 7.667  113: 32966.7644 +- 7.676  114: 32982.1741 +- 7.668  115: 32964.5571 +- 7.673
  116: 32982.0324 +- 7.699  117: 32976.2659 +- 7.678  118: 32969.1431 +- 7.68  119: 32979.4806 +- 7.702  120: 32981.6649 +- 7.686
ee91_jj NLO
  101: 34212.4827 +- 9.665  102: 34180.901 +- 9.835  103: 34216.1456 +- 9.882  104: 34217.9642 +- 9.778  105: 34213.8942 +- 9.923
  106: 34214.7551 +- 9.96  107: 34197.4948 +- 10.03  108: 34204.9448 +- 9.918  109: 34203.5268 +- 9.956  110: 34199.6648 +- 9.879
  111: 34196.8131 +- 10.05  112: 34215.1625 +- 9.754  113: 34176.5419 +- 9.917  114: 34192.6441 +- 9.834  115: 34216.9373 +- 10.16
  116: 34204.5668 +- 9.74  117: 34212.6245 +- 9.983  118: 34199.9082 +- 9.941  119: 34208.9453 +- 9.94  120: 34225.6059 +- 9.931
dy13_m60_120_mu_mz LO
  101: 1456.17146 +- 0.4154  102: 1455.30265 +- 0.4218  103: 1456.78608 +- 0.4158  104: 1456.19772 +- 0.4147  105: 1455.7329 +- 0.4136
  106: 1455.75092 +- 0.4241  107: 1455.10762 +- 0.4139  108: 1455.24001 +- 0.4145  109: 1455.84615 +- 0.4145  110: 1456.2016 +- 0.4147
dy13_m60_120_mu_mz NLO
  101: 1650.46996 +- 0.7162  102: 1651.95572 +- 0.7177  103: 1652.08255 +- 0.7172  104: 1651.25698 +- 0.7102  105: 1653.70915 +- 0.7197
  106: 1652.63265 +- 0.7183  107: 1651.85264 +- 0.7287  108: 1649.72965 +- 0.7298  109: 1652.25632 +- 0.726  110: 1654.48597 +- 0.7452
ee500_jj LO
  101: 2.1721588 +- 0.0004527  102: 2.17252332 +- 0.0004528  103: 2.17207402 +- 0.0004528  104: 2.17220428 +- 0.000453  105: 2.17230434 +- 0.000467
  106: 2.1722229 +- 0.0004671  107: 2.17152836 +- 0.0004528  108: 2.17256124 +- 0.0004531  109: 2.17297511 +- 0.0004533  110: 2.17247657 +- 0.0004531
ee500_jj NLO
  101: 2.25468288 +- 0.0007397  102: 2.25415468 +- 0.0007296  103: 2.25430742 +- 0.0007399  104: 2.25376585 +- 0.0007366  105: 2.25461762 +- 0.0007443
  106: 2.25518567 +- 0.0007392  107: 2.25384722 +- 0.0007341  108: 2.25407244 +- 0.0007312  109: 2.25407915 +- 0.0007359  110: 2.25323425 +- 0.0007319
dy13_m200_400_mu_mz LO
  101: 1.88656956 +- 0.000783  102: 1.88492521 +- 0.0007273  103: 1.88540672 +- 0.0007288  104: 1.88509353 +- 0.0007374  105: 1.88402043 +- 0.0007493
dy13_m200_400_mu_mz NLO
  101: 2.3792905 +- 0.001046  102: 2.37942054 +- 0.001102  103: 2.37930392 +- 0.0009797  104: 2.37930984 +- 0.001005  105: 2.37662813 +- 0.0009714
wp13_mlnu50 LO
  101: 9369.23182 +- 4.058  102: 9375.67263 +- 4.08  103: 9366.3737 +- 3.859  104: 9361.41444 +- 3.962  105: 9375.65877 +- 4.063
wp13_mlnu50 NLO
  101: 10438.9097 +- 6.945  102: 10447.4343 +- 6.589  103: 10443.5129 +- 6.959  104: 10446.3589 +- 6.955  105: 10443.0887 +- 6.578
```

```text
$ gen_nlo_sigma.sh extract
ee91_jj: LO 32970.2 +- 1.7 (chi2/dof 1.21)  NLO 34205.6 +- 2.2 (chi2/dof 1.60)  K 1.03747 +- 0.00010  alpha_s 0.11800044614252592
dy13_m60_120_mu_mz: LO 1455.83 +- 0.13 (chi2/dof 1.59)  NLO 1652.04 +- 0.23 (chi2/dof 3.67)  K 1.13477 +- 0.00033  alpha_s 0.13000271085472237
ee500_jj: LO 2.1723 +- 0.00014 (chi2/dof 0.70)  NLO 2.25419 +- 0.00023 (chi2/dof 0.55)  K 1.03770 +- 0.00013  alpha_s 0.11800044614252592
dy13_m200_400_mu_mz: LO 1.8852 +- 0.00033 (chi2/dof 1.45)  NLO 2.37879 +- 0.00046 (chi2/dof 1.51)  K 1.26182 +- 0.00040  alpha_s 0.13000271085472237
wp13_mlnu50: LO 9369.67 +- 1.8 (chi2/dof 2.36)  NLO 10443.9 +- 3 (chi2/dof 0.24)  K 1.11465 +- 0.00046  alpha_s 0.13000271085472237
```

`cargo build` and `cargo test` were not run: no Rust, manifest or existing reference
file changed.

## Found

- **`gen_hadronic_sigma.sh` downloads the PDF set into the pixi environment.** It
  exports `validation/pdf:<lhapdf datadir>`, and `mg5_pinned.sh` the same; only the
  second entry holds a `pdfsets.index`, so MadGraph's `copy_lhapdf_set` looks for the
  set there and downloads it, contrary to the script's comment. Read from the code
  and seen on the NLO path, not reproduced on that script. Closed by staging the
  index as `stage_pdf` does.
- **Fixed-energy beams refuse a multiparticle final state.** `e+ e- > j j` stops at
  LO with the message above although all legs are massless. Exit criterion 1 of the
  sprint names that process line. Closed by summing the subprocesses.
- **`mmnl` does not bound `ŝ`.** A proton card whose only cut is `mmnl` is refused
  as unbounded although `ŝ ≥ mmnl²`. Closed by adding it to the floor.
