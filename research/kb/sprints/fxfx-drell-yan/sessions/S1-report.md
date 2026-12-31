---
type: Session Report
title: "S1 report: FKS subtraction as aMC@NLO implements it"
description: "Sectors, S functions, maps, counterterms, integrated terms, cuts, scales and integration of MadFKS, with a tested MadGraph hook that prints every piece per point."
status: draft
tags: [nlo, fks, subtraction, survey, oracle, madgraph, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: base, resource: "https://github.com/nsmith-/vibegraph/commit/fc1ddeb", title: "vibegraph tree this survey read"}
  - {id: mg5, resource: "https://github.com/mg5amcnlo/mg5amcnlo/commit/b7687064", title: "MadGraph5_aMC@NLO 3.7.1, the pinned tree"}
  - {id: madfks, resource: "https://arxiv.org/abs/0908.4272", title: "Frederix, Frixione, Maltoni, Stelzer: Automation of NLO computations in QCD: the FKS subtraction"}
  - {id: fks95, resource: "https://arxiv.org/abs/hep-ph/9512328", title: "Frixione, Kunszt, Signer: Three-jet cross sections to next-to-leading order"}
  - {id: fks97, resource: "https://arxiv.org/abs/hep-ph/9706545", title: "Frixione: A general approach to jet cross sections in QCD"}
  - {id: amc, resource: "https://arxiv.org/abs/1405.0301", title: "Alwall et al.: MadGraph5_aMC@NLO"}
