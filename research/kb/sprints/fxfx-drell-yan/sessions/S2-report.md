---
type: Session Report
title: "S2 report: MC@NLO for Pythia 8 in aMC@NLO, from counterterms to the event file"
description: "The Born under a Pythia 8 counterterm is the FKS-mapped one; formulae for kernels, scales, S/H weights, MINT, the event file, the Pythia settings, a dump patch, and Drell-Yan ready to code."
status: draft
tags: [nlo, fks, matching, mc-at-nlo, pythia, madgraph, survey, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: base, resource: "https://github.com/nsmith-/vibegraph/commit/fc1ddeb", title: "The commit this session started from; its only change is this file"}
  - {id: mg, resource: "https://github.com/mg5amcnlo/mg5amcnlo/commit/b7687064b9a013317ca164aa1395bc9c0e39ae1e", title: "MadGraph5_aMC@NLO 3.7.1, the pinned submodule"}
  - {id: py8, resource: "https://pypi.org/project/pythia8mc/8.312.0/", title: "Pythia 8.312 source, from the pythia8mc sdist (sha256 cadf32be...)"}
  - {id: mcatnlo, resource: "https://arxiv.org/abs/hep-ph/0204244", title: "Frixione, Webber: MC@NLO"}
  - {id: py6, resource: "https://arxiv.org/abs/1002.4293", title: "Torrielli, Frixione: Matching NLO QCD computations with PYTHIA using MC@NLO"}
  - {id: amc, resource: "https://arxiv.org/abs/1405.0301", title: "Alwall et al.: MadGraph5_aMC@NLO"}
  - {id: delta, resource: "https://arxiv.org/abs/2002.12716", title: "Frederix, Frixione, Prestel, Torrielli: On the reduction of negative weights in MC@NLO-type matching procedures"}
  - {id: mec, resource: "https://arxiv.org/abs/2308.06389", title: "Matrix element corrections in the Pythia8 parton shower in the context of matched simulations at next-to-leading order"}
---
Brief: [S2](S2.md). A reading session: no Rust, no MadGraph run.

**How to read the sources.** `file:line` without a directory is under
`research/refs/mg5amcnlo/Template/NLO/SubProcesses/` at `b7687064`; `MCC` is
`montecarlocounter.f`, `FKS` is `fks_singular.f`. `PY8 file:line` is
`src/` of Pythia 8.312, the version `validation/pythia/mlm_match.py` names.
**[derived]** marks my own algebra from the cited code, **[checked]** a
derivation I also evaluated numerically (20 000 random points, a scratch
script, not committed). Everything else is what the source says.

## The answers the design depends on

1. **The Born under a counterterm is the FKS-mapped Born** (`p_born`), for the
   S weight and the H weight alike (section 2). The shower's own projection
   enters in one place only, the parton densities' arguments (`get_mc_lum`).
2. **Those two disagree away from the soft and collinear limits.** The FKS map
   keeps the lepton pair's lab rapidity; Pythia keeps the recoiling parton's
   momentum. Same invariants, different boost along the beam (section 2). **[checked]**
3. **For initial-state radiation the kernel is the Catani–Seymour
   initial–initial dipole**, at every angle, for `q -> q g` and `g -> q q~`; and
   Pythia's projection is that dipole's Born map. **[checked]** to 1e-11.
   vibegraph has both already.
4. **The default matching has three modulations, not one**: a scale-dependent
   damping `D`, a fake no-emission probability `Π` below 10 GeV that moves part
   of the real matrix element into S events, and `G` functions that swap the
   counterterm for FKS limits near the soft and collinear corners. F1's S
   weight `B + V + ∫(MC − subtraction)` has none of them (section 4).
5. **The shower scale is a random number**, one draw per point, distributed so
   that `P(scale > qMC) = D(qMC)`. For Drell–Yan the reference is
   `HT/2` = the lepton's `pT`, at least 30 GeV; not `m_ll` (section 3).
6. **The Monte Carlo term is not multiplied by the sector function `S_ij`**; the
   real term is (section 4).

## 1. The Monte Carlo counterterm

Notation: real momenta `p`, `s = (p1+p2)²`, sector `(i, j)`,
`ξ = 2E_i/√s`, `x = 1−ξ`, `y = cos θ_ij`, `g² = 4πα_s`; emitter leg
`ileg` = 1, 2 (initial), 4 (massless final; 3 is massive). `w2 = 2 p_i·p_j`,
`M² = (p1+p2−p_i−p_j)²` (`xm12`), the recoil mass for final-state emission.
Every quantity called `K` below carries the factor `ξ²(1−y)` taken out of the
matrix element, as `sreal` does.

**Structure** (`compute_xmcsubt_complete`, MCC:623–781):

```
MC_c = Π · D_c · Σ_{flows f linking father and c} N_p · (K · B̄_f + K̃ · B̃_f)
MC   = Σ_{colour partners c} Θ_c · MC_c
```

- *Father and partners* (`set_mc_matrices`, MCC:1): father = `min(i, j)` in Born
  numbering. A partner is a Born leg sharing a colour label with it in a
  leading-colour flow (`ICOLUP` of the Born, flows with `icolamp(f,·,1)` true).
  `N_p = 2` if father and partner are gluons joined by both their lines
  (`isspecial`), else 1.
- *Leading-colour Born of a flow* (`get_mbar`, MCC:3069–3115):
  `B̄_f = jamp2_f / Σ_{f' leading} jamp2_f' · B`, with `B` the full-colour Born,
  so `Σ_f B̄_f = B`. This is Odagiri's prescription (hep-ph/9806531, cited in the
  routine). `B̃_f` is the same with the spin-correlated Born; it is zero when
  the father is a quark. Both carry `iden_comp`, the ratio of the **identical
  particle** factors of Born and real (FKS:8061–8067), not of the colour or spin
  averages: with averaged matrix elements `g -> q q~` has `T_R`, as usual.

**Kernels** (MCC:1201–1428). `J = ∂(z, ξ_sh)/∂(x, y)`, `P` the unregularised
splitting function with `z` the fraction of parton `j`'s side:

