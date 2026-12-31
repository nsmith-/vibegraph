---
type: Session Report
title: "R2 report: MadLoop reference points without heavy-quark loops"
description: "88 MadLoop points on seven processes with b and t forbidden (four also at five flavours), summed and per helicity, with R2, UV and loop parts apart; qqgg proves blind to quark loops."
status: draft
tags: [nlo, one-loop, madloop, madgraph, oracle, report, sprint-one-loop-engine]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: bank, resource: "https://github.com/nsmith-/vibegraph/commit/b027815", title: "test(oneloop): MadLoop reference points without heavy-quark loops"}
  - {id: nf5, resource: "https://github.com/nsmith-/vibegraph/commit/37aa2d0", title: "test(oneloop): bank the four-quark MadLoop points at five flavours"}
  - {id: madloop, resource: "https://arxiv.org/abs/1103.0621", title: "Hirschi et al.: Automation of one-loop QCD corrections"}
---
Brief: [R2](R2.md). No Rust.

| What | Where |
|---|---|
| Bank | `validation/oneloop/madloop_reference.json` (267 kB) |
| Generator, both banks | `validation/madgraph/gen_madloop_poles.py [--work DIR] [--check] [poles] [reference]` |
| Its Fortran driver | `validation/madgraph/madloop_driver.f`, compiled in the place of `check_sa.f` |

About 2.5 minutes for the new bank, 4.5 for both, from an empty work area.
`--check` compares with the committed files instead of writing.

## The file

