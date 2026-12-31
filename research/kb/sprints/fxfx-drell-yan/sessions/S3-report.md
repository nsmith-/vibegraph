---
type: Session Report
title: "S3 report: FxFx merging in aMC@NLO and Pythia 8"
description: "FxFx as published and as coded at the pin: clustering, scales, NLL Sudakov, cuts, event attributes, Pythia's matching; a dump patch run on 0+1 jets; auto njmax is one too high."
status: draft
tags: [nlo, fxfx, merging, madgraph, pythia, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: fxfx, resource: "https://arxiv.org/abs/1209.6215", title: "Frederix, Frixione: Merging meets matching in MC@NLO"}
  - {id: amc, resource: "https://arxiv.org/abs/1405.0301", title: "Alwall et al.: MadGraph5_aMC@NLO"}
  - {id: weak, resource: "https://arxiv.org/abs/2108.07826", title: "Frederix, Tsinikos: On improving NLO merging for ttW production"}
  - {id: vjets, resource: "https://arxiv.org/abs/1511.00847", title: "Frederix, Frixione, Papaefstathiou, Prestel, Torrielli: A study of multi-jet production in association with an electroweak vector boson"}
  - {id: minlo, resource: "https://arxiv.org/abs/1206.3572", title: "Hamilton, Nason, Zanderighi: MINLO"}
---
Brief: [S3](S3.md). No Rust.

**Read:** MadGraph5_aMC@NLO 3.7.1 at the pinned `b7687064`; Pythia **8.312**
(what `pixi.lock` resolves: conda package `pythia8-8.312-py311h5756c45_105`;
its `JetMatching.h` is byte-identical to the one in the public 8.312 source
release); the five papers above from their arXiv sources, equation numbers from
their PDFs.
**Run:** the pinned tree, copied to a scratch area with the dump patch of
section 4, for `p p > e+ e- + 0, 1 j` at `ickkw = 3`, 300 events, then Pythia
8.312 on them. A statement marked **(run)** was checked on that output;
everything else is read from the source. The two-jet multiplicity was not run.

Short names: `SP/` = `Template/NLO/SubProcesses/`, `MC/` =
`Template/NLO/MCatNLO/`, `mi/` = `madgraph/interface/`, `JM:` = Pythia's
`include/Pythia8Plugins/JetMatching.h`. "0j", "1j", "2j" is the Born
multiplicity `i`; the "`i`-jet sample" has S events with `i` partons and H
events with `i+1`.

## What the design depends on most

1. **There is no `D` function in the code.** The matrix-element side has one
   sharp cut, `min(μ_0..μ_n) > ptj`, on the clustering scales of each
   kinematics. The upper limit `D(d_{i+1})` exists only as Pythia's veto at
   `qCut` and as the shower scale inside the Monte Carlo counterterm.
2. **The weights are**: S-type terms `× min(Δ_S, 1)` with the subtraction
   `−α_s min(E1, 0) B`; H-type terms `× min(Δ_H, 1)` without one. `Δ` is NLL
   with quark line `C_F(L − 3/4)` and is above 1, so replaced by 1, for
   roughly `d > Q/4.5`.
3. **For Drell–Yan plus jets a quark can be "weak"**: when the pair is clustered
   onto a final-state quark, that quark is not matched, has no `ptj` cut and
   gets no Sudakov. 8% of the sampled one-jet Born points **(run)**. The event
   tells Pythia by a `<scales>` entry 0.001 GeV below `SCALUP`.
4. **`njmax = -1` (automatic) is one too high at the pin** **(run)**. Write
   `njmax = 2` explicitly for `0, 1, 2 j`.
5. **There is no fixed-order or LO run with `ickkw = 3`**, and no cross section
   to which the samples' `S + H` must sum. The merged total is known only after
   Pythia's veto and is not the inclusive one.

# 1. The method

Notation of 1209.6215: `T_i` tree with `i` partons, `V_i` virtual, `K` the
fixed-order subtraction kernel, `K^MC` the shower's; `d_j` the kT distance at
which `j` jets become `j−1`, `d_1 ≥ d_2 ≥ …`; `d_j = √s` for `j ≤ 0` (2.11);
`Ξ_S`, `Ξ_H` the S and H kinematics; `N` the highest multiplicity.

**Unmerged** (2.4, 2.5): `S_i = T_i + V_i − T_i K + T_i K^MC`,
`H_i = T_{i+1} − T_i K^MC`.

**Merging-scale function** (2.6): `D(μ) = 1` for `μ ≤ μ_1`, decreasing, `0` for
`μ > μ_2`. Sharp form (2.7): `D(μ) = Θ(μ_Q − μ)`. Smooth form, (3.1) and (3.2):
`D = f(x)`, `f(x) = (1−x)^{2α} / ((1−x)^{2α} + c x^{2α})`,
`x = (μ−μ_1)/(μ_2−μ_1)` clipped to [0, 1], `α = c = 1`.

**Limited samples**, `i < N` (2.32, 2.33; `i = 0` is the special case 2.30,
2.31):

```
S̄_i = [ T_i + V_i − T_i K + T_i K^MC D(d_{i+1}(Ξ_H)) ]
        × (1 − D(d_i(Ξ_S))) Θ(d_{i−1}(Ξ_S) − μ_2)
H̄_i = { T_{i+1} (1 − D(d_i(Ξ_H))) Θ(d_{i−1}(Ξ_H) − μ_2)
        − T_i K^MC (1 − D(d_i(Ξ_S))) Θ(d_{i−1}(Ξ_S) − μ_2) } × D(d_{i+1}(Ξ_H))
```

`i = N` (2.34, 2.35): the same without any `D(d_{N+1})`. So `1 − D(d_i)` keeps
the sample's own jets hard, `D(d_{i+1})` keeps the extra emission soft. In `S̄`
the latter multiplies **only** the Monte Carlo term; in `H̄` it multiplies the
whole bracket. 1405.0301 section 2.4.5 restates these at fixed real process and
FKS pair (2.133 ff.), and says the merging does not impose unitarity.

**Shower scales** (2.36–2.38), with `μ_D = D^{-1}(r)`, `r` random:
S `min(d_i, μ_D)`; H `max(d_i − d_{i+1}, d_i − μ_D)`; for `i = N` no `μ_D`.

**Sudakov reweighting** (2.39–2.41):

```
Ŝ_i = [ S̄_i + dσ^Δ_i ] Δ_i(μ_S,min, μ_S,max)
Ĥ_i = H̄_i Δ_i(μ_H,min, μ_H,max)
dσ^Δ_i = − T_i (1 − D(d_i(Ξ_S))) Θ(d_{i−1}(Ξ_S) − μ_2) Δ_i^(1)
```

`Δ^(1)` is the order-`α_s` term of `Δ`. The subtraction is in S only and is
proportional to the Born; all of `H̄`, its `K^MC` term included, takes the `Δ`
of the H kinematics, with the softest `d` of the `i+1` partons left out. Scales
(2.42–2.47): `μ_max = max(μ_ME, d_1)`; `μ_min = min(d_i, μ_D)` for `i < N`,
`d_N` for `i = N`.