| | `K` | `N` |
|---|---|---|
| initial, `ileg` 1, 2 | `4/(s N) · (1−y)(1−x)/x · J · g² P(z)/ξ_sh` | 2 for a gluon father splitting line with two colour lines (`g->gg`, incoming `q` to Born `g`), 1 for `q->qg` and incoming `g` to Born `q` |
| final, `ileg` 4 | `2/(s N) · (2−(1−x)(1−y))/x_ij · (1−M²/s)(1−x)(1−y) · J · g² P(z)/ξ_sh` | 2 for `g->gg`, `g->qq~`; 1 for `q->qg`, `q->gq` |

`x_ij = 2(1−M²/s−(1−x))/(2−(1−x)(1−y))`. `N` shares the kernel among the
father's colour lines; the sum over partners restores it.

`(1−z)P(z)` (`AP_reduced`, FKS:5378): `g->gg` `2C_A((1−z)²/z + z + z(1−z)²)`;
`g->qq~` `T_R(z²+(1−z)²)(1−z)`; `q->qg` `C_F(1+z²)`; `q->gq`
`C_F(1+(1−z)²)(1−z)/z`.

*Azimuth.* `K̃` is `K` with `P` replaced by `Q` (FKS:5486, 5534), times
`(1−z)`: final `g->gg` `−4C_A z(1−z)²`, `g->qq~` `+4T_R z(1−z)²`; initial
`g->gg` `−4C_A(1−z)²/z`, `q->gq` `−4C_F(1−z)²/z`; the rest zero.

For `1−y < 1e−6` and `ξ >= 1e−6` explicit collinear forms replace these (the
`limit` branches, MCC:1209–1408). For `ξ < 1e−6` neither branch runs and the
kernel stays zero.

**Shower variables, Pythia 8** (`zPY8` MCC:4245, `xiPY8` 4299,
`xjacPY8_xiztoxy` 4352):

| | `z` | `ξ_sh` | `J` | `qMC` (`kinematics_driver`, MCC:3182) |
|---|---|---|---|---|
| initial | `x` | `s(1−x)²(1−y)/2` | `s(1−x)²/2` | `√ξ_sh` |
| final | `1 − s(1−x)/(s+w2−M²)` | `z(1−z) w2` | `abs(s/(s+w2−M²) · ∂w2/∂y · z(1−z))` | `√(z(1−z) w2)` |

`∂w2/∂y = −2(1−x)(s x−M²)/(1+y+x(1−y))²`. Limits, final state: soft
`ξ_sh = s(1−x)²(1−y)/2`, `J = s²(1−x)²/(2(s−M²))`; collinear
`ξ_sh = s(1−x)²(1−y)(s x−M²)²/(2(s−M²)²)`,
`J = 4s²(1−x)²(s x−M²)²/(2(s−M²))³`.

**The four configurations.** II and IF share the initial row, FI and FF the
final row: with Pythia's global recoil the variables do not know the partner.
The partner enters only through `B̄_f` and, for final emitters, the dead zone.
Pythia agrees for initial emitters: `Q² = pT²/(1−z)`, `x_mother = x/z`,
the other parton's `x` unchanged (PY8 `SimpleSpaceShower.cc:1430–1431,
2561–2562`); `iColPartner = 0`, recoil on the whole final state.

**Dead zone** (`get_dead_zone`, MCC:4992). `Θ_c = 1` unless:

- initial: `z > 1 − √(ξ_sh/(z s)) (√(1+ξ_sh/(4zs)) − √(ξ_sh/(4zs)))`. This is
  Pythia's own `zMaxAbs` (PY8 `SimpleSpaceShower.cc:1074`). It never excludes
  an FKS point: it is `ξ_sh <= s(1−x)²`. **[checked]**
- final: `z` outside `[max(z2−, z3−), min(z2+, z3+)]`,
  `z2± = (1 ± √(1 − 4 s w2/(s−M²+w2)²))/2`,
  `z3± = (1 ± √(1 − 4ξ_sh/(√s−M)²))/2`.
- all: `qMC > max(min(q_c, shower_S_scale), 3 GeV)`, with `q_c = scalemax` for
  initial emitters and `min(scalemax, √(2 p̄_father·p̄_c)/2, (√s−M)/2)` for
  massless final ones, the product taken at the Born.

With Born jets there is one more: if the emission's kT measure exceeds the
softest Born jet's (`pt_hardness > shower_S_scale`, MCC:1140) the whole term is
zero (`is_pt_hard`).

**Soft and collinear damping `G`** (`gfunction`, MCC:3122; parameters written by
`amcatnlo_run_interface.py:2243–2244`). With `t = (|w|−0.9)/0.1`:

```
G(w) = 1                                  |w| <= 0.9
     = (1−t)²/(t²+(1−t)²)                 0.9 < |w| < 0.99
     = 0                                  |w| >= 0.99
G_s = G(x)   (set to 1 when i is a quark)      alsf = 1, besf = −0.1
G_c = G(y)                                     alsf = 1, becl = −0.1
G_a = 1 − G(y)                                 alazi = −1, beazi = −0.1
```

`K` is multiplied by `G_s`; `K̃` by `G_s G_a` (MCC:1426). So the azimuthal term
exists only within `|y| > 0.9`. The missing part near the corners is replaced by
the FKS limits (section 4). `G` depends on `|y|`, so `G_c` also drops near
`y = −1`, where nothing is singular.

**The fake no-emission probability** (`bogus_probne_fun`, MCC:4454), used because
`UseSudakov = .true.` (`madfks_mcatnlo.inc`): `Π = 0` for `qMC <= 0.5` GeV, `1`
above 10 GeV, else `1 − u⁴/(u⁴+(1−u)⁴)`, `u = (10−qMC)/9.5`.

**Parton densities** (`get_mc_lum`, FKS:6141): final emitters use the Born's
`x1, x2`. For leg 1, `f(x1_B/z) f(x2_B)`, zero if `x1_B/z > 1`; mirrored for leg
2. The flavours are the real process's, `α_s` and scales are the real event's
(`driver_mintMC.f:892–897`).

## 2. Which Born

`get_mbar` (MCC:2820) evaluates the amplitude on the common block the FKS map
fills:

```fortran
      double precision p_born(0:3,nexternal-1)
      common/pborn/p_born
      ...
      if ((ileg.eq.1.or.ileg.eq.2) .and.
     &    (j_fks.eq.2 .and. nexternal-1.ne.3)) then
         do i=1,nexternal-1
            p_born_rot(0,i)=p_born(0,i)
            p_born_rot(1,i)=-p_born(1,i)
            p_born_rot(2,i)=p_born(2,i)
            p_born_rot(3,i)=-p_born(3,i)
         enddo
         calculatedBorn=.false.
         call sborn(p_born_rot,wgt_born)
         ...
      else
         call sborn(p_born,wgt_born)