`processes[]`, one entry per process and variant: `u`, `d`, `s`, `c` in the loops
(`nf4`) for all seven processes, plus a massless `b` (`nf5`) for `u u~ > g g`,
`g g > g g`, `u u~ > d d~` and `u u~ > u u~`. Each has `generated_as`, `n_f`, `alpha_s_power_of_born`, MadGraph's
diagram counts and eight `points`: four momentum configurations (`√s` = 200, 640,
430, 1000 GeV; the first two are M1's) at `μR` = 91.188 and 350 GeV. The 430 GeV
one is rotated and boosted off the `z` axis (`generic_frame`). `s`, `t`, `u` are
all different everywhere.

| Key of a point | Meaning |
|---|---|
| `momenta` | `[E, px, py, pz]`, GeV, process-string order, incoming first |
| `born_summed` | `\|M₀\|²` summed over colour and helicity, no average, no symmetry factor |
| `double_pole`, `single_pole`, `finite` | ratios to that Born, in M1's convention: `2 Re⟨M₀\|M₁⟩ = (αs/2π)(4π)^ε/Γ(1−ε) B (…)` |
| `loop_single_pole`, `loop_finite`, `r2_finite`, `uv_single_pole` | the split below |
| `helicities[]` | the same eight numbers per configuration, ratios to that row's own `born` (summed over colour, no average) |
| `zero_born_helicities` | configurations without a Born; the interference vanishes there |
| `finite_from_b_and_t_loops` | M1's finite part minus this one, on M1's points |

All helicities are banked at every point, not at two. They come from MadLoop's
`SLOOPMATRIXHEL_THRES(P, HEL, …)`, with its helicity filter off
(`HelicityFilterLevel = 0`), so none is copied from a partner and there is no
initialisation phase. Multiply `finite` by `born`, not by `born_summed`, before
adding rows.

**Helicity label.** `h` is HELAS `NHEL`, one integer per leg in process order:
the leg's own physical helicity, doubled for fermions, for antifermions and
incoming legs too. Evidence: `u g > u g` has a Born only at `h₁ = h₃`,
`h₂ = h₄`; `u u~` only at `h₁ = −h₂`; and in `e+ e- > u u~` the ratio of the
couplings of `[1,−1,−1,1]` to `[1,−1,1,−1]` is 14.2, which is
`e⁻_L u_L` over `e⁻_L u_R` with the card's `sin²θ_W`. The row order is
MadGraph's and differs between processes. The Z's helicities refer to the frame
of `momenta`.

## The split into loop, R2 and UV

It can be read, with no change to MadLoop: the driver calls MadLoop's own
counterterm routine (`HELAS_CALLS_AMPB_n`, and `HELAS_CALLS_UVCT_n` where there is
one) for a helicity, sorts the amplitudes `AMPL` into `R2` and `UV` by the name of
the coupling in the generated call, and sums them over MadLoop's colour matrix as
`SLOOPMATRIX` does. `loop_*` is the total minus both. With no massive quark, `R2`
has no pole and `UV` is a pure pole:
`single_pole = loop_single_pole + uv_single_pole`,
`finite = loop_finite + r2_finite`.

Independent check (not committed): MadLoop recompiled with its own
`SKIPLOOPEVAL=.TRUE.` returns `R2 + UV` for the sum and for every helicity. The
worst difference over seven processes and the two
`n_f = 5` variants of the brief, in units of `B αs/2π`, is 8.1e-14.

**`loop_finite` and `r2_finite` are not gauge invariant one by one.** They depend
on the external gluons' polarisation vectors. `u u~ > g g` has `r2_finite` −4
whenever the beams are on the `z` axis in the centre of mass, and −3.9210 in the
rotated and boosted frame (−3.8999 at `n_f = 5`), where the sum still does not
know `n_f`. Compare them only with HELAS polarisations (`VXXXXX`) at the banked
momenta and loops in Feynman gauge.

## What `/ b t` does

**From the code** (`madgraph/loop/loop_diagram_generation.py`): the forbidden
particles are left out of the list of cut particles, so no loop contains them;
`set_LoopCT_vertices` skips every `UVloop` content that intersects the forbidden
set and matches `R2` to loops that exist; `set_Born_CT` applies the same filter to
the external wavefunction constants. So the counterterms go with the loops. The
generated `u u~ > g g` shows it: with b and t it calls `UV_*T`, finite `UV_*B` and
`UVWFCT_G_*`; without them each coupling vertex has four quark-type `_1EPS` terms
and one gluon term, nothing else, and no `MDL_MB` or `MDL_MT` anywhere.

**From measurement**, `√s = 200`, `μR = 91.188`, ratios to the Born:

| Process | `−n β₀(4)` | UV pole, `/ b t` | UV pole, b and t in | UV finite, b and t in |
|---|---|---|---|---|
| `u u~ > z g` | −4.166667 | −4.166667 | −4.166667 | 0 |
| `u u~ > g g` | −8.333333 | −8.333333 | −8.333333 | 0 |
| `g g > g g` | −8.333333 | −8.333333 | −9.666667 | −3.099990 |
| `u u~ > d d~` | −8.333333 | −8.333333 | −7.000000 | +3.099990 |

`αs` is renormalised in MS-bar with four massless flavours and nothing else, for
every process and helicity (`uv_single_pole` check, 3.7e-12).

**The measurement the brief asked for cannot tell the two cases apart.** On two-
and three-parton processes the heavy quarks' coupling and wavefunction
counterterms cancel (first row), and decoupled quarks leave the total poles and
the `μR` shift at `n_f = 4` everywhere. The UV part alone, on `g g > g g` and
`q q̄ → q' q̄'`, does tell them apart.

## Against M1's points

Poles agree to 2.6e-13, Borns to 3.3e-16. Finite parts, M1's minus these,
independent of `μR`:

| Process | `√s` = 200 | `√s` = 640 |
|---|---|---|
| `e+ e- > u u~` | 0 | 0 |
| `u u~ > g g` | 4e-12 | 4e-13 |
| `u g > u g` | 7e-13 | 4e-13 |
| `u u~ > z g` | 0.344712 | 0.071497 |
| `g g > g g` | −2.866395 | −4.301658 |

**`u u~ > g g` and `u g > u g` do not see quark loops at all**, massive or
massless: `n_f = 5` and `n_f = 4` have the same `finite` to 2e-11, helicity by
helicity. A quark loop reaches these amplitudes only through one virtual gluon
coupled to the external pair, a spin-1 state, while the helicities with a Born
have `|J_z| = 2` along that pair (Born helicities
`h₃ = −h₄`). So M1's points were already the engine's there,
and these two processes test no closed quark loop beyond its cancelling. In
`u u~ > z g` a vector-coupled quark loop drops out by charge conjugation and
massless doublets cancel in the axial one, so I read the 0.34 as the b–t mass
splitting; that is inferred, not measured. **Only `g g > g g` and the two
four-quark processes test the size of a light-quark loop.** M1 has no four-quark
points; with b and t in, `u u~ > d d~` at the first point is +0.668066 against
−3.009305 here.

## Checks

The generator writes nothing unless all pass, on every point and every helicity
row. Worst deviations:

| Check | Covers | Worst | Bound |
|---|---|---|---|
| `double_pole` against `−Σ C_i` | all | 9.9e-14 | 1e-9 |
| `single_pole`, closed form | two and three partons | 8.7e-12 | 1e-9 |
| `finite`, closed form | `e+ e- > u u~` | 2.8e-12 | 1e-9 |
| `mu_r_shift` with `n β₀(n_f)` | all | 7.3e-11 | 1e-9 |
| `single_pole_per_flavour`: `n_f` 5 minus 4 is `⅔ T_R` per external gluon | the four `nf5` processes | 1.7e-12 | 1e-9 |
| `finite_per_flavour`: `n_f` 5 minus 4 is `−(4/3) T_R (ln(μR²/s) + 5/3)`, the vacuum polarisation; and 0 | `u u~ > d d~`; `u u~ > g g` | 2.0e-11 | 1e-9 |
| `uv_single_pole` = `−n β₀(n_f)` | all | 3.7e-12 | 1e-9 |
| `uv_finite`, `uv_double_pole`, `r2_poles` = 0 | all | 0 | 1e-9 |
| rows add up to the sum, `born` / `finite` / `loop_finite` | all | 1.9e-16 / 1.0e-10 / 1.6e-10 | 1e-9 |
| `zero_helicities`: interference without a Born | all | 9.9e-16 | 1e-9 |
| `poles_as_with_heavy_loops` | M1's points | 2.6e-13 | 1e-9 |
| return code 2xx or 3xx (stable, or rescued in quadruple precision) | all | 211 or 329 | |
| no massive quark in the generated loop code | all | | |

The helicity sum is a real check: for the summed value MadLoop adds the numerators
over helicities before the reduction. MadLoop's own accuracy estimate is at most
8.2e-11. Nearly all `g g > g g` values were rescued in quadruple precision and
state accuracy 0, "beyond double precision"; read 1e-10 as the file's accuracy.

**Blind spots.** The *finite part* of every process but `e+ e- > u u~` is
MadLoop's word alone, except for its `n_f` dependence on `u u~ > d d~` and
`u u~ > g g`, as is the *single pole* of the four-parton processes apart
from its `n_f` and `μR` dependence.

## Mutations

Each applied to a copy in memory or in scratch.

| Change | Result |
|---|---|
| `n_f = 5` in the checks of `nf4` | `single_pole` (`u u~ > z g`), `uv_single_pole` (`u u~ > g g`) |
| the same with the split check off | `mu_r_shift` |
| b and t left in | source check |
| the same with the source check off | `uv_single_pole` on `u u~ > d d~`; **nothing** on `u u~ > g g`, for the reason above |
| spin average 2 for 4 | `uv_single_pole` of a row |
| `R2` and `UV` exchanged; factor 1 for 2 in the driver | `uv_single_pole` (both) |
| `4/3` for `5/3` in the vacuum polarisation | `finite_per_flavour` |
| one banked number off by 1e-8 | `--check` |

## Gate

The committed file was written from one empty work area and compared from a second
empty one (`$WORK`, deleted before the run):

```text
$ gen_madloop_poles.py --work $WORK --check
validation/nlo/madloop_poles.json: reproduced, worst difference 7.5e-12, 0.06 of its bound
validation/oneloop/madloop_reference.json: reproduced, worst difference 0.0e+00, 0.00 of its bound
check rc=0
```

The bound is ten times the accuracy MadLoop states beside the number, at least
1e-11. M1's file is not rewritten: its numbers came from MadLoop's own driver, and
the 7.5e-12 is the difference between the two drivers.

```text
$ python3 scripts/kb.py lint     # what `pixi run kb-lint` runs, in the worktree
1594 concepts, 581 backlog items; 0 errors, 11 warnings   (none in this file)
```

`/home/user/vibegraph/.pixi/envs/madgraph/share/LHAPDF` held `lhapdf.conf` and
`pdfsets.index` before the first run and after the last.

## Deviations

- `n_f = 5` for the two four-quark processes as well. `u u~ > g g`, one of the two
  the brief chose, has no `n_f` in its finite part, and these are cheap and do;
  `u u~ > d d~` also has a closed form for it.
- One driver now serves both banks, in the place of the edited `check_sa.f`.
- Eight points a process, not four, and every helicity at each.
- The reference bank reads M1's committed file for the comparison, so run `poles`
  first if that one is ever regenerated.

## For downstream sessions

- Start with `u u~ > d d~`: nine loop diagrams, four helicities, sensitive to the
  gluon self-energy's quark loops. Use `g g > g g` last; it alone covers quark
  triangles and boxes.
- **Compare in the order `uv_single_pole`, `r2_finite`, `loop_single_pole`,
  `loop_finite`, per helicity.** The first two need no loop.
- `diagrams` holds MadGraph's counts for the loop census. `loop` excludes the
  `loop_identified_with_another` (quark flavours with the same value), and loops
  that differ in the direction of a ghost or quark are MadGraph's own convention.
- The all-parton Borns are QCD only (no electroweak exchange); `e+ e-` has photon
  and Z with the width in the propagator.
- For `u u~ > z g` the engine must sum complete light doublets: one flavour's
  axial triangle alone is anomalous.

## Errors in the brief

- "their finite parts are not the engine's" holds for `u u~ > z g`, `g g > g g`
  and the four-quark processes, not for `u u~ > g g`, `u g > u g` or
  `e+ e- > u u~`.
- `n_f = 5` for `u u~ > g g` banks no `n_f` dependence of the finite part, because
  there is none.
- The proposed measurement of what `/ b t` does is blind; see above.

## Found

- **MadLoop can resolve single loop groups.** After a call for one helicity the
  common block `ML5_0_LOOPRES` holds each group of loop diagrams' interference
  with the Born. The driver does not write it. If the engine's `loop_finite`
  disagrees, this is the next finer oracle; it needs a map from MadGraph's groups
  to the engine's diagrams.