**Coupling and factorisation scales** (2.48): `μ̄ = (μ_ME^b ∏_{j≤i} d_j)^{1/(i+b)}`,
`b` the power of `α_s` in the lowest Born; `μ_R = μ̄`, `μ_F = d_i`. No separate
`α_s` ratios.

**What is really done** (2.49 and the text after it): `Δ_i(μ_min, μ_max)` splits
into a part below `d_i`, which an MLM-type rejection after the shower supplies,
and `Δ_i(d_i, μ_max)`, which is computed at NLL. The hard events are generated
with the `1 − D` conditions relaxed. Jets: kT, `R_0 = 1`; matched within
`1.5 R_0` in η–φ; exactly `i` jets above `μ_D` for `i < N`; for `i = N` the
hardness is `d_N` and the `N` or `N+1` partons must match the hardest shower
jets. The same conditions hold for S and H. The paper's results use HERWIG 6.

**Later change** (2108.07826): jets from QCD emission off a leg that the shower
would not produce ("weak jets") are left out of the matching, and the clustering
follows MiNLO with electroweak lines included. Scales (3.1), (3.2):
`μ_R = [(μ_Q^h)² ∏ d_i]^{1/(2+n)}`, `μ_F = d_n`. The code at the pin is this
version, not the 2012 one.

# 2. The implementation at the pin

## 2.1 Run card

| Field | With `ickkw = 3` | Source |
|---|---|---|
| `ickkw` | 3; allowed −1, 0, 3, 4 | `madgraph/various/banner.py` `RunCardNLO`, 5710–5736 |
| `fixed_ren_scale`, `fixed_fac_scale`, `fixed_QES_scale` | forced `False` | `check_validity`, 5797–5819 |
| `dynamical_scale_choice` | forced `[-1]` | same |
| `jetalgo`, `jetradius` | forced 1.0, 1.0; not read by the FxFx cut | same; `SP/cuts.f` 448 |
| `ptj` | the generation cut, on `min μ_j` and on kT jets; default 10 | `SP/cuts.f:passcuts_fxfx` |
| `etaj` | not used | same |
| `maxjetflavor` | hidden, default 4, raised to the beams' largest flavour (6046–6048), and to the model's `Nf` at run time | `banner.py`; `SP/setcuts.f` 59–64 |
| `bwcutoff` | 15; which lepton pairs must be clustered as a resonance | `SP/cluster.f:IsBreitWigner` |
| `parton_shower` | `PYTHIA8` or `HERWIGPP`, needed for `npNLO` | `SP/driver_mintMC.f` 1153–1199 |
| `mll`, `mll_sf` | ordinary lepton cuts, still applied. There is **no upper mass cut** in the card | `banner.py` |

A process whose multiplicities differ gets `ickkw = 3`, the scale choices,
`jetalgo = jetradius = 1` and `PYTHIA8` by default (`banner.py` 6089–6123)
**(run)**.
Refused: fixed-order mode with `ickkw` 3 or 4
(`mi/common_run_interface.py` 6641–6645); `ickkw = 3` at LO
(`mi/amcatnlo_run_interface.py` 5894–5895).

## 2.2 The clustering (`SP/cluster.f`)

`cluster_and_reweight(iproc, …)` is called with `iproc = 0` for the Born
kinematics `p1_cnt(:,:,0)` and with `iproc = nFKSprocess` for the real one. The
`next`-body event is clustered `nbr = next − 3` times to a **2→1** process.

**Allowed histories.** `iforest_to_list` (158) turns every propagator of every
diagram topology of that process into a bit mask of external legs. A pair may
be merged if its mask is in at least one still-valid topology; after a merge,
topologies without that mask drop out (`cluster_one_step` 789,
`update_valid_confs`). QCD and electroweak propagators are treated alike. The
integration channel does not restrict the history
(`cluster_according_to_iconfig = .false.`, l. 336), with one exception: an
s-channel resonance of the channel whose pair mass is within `bwcutoff · Γ` must
be in the history (`IsBreitWigner` 657, `remove_confs_BW`).

**Choice.** At each step the allowed pair with the smallest scale; the first one
wins a tie (strict `<`). At the end several topologies can remain:
`set_cluster_conf` (1114) takes the only one, else the integration channel if it
is valid, else one by a round-robin counter that is saved between calls. In the
last case the result depends on the history of calls.

**Scale of a merge** (`cluster_scale` 1159; `dj_clus` 2144; `DJB_clus` 2201):

| Merge | Scale (GeV) |
|---|---|
| initial with final `j` | `√((E−p_z)(E+p_z))` of `j` = its `m_T`; `× (1 + 10⁻⁶)` if `j` goes opposite to that beam |
| final pair on a required resonance | pair mass |
| three massless lines; massive → massive + massless; three massive; massless → two massive | `√dj` with `dj = max(m_i, m_j)² + 2 min(p_T²)(cosh Δη − cos Δφ)`, η pseudorapidity, `D = 1` |
| massless → massless + massive (`q → q V`) | `½ √|p_massless · (p_i + p_j)|` |
| massive → two massless | pair mass |

A colour singlet inside the event counts as massive here. With no hadron beams
`dj` is Durham's. A light line (`m < 1`) against a heavy one replaces `dj` by
the light one's `m_T²`.

**Kinematics after a merge** (`update_momenta` 871): final pair: four-momentum
sum. Initial: `p_beam − p_j`, then boost to the new centre of mass and rotate the
beams onto `z`.

**After the last merge** the terminal scale `CL0` (`cluster_scales(0)`) is the
`m_T` of the one remaining final line if the last merge was final-final, else of
the line that was not clustered at the 2→2 step.

**Correction** (`update_cluster_scales` 998): every vertex with exactly **two**
coloured lines `a, b` (the "change-line" vertices, `q → q V`) gets
`√(2|p_a · p_b|)` in place of the scale above. If the 2→2 is a pure s-channel
QCD process, its two scales become the geometric mean of the two `m_T`.
The merges have already been ordered by the uncorrected scales.

**Which partons are jets** (`matching_particles` 1535–1736) → `need_matching`:

- 0: colourless. −1: massive and coloured. 1: every massless gluon.
- A massless quark is decided by the first merge (in order; the 2→1 last) that
  contains it. Final-state merge: −1 if the cluster also contains a 0 or −1
  leg; 1 if the mother is a gluon from a singular `g → q q̄`. Merge with a beam:
  −1 if the cluster contains a 0 or −1 leg; else 1 if both the incoming and the
  t-channel line are massless, −1 if not.
- The code says it "only works correctly for MAXIMALLY QCD-LIKE PROCESSES".

**Weak quarks in Drell–Yan (run).** For `q g → q Z` the pair is first merged to
`V`; then either `q` goes to a beam, or `V` goes onto `q` when
`½√|p_q·(p_q + p_V)|` is smaller than `p_T(q)`. In the second case the quark is
−1. Fractions of the clustered points: 1j Born 8% (1040 of 13016), 0j real 2.7%
(56 of 2048), 1j real 14% (1429 of 10093). These are fractions of sampled
points, not of cross section. Weak quarks
in the 300 events: 5.

## 2.3 The scales and which vertices carry them (`Reweighting`, 460–615)

Walk the merges `k = 1 … nbr`, keep `hard` = running maximum of their scales:

- **QCD vertex** (three coloured lines). Scale updates `hard`; if it raises it,
  the "central" scale `μ_0` is reset to it.
  - *S kinematics.* The first one that `startQCDvertex` accepts sets
    `μ_1 = μ_F = q0` = its scale. No Sudakov yet.
  - *H kinematics.* The first accepted one is **skipped** (its legs are
    remembered); the second is the start vertex. This is the paper's "softest
    `d` left out".
  - Every later one adds `μ_n = hard` (running maximum, not its own scale) and
    Sudakov factors for the lines present, from the previous `hard` to the new.
- **Change-line vertex.** No `μ_n`. If it raises `hard`, `μ_0` is multiplied by
  it (or set to it, just after a QCD vertex), and the Sudakovs run up to it.
- After each merge the two daughters are replaced by the mother in the list of
  lines (`update_type`). The 2→1 process is treated last with `CL0`.
- `μ_0` becomes the geometric mean of the change-line scales above the hardest
  QCD vertex; with none it is the hardest QCD scale; with neither it is
  `max(hard, CL0)`. If no start vertex was found, `μ_F = μ_0`, `n = 0`.

`startQCDvertex` (1426–1494) needs a cluster of exactly two external legs (three
if it contains the skipped one), all of its final-state legs with
`need_matching = 1`, and a singular splitting (`IR_cluster` 1496: `X → X g`,
`g → q q̄`, `q → q` with massless mother).

**μ_R** (`SP/setscales.f` 250–270), `b` = power of `α_s` in the Born of the
sample: `b > n`: `(μ_0^{b−n} ∏_{j=1..n} μ_j)^{1/b}`; `b = 0`: `μ_0`; else
`(∏ μ_j)^{1/b}`. **μ_F** = `μ_F` above (425–428). Both have a floor of 2 GeV.
The Ellis–Sexton scale is not an FxFx scale: it is the default `H_T/2`.

**Drell–Yan, spelt out** (`t` = the t-channel virtuality of the core line):

| Kinematics | Scales | `Δ` | |
|---|---|---|---|
| 0j S | `μ_R = μ_F = m_ll` | 1 | (run) 3072 points, 6e-16 |
| 0j H, standard | `μ_R = μ_F = max(p_T, √(m_ll² − t))` | 1 | (run) 1992 points, 1e-4 cut |
| 1j S, standard | `μ_1 = p_T` (or `× (1+10⁻⁶)`); `μ_R = μ_F = μ_1`; `Q = √(m_ll² − t)` | two quark lines, `Δ_q(p_T, Q)²` | (run) 11976 points, 5e-14 on `Q` |
| 1j S, weak quark | `n = 0`, `μ_R = μ_F = μ_0 = √ŝ` | 1 | (run) 1040 points |
| 1j H, standard | as 1j S after the softest merge is made | as 1j S | (run) scales and exponents, not the kinematics by hand |
| 2j S, both matched | `μ_1 = d_2`, `μ_2 = max(d_1, d_2)`; `μ_R = √(μ_1 μ_2)`, `μ_F = d_2` | lines at the 2→2+V level (`q, q̄, g` for `q q̄ → g V`) from `d_2` to `d_1`, then the two quark lines to `Q` | read only |

## 2.4 The Sudakov factor

`QCDsudakov(q0, q2, q1, …)` (1740): for each line of mass `m`, exponent
`S(q0, q2) − S(q0, max(q1, m))`, with `q0` the **lowest** scale of the event,
`q1 → q2` the step. So the hard scale inside the logarithm is `q2`, not the
overall `Q`. `Δ = exp(Σ)`. `S(q0, Q) = ∫_{q0}^{Q} Γ(q) dq` with (`Gamma`,
1934–2047), `L = ln(Q/q)`:

```
quark : Γ = −(2/q) (C_F α_s/π) [ L − 3/4 + L α_s κ/(2π) ]
gluon : Γ = −(2/q) { (C_A α_s/π) [ L − 11/12 + L α_s κ/(2π) ]
                     + Σ_{f ≤ maxjetflavor} α_s/(6π)
                     + Σ_{maxjetflavor < f ≤ 6} α_s/(4π) (1/(1+r)) (1 − 1/(3(1+r))) }
κ = C_A (67/18 − π²/6) − (5/9) maxjetflavor,   r = m_f²/q²
α_s = α_s(max(q, 0.5 GeV))
```

A massive quark line adds `−(2/q)(C_F α_s/2π)[½ − x atan(1/x) − (1 − x²/2) ln(1 + 1/x²)]`,
`x = q/m`; heavier coloured particles use `C α_s (ln(Q/m) − ½)/π`, no `κ`.

- **Order:** NLL, `A1, B1, A2`. With massless flavours only, it equals MiNLO's
  (A.1)–(A.3) per line; checked by algebra.
- **Expansion:** the same integral with `α_s = 1` and no `κ`; `E1` = the sum
  over lines. For one quark line `S1(q0, Q) = −(2C_F/π)(ℓ²/2 − 3ℓ/4)`,
  `ℓ = ln(Q/q0)`, and `E1` sums the differences **(run**: 41212 quark lines,
  3e-12**)**. `Δ = exp(Σ)` **(run**: 28229 points, 7e-15**)**. The `α_s`-dependent
  quark integral and the gluon line were not recomputed: gluon lines do not
  occur below 2j.
- **Method:** CERNLIB `DGAUSS`, relative 1e-7, no table; a cache of recent calls
  (64 slots, only the first 20 refilled). `α_s` is the PDF set's: LHAPDF's
  `alphasPDF` (`Source/alfas_functions_lhapdf6.f` 74), or for internal sets an
  interpolation in a 3 × 256 point grid (`Source/alfas_functions.f` 72).
- **Caps** (`SP/fks_singular.f` 1229, 1230, 1290): `Δ → min(Δ, 1)`,
  `E1 → min(E1, 0)`. For quark lines `E1 > 0` exactly when `ℓ < 3/2`, that is
  `q0 > Q/4.5`. **(run)** 9285 of 28229 points had a raw `Δ > 1`.

## 2.5 Where the weights enter

`set_FxFx_scale(iterm, p)` (`SP/fks_singular.f` 1141–1357) multiplies the
prefactors `f_*` that every contribution carries; negative `iterm` only restores
the scales.

| `iterm` | Kinematics | Factor | Terms multiplied |
|---|---|---|---|
| 1 | Born | `Δ_S` | Born, integrated counterterms, virtual (`f_b`, `f_nb`) |
| 2 | Born, inside the `n+1` loop | `Δ_S` | soft, collinear, soft-collinear FKS counterterms and the degenerate remnants (`f_s, f_c, f_dc, f_sc, f_dsc`); **the Monte Carlo term in S** (`f_MC_S`) and its soft/collinear forms (`f_s_MC_S`, …) |
| 3 | real | `Δ_H` | the real matrix element (`f_r`) and **the Monte Carlo term in H** (`f_MC_H`) |
| 3 | real | `Δ_S` | the soft/collinear forms of the H Monte Carlo term (`f_s_MC_H, f_c_MC_H, f_sc_MC_H`) |