```

The rotation is a convention for the spin-correlated part and changes no
summed `|M|²`. The S event is written with the same momenta
(`p1_cnt(:,:,0)`). There is no second projection anywhere in the file.

**The mismatch.** `get_mc_lum` justifies `x1_B/z, x2_B` by saying they are the
real event's own Bjorken `x` "due to event projection". The map says otherwise
(`generate_momenta_initial`, `genps_fks.f:2695`):

```
ω = √((2−ξ(1+y))/(2−ξ(1−y)))
x1 = x1_B/(√(1−ξ) ω),    x2 = x2_B ω/√(1−ξ)
```

which is `x1_B/(1−ξ), x2_B` only at `y = 1` (and in the soft limit). The Born
system gets a purely transverse boost, so it keeps its lab rapidity; both event
types are boosted to the lab with the Born's (`set_cms_stuff`, FKS:6118).
Pythia keeps the recoiler's momentum, so the pair shifts by
`Δ = −½ ln(1−ξ) + ln ω` towards the recoiler's side. **[checked]**

| `ξ` | `y` | `x1/x1_B` map | `1/z` | `x2/x2_B` map | `abs(Δ)` |
|---|---|---|---|---|---|
| 0.1 | 0.9 | 1.105 | 1.111 | 1.005 | 0.005 |
| 0.1 | 0 | 1.054 | 1.111 | 1.054 | 0.053 |
| 0.5 | 0.9 | 1.927 | 2.000 | 1.038 | 0.037 |
| 0.5 | 0 | 1.414 | 2.000 | 1.414 | 0.347 |

*What follows, my inference:* the shower's first emission from an S event
has the density the counterterm assumes, but lands at another pair rapidity than
the H event it was subtracted from. The total is untouched; the pair's rapidity
distribution carries a term of relative order `α_s`, localised at hard
wide-angle emission, partly cancelled between the two legs. I found no text
that discusses it. 1002.4293 (section 2) calls the projection largely
arbitrary but derives it from the shower. *What would settle it:* `VGMC lum`
against `VGMC partner` of the patch in section 9 (the `x`), and a showered
Drell–Yan `y_ll` against fixed order (the size). Mirroring aMC@NLO reproduces it.

**The other option for initial-state emission.** The Catani–Seymour
initial–initial map (`p̃_a = x p_a`, `p_b` fixed, the final state boosted) *is*
Pythia's projection: same `z = x`, same `s z`, same Born `x1, x2`. In its
variable `ṽ = p_a·p_i/p_a·p_b`: `Q² = s ṽ`, `pT²_evol = (1−x) s ṽ`,
`ṽ = (1−x)(1−y)/2`, and

```
K/(ξ²(1−y)) = 4g²(1−x)P(x)/(s x ξ²(1−y)) = 8πα_s P(x)/(x · 2p_a·p_i)
```

which is the initial–initial dipole. **[checked]** for `q->qg`, `g->qq~`, max
deviation 9e-12. It says the counterterm could sit on
`nlo::dipole::InitialInitial` with no rapidity mismatch, at the price of a
different Born per leg and of losing aMC@NLO's per-point oracle. I recommend
mirroring, and using the dipole as a test of the kernel.

## 3. The shower scale

**Reference** (`assign_ref_scale`, MCC:4764, `i_scale = 1`): `HT/2`
`= ½ Σ_final √((E+p_z)(E−p_z))` at the Born, then `max(·, 30 GeV)`.

**Range** (`assign_scaleminmax`, MCC:4681), with `κ` = run card
`shower_scale_factor`, default 1:

```
scalemin = max(0.1 κ ref, 10)
scalemax = min(max(κ ref, scalemin + 20), √S)
scalemin = min(scalemin, scalemax)
```

**The draw** (`assign_emsca`, MCC:4518): `r` uniform,
`emsca = scalemin + √r/(√r+√(1−r)) (scalemax−scalemin)`, replaced by `scalemax` if
`qMC >= scalemax`; one draw for all partners. If the range is under 0.1% of
`scalemax`, `emsca = scalemax`.

**The damping** (MCC:1430–1451): `p = (qMC−scalemin)/(scalemax−scalemin)` clipped
to [0, 1], `D = 1 − p²/(p²+(1−p)²)`. `D(qMC) = P(emsca > qMC)` **[derived]**: the
counterterm is the shower's emission rate averaged over its starting scale. A
matched pair must therefore use the same function for both.

**Without a jet at the Born** (`set_shower_scale_noshape`, FKS:4494):
`shower_S = √ŝ_B`, `shower_H = √ŝ − pT(emission)`, `ref_H = 0`. With jets (kT,
`R = 1`): `shower_S` = the smallest Born jet resolution, `ref_H` = the
second-smallest of the real's, `pt_hardness` = its smallest,
`shower_H = ref_H − pt_hardness/2`.

**Written scale** (`set_shower_scale`, FKS:4292), after `max(·, 3 GeV)`:

```
S: min(emsca, scalemax, shower_S)
H: min(scalemax, max(shower_H, ref_H − min(emsca, scalemax)))
```

**If the counterterm vanishes** at a point where it was computed (dead zone, or
`G_s = 0` at `x >= 0.99`; total below 1e−30), the draw is discarded and
`emsca = scalemax` (`assign_emsca_and_flow_statistical`, MCC:2531). If it was not
computed (the Born fails the cuts), `set_shower_scale` draws one itself.

If `is_pt_hard`: `shower_S` and `shower_H` as they are. For S events the
contributions of a point carry different scales; one is chosen, first a fold and
then a sector, in proportion to the absolute weights without the Born and other
n-body terms (`update_shower_scale_Sevents_v2`, FKS:3469).

**Per colour line:** nothing in the default. `emsca` is one number per event;
the partner drawn in `assign_emsca_and_flow_statistical` (MCC:2531) selects among
equal values. The `<scales ... scalup_a_b=...>` block is written only for
`mcatnlo_delta`; for `ickkw = 3` the `<scales pt_clust_...>` line is FxFx's (S3).

**What Pythia does with it.** `SCALUP` becomes `scale()` of every parton read
from the file; a daughter of a listed resonance gets the resonance mass instead
unless strict scales are on (PY8 `ProcessContainer.cc:850–861`).
`SpaceShower:pTmaxMatch = 1` starts ISR at it (PY8
`SimpleSpaceShower.cc:404–408`). For final emitters with global recoil and
`limitPTmaxGlobal` the start is `min(SCALUP, half the dipole mass)` (PY8
`SimpleTimeShower.cc:2270–2289`), which is the counterterm's `q_c`.

## 4. S and H events

One phase-space point gives a list of typed contributions (`add_wgt`,
FKS:1787). `f = ξ_norm/(ξ(1−y)) · jac · symmetry · vegas weight` is common to
the real and Monte Carlo terms (`compute_prefactors_n1body`, FKS:1621).

| Type | Term | Event |
|---|---|---|
| 1 | `+ Π S_ij R` | H |
| 11 | `+ (1−Π) S_ij R` | **S** |
| 12 / 13 | `+ MC` / `− MC` | S / H |
| 2, 3, 14, 15 | Born, integrated counterterms, virtual, average virtual | S |
| 4, 5, 6 | FKS soft, collinear, soft-collinear counterterms | S |
| 8, 9, 10 | the FKS limits that replace MC near the corners | H, with the opposite sign in S |

`MC` here is section 1's times `H_ij` (`fks_Hij`, `fks_Sij.f:523`: 1 except for
two final gluons, where it is `h_damp(E_i/(E_i+E_j))`), **not** times `S_ij`:
`UseSfun = .false.`. In formulae, sector by sector, `L` the luminosity:

```
H = Π S R L(x) − MC L(x_B/z) − [ w_s C_s + w_c (C_c − C_sc) ]
S = B + V + integrated − (C_s + C_c − C_sc) + (1−Π) S R L(x)
    + MC L(x_B/z) + [ w_s C_s + w_c (C_c − C_sc) ]