---
A reading session: no Rust was written. The formulae below were assembled from
the source, coded independently in Python, and compared with numbers printed by
the running MadGraph code ([evidence](#evidence)).

**Citations.** `file:line` is in `Template/NLO/SubProcesses/` of the pinned
tree unless a path is given; `fks:` abbreviates `fks_singular.f`. *Paper* is
arXiv:0908.4272, cited by its LaTeX equation label, because the source of the
paper and not its printed form was read. Momenta are `[E, px, py, pz]`, metric
`(+,−,−,−)`. Everything is massless; a massive `j` enters at `genps_fks.f:2371`
(map), `fks:5629` (splitting) and `fks:7290` (eikonal integrals), and is not
described.

## The answer in brief

- One sector is one pair `(i, j)`, `i` always final. Soft, collinear and
  soft-collinear counter-events share **one Born configuration**, and it is
  also the n-body one, so a sector and a random point define one Born.
- The final-state map keeps `ŝ, x1, x2` and boosts the recoil. The
  initial-state map keeps the Born's outgoing system up to a transverse boost
  and moves both `x`. Both are closed-form, with closed-form inverses.
- Defaults: `S` exponents 1.5, `ξ_cut = 0.5`, `δ_I = δ_O = 1`.
- aMC@NLO draws **one sector per point** and evaluates the n-body part on
  every point.
- The virtual needs **no constant shift**: `interference(p, B, Q_ES²).finite`
  is the number the FKS formula wants.
- A 170-line hook in the integrator prints every piece of every point. It has
  been run on three processes and changes no weight.

# 1. Sectors

**Rule.** For each Born, take each coloured leg and undo every three-point QCD
interaction with a massless gluon or a massless pair
(`madgraph/fks/fks_common.py`: `find_splittings` l.255, `split_leg` l.338,
`find_pert_particles_interactions` l.516). A final leg gives one splitting per
interaction; an initial leg gives two when the daughters differ, since either
may be the one that enters the hard process.

- *Which daughter is `i`* (`ij_final` l.375): the gluon, if there is one; for a
  final `q q̄` pair the antiquark is `i` and the quark `j`. An initial `j` keeps
  the leg number of the mother.
- *Mother flavour* (`combine_ij` l.459): `j` may not be a gluon with a quark
  `i` unless `j` is initial.
- *Equivalent sectors* (`fks_base.py:953–1023`, `find_reals_to_integrate`):
  sectors of one real process with the same mother and the same `(i, j)` ids
  are represented by one, the highest `i` for gluons and the lowest for
  `q q̄`; the rest is a symmetry factor. This is the paper's
  `P̄_FKS` (1405.0301 eq. `PFKSreddef`, `sumsymm`).
- *The sum is organised by Born* (1405.0301 eq. `RfromB`): a real process that
  several Borns reach is split among them by its sectors, never duplicated.

**Symmetry factors** (`setfksfactor`, fks:7752–8157; the choice is at l.8078).
With `fac_i` the number of final legs with `i`'s id, and `fac_j` the same for
`j` (1 if `j` is initial, one less if `i` and `j` have the same id),

    ς = fac_i · fac_j

multiplies the real, the counterterms and the remnants. The real matrix element
keeps its own identical-particle factor. The counterterms contain a Born matrix
element with the *Born's* factor, corrected by
`iden_comp = N_id(Born)/N_id(real)`, where `N_id = Π (multiplicity)!` over final
legs (fks:8064). The n-body part has factor 1 when evaluated separately
(`nbody=.true.`), which is how the fixed-order driver runs it.

**The lists** (`fks_info.inc` of generated code). `den` is the set of pairs in
the denominator of `S` that contain that `i`: `den 6:[1,2]` means pairs (6,1)
and (6,2). Legs 1, 2 are incoming; MadGraph orders `u g` as
`u g > u e- e+`, so the Born quark is leg 3 there. First two blocks: the full
`p p > e+ e- [QCD]` and `p p > e+ e- j [QCD]` with four flavours.

| Born | sector `(i,j)` | real legs | `den` |
|---|---|---|---|
| `u u~ > e- e+` | (5,1), (5,2) | `u u~ e- e+ g` | 5:[1,2] |
| | (5,1) | `g u~ e- e+ u~` | 5:[1] |
| | (5,2) | `u g e- e+ u` | 5:[2] |
| `u u~ > e- e+ g` | (6,1), (6,2), (6,5) | `u u~ e- e+ g g` | 5:[1,2,6] 6:[1,2,5] |
| | (5,1) | `g u~ e- e+ u~ g` | 5:[1] 6:[1,2,5] |
| | (5,2) | `u g e- e+ u g` | 5:[2] 6:[1,2,5] |
| | (6,5) | `u u~ e- e+ d d~` (`s` through the luminosity) | 6:[5] |
| | (6,5) | `u u~ e- e+ u u~` | 5:[1] 6:[2,5] |
| | (6,5) | `u u~ e- e+ c c~` | 6:[5] |
| `u g > u e- e+` | (6,1), (6,2), (6,3) | `u g u e- e+ g` | 3:[2] 6:[1,2,3] |
| | (6,1) | `g g u e- e+ u~` | 3:[1,2] 6:[1,2] |
| | (6,2) | `u d u .. d`, `u d~ u .. d~` | 3:[1] 6:[2] |
| | (6,2) | `u u~ u e- e+ u~` | 3:[1] 6:[2,3] |
| | (6,2) | `u u u e- e+ u` | 3:[1,2] 6:[1,2] |
| | (6,2) | `u c u .. c`, `u c~ u .. c~` | 3:[1] 6:[2] |

Two partons, generated alone with five flavours:

| Born | sector `(i,j)` | real legs | `den` |
|---|---|---|---|
| `u u~ > e- e+ g g` | (7,1), (7,2), (7,6) | `.. g g g` | each of 5, 6, 7 with 1, 2 and the other two |
| | (5,1) / (5,2) | `g u~ .. u~ g g` / `u g .. u g g` | 5:[1] / 5:[2] |
| | (6,5) | `.. q q~ g`, `q = d, u, c` | 6:[5] |
| `u u~ > e- d d~ e+` | (7,1), (7,2), (7,4), (7,5) | `.. g` | 7:[1,2,4,5] |
| | (7,1) / (7,2) | `g u~ .. u~` / `u g .. u` | 7:[1] / 7:[2] |

**The denominators depend on what else was generated.** `FKSMultiProcess`
collects the ids of *all* Borns of the process
(`madgraph/fks/fks_base.py:255–262`) and a pair enters a denominator only if its
reduced Born is among them (l.469). Generated alone, `u u~ > e+ e- g` gives
`u u~ > e+ e- u u~` the denominator 6:[5], and its (5,1) and (5,2) reals lose the
pairs whose Born was not requested. The two-parton lists above are of that kind.
A per-point comparison must take its denominators from the run it compares with.

# 2. The sector functions

In the partonic centre of mass (`fks_Sij.f:28`, `get_dkl_Sij` l.291,
`fks_powers.inc`; paper eqs. `SfunC1`–`SfunC4`), up to a factor that cancels,

    d_kl = (k_k · k_l)^{3/2}          (a = b = 1.5, massless)

    1/S_ij = Σ_{{k,l} ∈ P} d_ij / d_kl ,       S_ij → h(z) S_ij  if i, j are both gluons and j is final

`P` holds each unordered pair of the denominators above **once**; `(i,j)` itself
gives the 1. `z = E_i/(E_i + E_j)` and

    h(z) = 1 (z ≤ 0.01);  0 (z ≥ 0.99);  (1−y)²/((1−y)² + y²),  y = (z − 0.01)/0.98

(`h_damp` l.494, `a_h_damp = 1`, `one_h_damp = 0.01`).

| limit | `S_ij` |
|---|---|
| soft, `ξ = 0` | only pairs containing `i`: `[Σ_l (n·k_j / n·k_l)^{3/2}]⁻¹`, `n = k_i/E_i`; `h → 1` |
| collinear, `y = 1` | `h(z)` for a final gluon pair, else 1 |
| soft-collinear | 1 |
| `i` collinear to `l ≠ j`, or another pair singular | 0 |

The code evaluates the soft limit without a 0/0, by cancelling `E_i` between
numerator and denominator. It returns 0 when an energy is below `1e-8 √ŝ/2` or
`1 − cos θ < 1e-8` for another pair. In double precision `k_k·k_l` for nearly
collinear legs needs `massless_dot`, not the plain contraction.

# 3. Phase space

**Variables.** `ξ = 2E_i/√ŝ`; `y = cos θ_ij`, both in the partonic centre of
mass of the *real* event. `φ` is the azimuth of `i` about the mother (final) or
the beam (initial).

**Sampling** (`genps_fks.f:1052`, `generate_FKS_kinematics`), `r ∈ [0,1]`:

    ξ̂ = 1e-6 + (1 − 1e-6) r²,   ξ = ξ_min + (ξ_max − ξ_min) ξ̂
    y = 1 − 2(5e-7 + (1 − 5e-7) r²),   φ = 2π r

Counter-events reuse the same random numbers: soft has `ξ = 0`, collinear has
`y = 1`, soft-collinear both.

## 3a. `j` in the final state

`generate_momenta_massless_final`, l.2105–2370; paper eqs. `tphispdef`,
`tphisoft`, `tphicoll`. Born: `k̄_m` (the mother, energy `Ē_m`), others `k̄_l`.
`x1, x2, ŝ` do not change.

    M² = (k1 + k2 − k̄_m)²                       (get_recoil, l.3918)
    ξ_max = 1 − M²/ŝ                            (no dependence on y)
    E_i = ξ√ŝ/2
    E_j = (ŝ − M² − 2√ŝ E_i) / (2(√ŝ − E_i(1 − y)))
    |k_m| = √(E_i² + E_j² + 2E_iE_j y)          k_m = k_i + k_j

1. `k⃗_m` keeps the direction of the Born mother.
2. `i` is at `cos θ = (|k_m|² + E_i² − E_j²)/(2|k_m|E_i)` from it, azimuth `φ`:
   `k⃗_i = E_i R_z(φ_m) R_y(θ_m) (sinθ cosφ, sinθ sinφ, cosθ)`;
   `k⃗_j = k⃗_m − k⃗_i`. Expansions replace `cos θ` for `ξ` or `1 − y < 1e-7`; at
   `ξ = 0`, `cos θ = y`.
3. Every other outgoing Born leg is boosted along the mother's direction `m̂`:
   `E' = E ch − p_∥ sh`, `p'_∥ = p_∥ ch − E sh`, with
   `Σ = √ŝ − E_i − E_j + |k_m|`, `sh = −(ŝ − Σ²)/(2Σ√ŝ)`, `ch = (ŝ + Σ²)/(2Σ√ŝ)`.

*Inverse:* `ξ` and `y` from energies and angle of `i, j`; the direction of
`k_i + k_j` is the mother's; undo the boost, whose parameters depend only on
`(k_i, k_j)`; `Ē_m = (ŝ − M²)/(2√ŝ)`.

*Jacobian:*

    dΦ_{n+1} = dΦ_n · ξ dξ dy dφ · [2ŝ/(4π)³] · (E_j/Ē_m) / (2 − ξ(1 − y))

## 3b. `j` in the initial state

`generate_momenta_initial`, l.2695–3110. The paper defers this map; the formulae
are the code's. Born: `x̄1, x̄2, s̄ = x̄1x̄2S`. Let `c = cos θ_i` relative to beam
1: `c = y` for `j = 1`, `c = −y` for `j = 2`.

    ω = √[(2 − ξ(1+c)) / (2 − ξ(1−c))]
    x1 = x̄1 / (√(1−ξ) ω),     x2 = x̄2 ω / √(1−ξ),     ŝ = s̄/(1−ξ)
    y_cm = ȳ_cm − ln ω

Collinear to beam 1: `x1 = x̄1/(1−ξ)`, `x2 = x̄2`. Soft: unchanged.

    ξ_max = 1 − max{ f(c, x̄1), f(−c, x̄2) }
    f(c, x) = 2(1+c)x² / ( √[((1+x²)(1−c))² + 16c x²] + (1−c)(1−x²) )

At `y = 1` this is `1 − x̄_j`. **`ξ_max` depends on `y`**, so the event and its
collinear counter-event share `ξ̂` and have different `ξ`.

The outgoing legs, in the real event's partonic centre of mass with
`b = √[(2 − ξ(1−c))(2 − ξ(1+c))]`:

1. Boost each Born leg by the rule of step 3 above, along
   `x̂ = −(cos φ, sin φ, 0)`, `sh = −ξ√(1−c²)/(2√(1−ξ))`, `ch = b/(2√(1−ξ))`.
   This is the frame at longitudinal rapidity `y_cm` shifted so that the Born
   system has rapidity `ȳ_cm`.
2. In that frame, with `sh_l = −ξc/b`, `ch_l = (2−ξ)/b`:

       k1 = (√ŝ/2)(ch_l − sh_l)(1, 0, 0,  1)
       k2 = (√ŝ/2)(ch_l + sh_l)(1, 0, 0, −1)
       k_i = (ξ√ŝ/2)(ch_l − sh_l c, sinθ cosφ, sinθ sinφ, ch_l c − sh_l)

   The incoming energies differ. To the laboratory it is the boost `ȳ_cm`, the
   same for event and counter-events (`set_cms_stuff`, fks:6085).

*Inverse:* `ξ = 1 − M²_rec/ŝ`, `c` from the invariants `k1·k_i`, `k2·k_i`; then
`x̄1 = x1√(1−ξ)ω`, `x̄2 = x2√(1−ξ)/ω`, and undo the boosts.

*Jacobian* (`ŝ` of the event):

    dx1 dx2 dΦ_{n+1} = dx̄1 dx̄2 dΦ_n · ξ dξ dy dφ · [ŝ/(4π)³] / (1−ξ)

When `s̄/S` is below the lower bound that cuts put on the real event, `ξ_min =
1 − τ̄/τ_low > 0`, the range of `y` is restricted, and counter-events may not
exist.

**Measure used below.** `J_α` is everything multiplying `|M|²` at point `α`
(event, S, C, SC) *except* the emission factor `ξ dξ`: the Born measure, the
bracketed factors above at that point's own `ξ, y`, the flux `1/(2ŝ_α)` and the
sampling Jacobians of `y`, `φ` and `ξ̂` (`compute_flux`, l.1686). `Δ =
ξ_max − ξ_min` is kept separate, `Δ_1`, `ξ_1`, `ξ_max,1` being the collinear
point's.

# 4. The subtracted real term

**What is sampled.** `σ̂(ξ, y) = ξ²(1−y)|M_real|²` (`sreal`, fks:4623), replaced
by its analytic limit at counter-event points.

*Collinear, `y = 1`* (`sborncol_fsr` l.4711, `sborncol_isr` l.4877):

    σ̂ = iden_comp · (g²/t) · [ P̂(z) B + Q(z) (½B − B(q̂)) ],     t = zŝ/4
    z = E_j/(E_i + E_j) (final);  z = 1 − ξ (initial)

`B` is averaged over the *Born's* initial state; the kernels are for that
convention. `P̂ = (1−z)P` (`AP_reduced` l.5378) and `Q` (l.5486 final, l.5534
initial), with `T_R = 1/2`:

| splitting | `P̂(z)` | `Q` final | `Q` initial |
|---|---|---|---|
| mother `g`, `i = g`, `j = g` | `2C_A[(1−z)²/z + z + z(1−z)²]` | `−4C_A z(1−z)²` | `−4C_A(1−z)²/z` |
| final `g → q q̄` | `T_R[z² + (1−z)²](1−z)` | `+4T_R z(1−z)²` | |
| initial `g → q*`, `i` a quark | `T_R[z² + (1−z)²](1−z)` | | 0 |
| mother `q`, `i = g` | `C_F(1 + z²)` | 0 | 0 |
| initial `q → g*`, `i` a quark | `C_F[1 + (1−z)²](1−z)/z` | | `−4C_F(1−z)²/z` |

`B(q̂) = Σ|q̂·M|²` with `q̂` the unit transverse vector in the direction of `i`:
rotated from azimuth `φ` about the mother (final), `(0, cosφ, sinφ, 0)`
(initial). In MadGraph the bracket's second term is `Re(B̃ Q)`, with a helicity
interference `B̃` and phases that translate between spinor conventions (paper
app. `app:Qfun`, eq. `Mtilda`). `Re B̃ → ½B − B(q̂)` is **my derivation**, from
comparison with the Catani–Seymour kernels; it was then checked numerically for
all four splittings with a gluon mother.

*Soft, `ξ = 0`* (`sbornsoft` l.5683, `eikonal_reduced` l.5761). With
`n = k_i/E_i`, over unordered pairs of coloured Born legs,

    σ̂ = iden_comp · (4/ŝ) (1−y) g² · 2 Σ_{k<l} (−B_kl) (k_k·k_l) / ((n·k_k)(n·k_l)),   B_kl = ⟨M|T_k·T_l|M⟩

MadGraph's `sborn_sf(k,l)` is `g² B_kl`. For `k` or `l = j` cancel `1 − y`
analytically: `n·k_j = E_j(1−y)`.

*Soft-collinear:* `σ̂ = iden_comp · 8 C(m) g² B/ŝ`, `m` the mother; zero if `i`
is not a gluon.

**The plus distributions.** They are defined by the paper's eqs. `distrxii`,
`distryij` with cut parameters `ξ_cut` and `δ` (`δ_O` for final, `δ_I` for
initial `j`), and realised with *separate* technical ranges `ξ_Scut`, `δ_S` in
which the counter-events are active, plus logarithms that compensate.
Defaults, `fks_powers.inc`: `ξ_cut = ξ_Scut = 0.5`, `δ_I = δ_O = δ_S = 1`,
`ξ_BSVcut = 1`; compiled in, not in any card. The prefactors
(`compute_prefactors_n1body`, l.1621–1785), with
`m = min(ξ_max, ξ_Scut)`, `m_1 = min(ξ_max,1, ξ_Scut)`, and `J`, `ς` included in
each:

    f_R  = ς J_ev · Δ/(ξ(1−y))
    f_S  = ς J_S  · [ Δ/(ξ(1−y)) + (Δ/m) ln(ξ_cut/m)/(1−y) ]
    f_C  = ς J_C  · [ Δ_1/(ξ_1(1−y)) + (Δ_1/ξ_1) ln(δ/δ_S)/δ_S ]
    f_SC = ς J_SC · [ Δ_1/(ξ_1(1−y)) + (Δ_1/ξ_1) ln(δ/δ_S)/δ_S
                      + (Δ_1/m_1) ln(ξ_cut/m_1)/(1−y) + (Δ_1/m_1) ln(ξ_cut/m_1) ln(δ/δ_S)/δ_S ]

| contribution (type) | weight | active when | routine |
|---|---|---|---|
| real (1) | `+S σ̂ f_R` | event passes cuts | l.616 |
| soft (4) | `−S_S σ̂_S f_S` | `ξ ≤ ξ_Scut` | l.664 |
| collinear (5) | `−S_C σ̂_C f_C` | `y > 1 − δ_S` | l.734 |
| soft-collinear (6) | `+S_SC σ̂_SC f_SC` | `ξ_1 < ξ_Scut` and `y > 1 − δ_S` | l.835 |

`y` here is the **event's**. With `δ_S = 1` the collinear subtraction is off for
half of the range, and the `1/(1−y)` there is harmless.

# 5. The integrated terms

## 5a. Degenerate remnants, initial `j` only

`sreal_deg`, fks:5840; paper eqs. `sigcp`, `sigcm`; hep-ph/9512328 eqs.
`collplusfinal`, `collminusfinal`. With `z = 1 − ξ_1`, `Q² = Q_ES²`, and
`P̂' = (1−z)P'` the part of order `ε` (`AP_reduced_prime`, l.5439):

    D0(z) = iden_comp (g²/8π²)(B/z) [ P̂(z) ln(ŝδ_I/(2Q²)) − P̂'(z) ]
    D1(z) = iden_comp (g²/8π²)(B/z) 2P̂(z)
    DF(z) = −iden_comp (g²/8π²)(B/z) P̂(z)          coefficient of ln(μ_F²/Q²)

| splitting | `P̂'(z)` |
|---|---|
| `g → g g` | 0 |
| `g → q q̄` | `−2T_R z(1−z)²` |
| `q → q*(z) g` | `−C_F(1−z)²` |
| `q → g*(z) q` | `−C_F z(1−z)` |

`ŝ` is the collinear point's in `D(z)` and the soft point's in `D(1)`. Added to
the collinear and soft-collinear contributions, whatever `y` is:

    collinear:       + [D0(z) + D1(z) ln ξ_1] f_dc                                     and DF(z) f_dc
    soft-collinear:  − [D0(1) + D1(1) ln ξ_1] f_1 − D0(1) f_2 − D1(1) f_3               and −DF(1) f_4

    f_dc = ς J_C (Δ_1/ξ_1)/δ_S /(ŝ_C/32π²)
    f_1 = K Δ_1/ξ_1,   f_2 = K (Δ_1/m_1) ln(ξ_cut/m_1),   f_3 = K (Δ_1/2m_1)(ln²ξ_cut − ln²m_1),   f_4 = f_1 + f_2
    K = ς J_SC /δ_S /(ŝ_S/32π²)

The densities are those of the **real** process's partons, at `x̄_j/(1−ξ_1)` in
the collinear and `x̄_j` in the soft-collinear piece. MS-bar densities have no
further term; DIS kernels exist at l.5063–5377.

## 5b. The n-body part

`bornsoftvirtual` fks:6689, `compute_nbody_noborn` l.428, `compute_born` l.1.
Paper eqs. `dsignS`, `Qdef`, `eik00`, `dsignV`. In units of `(α_s/2π)`:

    dσ_n ∝ B + (α_s/2π) { B 𝒬 − 2 Σ_{k<l} B_kl I_kl + 𝒱_FIN }

    𝒬 = Σ_{final}  { γ'_k − ln(ŝδ_O/2Q²)[γ_k − 2C_k ln(2E_k/(ξ_cut√ŝ))]
                       + 2C_k[ln²(2E_k/√ŝ) − ln²ξ_cut] − 2γ_k ln(2E_k/√ŝ) }
        − ln(μ_F²/Q²) Σ_{initial} [γ_k + 2C_k ln ξ_cut]

    I_kl = ½ L² + L ln r − Li₂(r) + ½ ln²r − ln(1−r) ln r,    L = ln(ξ_cut²ŝ/Q²),   r = k_k·k_l/(2E_kE_l)
    I_kl = ½ L² − π²/6                                         back to back (r = 1)

| | `C` | `γ` | `γ'` |
|---|---|---|---|
| quark | `4/3` | `3C_F/2` | `(13/2 − 2π²/3) C_F` |
| gluon | `3` | `(11C_A − 2N_f)/6` | `(67/9 − 2π²/3) C_A − (23/18) N_f` |

(fks:7876–7885.) Normalisation (`compute_prefactors_nbody`, l.1360):
`f_n = J_S Δ/(min(ξ_max, 1) ŝ/16π²)`, which undoes the dummy integration over
`ξ, y, φ`; an implementation with a separate n-body integral uses the Born
measure and `1/2ŝ`.

**Scale dependence.** With `α_s^b` in the Born and `β0 = γ_g/2π`
(paper app. `app:scales`, eqs. `Csol`, `VmuFneMuR`, `factTH4`),

    + (α_s/2π) B · 2πβ0 b ln(μ_R²/Q²)

added to a virtual renormalised at `Q`. `include_PDF_and_alphas` (l.2098) then
forms `lum · g^p · [w1 + w2 ln(μ_R²/Q²) + w3 ln(μ_F²/Q²)]`. Any `Q` gives the same
sum; that is a test of an implementation.

## 5c. The virtual: conversion to `VirtualProvider`

- *What the code takes.* `BinothLHA.f:1` calls MadLoop at `μ = √Q_ES²` and uses
  the finite part as it is: CDR, coefficient of
  `(α_s/2π)(4π)^ε/Γ(1−ε) (μ²/Q²)^ε` (paper eqs. `Virt1`, `CDRtoDR`). A provider
  in DR would add `DRtoCDR` (l.599): `−C_F/2` per quark, `−C_A/6` per gluon.
- *What vibegraph returns.* `VirtualAmplitude::interference(p, born, mu_r2)`:
  Laurent coefficients with the same prefactor, CDR, MS-bar, `μ_R` in the
  coefficients (`virtuals/mod.rs:70`).

**Exactly:** `𝒱_FIN(Q) = interference(p, B, Q²).finite`, with `B` and the
result in the same average. No constant. Then add the `μ_R` term of 5b, for
`Q ≠ μ_R`.

Not the same as calling it with `mu_r2 = μ_R²`: `Q` is also the scale of the
infrared poles, so the double and single logarithms would be wrong.

# 6. Cuts and jets

`passcuts`, `cuts.f:765`, boosts to the laboratory and applies, among others:

- **Partons** are legs with `|id| ≤ maxjetflavor` or 21, from the
  `(n+1)`-long record. A counter-event has the extra leg, with zero or
  collinear momentum, so `nQCD` = Born partons + 1 in *every* contribution,
  the n-body one included.
- **Jets** (`passcuts_jets`, l.487), only if `ptj > 0` and `nQCD > 1`: more than
  one parton with `E/E_beam < 1e-8` rejects the point; FastJet with
  `jetalgo` (1 kT, 0 C/A, −1 anti-kT), `jetradius`, transverse momentum at
  least `ptj`, `|pseudorapidity| < etaj` if `etaj > 0`.
- **"At least as many jets as Born partons" is literally**

      accept  ⟺  n_jet = nQCD   or   n_jet = nQCD − 1

  A Born without partons (`nQCD = 1`) has no jet cut.
- **`ickkw = 3`** replaces this by `passcuts_fxfx` (l.448): kT, `R = 1`,
  `|η| < 1000`, smallest merging scale at least `ptj`.
- **Leptons** (`passcuts_leptons`, l.622): `ptl`, `etal`, `drll`, `drll_sf`,
  `mll`, `mll_sf`. All mass cuts are *lower* bounds.

Card defaults: `jetalgo 1`, `jetradius 0.7`, `ptj 10`, `etaj −1`, `mll_sf 30`.
`setcuts.f` turns cuts into a lower bound on `τ` for sampling only; with `j`
initial the `ptj` part is a soft bound.

Which kinematics decides (`driver_mintFO.f:436–520`): the Born for the n-body,
soft and soft-collinear pieces; the same decision for the collinear one with
event projection (the `p p` setting); the event for the real.

# 7. Scales

`setscales.f`: `set_alphaS(p)` l.48, `muR_ref_dynamic` l.213, `muF` l.404, `QES`
l.491, `scale_global_reference` l.526. Each of `μ_R, μ_F, Q_ES` is fixed at its
reference value or dynamical, times a ratio. `dynamical_scale_choice`: 1 `ΣE_T`,
2 `Σm_T`, 3 or −1 `½Σm_T`, 0 or 10 user. Lower limit 2 GeV.

| contribution | momenta for scales and `α_s` |
|---|---|
| Born, integrated, virtual, soft, soft-collinear | soft counter-event (Born kinematics) |
| collinear and its remnant | collinear counter-event |
| real | event |

`½Σm_T` over partons is unchanged by a collinear split and the soft limit, so
the counter-events agree; the event differs. The driver **stops if
`μ_F1 ≠ μ_F2`**. With `ickkw = 3` the FxFx scales override `μ_R` and `μ_F`.

# 8. Integration

`sigint`, `driver_mintFO.f:335–545`.

- **Channels.** One per Born diagram, enhanced by `|A_d|²/Σ|A|²` on the *Born*
  momenta for all contributions (`include_multichannel_enhance`, fks:1438).
  A job covers a channel either with all sectors (`.0`) or split in final
  (`.1`) and initial (`.2`) `j`; the n-body part then has weight ½ in each.
- **Sectors.** One drawn per point with adaptive probability
  (`get_MC_integer`), weight `1/p`. The probability is trained on `|weight|`
  without the n-body part. The driver has a switch to sum them.
- **n-body part.** On every point, in a sector of the same Born that has a
  gluon `i` (`get_born_nFKSprocess`, l.598), with the full random vector.
- **MINT** (`mint_module.f90`). VEGAS-like grids, at most 32 intervals per
  dimension; integrals of `f` and `|f|`; an envelope for generation. *Folding*
  averages up to 8 values of each of `ξ, y, φ` at fixed Born, to reduce
  negative weights.
- **Virtual.** Evaluated on a fraction `f_k` of the points, relative to
  `c_k B` fitted in the previous iteration (1405.0301 eqs. `IkVmVt`–`fkrange`).
  First iteration: `f = 1`, `c = 0`.
- **No soft damping** at fixed order. The `G` functions belong to the MC@NLO
  contributions (types 8–13), which S2 covers.
- A special map for a radiating daughter of an s-channel resonance
  (`genps_fks.f:283–613`) does not arise here.

# 9. Per-point oracles

**What exists.**

| program | prints | does not see |
|---|---|---|
| `test_ME` (`test_soft_col_limits.f`, input 2) | per sector, for ≤ 10 points: `ξ²(1−y)|M|²` at the event against its limit, for `ξ` or `1−y` falling by 10; else pass or fail | `S_ij`, prefactors, densities, integrated terms |
| `test_MC` (same, input 0 or 1) | the same with the Monte Carlo counterterms | the same |
| `check_poles.f` | at 20 random Born points: `μ_R`, `α_s`, both poles against MadLoop's, 1e-5 | every finite part |

`FKS_params.dat` can also select contribution types
(`SelectedContributionTypes`), which isolates one in a cross section with no
patch.

**The hook.** `vg_fks_dump` is called at the end of `sigint`, so what it prints
is what the integrator adds. `VG_FKS_DUMP=N` prints the first `N` points whose
Born passes the cuts to `vg_fks_dump.dat`; unset, it does nothing. It re-evaluates
`σ̂` and `S` at the four kinematics and adds nothing to the weights.

*To run it.* Copy the pinned tree, `patch -p1` the copy, generate through
`mg5_pinned.sh` with `VG_MG5_ROOT` pointing to it, compile a fixed-order run, and
start `madevent_mintFO` in a channel directory with `VG_FKS_DUMP` set. Run the
first iteration from fresh grids (`RESTART = 0`), where the virtual is evaluated
at every point without the approximant. The environment variable passes through
to jobs that `bin/aMCatNLO` starts locally; I ran the executable directly.

*Records:* a keyword, four integers, up to eight reals.

| keyword | integers | reals |
|---|---|---|
| `POINT` | number, sector, n-body sector, – | `1/p(sector)`, VEGAS weight, event Jacobian |
| `SECTOR` | `i, j`, event passes cuts, number of weights | `ξ, y, φ, ξ_max, Δ` |
| `LEG`, `PAIR` | leg, id, colour, number of pairs; `i, l` | |
| `PREF_R`, `PREF_DEG`, `PREF_B` | | `f_R f_S f_C f_SC`; `f_dc f_1 f_2 f_3 f_4`; `f_n` |
| `KIN` | kinematics `k` | `ξ, ξ_max, Δ, J, ŝ, x1, x2`, boost |
| `P` | `k`, leg | momentum |
| `SIGMA` | `k` | `S`, `σ̂` |
| `PBORN`, `BORN`, `LINK` | leg; –; `k, l` | momentum; `B`, double and single pole of the FKS side, `Q_ES²`, `g`; `g²B_kl` |
| `WEIGHT` | type, sector, power of `g` | coefficients of `1, ln μ_R²/Q², ln μ_F²/Q²`; `g`; `Q_ES, μ_R, μ_F`; weight in pb |

`k` is −1 event, 0 soft, 1 collinear, 2 soft-collinear. Types: 1 real, 2 Born, 3
integrated, 4 soft, 5 collinear, 6 soft-collinear, 14 virtual, 15 approximant.

*Traps when comparing.* `BORN`, `SIGMA` and `LINK`
use the `g` printed on the `BORN` line (the event's, if it passed the cuts);
`WEIGHT` coefficients have `g^p` divided out. `LINK` is empty in sectors whose
`i` is a quark. The `f` include the multichannel enhancement, except `f_R` when
the event failed its cuts. The event `SIGMA` is missing when the event fails.

*One point,* `u g > u e- e+`, sector (6,3) (`WEIGHT` in pb). The real and its
three counterterms, 25 to 28 pb each, leave 0.86 pb:

    SECTOR 6 3  ξ 4.8346806425e-2  y 8.8161714790e-1  φ 1.7500132946  ξ_max 7.8645599472e-1
    SIGMA  event    S 9.0881169798e-1  σ̂ 7.2337897692e-8
    SIGMA  soft     S 9.0399867293e-1  σ̂ 7.0844172982e-8
    SIGMA  coll     S 1                σ̂ 6.9853838061e-8
    SIGMA  s-coll   S 1                σ̂ 6.9713483241e-8
    WEIGHT  1 real +24.855302   4 soft −25.658653   5 coll −26.266269   6 s-coll +27.930500
    WEIGHT  2 Born +0.81363193  3 integrated −0.083352976  14 virtual +0.11294137

**The patch.** Against the pinned `b7687064`; `patch -p1` was tested on a clean
copy of the file and reproduces the source I compiled. To be saved as
`validation/madgraph/patches/fks-point-dump.patch` with this section's first
paragraph on top, by a session that may write there.

```diff
--- a/Template/NLO/SubProcesses/driver_mintFO.f
+++ b/Template/NLO/SubProcesses/driver_mintFO.f
@@ -546,6 +546,10 @@
      $        ,abs(sig)*vol)
       endif
 
+c Print the pieces of this point (inactive unless VG_FKS_DUMP is set)
+      call vg_fks_dump(nFKS_picked,nFKS_born,vol,vegas_wgt,jac,x
+     $     ,passcuts_nbody,passcuts_n1body)
+
 c Finalize PS point
       call fill_plots
       call fill_mint_function(f)
@@ -939,3 +943,158 @@
       lbw(0)=0
       end
 c
+
+
+      subroutine vg_fks_dump(nFKS_picked,nFKS_born,vol,vegas_wgt,jac_ev
+     $     ,x,passcuts_nbody,passcuts_n1body)
+c Prints, for the first VG_FKS_DUMP phase-space points whose Born passes
+c the cuts, every ingredient of the subtracted cross section, to
+c vg_fks_dump.dat. One record per line: a keyword, then integers, then
+c reals. Changes no weight.
+      use weight_lines
+      use mint_module
+      implicit none
+      include 'nexternal.inc'
+      include 'run.inc'
+      include 'coupl.inc'
+      include 'q_es.inc'
+      integer nFKS_picked,nFKS_born
+      double precision vol,vegas_wgt,jac_ev,x(99)
+      logical passcuts_nbody,passcuts_n1body
+      integer nmax,ndone,i,k,m,n,ic,ios
+      save nmax,ndone
+      data nmax/-1/,ndone/0/
+      character*32 env
+      double precision s,sig,xi,y,wgt1,dbl,sgl
+      double precision fks_Sij
+      external fks_Sij
+      double precision pi
+      parameter (pi=3.1415926535897932385d0)
+      integer i_fks,j_fks
+      common/fks_indices/i_fks,j_fks
+      double precision p1_cnt(0:3,nexternal,-2:2),wgt_cnt(-2:2)
+     $     ,pswgt_cnt(-2:2),jac_cnt(-2:2)
+      common/counterevnts/p1_cnt,wgt_cnt,pswgt_cnt,jac_cnt
+      double precision p_born(0:3,nexternal-1)
+      common/pborn/p_born
+      double precision p_ev(0:3,nexternal)
+      common/pev/p_ev
+      double precision xi_i_fks_ev,y_ij_fks_ev,p_i_fks_ev(0:3)
+     $     ,p_i_fks_cnt(0:3,-2:2)
+      common/fksvariables/xi_i_fks_ev,y_ij_fks_ev,p_i_fks_ev,p_i_fks_cnt
+      double precision xi_i_fks_cnt(-2:2)
+      common/cxiifkscnt/xi_i_fks_cnt
+      double precision xiimax_ev,xinorm_ev
+      common/cxiimaxev/xiimax_ev
+      common/cxinormev/xinorm_ev
+      double precision xiimax_cnt(-2:2),xinorm_cnt(-2:2)
+      common/cxiimaxcnt/xiimax_cnt
+      common/cxinormcnt/xinorm_cnt
+      double precision xbjrk_ev(2),xbjrk_cnt(2,-2:2)
+      common/cbjorkenx/xbjrk_ev,xbjrk_cnt
+      double precision ybst_til_tolab,ybst_til_tocm,sqrtshat,shat
+      common/parton_cms_stuff/ybst_til_tolab,ybst_til_tocm,sqrtshat,shat
+      double precision f_r,f_s,f_c,f_dc,f_sc,f_dsc(4)
+      common/factor_n1body/f_r,f_s,f_c,f_dc,f_sc,f_dsc
+      double precision f_b,f_nb
+      common/factor_nbody/f_b,f_nb
+      logical nocntevents
+      common/cnocntevents/nocntevents
+      logical calculatedBorn
+      common/ccalculatedBorn/calculatedBorn
+      integer fks_j_from_i(nexternal,0:nexternal)
+     $     ,particle_type(nexternal),pdg_type(nexternal)
+      common/c_fks_inc/fks_j_from_i,particle_type,pdg_type
+      logical need_color_links,need_charge_links
+      common/c_need_links/need_color_links,need_charge_links
+      if (nmax.lt.0) then
+         nmax=0
+         call get_environment_variable('VG_FKS_DUMP',env)
+         read(env,*,iostat=ios) i
+         if (ios.eq.0) nmax=i
+         if (nmax.gt.0) open(unit=97,file='vg_fks_dump.dat'
+     $        ,status='replace')
+      endif
+      if (ndone.ge.nmax .or. .not.passcuts_nbody .or. nocntevents)
+     $     return
+      ndone=ndone+1
+ 10   format(a,1x,4(i4,1x),8(es24.16e3,1x))
+      write (97,10) 'POINT',ndone,nFKS_picked,nFKS_born,0,vol,vegas_wgt
+     $     ,jac_ev
+      write (97,10) 'SECTOR',i_fks,j_fks,merge(1,0,passcuts_n1body)
+     $     ,icontr,xi_i_fks_ev,y_ij_fks_ev,2d0*pi*x(ndim),xiimax_ev
+     $     ,xinorm_ev
+      do i=1,nexternal
+         write (97,10) 'LEG',i,pdg_type(i),particle_type(i)
+     $        ,fks_j_from_i(i,0)
+         do k=1,fks_j_from_i(i,0)
+            write (97,10) 'PAIR',i,fks_j_from_i(i,k),0,0
+         enddo
+      enddo
+      write (97,10) 'PREF_R',0,0,0,0,f_r,f_s,f_c,f_sc
+      write (97,10) 'PREF_DEG',0,0,0,0,f_dc,(f_dsc(i),i=1,4)
+      write (97,10) 'PREF_B',0,0,0,0,f_b
+c kinematics: -100 event, 0 soft, 1 collinear, 2 soft-collinear
+      do k=-1,2
+         if (k.eq.-1) then
+            call set_cms_stuff(-100)
+            xi=xi_i_fks_ev
+            y=y_ij_fks_ev
+            write (97,10) 'KIN',k,0,0,0,xi,xiimax_ev,xinorm_ev,jac_ev
+     $           ,shat,xbjrk_ev(1),xbjrk_ev(2),ybst_til_tolab
+            do i=1,nexternal
+               write (97,10) 'P',k,i,0,0,(p_ev(m,i),m=0,3)
+            enddo
+            if (.not.passcuts_n1body) cycle
+            s=fks_Sij(p_ev,i_fks,j_fks,xi,y)
+            calculatedBorn=.false.
+            call sreal(p_ev,xi,y,sig)
+         else
+            call set_cms_stuff(k)
+            xi=xi_i_fks_cnt(k)
+            if (k.ne.1) xi=0d0
+            y=y_ij_fks_ev
+            if (k.ge.1) y=1d0
+            write (97,10) 'KIN',k,0,0,0,xi,xiimax_cnt(k),xinorm_cnt(k)
+     $           ,jac_cnt(k),shat,xbjrk_cnt(1,k),xbjrk_cnt(2,k)
+     $           ,ybst_til_tolab
+            do i=1,nexternal
+               write (97,10) 'P',k,i,0,0,(p1_cnt(m,i,k),m=0,3)
+            enddo
+            s=fks_Sij(p1_cnt(0,1,k),i_fks,j_fks,xi,y)
+            calculatedBorn=.false.
+            call sreal(p1_cnt(0,1,k),xi,y,sig)
+         endif
+         write (97,10) 'SIGMA',k,0,0,0,s,sig
+      enddo
+      do i=1,nexternal-1
+         write (97,10) 'PBORN',i,0,0,0,(p_born(m,i),m=0,3)
+      enddo
+      call set_cms_stuff(0)
+      calculatedBorn=.false.
+      call sborn(p_born,wgt1)
+      call getpoles(p1_cnt(0,1,0),QES2,dbl,sgl,.true.)
+      write (97,10) 'BORN',0,0,0,0,wgt1,dbl,sgl,QES2,g
+      if (need_color_links) then
+         do m=1,nexternal-1
+            do n=m+1,nexternal-1
+               if (abs(particle_type(m)).eq.1) cycle
+               if (abs(particle_type(n)).eq.1) cycle
+               call sborn_sf(p_born,m,n,wgt1)
+               write (97,10) 'LINK',m,n,0,0,wgt1
+            enddo
+         enddo
+      endif
+c what the integrator adds up: wgt(1:3) are the coefficients of 1,
+c ln(muR^2/Q^2) and ln(muF^2/Q^2), without g**QCDpower and densities;
+c wgts includes both and is in pb.
+      do ic=1,icontr
+         write (97,10) 'WEIGHT',itype(ic),nFKS(ic),QCDpower(ic)
+     $        ,0,(wgt(m,ic),m=1,3),g_strong(ic),(sqrt(scales2(m,ic)),m=1
+     $        ,3),wgts(1,ic)
+      enddo
+      flush(97)
+      call set_cms_stuff(-100)
+      calculatedBorn=.false.
+      return
+      end
```

## Evidence

All comparisons are between code I wrote from the formulae above and MadGraph.

| oracle | what was compared | result | what it cannot see |
|---|---|---|---|
| hook on `u u~ > e+ e-`, `u u~ > e+ e- g`, `u g > e+ e- u` (`[QCD]`, each generated alone, 13 TeV, 5 flavours) | 867 points in every sector of the three: maps, `x`, `ξ_max`, `J` ratios, `S` at four kinematics, soft and soft-collinear limits, all `f`, 𝒬 and the eikonal sum, both scale coefficients, remnants, final weights | relative difference ≤ 2.4e-12, most ≤ 1e-14 | the logs of `Q_ES/μ` between different scales (all three equal in the run); absolute normalisation of `J`; Borns with more than three coloured legs |
| spin-correlated term | 264 points with a gluon mother: `σ̂_C` from `½B − B(q̂)` with `B(q̂)` from Dirac traces | ≤ 1.4e-13 for final `gg`, `q q̄`, initial `g → g*g`, `q → g*q` | vibegraph's own `eval_spin_correlated_m2` was not called |
| virtual | 289 points of `u u~ > e+ e-`: MadLoop's finite part against `C_F(π² − 8 − 3l − l²)B`, `l = ln(Q²/ŝ)`, the expression in `QuarkFormFactor` | ≤ 1.2e-12 | the finite part with a gluon leg (`OneLoopProvider`) was not compared here |
| integral with the hook on and off | `u u~ > e+ e- g`, `u g > e+ e- u`, 400 points per channel | the same printed σ and error, all digits | – |
| MadGraph's own tests, unpatched | `test_ME`, `check_poles` in the three processes | passed; poles 20/20 at 1e-5 | see section 9 |
| totals from the formulae, at `(ξ_cut, δ)` = (1, 2), (0.5, 1), (0.3, 0.4) | NLO coefficients in `α_s/2π` | below | logs of scales; spin correlations; three or more coloured legs |

| total | (1, 2) | (0.5, 1) | (0.3, 0.4) | expected |
|---|---|---|---|---|
| `e+e- → q q̄` | 1.9993 | 1.9999 | 1.9999 | 2 |
| `H → g g`, `N_f = 0` | 47.494 | 47.497 | 47.495 | 47.5 |
| `H → g g`, `N_f = 5` | 35.826 | 35.830 | 35.828 | 35.8333 |
| Drell–Yan `q q̄`, test luminosity | 113.68898 | 113.68903 | 113.68902 | 113.68904 |
| Drell–Yan `q g`, test luminosity | −1.3443055 | −1.3443055 | −1.3443055 | −1.3443056 |

The expected values are standard results that I supplied from knowledge, not
from the listed sources.

**Mutations** of the comparison code, each of which it caught:

| mutation | caught by, largest relative difference |
|---|---|
| `h(z)` without plateaus | `S`, 5e-3 |
| `S` exponent 1 instead of 1.5 | `S`, 0.16 |
| final-state collinear Jacobian without `E_j/Ē_m` | `J_C/J_S`, 0.99 |
| sign of `P̂'` | remnant, up to 200 |
| `γ'_q` lower by `C_F/2` | integrated term, 0.022 |
| sign of the soft sum | integrated term, 2 |
| sign of the azimuthal term / term omitted | `σ̂_C`, up to 16 / 8 |

The comparison scripts lived in this session's scratch directory and are not
kept; the report was the only file allowed.

**Gates.** No Rust was written, so none of the Rust gates was run. `pixi` is not
installed here; `python3 scripts/kb.py lint` was run directly, 0 errors.

# 10. What vibegraph has

No public signature was added. Paths under `vibegraph-lib/src/`.

| need | exists |
|---|---|
| Born with `B_kl` and `B(q̂)` | `helas/eval/run.rs:658` `eval_color_correlated_m2`, `:731` `eval_spin_correlated_m2`; `CorrelatedBorn`, `Subprocesses::born` in `nlo/subtraction.rs` |
| real matrix element | `RealSubprocess`, `eval_real` (`nlo/subtraction.rs:699`) |
| `C`, `γ` | `Parton::{casimir, gamma}` (`nlo/insertion/kernels.rs`); `γ'` is new, `Parton::k` is a different constant |
| virtual | `nlo/virtuals/`, conversion in 5c |
| `N_f`, renormalisation | `massless_quarks`, `Renormalisation` (`nlo/integrand/process.rs`) |
| proton integrand | `nlo/integrand/proton.rs`: Born map in `τ`, `y`, both beam orderings, densities |
| stable products, transverse directions | `massless_dot`, `TransverseBasis` (`nlo/dipole/kinematics.rs`) |
| independent check of σ | the dipole implementation, where it runs |

*Missing:*

1. sector enumeration, merging, `ς`, `iden_comp`, and the denominators of `S`;
2. `S_ij` with its analytic soft and collinear limits;
3. both maps, with inverses, `ξ_max` and Jacobians;
4. the local limits and prefactors of section 4;
5. the n-body `𝒬` and `I_kl`. The dipole `I` operator has the same poles and a
   different finite part, so it cannot stand in;
6. the degenerate remnants. `P'` differs from the content of `k_bar`;
7. a jet algorithm, and observables that receive partons (`ColourlessCuts`
   refuses parton cuts);
8. a coloured final state at proton beams (`ProtonNloError::ColouredFinalState`);
9. dynamical scales per contribution;
10. an integrator that draws a sector and fills one Born with several weights.

*Two mismatches to design around.* `RealTerm` applies the real process's own
identical-particle factor and sums everything; the FKS sum has `ς` and merged
sectors, so the factor must be applied once. The proton integrand sums both beam
orderings on one point, while `(i, j = 1)` and `(i, j = 2)` of a sector have
different maps.

# 11. Disagreements

**Source against papers**

1. *`h(z)`* has plateaus of 1 % at both ends; paper eq. `hdef3` has none.
   Needed for per-point agreement, irrelevant for σ.
2. *Collinear phase space.* Paper eq. `tphicoll` for massless `i, j` gives the
   factor `ŝ/(4π)³`; the code has `ŝ/(4π)³ · E_j/Ē_m`, which is also the
   `y → 1` limit of the code's general formula. The totals above come out right
   with the code's factor. (Read as a definition of `ξ dξ` relative to another
   Born measure, the paper's form may be consistent; I did not find that
   statement in it.)
3. *Collinear range.* `δ_S = 1` with logarithms is an implementation choice
   beyond eq. `distryij`; the results are equal.
4. *Born viewpoint.* The paper sums over real processes and assigns the Born
   through `S_ij(ξ = 0)` (eq. `BfromR` of 1405.0301); the present code loops
   over Borns and gives the n-body part `S = 1`.
5. hep-ph/9512328 agrees with section 5a (eqs. `collplusfinal`,
   `collminusfinal`) and defines its sectors through a jet algorithm, which is
   not what is implemented. hep-ph/9706545 was read in outline only; nothing
   above rests on it.

**Against F1.** Nothing contradicts the decision; its premise, one map and one
Born per sector, is what the code does. On its undecided points: at fixed order
there is no damping of the soft region, and the sampling worth copying is small
(Born channels, one sector per point, the quadratic maps of `ξ̂` and `y`).

**Against F2.** Nothing contradicts the setup, but it does not follow from card
settings alone:

- *Window around the `Z`.* The card has no upper mass cut. It needs a user cut,
  as `validation/nlo/amcatnlo/*_cuts.f` do.
- *Jets.* Anti-kT `R = 0.4` must be set (`jetalgo = −1`, `jetradius = 0.4`);
  the default is kT, 0.7. With `ickkw = 3` these entries do not act on the
  generation cut, which becomes kT, `R = 1`.
- *Four flavours.* `maxjetflavor`, the model's massless quarks and the `p`, `j`
  labels must all say 4. `maxjetflavor` is hidden in the default card.
- *Process.* Generate `p p > e+ e- j`, not single subprocesses, or the `S`
  denominators differ from vibegraph's (section 1).
- *One `μ_F`* for both beams. The fixed `m_Z` satisfies it.

**Errors in the brief**

- arXiv:0903.0005 does not fix a virtual convention: it is a paper on
  single-top production at NLO. The convention is in 0908.4272 (eqs. `Virt1`,
  `CDRtoDR`) and `BinothLHA.f`. For MadLoop itself, `research/refs/README.md`
  lists arXiv:1103.0621, which I did not read.

# Deviations from the brief

- The brief asked for a *proposed* patch; it was also built and run, because
  its output tests the formulae.
- Processes were generated with four flavours for the sector lists and with
  five for the point comparison.
- `symmetry_fks_v3.f` (channel symmetry) and most of `setcuts.f` were read in
  outline.
- The git identity of this checkout was set to the owner's, as `dispatch.md`
  requires, and the `mg5amcnlo` submodule was populated. Neither is committed.

# For downstream sessions

- *Order of work that keeps an oracle at every step:* `S_ij`; final map; initial
  map; collinear and soft limits; prefactors; n-body; remnants; σ. Each has its
  own record in the dump.
- Compare intermediate values with `SIGMA`, `KIN` and `PREF_*`, not only
  `WEIGHT`: a weight hides compensating factors.
- Vary `ξ_cut`, `δ_I`, `δ_O` and `Q_ES` from the start. The first three test
  4 against 5; the last tests the virtual conversion.
- `ξ_cut` and `δ` are compiled into MadGraph; only the defaults can be compared
  per point without editing `fks_powers.inc`.
- For S2: `fks_singular.f` contribution types 8–13 and `use_evpr` are where the
  Monte Carlo counterterms attach to the sectors above.

# Open questions

1. **The `Q_ES ≠ μ_R ≠ μ_F` logarithms per point.** The coefficients are
   verified; the `𝒬` and `I_kl` logs in `Q²` were tested only at the run's
   `Q²` of each point (which varies relative to `ŝ`), and the reassembly with
   different scales was not. Settled by one dump with
   `muR_over_ref = 0.5, muF_over_ref = 2`.
2. **Four or more coloured Born legs.** The formulae are the same; not run.
   Settled by a dump of a two-jet Born, needed only if the sprint goes there.
3. **`eval_spin_correlated_m2` in `σ̂_C`.** The identity is verified with traces;
   whether the production function returns that `B(q̂)` in every crossing is a
   test for the session that builds the counterterm.
4. **What `ξ_min > 0` does to counter-events under a jet cut.** Read, not
   exercised: none of the 867 points had it, so the `ξ_min` formula in 3b is
   untested. Settled by a dump with `ptj` well above 10.
5. **`tphicoll`** (disagreement 2): an authors' erratum or the printed version
   would tell whether it is a misprint.
6. **How the FxFx cut and the `n_jet` rule combine** for the merged samples:
   S3's scope.

# Found

- `validation/madgraph/patches/fks-point-dump.patch` with a generator script and
  a committed small reference (a few points per sector) does not exist; the text
  is above.
- `research/refs/README.md` does not list the FKS papers of this survey
  (0908.4272, hep-ph/9512328, hep-ph/9706545, 1405.0301).