The subtraction is one line of `compute_nbody_noborn` (532–544):
`wgt −= E1 · B · f_nb · g_s² / 4π`, i.e. `−α_s(μ_R,S) E1 B Δ_S`. Since `E1 ≤ 0`
it is positive for `B > 0`. This is (2.41). It runs only with one Born coupling
order and not in a Born-only call.

**Order in `sigintF`** (`SP/driver_mintMC.f` 693–968):

| Piece | Scales and `α_s` | Cut |
|---|---|---|
| Born, virtual (817–821) | S | S |
| Monte Carlo term, S and H parts alike (893–897) | **H** | **S** |
| FKS counterterms (911–921) | S | S |
| real (924–931), times the damping `probne` of S2's subject | H | H |

**Cut** (`SP/cuts.f:passcuts_fxfx` 448–485), with the partons whose
`need_matching ≠ −1`: (a) FastJet kT, `R = 1`, `p_T > ptj`, `|η| < 1000`, must
find `n` or `n − 1` jets; (b) `min(μ_0 … μ_n) ≥ ptj`. For the S kinematics the
FKS parton is present with zero momentum and counts as matched (1232).

**Shower scales.**

- `shower_S = min(μ_0 … μ_n)` of S, `shower_H = min(μ_0 … μ_n)` of H
  (1238, 1293–1305) **(run)**: the lowest scale the Sudakovs reached.
- `ref_H = shower_H + h/2` for `i ≥ 1`, with `h` the smallest kT distance
  (`R = 1`) of the real event, from `set_shower_scale_noshape` (4494–4619)
  **(run)** 10040 points, 5e-11. For 0j the routine gives `ref_H = shower_H −
  (√ŝ − p_T)` **(run)**, 2048 points, 7e-15, so the H formula below always
  returns `shower_H` there, and its hardness for the test of l. 1140 is 0.
- In the Monte Carlo counterterm the upper scale is
  `max(min(·, shower_S), floor)`, and an emission above it is outside the
  shower's region (`SP/montecarlocounter.f` 5135–5137). The counterterm is zero
  if `h > shower_S` (1140). **This is the code's `D(d_{i+1})` on `K^MC`**, with
  `d_i` in the place of `μ_2`.
- Written `SCALUP` (`set_shower_scale` 4292–4491): S
  `min(t, scalemax, shower_S)`; H
  `min(scalemax, max(shower_H, ref_H − min(t, scalemax)))`, `t` the shower scale
  drawn by the matching.

**Scale variations** (`reweight_scale` 2564–2640) rescale `μ_R`, `μ_F` in `α_s`
and the PDFs; `Δ` and `E1` stay at their central value.

## 2.6 What is written to the event

| Item | Form | Source |
|---|---|---|
| Multiplicity | `<event npLO=' -1 ' npNLO=' i '>`, the **Born** multiplicity: coloured light legs of the real process minus one; same for S and H **(run)** | `SP/driver_mintMC.f` 1153–1199; `SP/handling_lhe_events.f` 757–772 |
| `SCALUP` | 2.5 | |
| Per-leg scales | `<scales pt_clust_4="20.92640" …></scales>`, just before `</event>`; one per **final** particle, leptons too; the number is its 1-based position in the event | `SP/add_write_info.f` 623–652; `handling_lhe_events.f` 864–866 |
| Their value | `SCALUP`; for `need_matching = −1`, `SCALUP − 0.001` | same |
| LHE version | 3.0 | `handling_lhe_events.f` 30, 163 |

The leptons' entries matter: they keep Pythia's maximum at `SCALUP` when every
quark is weak. The clustering, `μ_j`, `Δ` and `E1` are **not** in the event
file. `μ_R` and `μ_F` are only in the reweighting record, if it is switched on.

**Example (run).** `npNLO = 1`, H event `g s̄ → Z s̄ g`, `SCALUP = 102.46857`:
`s̄` has 102.46757 (weak), gluon and leptons 102.46857.

## 2.7 Term by term against the paper