w_s = (1−G_s) Π,   w_c = (1−G_c)(1−G_s) Π
```

(`driver_mintMC.f:905–932`; the signs of the bracket from FKS:664, 734, 835 and
`xmcsubtME`, MCC:889.) `S + H` is the fixed-order NLO integrand for any `MC`,
`Π`, `G`: a sum rule with no reference needed. The Born-level cuts gate `MC` and
the counterterms, the real's cuts gate `R`.

**What is chosen for the written event** (`pick_unweight_contr`, FKS:3729;
`add_write_info.f`):

- *Which contribution:* in proportion to `|weight|` over all contributions and
  flavour combinations, after equal ones are merged (`sum_identical_contributions`,
  FKS:3220). All S contributions of all sectors at the point merge into one; H
  contributions merge only with equal flavours, scale and momenta.
- *Sector:* H keeps its own. S is attributed to one with a soft singularity.
- *Colour:* a Born flow with probability `jamp2_f` among those allowed by the
  integration channel. H colours are that flow plus the emission
  (`fill_icolor_H`); `g->gg` picks one of two orderings at random.
- *Helicity:* none; `SPINUP = 9` throughout.

## 5. Unweighting: MINT

`mint_module.f90`, driven by `driver_mintMC.f`.

1. `imode 0`: grids. 32 intervals per dimension, points doubled per iteration.
   Folding is forced to 1 1 1 here.
2. `imode 1`: the integral, and the envelope: a product over dimensions of
   `ymax(cell, dim)`, started at `ans(1)^(1/ndim)`, raised by at most a factor 2
   per offending point. Virtuals have a constant envelope of their own
   (`ymax_virt`), are computed on a fraction `virtual_fraction` of points, and
   have `k · Born` subtracted, which is integrated everywhere (type 15).
3. `imode 2`: hit or miss. 'virt' or 'novi' is chosen by the two integrals.
   Points above the envelope are counted, not reweighted.

- *The function* (`fill_mint_function_NLOPS`, FKS:3628): `f(1) = Σ|w|`, `f(2) = Σ w`.
  Accept on `f(1)`; the event's sign is that of the picked contribution.
- *Folding:* `folding = n_ξ n_y n_φ`, each in {1, 2, 4, 8}, default 1 1 1
  (`banner.py:5706, 5930`). For fixed Born variables the radiation variables are
  sampled at all folds and S contributions are **summed before the absolute
  value**, which is what removes negative weights (2002.12716, eqs. genSevI, fold).
- *`event_norm`* (`driver_mintMC.f:669–688`): `average` (default) and `bias` give
  `IDWTUP = −4`, `unity` and `sum` −3. `XWGTUP = ±σ_abs` (average), `±1` (unity),
  `±σ_abs/N` (sum), `σ_abs = ∫f(1)`. So `<XWGTUP>` is `σ`, not `σ_abs`.
- *Negative fraction:* `f = ½(1−σ/σ_abs)` (hep-ph/0204244, eq. nfrac). For
  `p p > e+ e-` at 13 TeV **6.9%** unfolded, 3.5% at 2 2 1, 3.2% at 4 4 1;
  `W+ j` with a 50 GeV jet cut 21.7, 16.5, 15.7% (2002.12716, table tab:procs;
  no hadronisation, MPI or QED shower, NNPDF2.3).
- *Sectors:* one group per soft-singular sector, with the others attached
  (`setup_proc_map`, `driver_mintMC.f:971`), chosen by `MC_integer.f`.

## 6. The event file

**Mass shells** (`add_write_info.f:332–398`). Momenta are regenerated from the
*same random numbers* with Pythia's masses; there is no after-the-fact
reshuffling. `momentum_reshuffling.f` is not on this path: only generated code
calls it (`export_fks.py:3405`). If it fails, the massless momenta and MadGraph's
masses are written. Masses (`MCmasses_PYTHIA8.inc`), GeV: `d u` 0.33, `s` 0.50,
`c` 1.50, `b` 4.80, `e` 0.510998928e−3, `μ` 0.1056583715, `τ` 1.77682, gluon and
neutrinos 0. Incoming partons get them too. They are also written in the header
as `<MonteCarloMasses>` and passed to Pythia as `n:m0`.

**The block** (`write_lhef_event`, `handling_lhe_events.f:691`):

- Tag: `<event>`; for `ickkw = 3, 4` with Pythia 8 `<event npLO=' -1 ' npNLO=' n '>`
  (`driver_mintMC.f:1173–1197`), `n` = light partons of the real process minus one,
  so the *Born* multiplicity, for S and H alike. No event id.
- Line 1: `NUP IDPRUP XWGTUP SCALUP AQEDUP AQCDUP`, `(1x,i2,1x,i6,4(1x,e14.8))`.
- Particles: `(1x,i8,1x,i2,4(1x,i4),5(1x,e24.17),2(1x,e10.4))`.
- Status −1, 1, and 2 for an s-channel resonance within `bwcutoff` widths, inserted
  from position 3 on; mothers 1 2, or the resonance.
- `#aMCatNLO` line, `(a9,1x,i1,4(1x,i2),2(1x,d14.8),2x,i2,2(1x,i2),5(1x,d14.8))`:
  1 for S or 2 for H, `i_fks`, `j_fks`, father, partner, two hardness scales,
  reweight tag (0 without reweighting), `nexternal`, partner count, five weights.
