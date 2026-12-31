# aMC@NLO's matching to Pythia 8, point by point

`pp_to_ll.json` (`p p > e+ e- [QCD]`) and `pp_to_llj.json`
(`p p > e+ e- j [QCD]`), four flavours, 13 TeV, `60 < m_ll < 120` GeV, anti-kT
`R = 0.4` jets above 20 GeV, fixed scales `muR = muF = 91.188`, no folding.
What pinned MadGraph 3.7.1 computes in event mode for `parton_shower = PYTHIA8`
at a few integration points. Written, and compared with a fresh run, by

    pixi run -e madgraph bash validation/madgraph/gen_mcatnlo_points.sh [--check]

`python3 validation/madgraph/check_mcatnlo_points.py` evaluates the matching
formulae at the points with no MadGraph; it is a worked example of every
quantity below.

## Layout

A file has `runs`, one per subprocess. `born_flavours` are the flavour copies the
subprocess stands for; `flows` the Born's leading-colour flows, per leg the
(colour, anticolour) labels. Legs count from 1, incoming first, in the order of
`born_flavours`: the jet is leg 5 for a `q q~` Born and leg 3 for the others. Coupling and scales are constant and stand once at the top
(`g` is the strong coupling itself, not its square).

A **point** evaluates the sectors of its `group` together. `x` are the
integration variables, `vegas_wgt` their weight, `group_volume` the factor
`vol1` of the choice of the group.

| Field of a point | Meaning |
|---|---|
| `n_body.scales`, `n_body.draws` | scales set for the n-body part, and their draws |
| `born_momenta` | `[E, px, py, pz]` of the FKS-mapped Born, the same for every sector of the point |
| `sectors` | one entry per sector, below |
| `weights` | contributions, columns in `weight_fields` |
| `merged` | what is unweighted: weights `from` are summed `into` one, per flavour copy, in pb |
| `mint` | the integrand: `abs` = Σ of `abs(merged)`, `signed` = Σ |
| `s_scale_draw` | the sector whose scale the S event takes, and the draws `r_fold`, `r_sector` |
| `fixed_order` | the same point in the fixed-order program, columns in `fixed_order_fields` |

| Field of a sector | Meaning |
|---|---|
| `i`, `j`, `xi`, `y`, `pdg` | FKS pair, variables, flavours of the real process |
| `momenta` | `[E, px, py, pz]` of the real event; the last leg is `i` |
| `kinematics` | `s`, momentum fractions, the boost to the laboratory |
| `prefactors` | flux, phase space, symmetry and integration weight, per kind of term, as used |
| `born` | `born` = full `abs(M)²`, `born_tilde` = Re of the spin-correlated one, `jamp2` and `leading` per flow, `iden_comp` = identical-particle factor |
| `draws` | every draw of the shower scale: uniform `r`, `q_mc`, the window, the result `emsca` |
| `pt_hard` | present if the emission is harder than the Born's softest jet: no counterterm |
| `shower` | what all colour partners share: father, `z`, `xi_shower`, `jacobian`, `q_mc`, `G` functions, scale window, `no_emission` (Π) |
| `partners` | per colour partner: `live` (inside the shower's zone), `kernel`, `kernel_azimuthal`, `damping` (D), `mc`, `flows`, `luminosity` |
| `partner_draw` | uniform `r` and the partner drawn |
| `limits` | FKS limits: 0 soft, 1 collinear, 2 soft-collinear; `replace` is the weight they enter the H event with |
| `real` | `s_ij`, the matrix element, Π |
| `scales` | `scalup` for S (`h_event` 0) and H, and what it was formed from |

A weight in pb is `c0 · g^g_power` times densities, summed over the flavour
copies, times 3.894e8. `c_mur` and `c_muf` multiply `ln(mu²/q_es²)`.
Types: 1 real in H, 11 real in S, 12 and 13 counterterm in S and H, 2, 3, 14, 15
n-body, 4 to 6 FKS counterterms in S, 8 to 10 the limits that replace the
counterterm, in H. Their opposites in S are inside types 4 to 6.

Inputs (`x`, momenta, `xi`, `y`, the uniforms) are printed in full, everything
else to 13 digits.

## Before comparing

- **Matrix elements carry `xi²(1 − y)`**: `real`, the limits' `real`, `kernel` and
  `mc` all do. `prefactors` hold the inverse.
- `kernel` includes `g_soft`; `kernel_azimuthal` includes `g_soft · g_azi`; neither
  includes D. Both are 0 for a partner that is not `live`. A flow's `mc` is before
  Π, a partner's `mc` after it.
- `momenta` are not in the partonic centre-of-mass frame of the real event when
  the emitter is incoming: they are in the frame `boost` takes to the laboratory,
  that of the Born. Use `xi` or invariants.
- `m2_recoil` and `w2` mean something for an outgoing emitter only. `w2 = 2 p_i·p_j`
  loses digits near the limits; `s xi (1 − y)(1 − xi − m2_recoil/s)/(2 − xi(1 − y))`
  is the same number without the loss.
- Where `born_passes_cuts` is 0, `kinematics.s_born` and `x1_born`, `x2_born` can
  hold the real event's values; `born_momenta` are the Born's all the same.
- `kinematics.x1_real` is not the fraction the counterterm's densities take;
  `luminosity.x1` is.
- Do not form `1 − z` from the printed `z` near the soft limit: compute it from the
  formula. Below `xi = 1e-5` or `1 − y = 1e-5` an outgoing emitter's `z`,
  `xi_shower` and `jacobian` are leading-limit forms, off the full ones by O(`xi`)
  or O(`1 − y`); `q_mc` keeps the exact `w2`. Below `xi = 1e-6` every kernel is 0.
- Where no counterterm is computed because the Born fails the cuts, `draws` has
  two entries: the S and the H scale each draw their own.
- `r = -1` means that nothing was drawn. `partner = 0` means no partner survived;
  the program then keeps an unrelated one from an earlier call.
- The first energy of `momenta` is −99 where the real event is unphysical.
- `scalup` of a sector is not always written: the S event takes the scale of
  the sector drawn in `s_scale_draw`. `shower_scale` in `weights` is before that
  choice except for the entries `merged.into`.
- `scale_max` in a sector's `scales` is left over from the previous call where no
  scale window was computed; the same holds for `emsca`.
- The points are chosen to cover the branches. They are not a sample: no
  average over them means anything.
- An event's colour flow and flavour copy are not recorded; they are drawn at
  unweighting, which these runs do not reach.