| Paper | Code |
|---|---|
| `1 − D(d_i)`, `Θ(d_{i−1} − μ_2)` at `μ_Q` | sharp `min μ_j ≥ ptj`, `ptj ≤ qCut/2` advised; the rest left to Pythia (the paper's "relaxing") |
| `D(d_{i+1})` on `T_{i+1}` in H | absent; Pythia vetoes |
| `D(d_{i+1})` on `T_i K^MC`, S and H | `Θ(shower_S − t)` in the counterterm; Pythia vetoes |
| `K^MC` in H with `Δ_H` | same, except its soft/collinear limits, with `Δ_S` |
| `dσ^Δ` | same, with `E1` capped |
| `μ_max = max(μ_ME, d_1)`, `μ_ME` fixed | clustered: running maximum, `√(2 p·p)` at electroweak vertices |
| `μ_min = min(d_i, μ_D)` | `d_i`; the part below is Pythia's |
| `μ̄` with `μ_ME^b` | same form, `μ_0` and running-maximum `μ_j` |
| shower scale S `min(d_i, μ_D)` | `min(d_i, t)` |
| shower scale H `max(d_i − d_{i+1}, d_i − μ_D)` | `max(d_i, d_i + d_{i+1}/2 − t)` for `i ≥ 1`; `μ_0` for `i = 0` |

# 3. The shower side

## 3.1 `JetMatchingMadgraph` with `doFxFx` (Pythia 8.312)

**It does not distinguish S from H.** It reads `npNLO` from the event's
attributes (`JM:` 1355–1361; the setting `nPartonsNow` if it is absent) and
counts the partons it finds.

*Classes* (`sortIncomingProcess` 1367–1464): a gluon or quark with
`|id| ≤ nQmatch` is **type 0** (match) if
`trunc(1000 · scale) == trunc(1000 · SCALUP)`, else **type 2** (weak); heavier is
type 1. The per-leg `scale` exists only with
`Beams:setProductionScalesFromLHEF = on` (`src/LesHouches.cc` 1023–1068): last
integer of each `pt_clust_N` = the particle; smallest value if several;
`SCALUP` is reset to the largest. **(run)** Pythia's counts per class equal the
event file's for all 300 events; with the switch off all five weak quarks
become type 0.

*When*: `doVetoPartonLevelEarly` (384–460), called from
`src/PartonLevel.cc` 1012, after ISR, FSR and MPI, before remnants, resonance
decays and hadronisation. MPI partons are removed (`subEvent`).

*Input*: final coloured partons that do not descend from a type 1 or type 2
parton (`jetAlgorithmInput` 1470).

*Jets*: `SlowJet`, `kT` (power 1) whatever `slowJetPower` and `jetAlgorithm` say
(1139–1140), `R = coneRadius`, `|η| < etaJetMax`. Measure
`d_iB = p_T²`, `d_ij = min(p_T²)(Δy² + Δφ²)/R²` (`useStandardR` default,
`src/Analysis.cc` 988–992), although the comment says "QCD distance measure".
Clustering stops when the smallest distance exceeds `qCut²`; what is left are
the jets (1610–1622).

*Light matching* (`matchPartonsToJetsLight`), `n = npNLO`, `n2` = number of
type 2, `Nmax = nJetMax`:

1. `nReq = n − n2`; but the number of type 0 if `n = Nmax` and `n2 = n + 1`
   (1629–1633).
2. `n < Nmax`, `n2 > 0` and `n2 = n + 1`: veto (1638).
3. Fewer jets than `nReq`: veto (1644).
4. `n < Nmax` and more jets than `nReq`: veto (1657).
5. `q² = max(qCut², softest type-0 p_T²)` (1692), `× clFact²` (1698).
6. The `nReq` hardest jets, one at a time against each type 0 parton: matched if
   the pair would merge (not go to the beam) at `d_ij < q²` (1740–1783). One
   parton may match several jets.
7. `n < Nmax`: veto unless all `nReq` matched; `n = Nmax`: veto if fewer
   (1791–1794).

*Then* type 1 partons (1865), and type 2 only if there are any (1945): the weak
partons are rescaled to `p_T = E_cm`, clustered with their radiation, vetoed if
fewer than `n2` clusters above `qCut`, or (exclusive mode) more.

**So, for an S event** (`n` partons): the jets at `qCut` must be exactly the
partons (`n < Nmax`), or the hardest ones must be (`n = Nmax`). **For an H
event** (`n+1` partons): the same, but the `n` jets may match any of the `n+1`
partons; a real emission that is a jet above `qCut` is vetoed for `n < Nmax`.
This is `D(d_{i+1})` for `T_{i+1}`.

**Merged cross section** = `Σ` weights of the accepted events / number of
showered events (`MC/srcPythia8/Pythia83.cc`), read by the interface from the
log (`mi/amcatnlo_run_interface.py` 4394–4425).

## 3.2 Settings

Written by MadGraph, in `MC/Scripts/MCatNLO_MadFKS_PYTHIA8.Script` ("Script").
The dampening, recoil and scale settings of the unmerged matching belong to S2;
they are listed because one driver must write all of them.

```python
MG_SETTINGS = [
    ("JetMatching:doFxFx", "on", "Script:622 ickkw=3; off at 613 for ickkw=0"),
    ("JetMatching:merge", "on", "Script:623"),
    ("JetMatching:qCut", "<Qcut>", "Script:624 shower_card Qcut; -1 -> 2*ptj, common_run_interface.py:6683"),
    ("JetMatching:qCutME", "<ptj>", "Script:625 run_card ptj"),
    ("JetMatching:coneRadius", "1.0", "Script:626"),
    ("JetMatching:etaJetMax", "1000.0", "Script:627"),
    ("JetMatching:nJetMax", "<njmax>", "Script:628 shower_card njmax; -1 -> max_n_matched_jets, common_run_interface.py:6691 (one too high)"),
    ("JetMatching:scheme", "1", "Script:629"),
    ("JetMatching:setMad", "off", "Script:630"),
    ("Beams:setProductionScalesFromLHEF", "on", "Script:631"),
    ("Beams:frameType", "4", "Script:389"),
    ("Check:epTolErr", "0.001", "Script:365-376"),
    ("TimeShower:pTmaxMatch", "1", "Script:546-562"),
    ("TimeShower:pTmaxFudge", "1", "Script:546-562"),
    ("TimeShower:alphaSvalue", "0.118", "Script:546-562"),
    ("TimeShower:alphaSorder", "1", "Script:546-562"),
    ("TimeShower:alphaEMorder", "0", "Script:546-562"),
    ("TimeShower:alphaSuseCMW", "false", "Script:546-562"),
    ("TimeShower:dampenBeamRecoil", "off", "Script:546-562"),
    ("TimeShower:globalRecoil", "on", "Script:546-562"),
    ("TimeShower:nMaxGlobalRecoil", "1", "Script:546-562"),
    ("TimeShower:globalRecoilMode", "2", "Script:546-562"),
    ("TimeShower:nMaxGlobalBranch", "1", "Script:546-562"),
    ("TimeShower:nPartonsInBorn", "-1", "Script:546-562"),
    ("TimeShower:limitPTmaxGlobal", "on", "Script:546-562"),
    ("TimeShower:weightGluonToQuark", "1", "Script:546-562"),
    ("SpaceShower:pTmaxMatch", "1", "Script:575-583"),
    ("SpaceShower:pTmaxFudge", "1", "Script:575-583"),
    ("SpaceShower:alphaSvalue", "0.118", "Script:575-583"),
    ("SpaceShower:alphaSorder", "1", "Script:575-583"),
    ("SpaceShower:alphaEMorder", "0", "Script:575-583"),
    ("SpaceShower:alphaSuseCMW", "false", "Script:575-583"),
    ("SpaceShower:rapidityOrder", "off", "Script:575-583"),
    ("SpaceShower:MEcorrections", "<shower card>", "Script:640-682"),
    ("TimeShower:MEcorrections", "<shower card>", "Script:640-682"),
    ("TimeShower:MEextended", "<shower card>", "Script:640-682"),
    ("TimeShower:MEafterFirst", "<shower card>", "Script:640-682"),
]
```

The same blocks also write the QED-shower switches, primordial kT (586), masses
and widths (590–605), MPI (507/512), hadronisation (519/524) and the PDF
(481/493) from the shower card.

`JetMatching` settings MadGraph does **not** write, so Pythia's default holds
(`share/Pythia8/xmldoc/JetMatching.xml`):

| Setting | Default | Effect under FxFx |
|---|---|---|
| `nQmatch` | **5** | classifies the hard partons only. The shower's `g → b b̄` is not affected. **(run)** 4 and 5 give the same number of vetoes in every class |
| `clFact` | 1.0 | step 5 |
| `exclusive` | 2 | set from the parton count and `nJetMax`; only used for type 1 and 2 |
| `jetAllow` | 1 | drops colourless particles |
| `eTjetMin` | 20 | passed to `SlowJet` as its `pTmin`; the counts use `sizeAll − sizeJet` |
| `slowJetPower`, `jetAlgorithm` | −1, 1 | overwritten |
| `nPartonsNow` | −1 | only without `npNLO` |
| `doShowerKt` | off | on would switch this matching off |
| `doVeto` | on | |

`qCutME` enters only the jet lists kept for differential jet rates, not the
decision.

**`Qcut` below `2 ptj`** gives an error message, not a stop
(`common_run_interface.py` 6684–6686); `Pythia83.cc` 78 refuses `Qcut ≤ ptj`.

**`njmax = -1` is wrong at the pin.** The documentation page defines it
as the largest **Born** multiplicity. The automatic value is
`max_n_matched_jets`, filled in `write_split_me_fks`
(`madgraph/iolibs/export_fks.py` 1988–2003), which writes Born **and real**
matrix elements (called for the reals at 1900). **(run)** the `0, 1 j` process
has `max_n_matched_jets = 2`. With `nJetMax = 2` the one-jet sample is treated
as not the highest: vetoes in it rise from 81 to 100 of 161 events at the same
seed. For `0, 1, 2 j` the code gives 3 (read, not run).

# 4. Per-event oracles

One switch, `VG_FXFX_DUMP=<n>`, writes the first `n` clustered points of each
channel to `fxfx_dump.dat` in the channel's directory. Proposed file:
`validation/madgraph/patches/fxfx-dump.patch`, applied to a **copy** of the tree
that `VG_MG5_ROOT` then names. **(run)** It applies to the pin with `patch -p1`,
compiles, and produced every "(run)" number about scales above.

| Record | Fields | What it pins |
|---|---|---|
| `SUD` | line, type, mass, `q0`, `q1`, `q2`, exponent, expansion | each Sudakov factor; written **before** its `PT` |
| `PT` | `iproc` (0 = S), channel, chosen topology, `next`, `nbr`, `n` | starts a point |
| `P` | leg, pdg, `need_matching`, `E px py pz` | join key, jet class |
| `CL` | step, mask, side, scale, pdg of mother and daughters | the clustering |
| `CL0` | terminal scale | |
| `MUR` | `j`, `μ_j` for `0 … n` | nodal scales |
| `W` | `μ_F`, raw `Δ`, raw `E1` | before the caps |
| `SHS` / `SHH` | `iterm`, FKS configuration, `shower_S` / `shower_H`, `ref_H` | shower scales |
| `CUT` | partons, jets, `ptj`, `min μ_j`, smallest energy | the merging-scale function: pass if jets ≥ partons − 1 and `min μ_j ≥ ptj` |

Limits:

- `CUT` lines do not belong to the `PT` above them: in the `n+1` loop both
  kinematics are clustered first and cut afterwards. Match them by `min μ_j`.
  (Last field 0 = S kinematics.)
- The points are phase-space points, not accepted events. For an event, set
  `n` large in the generation step and join by momenta; events are written
  after a boost to the laboratory (`SP/add_write_info.f` 447).
- `P` shows the flavours of the first process of a subprocess group only
  (`SP/cluster.f`, `pdg(i,0)`), and momenta in the partonic centre of mass.
- `Δ` multiplies prefactors, so a point's weights need S1's and S2's dumps.
- The round-robin choice makes the topology of some points irreproducible from
  the momenta. `PT`'s third field shows which was taken.

```diff
FxFx per-point dump: clustering sequence, nodal scales, Sudakov exponents and
their expansion, shower scales and the merging-scale cut.

VG_FXFX_DUMP=<n> makes every channel write its first n clustered points to
fxfx_dump.dat (unit 77) in its run directory; without it nothing is written and
no number changes. SUD lines precede the PT line of their point.

Applied by <the generator script> to a copy of the pinned MadGraph 3.7.1 tree,
never to the tree itself.

--- a/Template/NLO/SubProcesses/cluster.f
+++ b/Template/NLO/SubProcesses/cluster.f
@@ -40,7 +40,8 @@ C given by the to_mconfigs common block.
       double precision cluster_scales(0:max_branch),qcd_fac_scale
      $     ,qcd_ren_scale(0:nexternal),sudakov,expanded_sudakov,pcl(0:3
      $     ,nexternal)
-      logical firsttime(0:fks_configs),skip_first
+      logical firsttime(0:fks_configs),skip_first,vg_fxfx_on
+      external vg_fxfx_on
       data (firsttime(i),i=0,fks_configs) /nfks1*.true./
       save ipdg,cluster_list,cluster_pdg,cluster_type,firsttime
       if (iproc.eq.0) then      ! n-body contribution
@@ -110,6 +111,56 @@ c form factor and renormalisation and factorisation scales.
      $     ,cluster_pdg(il_pdg),cluster_scales,iord,sudakov
      $     ,expanded_sudakov,nqcdrenscale,qcd_ren_scale,qcd_fac_scale
      $     ,need_matching(1))
+      if (vg_fxfx_on(iproc)) then
+         write(77,'(a,6(1x,i6))') 'PT',iproc,iconfig,cluster_conf,next
+     $        ,nbr,nqcdrenscale
+         do i=1,next
+            write(77,'(a,3(1x,i6),4(1x,e24.16))') 'P',i,ipdg(i,iproc)
+     $           ,need_matching(i),(pcl(j,i),j=0,3)
+         enddo
+         do i=1,nbr
+            write(77,'(a,3(1x,i6),1x,e24.16,3(1x,i6))') 'CL',i
+     $           ,cluster_ij(i),iord(i),cluster_scales(i)
+     $           ,(cluster_pdg(il_pdg+3*iord(i)+j),j=0,2)
+         enddo
+         write(77,'(a,1x,e24.16)') 'CL0',cluster_scales(0)
+         do i=0,nqcdrenscale
+            write(77,'(a,1x,i6,1x,e24.16)') 'MUR',i,qcd_ren_scale(i)
+         enddo
+         write(77,'(a,3(1x,e24.16))') 'W',qcd_fac_scale,sudakov
+     $        ,expanded_sudakov
+      endif
+      return
+      end
+
+      logical function vg_fxfx_on(iproc)
+c Dump switch: VG_FXFX_DUMP=<n> opens fxfx_dump.dat (unit 77) in the
+c channel's run directory and records the first n clustered points.
+c iproc=-1 asks whether the point clustered last was recorded, iproc=-2
+c whether the one being clustered now will be: SUD lines precede their PT.
+      implicit none
+      integer iproc,nmax,npt
+      character*32 val
+      logical firsttime,on
+      save nmax,npt,firsttime,on
+      data firsttime/.true./,npt/0/,on/.false./
+      if (firsttime) then
+         firsttime=.false.
+         nmax=0
+         call get_environment_variable('VG_FXFX_DUMP',val)
+         if (val.ne.' ') read(val,*) nmax
+         if (nmax.gt.0) open(unit=77,file='fxfx_dump.dat'
+     $        ,status='unknown')
+      endif
+      if (iproc.eq.-2) then
+         vg_fxfx_on=npt.lt.nmax
+         return
+      endif
+      if (iproc.ge.0) then
+         on=npt.lt.nmax
+         if (on) npt=npt+1
+      endif
+      vg_fxfx_on=on
       return
       end
       
@@ -1752,6 +1803,8 @@ c counting with NLO corrections to the main process).
      $     ,sudakov_exp,q1tmp
       logical found
       external sudakov_exp,expanded_sudakov_exp
+      logical vg_fxfx_on
+      external vg_fxfx_on
       do i=1,type(0)
          found=.false.
          ! use cached one if already computed:
@@ -1783,6 +1836,8 @@ c$$$         q1tmp=q1
          ! Add this sudakov to the result:
          QCDsudakov_exp=QCDsudakov_exp+tmp1(i)
          expanded_QCDsudakov_exp=expanded_QCDsudakov_exp+tmp2(i)
+         if (vg_fxfx_on(-2)) write(77,'(a,2(1x,i6),6(1x,e24.16))') 'SUD'
+     $        ,i,type(i),mass(i),q0,q1tmp,q2,tmp1(i),tmp2(i)
       enddo
       return
       end
--- a/Template/NLO/SubProcesses/cuts.f
+++ b/Template/NLO/SubProcesses/cuts.f
@@ -461,6 +461,8 @@ c In case of FxFx merging, use the lowest clustering scale to apply the cut
      $                 FxFx_fac_scale(2)
       common/c_FxFx_scales/FxFx_ren_scales,nFxFx_ren_scales,
      $                     FxFx_fac_scale
+      logical vg_fxfx_on
+      external vg_fxfx_on
       passcuts_fxfx=.true.
 c First apply a numerical stability cut
 c Define jet clustering parameters with a pTmin=1 GeV
@@ -472,6 +474,10 @@ c     call FASTJET to get all the jets
       call amcatnlo_fastjetppgenkt_etamax_timed(
      $     pQCD,nQCD,rfj,sycut,etaj_max,palg,pjet,njet,jet)
 c     Apply the jet cut
+c The last field is zero for an S kinematics (its FKS parton is soft)
+      if (vg_fxfx_on(-1)) write(77,'(a,2(1x,i6),3(1x,e24.16))') 'CUT'
+     $     ,nQCD,njet,ptj,minval(FxFx_ren_scales(0:nFxFx_ren_scales))
+     $     ,minval(pQCD(0,1:nQCD))
       if (njet .ne. nQCD .and. njet .ne. nQCD-1) then
          passcuts_fxfx=.false.
          return
--- a/Template/NLO/SubProcesses/fks_singular.f
+++ b/Template/NLO/SubProcesses/fks_singular.f
@@ -1203,6 +1203,8 @@ c     iterm= -3 : only restore scales for n+1-body w/o recomputing
      &     ,pt_hardness
       common /cshowerscale2/shower_S_scale,shower_H_scale,ref_H_scale
      &     ,pt_hardness
+      logical vg_fxfx_on
+      external vg_fxfx_on
       call cpu_time(tBefore)
       ktscheme=1
       if (iterm.eq.0) then
@@ -1239,6 +1241,9 @@ c Sudakov factors are included.
      $           minval(FxFx_ren_scales(0:nFxFx_ren_scales))
             shower_S_scale(nFKSprocess*2)=
      $           shower_S_scale(nFKSprocess*2-1)
+            if (vg_fxfx_on(-1)) write(77,'(a,2(1x,i6),1x,e24.16)')
+     $           'SHS',iterm,nFKSprocess
+     $           ,shower_S_scale(nFKSprocess*2-1)
          endif
          rewgt_izero_calculated=.true.
          iterm_last_izero=iterm
@@ -1303,6 +1308,10 @@ c Update shower starting scale
      $           shower_H_scale(nFKSprocess*2)
             ref_H_scale(nFKSprocess*2-1)=shower_H_scale(nFKSprocess*2-1)
      $           +pthardness
+            if (vg_fxfx_on(-1)) write(77,'(a,2(1x,i6),2(1x,e24.16))')
+     $           'SHH',iterm,nFKSprocess
+     $           ,shower_H_scale(nFKSprocess*2)
+     $           ,ref_H_scale(nFKSprocess*2)
          endif
          rewgt_mohdr_calculated=.true.
          iterm_last_mohdr=iterm
```

**Order of comparison.** (1) `need_matching`, `CL`, `CL0`, `MUR`: exact classes,
scales to round-off. (2) `SUD` expansion terms (closed form for quarks). (3)
exponents, which need the same `α_s` first. (4) `SHS`, `SHH`, `CUT`. (5) Pythia:
per-event class counts and veto decision at a fixed seed.

Blind spots: the dump cannot see a weight applied to the wrong term of 2.5 (use
the per-term prefactors of S1/S2's dumps with `ickkw` 0 and 3); 0j and 1j cannot
see the gluon Sudakov, the running maximum, or the order of two QCD vertices.
Those need 2j.

# 5. What vibegraph has

| Have | Serves | Missing |
|---|---|---|
| `coupling/cluster/configs.rs`, `graph.rs`: topologies from our diagrams, leg-mask tables, valid-set filtering | the allowed histories | clustering to 2→1, not 2→2; topologies of the **real** and Born process of each sector; four-point vertices are absent from the forests: check against MadGraph's `iforest` |
| `coupling/cluster/kt.rs`: `djb`, `dj` (its header maps each arm), beam merges with boost, the `1 + 10⁻⁶`, first-minimum tie, resonance mass | the same measures for massless lines | the `q → q V` scale, `update_cluster_scales`, terminal scale, FxFx's choice among topologies |
| `coupling/cluster/setclscales.rs` | nothing directly: it is MadEvent's walk | `Reweighting`'s walk, `matching_particles`, `startQCDvertex` |
| `coupling/cluster/rewgt.rs` | nothing: FxFx has no `α_s` or PDF ratios | — |
| running `α_s` of the PDF set | the Sudakov integrand | `Γ` quark and gluon, the integral, `E1`, the caps |
| MLM cuts | — | `passcuts_fxfx`: an inclusive kT jet count (session J1) and `min μ_j` |
| LHE writer, `<scales>` for MLM | the block's form | `npLO`/`npNLO` attributes, entries for leptons, `SCALUP − 0.001`, negative weights |
| `validation/pythia/mlm_match.cc`: records class, veto and jet rates per event through a subclass of `JetMatchingMadgraph` | the same class runs FxFx | multiplicity from `npNLO` (now from `IDPRUP`), type 2 count, signed weights |
| `validation/pythia/mlm_match.py` | settings with source lines, two-file comparison | the settings of 3.2; statistics for signed weights (an acceptance is not a cross section); `Σw/N` with `N` = showered events |

`kt.rs` was read for its interface and measures, not re-derived. The MLM record
([close-out](../../mlm/closeout.md)) warns that seeds of one MadEvent directory
are not independent draws; check that for this generator as well.

The FxFx clustering should be a sibling of the MLM one that shares the tables
and measures. A switch inside the MLM walk would mix two sets of rules that
differ in the terminal process, in the ordering and in the scales.

# 6. The reference run

```
import model loop_sm
define p = g u c d s u~ c~ d~ s~
define j = p
generate    p p > e+ e-     / b t [QCD] @0
add process p p > e+ e- j   / b t [QCD] @1
add process p p > e+ e- j j / b t [QCD] @2
output dy012_fxfx -nojpeg
```

**(run)** the first two lines generate and run in event mode: 24 subprocesses at
`@1`, 624 virtual diagrams. The `@2` line was not run.

| Run card | Value | Why |
|---|---|---|
| `ickkw` | 3 | |
| `parton_shower` | `PYTHIA8` | |
| `ptj` | 10 | default; literature 8 (1511.00847) |
| `jetalgo`, `jetradius` | 1, 1 | forced |
| `mll_sf` | 60 (used here) or R0's window | the upper edge needs a cut in `cuts.f` or in the analysis |
| `maxjetflavor` | 4 | default |
| `pdlabel`, `lhaid` | `lhapdf`, a four-flavour set | below |
| `iseed` | set it | 0 is automatic |
| `reweight_scale`, `reweight_PDF` | `False` | cost |
| `nevents`, `req_acc` | small, e.g. 2000 and 0.02 | |

| Shower card | Value |
|---|---|
| `Qcut` | **20** (= `2 ptj`), then 25 or 30 as the variation; literature 15, 25, 45 |
| `njmax` | **2, written out** (3.2) |

Launch without the shower: `./bin/generate_events aMC@NLO -p -f -n <name>`
(`-p` = parton level; the mode word `noshower` is refused) **(run)**. Then our
own driver on Pythia 8.312, because MadGraph refuses it:
`amcatnlo_run_interface.py` 4017–4026 wants Pythia's `JetMatching.h`
byte-identical to its own `MC/Scripts/JetMatching.h`. The two differ in comments,
formatting and casts only.

**PDF.** The repository pins `NNPDF23_lo_as_0130_qed` and `NNPDF31_lo_as_0130`;
neither has four flavours. LHAPDF's index lists `NNPDF30_nlo_as_0118_nf_4`
(260400), `MSHT20nlo_nf4` (27700), `PDF4LHC21_40_nf4` (93500), among others. The
first has the shower's `α_s(m_Z)` in its name; I did not download any. R0
decides. My run used the internal `nn23nlo`, which is a five-flavour set.

**Cost.**

- *MadGraph's documentation* (amcatnlo.cern.ch/FxFx_merging.htm) states none.
- *Literature:* 1511.00847 calls the runs time-consuming and gives no CPU time.
  It used 15 M unweighted events; Pythia 8 kept 45, 37, 32% of them at
  `μ_Q` = 15, 25, 45 GeV. Its `Z` rate is 2.168, 2.150, 2.117 nb against 2.011
  inclusive, that is +8% to +5%.
- *Measured here,* 0 + 1 jet, 4 cores: generation and output 3 minutes; compile
  and run 8 minutes, of which 23 CPU minutes in the integration, for 300 events
  at `req_acc = 0.05`. `σ` before matching 2751 ± 9 pb, `Σ|w|` 4761 pb, 21% of
  events negative. Output 0.7 GB.
- *0 + 1 + 2 jets:* unknown. R0 measures it. The two-jet virtuals are the
  expensive part.

# 7. Disagreements

## Source against the papers

1. No `D` function and no `μ_D`; sharp cuts at two scales, `ptj` and `qCut`
   (2.7). The smooth `D` of the paper's results cannot be selected.
2. The hard scale of the Sudakovs and of `μ_0` is clustered, not `μ_ME`. For
   Drell–Yan plus one jet it is `√(m_ll² − t)`. 1511.00847 describes `H_T/2` of
   the reclustered event: an earlier version of the code. Its numbers are
   therefore no target for this pin.
3. `μ_j` for `j ≥ 2` are running maxima.
4. H shower scale: 2.7.
5. The Monte Carlo term is cut with the S kinematics but takes `α_s` and PDFs at
   the H scales, also inside S events.
6. Matching: distance below `max(qCut, softest p_T)`, not `ΔR < 1.5 R_0`; and
   Pythia clusters with `Δy² + Δφ²` where the matrix element uses
   `2(cosh Δη − cos Δφ)`.
7. Weak jets: as 2108.07826, absent from the 2012 paper.
8. The gluon Sudakov sums six flavours, those above `maxjetflavor` with the
   model's masses, while `κ` counts `maxjetflavor`.
9. MadGraph's update notes: a serious FxFx error entered in 3.3.1 and was fixed
   in 3.5.11 and 3.6.4. The pin has the fix; results of versions between do not
   compare.

## F1

**Confirmed:** the FxFx weights are functions of the event and counter-event
kinematics of an FKS sector, and MadGraph can print them. Two amendments:

- They are not a function of the momenta alone when the round-robin choice is
  used (2.2).
- The FxFx scale changes the Monte Carlo counterterm itself, through `shower_S`
  (2.5). The matching code must take that scale as an input from the start.

## F2

- **"Pythia 8, one driver, the settings aMC@NLO writes":** possible, but
  MadGraph's own chain will not run 8.312, so MadGraph's merged cross section is
  not available as a cross-check without the 8.3 version whose header matches.
- **"FxFx scales":** forced, no choice. **"kT measures":** yes, `R = 1`; the
  anti-kT jets of the setup are for the analysis only.
- **Four flavours:** the gluon Sudakov also contains `b` and `t` at their model
  masses, though F2 removes them from the loops. And Pythia's shower still
  splits `g → b b̄`.
- **"A PDF set the repository already pins":** none fits.
- **The shower's `α_s`** is 0.118 at one loop, whatever the PDF set.
- **Mass window:** the run card has no upper edge.

The sprint's cross-section checks cannot use the merged samples before
matching: fixed order with `ickkw = 3` is refused, the scales differ from a
fixed-order run, and `Δ`, `E1` change `S + H` beyond NLO. Check `S + H` against
fixed order with `ickkw = 0`, then FxFx against MadGraph per point.

# Open questions

| Question | What settles it |
|---|---|
| How often is the round-robin choice used in 1j and 2j, and does it change `μ_j` or `Δ` or only labels? | print the number of valid topologies in `set_cluster_conf`; recompute each one's walk |
| Cross section carried by weak quarks at `m_ll ≈ m_Z` | a weighted count in R0's event file, from `<scales>` |
| CPU cost of the two-jet virtuals | R0 |
| Do `/ b t` and the virtual's `α_s` renormalisation agree with a four-flavour set in event mode? | R0: `check_poles` passed inside my run's build, but with a five-flavour PDF |
| Is the gluon exponent as coded reproduced by an independent integral? | the dump on a 2j channel |
| Should vibegraph copy `b`, `t` in the gluon Sudakov, and the round-robin? | the manager. My advice: copy the first, since the oracle has it; replace the second by a fixed rule and exclude those points from the point-wise comparison |
| Size of the `Δy²` against `cosh Δη` mismatch at `R = 1` | run Pythia's matching with `useStandardR = false` |
| Does a scale variation with `Δ` fixed match what the sprint wants to quote? | the manager |

# For downstream sessions

- **R0:** the cards of section 6; `njmax = 2`; `-p`; name the PDF set; keep the
  event file, whose attributes suffice for the Pythia driver.
- **FxFx clustering:** new walk to 2→1 (2.2, 2.3); test against `CL`, `MUR`,
  `need_matching` before any weight.
- **Matching (S2's follow-up):** `shower_S` as an input; prefactor table in 2.5.
- **Event writer:** 2.6, leptons included.
- **Pythia driver:** 3.2; run with `setProductionScalesFromLHEF` off as the
  negative control, it must change the class counts.

# Gates, deviations, errors in the brief

- **Gates:** a no-Rust session runs none of `cargo` or `pixi` gates, and none was
  run. `python3 scripts/kb.py lint` passes with 0 errors (pixi is not in this
  container).
- **Oracles added:** none committed; the patch is a proposal, so there is no
  mutation. It caught one error of its own: with the switch tested on the wrong
  point, `Δ = exp(Σ)` failed at the ends of the record.
- **Deviations:** the brief asks for reading only. I also ran MadGraph and Pythia
  in a scratch area, because a patch that has never compiled is no proposal. No
  tracked file changed except this one; the submodule is unmodified.
- **Statistics:** the Pythia comparisons are 300 events at one seed. They show
  that code paths are taken, not rates.
- **Brief:** it asks for "the value of the merging-scale function". The code has
  none; the `CUT` record is the nearest thing. It lists `nQmatch` among the
  settings; MadGraph does not write it.

# Found

- MadGraph at the pin: automatic `njmax` one too high (3.2). Not reported
  upstream.
- MadGraph at the pin: `write_born_fks` in `export_fks.py` 2642 prints a debug
  line (`misc.sprint`) for the same quantity.
- `validation/pythia/mlm_match.py` takes the multiplicity from `IDPRUP` and
  counts acceptances: it needs `npNLO` and signed weights before it can read an
  NLO file.