- Then `<mgrwgt>`, `<rwgt>` if asked for, and the `<scales>` line.

**What Pythia reads** (PY8 `LesHouches.cc:540–610`, `ProcessContainer.cc:836–905`):
the numeric block; `E` is recomputed from `p` and the written mass (`m` is kept as
`LesHouches:mRecalculate = −1`); a final `c` or `b` whose mass is off by more than
50% is moved to Pythia's. The comment line is ignored: only the tokens `#pdf`,
`#scaleShowers` and a bare `#` mean anything. `npNLO` is read by the global-recoil
code (`SimpleTimeShower.cc:709`) and the FxFx veto (`JetMatching.h:1355`).

## 7. Pythia 8 settings

From `Template/NLO/MCatNLO/Scripts/MCatNLO_MadFKS_PYTHIA8.Script` (line in the
last column), card values at the defaults of `madgraph/various/shower_card.py`.

```python
MCATNLO_SETTINGS = [
    ("SpaceShower:pTmaxMatch", "1", "Script:575"),
    ("SpaceShower:pTmaxFudge", "1.", "Script:576"),
    ("SpaceShower:alphaSvalue", "0.118", "Script:577"),
    ("SpaceShower:alphaSorder", "1", "Script:578"),
    ("SpaceShower:alphaEMorder", "0", "Script:579"),
    ("SpaceShower:QEDshowerByQ", "on", "Script:580, card qed_shower"),
    ("SpaceShower:QEDshowerByL", "on", "Script:581, card qed_shower"),
    ("SpaceShower:rapidityorder", "off", "Script:582"),
    ("SpaceShower:alphaSuseCMW", "false", "Script:583"),
    ("SpaceShower:MEcorrections", "off", "Script:647, card space_shower_me_corrections"),
    ("TimeShower:pTmaxMatch", "1", "Script:546"),
    ("TimeShower:pTmaxFudge", "1.", "Script:547"),
    ("TimeShower:alphaSvalue", "0.118", "Script:548"),
    ("TimeShower:alphaSorder", "1", "Script:549"),
    ("TimeShower:alphaEMorder", "0", "Script:550"),
    ("TimeShower:dampenBeamRecoil", "off", "Script:551"),
    ("TimeShower:globalRecoil", "on", "Script:552"),
    ("TimeShower:nMaxGlobalRecoil", "1", "Script:553"),
    ("TimeShower:globalRecoilMode", "2", "Script:554"),
    ("TimeShower:nMaxGlobalBranch", "1", "Script:555"),
    ("TimeShower:nPartonsInBorn", "-1", "Script:556"),
    ("TimeShower:limitPTmaxGlobal", "on", "Script:557"),
    ("TimeShower:QEDshowerByQ", "on", "Script:558, card qed_shower"),
    ("TimeShower:QEDshowerByL", "on", "Script:559, card qed_shower"),
    ("TimeShower:QEDshowerByGamma", "on", "Script:560, card qed_shower"),
    ("TimeShower:alphaSuseCMW", "false", "Script:561"),
    ("TimeShower:weightGluonToQuark", "1", "Script:562"),
    ("TimeShower:MEcorrections", "on", "Script:654, card time_shower_me_corrections"),
    ("TimeShower:MEextended", "off", "Script:669, card time_shower_me_extended"),
    ("TimeShower:MEafterFirst", "off", "Script:680, card time_shower_me_after_first"),
    ("PartonLevel:MPI", "off", "Script:507, card ue_enabled"),
    ("HadronLevel:Hadronize", "on", "Script:524, card hadronize; off in F2"),
    ("BeamRemnants:primordialKT", "off", "Script:586, card primordialkt"),
    ("PDF:pSet", "LHAPDF6:<run set>", "Script:481; 13 without LHAPDF, Script:493"),
    ("Beams:frameType", "4", "Script:389"),
    ("Check:epTolErr", "0.001", "Script:376"),
    # masses and widths
    ("1:m0", "0.33", "Script:590"), ("2:m0", "0.33", "Script:591"),
    ("3:m0", "0.50", "Script:592"), ("4:m0", "1.50", "Script:593"),
    ("5:m0", "4.80", "Script:594; card b_mass overrides"),
    ("6:m0", "<run>", "Script:595"),
    ("11:m0", "0.510998928e-3", "Script:596"), ("13:m0", "0.1056583715", "Script:597"),
    ("15:m0", "1.77682", "Script:598"),
    ("23,24,25:m0", "<run>", "Script:599-601"),
    ("6,23,24,25:mWidth", "<run>", "Script:602-605"),
    # ickkw = 0
    ("JetMatching:doFxFx", "off", "Script:613"),
]
FXFX_SETTINGS = [  # ickkw = 3
    ("JetMatching:doFxFx", "on", "Script:622"),
    ("JetMatching:merge", "on", "Script:623"),
    ("JetMatching:qCut", "<Qcut>", "Script:624"),
    ("JetMatching:qCutME", "<ptj>", "Script:625"),
    ("JetMatching:coneRadius", "1.0", "Script:626"),
    ("JetMatching:etaJetMax", "1000.0", "Script:627"),
    ("JetMatching:nJetMax", "<njmax>", "Script:628"),
    ("JetMatching:scheme", "1", "Script:629"),
    ("JetMatching:setMad", "off", "Script:630"),
    ("Beams:setProductionScalesFromLHEF", "on", "Script:631"),
]
```

