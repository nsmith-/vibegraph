---
type: Session Report
title: "R2 report: aMC@NLO's Monte Carlo counterterm, dumped, checked and banked"
description: "The dump patch builds and changes nothing; S2's formulae hold at 9793 points once six corrections are made; S + H is the fixed-order integrand to rounding; 74 points are banked with a --check."
status: draft
tags: [nlo, fks, matching, mc-at-nlo, pythia, madgraph, oracle, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: work, resource: "https://github.com/nsmith-/vibegraph/commit/58fd4a1", title: "The patch, the generator, the checker and the banked files"}
  - {id: s2, resource: "S2-report.md", title: "S2 report: the formulae compared here"}
  - {id: mg, resource: "https://github.com/mg5amcnlo/mg5amcnlo/commit/b7687064b9a013317ca164aa1395bc9c0e39ae1e", title: "MadGraph5_aMC@NLO 3.7.1, the pinned submodule"}
---
Brief: [R2](R2.md). `MCC` is `montecarlocounter.f`, `FKS` is `fks_singular.f`,
both in `Template/NLO/SubProcesses/` of the pinned tree.

## Result

- **S2's formulae are right** for everything the two processes reach, after the
  [corrections](#corrections-to-s2s-report) below. None of them touches a kernel, a
  modulation or a weight away from the soft and collinear corners.
- **S + H equals the fixed-order integrand** at each of 9793 points, to 2e-12 of the
  point's largest weight, sector by sector and term by term. The other side is
  MadGraph's own fixed-order program given the same points.
- **The dump changes nothing**: the integral agrees in all 17 printed digits
  between a build without the patch and the patched one with the dump off and on.
- **Four things of S2's are still unchecked**, because Drell–Yan with at most one
  jet does not reach them: the final `q->gq` kernel, how the Born is shared among several colour flows, the
  factor `N_p = 2`, and the `z` window of an outgoing emitter.

## What was built

| File | Holds |
|---|---|
| `validation/madgraph/patches/mc-counterterm-dump.patch` | the dump (`VG_MC_DUMP=N`) and the replay in the fixed-order program (`VG_MC_REPLAY`) |
| `validation/madgraph/gen_mcatnlo_points.sh` | generation, builds, runs, `--check` |
| `validation/madgraph/extract_mcatnlo_points.py` | dump to JSON, choice of points, comparison of files |
| `validation/madgraph/check_mcatnlo_points.py` | the formulae, coded from S2's text; plain Python, no MadGraph, under a second |
| `validation/nlo/mcatnlo/` | the two files, the run card, a `README.md` with every field and trap |

The patch replaces the one in S2 section 9, which I did not try to compile. It
is new code: it records more (uniforms, weights, limits, the merge) and writes a
file instead of the log.

**The banked files** (868 kB):

| File | Subprocess | Born | Points | Visits per sector |
|---|---|---|---|---|
| `pp_to_ll.json` | `P0_uux_emep_no_bt` | `u u~` | 10 | 5 |
| | `P0_uxu_emep_no_bt` | `u~ u` | 10 | 5 |
| `pp_to_llj.json` | `P0_uux_emepg_no_bt` | `u u~ > e+ e- g` | 18 | 4 to 7 |
| | `P0_ug_uemep_no_bt` | `u g > u e+ e-` | 19 | 6 or 7 |
| | `P0_gux_uxemep_no_bt` | `g u~ > u~ e+ e-` | 17 | 5 or 6 |

Points are chosen to cover the branches: live and dead partners, the hard veto,
damping strictly between 0 and 1, the replacement by FKS limits, near-limit
variables, a momentum fraction above one. They are not a sample.

## Commands and times

Four cores, `madgraph` pixi environment (gfortran 14.4.0; it installed in seconds
from the lock file, pixi 0.84.1):

```
$ pixi run --locked -e madgraph bash validation/madgraph/gen_mcatnlo_points.sh          # empty cache
>>> [ll] P0_uux_emep_no_bt  |integral| error integral error: 25.878585469251433 0.93529725160095045 21.338976002653371 0.86907594874395244
...
real 8m28.282s   EXIT 0
$ pixi run --locked -e madgraph bash validation/madgraph/gen_mcatnlo_points.sh --check  # warm
6915 numbers compared, largest relative difference 0.00e+00
29509 numbers compared, largest relative difference 0.00e+00
74 points
real 0m52.556s   CHECK 0
$ python3 scripts/kb.py lint
0 errors, 11 warnings
```

The 11 warnings are in backlog items I did not touch. No Rust was written, so
`fmt`, `clippy` and `cargo test` were not run. `--check` ran on the machine that
wrote the files; its tolerance (1e-8) is untested on another platform.

Also run once each, as whole event-mode runs of 200 events: `p p > e+ e-` 1827 pb
(negative fraction 7.7% from the two integrals), `p p > e+ e- j` 506.7 ± 2.9 pb.
**These used an earlier version of the patch that did change the run** (see
Found); use them for orders of magnitude only.

## Agreement

`all` is every dumped point of the five subprocesses, `banked` the committed
ones. The figure is the largest relative deviation; values other than inputs are
kept to 13 digits, which sets the floor near 5e-13.

| Quantity | S2 | Compared, all | Deviation, all | Compared, banked | Mutation caught by the banked file |
|---|---|---|---|---|---|
| `z`, `ξ_sh`, `J`, `qMC` | 1 | 20969 each | 3e-10 | 187 each | near-limit forms off |
| father, partners | 1 | 29122 | exact | 288 | – |
| dead zone | 1 | 29122 | exact | 288 (60 dead) | dipole limit, `shower_S` limit |
| kernels, 7 splittings (initial `q->qg`, `g->qq~`, `g->gg`, `q->gq`; final `q->qg`, `g->gg`, `g->qq~`) | 1 | 29122 | 5e-12 | 288 | prefactor, colour share |
| azimuthal kernels (nonzero for 4 of the 7) | 1 | 4598 nonzero | 3e-12 | 52 nonzero | sign, spacelike and timelike |
| `G_s`, `G_c`, `G_a` | 1 | 20969 | 5e-14 | 187 | threshold |
| `Π` | 1 | 20969 | 2e-13 | 187 | upper edge |
| `D` | 3 | 29122 | 5e-14 | 288 | `qMC` off by 1% |
| counterterm, per flow and partner | 1 | 29122 | 1.1e-11 | 288 | as the kernels |
| `x1`, `x2` of the densities; `x > 1` | 1, 2 | 25294 | 8e-13 | 228 (30 closed) | wrong leg |
| real event's `x` from the FKS map | 2 | 18325 | 9e-13 | 175 | – |
| `H_ij` | 4 | 25294 | 5e-13 | 228 | set to 0 |
| scale window, reference, drawn scale | 3 | 29238 | 5e-13 | 215 | – |
| `shower_S`, `shower_H`, `ref_H`, hard veto | 3 | 25740 | 7e-13 | 215 | – |
| `SCALUP` for S and H | 3 | 25740 each | 5e-13 | 215 each | without `shower_S`; without `ref_H`; draw kept at zero counterterm |
| partner drawn; sector of the S scale | 3 | 14345; 8848 | exact | 107; 74 | n-body weights included |
| types 1, 11, 12, 13 | 4 | 25740 | 1.2e-12 | 215 | – |
| types 8, 9, 10 and `w_s`, `w_c` | 4 | 2504 | 1.2e-12 | 43 | without `Π` |
| S + H, and each kind of term, against fixed order | 4 | 9793 | 1.7e-12 | 74 | – |
| MINT's `Σ abs(w)` and `Σ w` after merging | 5 | 9793 | 9e-13 | 74 | – |

Inputs taken as given: `abs(M)²`, `jamp2`, the spin-correlated Born, `S_ij`, the FKS
limits, prefactors and densities. S2's three test rows (section 10) come out of
the checker's functions to all digits shown, so they can be used as printed.

**Mutations that nothing caught**, on the banked file or on all points:

| Mutation | Why |
|---|---|
| initial `z` limit removed | S2 showed that it never excludes a point; confirmed |
| 30 GeV floor on the reference removed from the window | the window's own `scalemin + 20` gives 30 too, for `shower_scale_factor = 1` |
| final `z2±` window, final `z3±` window, `(√s−M)/2` limit | never decisive in 3910 outgoing-emitter sectors |
| 3 GeV floor in the dead zone | needs `shower_S` or the dipole limit below 3 GeV; not met |
| Born not shared among flows; `N_p = 1` | each Born here has one leading flow and no doubly connected gluon pair |

S2's final `q->gq` row was not reached either: no sector here has an outgoing quark as
`i` and an outgoing gluon as `j`.

## Corrections to S2's report

All dated 2026-12-31.

1. **Section 1, near-limit variables.** S2 gives the limit forms without saying where
   they apply. For an outgoing emitter `z`, `ξ_sh` and `J` are the soft forms for
   `ξ < 1e-5` and the collinear ones for `1−y < 1e-5` (MCC:4245–4440). The kernel's
   own switch, `1e-6`, is a different one. The forms are off by O(`ξ`) or O(`1−y`).
2. **Section 1, `qMC`.** For an outgoing emitter it is `√(z(1−z) w2)` with the exact
   `w2`, also where `ξ_sh` has its limit form, so there `qMC² ≠ ξ_sh`.
3. **Section 1, zero kernel.** Confirmed below `ξ = 1e-6`; the point is still counted
   as live, and its scale is then treated as "counterterm vanished".
4. **Section 3, scale without a counterterm.** "`set_shower_scale` draws one itself" is
   incomplete: it is called for S and for H, and **each call draws**, so the two scales
   of such a point come from different uniforms. With an unphysical real event (first
   energy −99) nothing is drawn and the scale is `shower_S` (read; no dumped point
   has it).
5. **Section 3, hard veto.** When the emission is harder than the Born's softest jet
   only the counterterm is dropped. `Π` still multiplies the real term, and the FKS
   replacement with `w_s`, `w_c` still acts. The scale is drawn and not used.
6. **Section 4, `h_damp`.** Not spelled out there: `(1−t)²/(t²+(1−t)²)`,
   `t = (z−0.01)/0.98`, 1 below `z = 0.01` and 0 above 0.99, `z = E_i/(E_i+E_j)`.
7. **Section 9.** The patch there is superseded. Its remark that the draw can only be
   replayed no longer holds: the uniforms are banked.

Confirmed where S2 marked its own inference: the densities' `x` are not the real
event's (section 2); S and H weights with the signs given (section 4).

## Oracles

| Test | Compared with | Cannot see |
|---|---|---|
| unpatched against patched build | the integral of MINT, 17 digits | an error in what is printed |
| `--check` | a fresh dump | a wrong meaning given to a field |
| the formulae | the dump, one step at a time | what is taken as given; branches in the table of uncaught mutations; `α_s` at a running scale (scales are fixed) |
| S + H | the fixed-order program at the same points | any error in the counterterm, `Π` or `G`: they cancel |

Mutation of `--check`: one matrix element changed by 1e-6 in a copy; it names the
value and exits 1. Mutation of the first test: see the defect in Found, which it
caught and "on against off" did not.

## Deviations from the brief

- **Densities**: MadGraph's built-in `nn23nlo`, a five-flavour set, where F2 asks for
  four flavours. The set of F2 needs a download whose consent flag I was not given.
  The processes and `maxjetflavor` have four flavours. The matching formulae do
  not depend on the set; the weights in pb do.
- **Four to seven visits per sector**, not about eight: with eight the files were
  1.5 MB. At 868 kB they are still larger than "a few hundred kB".
- The formulae script is kept, since the generator's `--check` runs it.
- The event's flavour copy and colour flow are not recorded. They are drawn at
  unweighting, which the banked runs do not reach.

## For downstream sessions

- Read `validation/nlo/mcatnlo/README.md` first, then follow
  `check_mcatnlo_points.py`: each formula is one short function there.
- `real`, `kernel` and `mc` carry `ξ²(1−y)`. `kernel` contains `G_s`; no kernel
  contains `D`; a flow's `mc` is before `Π`, a partner's after it.
- For a `q q~` Born the jet is Born leg 5; for the `q g` ones it is leg 3 and the
  leptons are 4 and 5.
- Compute `1−z` and `w2` from `(ξ, y)`, not from the printed numbers, near a limit.
- Where the Born fails the cuts, `s_born`, `x1_born`, `x2_born` can be the real event's.
- Passing against these files says nothing about several colour flows. A Born with
  two flows or a `g g` pair (`p p > e+ e- j j`, or any `g g` Born) is needed for that.
- `validation/manifest.toml` has no row for these files; whoever gates on them adds it.

## Errors in the brief or conventions

None.

## Found

- **MadGraph defect, seen in a run**: where no counterterm survives,
  `assign_emsca_and_flow_statistical` (MCC:2531) leaves `jpartner` at its value from an
  earlier call and goes on to use it. Clearing it, as my first patch did, changed the
  number of random numbers drawn and so the integral (20.58 to 21.97 pb in one
  subprocess, within the error). The effect is on the random stream and on the
  partner written in the `#aMCatNLO` line; I found none on a weight. The final patch
  leaves it alone and prints partner 0.
- S2's other two suspected defects (`isspecial` indexed by the loop counter, the call
  of `add_wgt` without `orders`) are not reached by these processes: still read, not
  reproduced.
- Two MadGraph generations at once in one tree race while building CutTools, and one
  of them fails. The generator runs them one after the other.