Also written: event counts, printing, tolerance of errors (365–375), decays and
stability by card (689–753), `Random:setSeed` and `seed` (757–758), free lines from
the card (764). `Beams:setProductionScalesFromLHEF = on` at line 433 is for Δ only.
`rapidityorder` is spelled so; Pythia's keys ignore case (PY8 `Settings.cc:1479`).
`srcPythia8/Pythia83.cc` attaches the matching hook only when `doFxFx` is on, and
refuses `Qcut <= qCutME`.

- **`nPartonsInBorn = −1` is a trigger**: Pythia then takes the number from `npNLO`
  and skips global recoil for H events, but only if that number is positive (PY8
  `SimpleTimeShower.cc:709–714, 2230`). Without the attribute (`ickkw = 0`), and for
  zero Born partons, H events do get global recoil on the first trial emission.
- **FSR matrix-element corrections are on**, against the Pythia manual's
  page on aMC@NLO matching, which says off for both. 2308.06389 (section 2) justifies
  `MEcorrections = on, MEextended = off`, and warns of `q q~ > Z* > q q~`-like cases.
  For Drell–Yan no Born parton radiates in the final state.

## 8. The alternative counterterm and the Fortran calls to Pythia

- `montecarlocounter_alt.f` is **dead code**: nothing in `Template/NLO` or `madgraph`
  names it, and the makefile lists only `montecarlocounter.o`. It is an older form.
- Pythia is called from Fortran only for MC@NLO-Δ (2002.12716): run card
  `mcatnlo_delta`, **default False** (`banner.py:5670`), Pythia 8 only (5934).
  `activate_Pythia8_compilation` (`amcatnlo_run_interface.py:5237`) then links
  `pythia8_wrapper.o`; otherwise `pythia8_fortran_dummy.o`, whose functions are
  empty, with `is_pythia_active = −1`. The Δ branches are guarded by
  `if (mcatnlo_delta)` (MCC:681, 687, 761, 1114, 1459). The default uses neither.

## 9. Per-point oracles

**`test_MC`** (`test_soft_col_limits.f`) compares counterterm plus `(1−G)` FKS
limits with the real matrix element's limit as `ξ -> 0` and `y -> 1`, and passes
when under 30% of points fail. It sets `shower_S_scale` to `1e10` beam energies in the
soft part and fixes the Bjorken `x`. So it cannot see: the kernel at finite angle, the
dead zone, `D`, `Π`, the luminosity, the scales, or the split into S and H.

**The patch** gives all quantities the brief lists. It applies to the pinned
files (`patch -p1 --dry-run`, both files clean); **it has not been compiled or
run** (no Fortran compiler here). Each point prints: one `VGMC partner` record per
partner with real and Born momenta, `VGMC flow` per flow, `VGMC sum`, then
`VGMC lum`, then `VGMC scalup` twice (S, H). Save as
`validation/madgraph/patches/mcatnlo-counterterm-dump.patch`, apply to a *copy* of
the tree named by `VG_MG5_ROOT`, never to the tree itself, and run few points
(the volume is a few kB per point).

```diff
--- a/Template/NLO/SubProcesses/fks_singular.f
+++ b/Template/NLO/SubProcesses/fks_singular.f
@@ -1003,6 +1003,8 @@
          do i=1,nofpartners
             if(lzone(i))then
               call get_mc_lum(j_fks,zhw(i),xi_i_fks_ev,xlum_mc_fact)
+              write(*,'(a,1x,i3,5(1x,d23.16))')'VGMC lum',i,
+     &             zhw(i),xlum_mc_fact,sevmc,xbk(1),xbk(2)
               do iamp=1, amp_split_size
                 if (amp_split_xmcxsec(iamp,i).eq.0d0) cycle
                 call amp_split_pos_to_orders(iamp, orders)
@@ -4487,6 +4489,9 @@
             enddo
          enddo
       endif
+      write(*,'(a,1x,i3,1x,l1,1x,i3,6(1x,d23.16))')'VGMC scalup',
+     &     iFKS,Hevents,MCcntcalled,SCALUP(iFKS),emsca,scalemax,
+     &     shower_S_scale(iFKS),shower_H_scale(iFKS),ref_H_scale(iFKS)
       return
       end
 
--- a/Template/NLO/SubProcesses/montecarlocounter.f
+++ b/Template/NLO/SubProcesses/montecarlocounter.f
@@ -771,6 +771,19 @@
          amp_split_xmcxsec(1:amp_split_size,1:ipartners(0))=
      $        amp_split_xmcxsec(1:amp_split_size,1:ipartners(0))*probne
       endif
+      do npartner=1,ipartners(0)
+         do cflows=1,max_bcol
+            if (colorflow(npartner,cflows).eq.0) cycle
+            write(*,'(a,2(1x,i3),1x,l1,4(1x,d23.16))')'VGMC flow',
+     &           ipartners(npartner),colorflow(npartner,cflows),
+     &           isspecial(cflows),
+     &           bornbars(colorflow(npartner,cflows),qcd_pos),
+     &           bornbarstilde(colorflow(npartner,cflows),qcd_pos),
+     &           MCsec(npartner,colorflow(npartner,cflows)),probne
+         enddo
+         write(*,'(a,1x,i3,1x,d23.16)')'VGMC sum',
+     &        ipartners(npartner),xmcxsec(npartner)
+      enddo
       if (btest(Mccntcalled,4)) then
          write (*,*) 'Fifth bit of MCcntcalled should not '/
      $        /'have been set yet',MCcntcalled
@@ -1488,6 +1501,20 @@
          write(*,*)'dampMCsubt = .false. : reconsider scale assignment'
          stop
       endif
+      write(*,'(a,6(1x,i3),1x,l1,20(1x,d23.16))')'VGMC partner',
+     &     nFKSprocess,i_fks,j_fks,ileg,fksfather,ipartners(npartner),
+     &     lzone(npartner),shat,xi_i_fks,y_ij_fks,qMC,z(npartner),
+     &     xi(npartner),xjac(npartner),xkern(1),xkernazi(1),
+     &     gfactsf,gfactcl,gfactazi,wcc,emscwgt(npartner),
+     &     emscav(npartner),scalemin,scalemax,probne
+      do i=1,nexternal
+         write(*,'(a,1x,i3,4(1x,d23.16))')'VGMC preal',i,
+     &        (pp(j,i),j=0,3)
+      enddo
+      do i=1,nexternal-1
+         write(*,'(a,1x,i3,4(1x,d23.16))')'VGMC pborn',i,
+     &        (p_born(j,i),j=0,3)
+      enddo
 c Main loop over colour partners used to end here
       return
       end
```

Fields of `VGMC partner`: sector, `i`, `j`, `ileg`, father, partner, live flag; `s`,
`ξ`, `y`, `qMC`, `z`, `ξ_sh`, `J`, `K G_s`, `K̃ G_s G_a`, `G_s`, `G_c`, `G_a`, `wcc` (1 for
Pythia 8), `D`, drawn scale, `scalemin`, `scalemax`, `Π`. `VGMC flow`: partner, flow,
special flag, `B̄`, `B̃`, `MC` **before** `Π`, `Π`. `VGMC sum`: `MC_c` **after** `Π`.
`VGMC lum`: partner, `z`, Jacobian factor, `H_ij`, the two `x`. `VGMC scalup`: event
index (odd S, even H), H flag, call bits, `SCALUP`, `emsca`, `scalemax`, `shower_S`,
`shower_H`, `ref_H`.

A dead partner has `K = 0`; if `is_pt_hard`, `VGMC partner` is absent. The draw
`emsca` cannot be reproduced, only replayed: feed the dumped value.

## 10. The first case: `q q~ > l+ l-` and its `q g` channel

One flow, one partner (the other incoming leg), `N = N_p = 1`, no azimuthal term
(quark father), `H_ij = 1`, never `is_pt_hard`.

| Real process | Sectors (`i`, `j`) | Splitting |
|---|---|---|
| `q q~ > l+ l- g` | (`g`, 1), (`g`, 2) | `q -> q g` |
| `g q~ > l+ l- q~` (and conjugate, mirrored) | (`q~`, the incoming gluon) | `g -> q q~` |

**Counterterm.** Emitter leg 1; exchange 1 and 2 for leg 2, with `y` always the
cosine to the emitter. `B` = Born `|M|²` averaged over colour and spin, full
colour, at the FKS Born; `s = m_ll²/x`:

```
|M|²_MC = 2 g² P(x) / (x Q²) · B · G_s · D(qMC) · Π(qMC) · Θ(qMC)
Q²      = s (1−x)(1−y)/2             = 2 p_a·p_i
qMC²    = (1−x) Q²
P(x)    = C_F (1+x²)/(1−x)           q -> q g
        = T_R (x² + (1−x)²)          g -> q q~
G_s     = G(x) for q -> q g ;  1 for g -> q q~
K       = ξ²(1−y) · 2 g² P/(x Q²) = 4 g² (1−x) P(x) / (s x)
density = f_a(x1_B/x) f_b(x2_B), 0 if x1_B/x > 1;  leg 2: f_a(x1_B) f_b(x2_B/x)
```

The flavours are the real process's; the flux, phase space and Jacobian are the
real's (the common factor `f` of section 4).

**Scales.** With `pT_l` the leptons' common `pT` in the Born frame:

```
ref      = max(pT_l, 30)
scalemin = max(0.1 ref, 10)
scalemax = max(ref, scalemin + 20)
p        = clip((qMC − scalemin)/(scalemax − scalemin), 0, 1)
D        = 1 − p²/(p² + (1−p)²)
Θ        = qMC <= max(min(scalemax, m_ll), 3)
u        = (10 − qMC)/9.5
Π        = 0 (qMC <= 0.5) | 1 (qMC > 10) | 1 − u⁴/(u⁴ + (1−u)⁴)
emsca    = scalemin + √r/(√r + √(1−r)) (scalemax − scalemin);  scalemax if MC = 0
SCALUP_S = max(min(emsca, scalemax, m_ll), 3)
SCALUP_H = max(min(scalemax, √s − pT_emission), 3)
```

`√s − pT_emission >= m_ll`, so for `m_ll >= 30` GeV `SCALUP_H = scalemax`. On the
`Z` peak `pT_l < 46` GeV, hence `scalemin = 10` and `30 <= scalemax < 46`. **[derived]**

**Weights**, per sector, `C` the FKS limits (S1's report):

```
H, q q~ : Π S_ij R L(x) − MC − (1−G_s) Π [ C_s + (1−G_c)(C_c − C_sc) ]
H, q g  : Π S_ij R L(x) − MC
S, q q~ : B + V + integrated − (C_s + C_c − C_sc) + (1−Π) S_ij R L(x) + MC
          + (1−G_s) Π [ C_s + (1−G_c)(C_c − C_sc) ]
S, q g  : integrated remnant − C_c + (1−Π) S_ij R L(x) + MC
```

For the gluon channel the replacement vanishes because `G_s = 1`. With one sector
in the `q g` channel `S_ij = 1`.

**Colour of the written event.** S: `q (501, 0)`, `q~ (0, 501)`. H, from it with a
new label: for `q q~ -> g` leg 1 `(502, 0)`, leg 2 `(0, 501)`, gluon `(502, 501)`; for
`g q~ -> q~` gluon `(501, 502)`, `q~ (0, 501)`, outgoing `q~ (0, 502)`. (Written from
colour conservation; compare up to relabelling.)

**Values to test against**, evaluated from the formulae above, not by MadGraph:
`m_ll = 91.188`, `ref = 40`, `α_s = 0.118`.

| `ξ` | `y` | `s` | `qMC` | `K` `q->qg` | `K` `g->qq~` | `G_s` | `D` | `Π` |
|---|---|---|---|---|---|---|---|---|
| 0.3 | 0.6 | 11878.9 | 14.6226 | 1.417103e−3 | 6.205771e−5 | 1 | 0.967885 | 1 |
| 0.3 | −0.8 | 11878.9 | 31.0192 | 1.417103e−3 | 6.205771e−5 | 1 | 0.154373 | 1 |
| 0.05 | −0.4 | 8752.90 | 3.91377 | 1.809422e−3 | 1.613857e−5 | 0.5 | 1 | 0.0900641 |

`K` here is before `G_s`. (0.5 is `G_s` for `q->qg`; it is 1 for `g->qq~`.)

## 11. What vibegraph has

| Need | State |
|---|---|
| Event record, `IDWTUP` −4, −3, 3, `SCALUP`, `<init>` | Serves (`lhef/record.rs`, `write.rs`) |
| `<scales>` line, `#aMCatNLO` line | Serve: `pt_clust_scales` (`build.rs:53`), `LheEvent::trailer` |
| Event attributes (`npNLO`, `npLO`) | **Missing**: `write_event` (`write.rs:254`) writes a bare tag, `LheEvent` has no field, `parse_event` sees only the body |
| Signed weights, unweighting | **Missing**: `trial_with` (`unweight.rs`) drops `w <= 0` as vanishing and `AcceptedPoint::weight` is at least 1. Needs an accept on `Σ\|w\|` and a signed pick |
| Signed weights, writing | The number prints. **Not safe**: `XMAXUP` is a `max` of signed weights from 0, `stochastic_multiplicity` returns 0 for `w <= 0`, parts with total weight `<= 0` are skipped, `WeightNormalisation` divides by the mean weight (`emit.rs`, `build.rs`) |
| Several events, scales, multiplicities per point; folding | **Missing**: `ChannelIntegrand` returns one value per point |
| Shower masses at fixed random numbers, incoming included | **Missing**: no such code found in `lhef/` or `unweight` |
| Kernel cross-check | Serves: `nlo/dipole/kinematics.rs` `InitialInitial`, `kernels.rs` `initial_initial` |
| Pythia driver | `mlm_match.cc` reads any settings file and records jet rates; it attaches `JetMatchingMadgraph` only under `merge` or `setMad`. It neither histograms `pT_ll` nor accumulates `info.weight()` |

## 12. Disagreements

**Source against papers**

1. Reference scale: 1405.0301 section 2.4.4 uses the Born `√ŝ`; the code uses
   `HT/2`, since version 2.5.3 (2002.12716, section 5), with an undocumented 30 GeV floor.
2. `G`: 1405.0301 (MCcntG) defines it going to 1 in the soft limit; the code's
   goes to 0 there.
3. 1002.4293 needs no soft damping for Pythia (its summed counterterms have the right
   soft limit); the code damps for Pythia 8 as for the others.
4. `Π` without Δ: 1405.0301 and 2002.12716 define MC@NLO with `R` wholly in H and
   an undamped MC term (Δ = 1). The code multiplies by `bogus_probne_fun` in the
   default too. I found no paper that documents it.
5. `get_mc_lum`'s comment against the FKS map (section 2).
6. Pythia's manual against MadGraph on `TimeShower:MEcorrections` (section 7).

**Against F1**

- *"B + V + ∫(MC − subtraction)"* omits `(1−Π) S R` and the `G` replacement.
- *"a dipole's counterterm lives on its own mapped Born"* is offered as a reason
  against dipoles; for initial-state emission that Born is the shower's own, and the
  FKS Born is not. F1's conclusion stands on its oracle argument, not on this one.
- Its open question is answered: the FKS-mapped Born.

**Against F2:** nothing contradicts it. It must switch off by hand what the default
card has on: hadronisation (F2 says so) and the **QED shower**, which F2 does not
mention and which moves lepton momenta. MPI and primordial kT are off by default.

**Apparent MadGraph defects** (read, not reproduced)

- `isspecial` is indexed by the loop counter, not the flow it points to
  (MCC:707, and 570): `isspecial(cflows)` against
  `isspecial(colorflow(npartner,cflows))`. Wrong only if leading flows are not
  numbered from 1; irrelevant with quarks at the ends.
- `special_check_SoftSing` calls `add_wgt` without its `orders` argument.

## Open questions

| Question | What would settle it |
|---|---|
| Size of the rapidity mismatch of section 2 | Showered `y_ll` of aMC@NLO against fixed order, and `VGMC lum` against the map |
| Pythia regularises `pT²` with `pT0Ref = 2` GeV in ISR; the counterterm does not. Is `Π` meant to cover it? | The authors; numerically, `pT_ll` below 10 GeV with the cut varied |
| Whether `gen`'s points above the envelope bias the sample visibly | The counts `imode 3` prints in R0's run |
| Whether the patch compiles, and its exact cost | One build in R0 or the counterterm session |

## Report items that do not apply

- **Public signatures:** none. **Gate:** no Rust, so `fmt`, `clippy` and `test` were not
  run. `pixi` is absent, so `kb-lint` was **not run**. **Oracle table and mutations:** no
  test was written. The scratch check behind **[checked]** compares my transcriptions of
  the formulae with each other and with explicit momenta; it cannot see a misreading of
  the Fortran, nor anything about MadGraph's output.
- **Sources:** the report's own commit cannot be listed in it; the base commit is.

**Deviations from the brief**

- I read Pythia 8.312's source, which the brief does not list, for "what Pythia does with
  it". R0 should confirm its Pythia is the same version.
- FxFx's scales and `<scales>` content are left to S3, the FKS limits `C` to S1.
- The git identity was set repo-locally as the dispatch notes ask.

## For downstream sessions

- Test first, without any reference: `S + H` equals the fixed-order integrand at each
  point; `K` equals the initial–initial dipole; `P(emsca > q) = D(q)`.
- Then the dump: compare `K`, `D`, `Π`, `B̄`, luminosity separately. `VGMC sum` alone
  hides compensating errors, and is blind to the azimuthal term in Drell–Yan.
- Compare with folding 1 1 1; the negative fraction to expect is near 7%.
- Use `(1−x)Q²`, not the emission's true `pT²`: they differ (14.62 against 13.08 GeV in
  the first row of section 10).

## Found

- vibegraph writes massless `c` and light quarks. Pythia moves a massless final `c` or `b`
  to its own mass by shuffling momentum between final partons (section 6); the MLM samples
  go through that today.
- `XMAXUP` and the sample cross section in `lhef/emit.rs` assume positive weights
  throughout; no assertion guards it.
- Two MadGraph defects above could be reported upstream once reproduced.
