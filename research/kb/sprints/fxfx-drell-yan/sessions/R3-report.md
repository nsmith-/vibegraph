---
type: Session Report
title: "R3 report: a per-point reference of FxFx in aMC@NLO"
description: "Dump patch, generator and banked points for Drell–Yan with 0 and 1 jets at two merging cuts; gluon Sudakov confirmed; the counter changes labels only; unmatched quarks carry 1–2%."
status: draft
tags: [nlo, fxfx, merging, madgraph, oracle, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: points, resource: "https://github.com/nsmith-/vibegraph/commit/386fb8112754c6f7366d326922811499292d1acc", title: "FxFx: per-point reference of the clustering, scales, Sudakov factors and cuts"}
  - {id: share, resource: "https://github.com/nsmith-/vibegraph/commit/3a2b68c70dcb49c91448fb55b7d842aa2f190544", title: "FxFx: share of the cross section with a quark the merging does not match"}
  - {id: two, resource: "https://github.com/nsmith-/vibegraph/commit/b09006e4b309d5d763380196ae70cb1188060102", title: "FxFx: bank whole integrand calls with two partons at the Born"}
  - {id: virtual, resource: "https://github.com/nsmith-/vibegraph/commit/0255c8890799567ed0ff9127d3a5018199c06e57", title: "FxFx: bank calls with the virtual for two partons at the Born"}
  - {id: matching, resource: "https://github.com/nsmith-/vibegraph/commit/2b54dd9ca43e86ae53aef8d1bb4a4c592aa3510e", title: "aMC@NLO matching points for Borns with two partons"}
---
Brief: [R3](R3.md). No Rust. The manager's follow-up, two partons at the Born, is
the [last section](#follow-up-two-partons-at-the-born); it corrects two
statements above it.

All four deliverables are done. Everything below was run in this session unless
it says "read".

## Results of the open checks

1. **Gluon line: confirmed.** 18024 gluon steps from a real two-gluon Born
   (`u u~ > e+ e- g g`, no virtuals, 7 s to generate) agree with an integration
   written in Python: exponent to 4e-6 absolute, expansion to 3e-14.
2. **`α_s`-dependent integral: confirmed**, to 2.1e-6 absolute for quarks. The
   difference is MadGraph's quadrature, not physics: its adaptive rule steps
   over the kinks of its interpolated `α_s` table. The same rule fed with my
   integrand gives its numbers to 8e-8.
3. **The counter changes labels only.** It picks the topology at 26% of the
   sampled one-jet Born points (table below). At every one of the 50% to 54% of
   points with several topologies open, all of them give the same `μ_j`, `μ_F`,
   `Δ`, `E1` and matching flags. The only thing that differs is `γ` or `Z` for
   the lepton pair.
4. **Unmatched ("weak") quarks carry 1.35 ± 0.17% of the cross section at
   `ptj = 10`, 2.21 ± 0.20% at `ptj = 30`** (before the shower's veto).
5. **Heavy flavours in the gluon Sudakov: `b` and `t`**, at `MB = 4.7` and
   `MT = 173` of the param card. `/ b t` in the process does not remove them.

## Files

| File | Holds |
|---|---|
| `validation/madgraph/patches/fxfx-point-dump.patch` | the dump; switch `VG_FXFX_DUMP=<n>` |
| `validation/madgraph/gen_fxfx_points.py` | generates, builds, runs, checks, banks; `--check`; `events` |
| `validation/nlo/fxfx/points.json` (391 kB) | 48 integrand calls; every field is explained in its `_comment` |
| `validation/nlo/fxfx/weak_share.json` (5 kB) | the shares of result 4 by multiplicity, S/H and mass window |

| Variant in `points.json` | Process | `ptj` | Subprocesses | Calls |
|---|---|---|---|---|
| `ptj10` | `p p > e+ e- / b t [QCD] @0` and `+ j @1`, one process, `p = j = g u d s c` | 10 | `u ū` (0j); `u ū`, `u g`, `g d̄` (1j) | 19 |
| `ptj30` | the same | 30 | the same | 23 |
| `gluon_lines` | `u u~ > e+ e- g g / b t [real=QCD]` | 10 | `u ū` (2j), Born kinematics only | 6 |

Pair mass 60 to 120 GeV, no lepton cuts. The calls are the first ones that show
each case, at any point and again at a point that passes all cuts: the factor
below one or capped, cut by scale or by jet count, topology chosen by the
counter, an unmatched quark.

## Deviations from the brief

- **PDF: `nn23nlo`** (MadGraph's internal copy, `α_s = 0.119`, five flavours),
  not F2's `NNPDF30_nlo_as_0118_nf_4`. That set is not in this container and
  downloading PDF sets needs the owner's consent. The factors depend on the PDF
  only through `α_s`, whose table is banked, and the weight coefficients have
  the densities divided out. Only the last column, `weight`, needs the densities.
- **Not `nn23lo1`**, which the repository pins: with it MadGraph integrates NaN
  and can hang (see Found).
- "F2's cuts" is the mass window; I took no others from F2.
- The generator is one Python program rather than a shell script like
  `gen_nlo_sigma.sh`; it uses `mg5_pinned.sh` through `VG_MG5_ROOT`.

## Gate

`pixi` is absent here; the commands were run directly.

```
$ python3 -B validation/madgraph/gen_fxfx_points.py --work <empty dir> --check
...
real 6m16.601s
exit 0
$ python3 scripts/kb.py lint
1679 concepts, 614 backlog items; 0 errors, 11 warnings
```

Dump on and off: the first channel of each of the nine built subprocesses gives
byte-identical `mint_grids` and `res_0`. The generator repeats this every run
and stops if they differ.

| Step (4 cores) | Time |
|---|---|
| generate 0+1 jets / two gluons | 193 s / 7 s |
| compile one variant (chosen subprocesses only) | 31 to 38 s |
| dump, check and bank everything from built variants, 300 calls per channel | 37 s |
| 10000 events, one `ptj`, with compilation | about 6 min |
| work area | about 1 GB, plus 0.5 GB per event sample |

## Oracles

Comparisons are summed over the three variants.

| Check | Comparisons | Worst | Cannot see |
|---|---|---|---|
| quark exponent, own integration | 150300 | 2.1e-6 | lines with `q0 < 4.7` GeV, skipped; none of those points passes the cuts |
| gluon exponent / expansion | 18024 | 4.1e-6 / 3e-14 | as above; `g → gg` in H kinematics is checked but not banked |
| quark expansion | 150300 | 2e-14 | the coupling |
| `α_s` table above 4.7 GeV | 1053 | 2.2e-7 | anything below `m_b` |
| prefactor rule (which term gets `Δ_S`, `Δ_H`, none) | 1118606 | 0 | whether the prefactor itself is right |
| cut decision from jet count and smallest scale | 67068 | 0 | the jet algorithm; the count is MadGraph's |
| `Q = √(m² − t)`, `μ_1 = p_T` for one jet; `μ_0 = m_ll` for none | 25421 / 3072 | 5e-14 / 1e-6 / 0 | which line takes which scale. 1e-6 is MadGraph's tie-breaking factor |
| `shower_S`, `shower_H` = smallest `μ` | 83521 | 0 | see the last mutation |

The integration shares its formula with MadGraph's `Gamma`, which I had read, so
it tests the evaluation, masses, flavour number and coupling, not the published
coefficients. S3 compared those with MiNLO by algebra.

**Mutations** (one channel of `u g` and of the two-gluon process):

| Change to the checking side | Result |
|---|---|
| `b` massless / 4.8 GeV / left out | gluon exponent off by 4e-3 / 1.5e-4 / 5e-2: fails |
| `t` at 172.5 GeV / left out | 3e-5 / 1.5e-2: fails |
| five massless flavours | 1.4e-2 quark, 1.9e-2 gluon: fails |
| one-loop running / `α_s(m_Z) = 0.118` | 1.9e-2 / 8.6e-3: fails |
| `f_MC_S` left without its factor | prefactor rule fails |
| one unresolved parton not allowed by the cut | cut decision fails |
| other topologies' `μ_0` moved by 1e-9 | reported as different at all 2053 points |
| two numbers edited in the committed file | `--check` names both, exit 1 |
| shower scale = last `μ` instead of the smallest | **passes with one jet**, where they are always equal; they differ at 15479 of 16631 two-gluon Born points |

## Measurements

**Topology** (share of sampled points, not of cross section; 300 calls per
channel; alternatives that change a number: 0 in every row).

| | only one left | integration channel | counter |
|---|---|---|---|
| 0j S | 50% | 50% | 0 |
| 0j H | 50% | 41% | 9% |
| 1j S | 47% | 27% | 26% |
| 1j H | 46% | 16% | 37% |
| 2j S (two gluons) | 48% | 8% | 44% |
| 2j H (two gluons) | 48% | 4% | 48% |

This holds for one electroweak pair. A process whose open topologies differ in
coloured lines was not tried.

**Unmatched quarks** (10000 events per `ptj`; signed weights; pair mass 60 to
120 GeV, then 81 to 101).

| Sample | `ptj = 10` | `ptj = 30` |
|---|---|---|
| all | 1.35(17)%, 1.37(18)% | 2.21(20)%, 2.22(20)% |
| Born 0j (all of it in H) | 0.73(14)%, 0.73(14)% | 0.86(12)%, 0.86(12)% |
| Born 1j | 2.5(4)%, 2.5(4)% | 10.0(1.2)%, 10.2(1.2)% |
| Born 1j, S | 1.8(4)%, 1.8(4)% | 7.9(9)%, 7.7(9)% |

There is no sign of a dependence on the distance from the `Z`. The 1j H row of
the file has a signed sum near zero, so its share means nothing. Total before
matching: 2754 ± 8 pb and 2128 ± 4 pb. These are not physical cross sections,
and they differ because the veto at `qCut` has not been applied.

**Heavy flavours.** `Gamma` fills `qmass(i)` from `get_mass_from_id`
(`Source/MODEL/get_mass_width_fcts.f`), which returns `MDL_MB` and `MDL_MT`.
Flavours up to `maxjetflavor` count as massless; the rest up to 6 are massive.
Size in the exponent up to `Q = m_Z`, banked settings:

| `q0` | as coded | without `b` | `b` massless | without `t` |
|---|---|---|---|---|
| 10 | −0.4067 | −0.3735 | −0.4076 | −0.4043 |
| 30 | 0.0026 | 0.0179 | 0.0025 | 0.0047 |

So leaving `b` out moves `Δ` by 3% at 10 GeV, and `t` by 0.2%. The thresholds
of `α_s` (1.42 and 4.7) are separate constants in the code, not the param card.

## Corrections to S3's report

- 2026-12-31, headline 3 and section 2.2: "8% of the sampled one-jet Born
  points" is not a cross section, as S3 said; the weighted share there is 1.8%
  at `ptj = 10` and 7.9% at `ptj = 30`.
- 2026-12-31, section 2.4, "`DGAUSS`, relative 1e-7": the test is
  `1e-7 (1 + |I|)`, so absolute for a small exponent. The reached accuracy is
  about 2e-6 (quark) and 4e-6 (gluon) with an internal PDF set.
- 2026-12-31, section 2.4, the freeze at 0.5 GeV: it does not protect a set
  whose coupling diverges above 0.5 GeV (`nn23lo1`).
- 2026-12-31, section 2.2, "the result depends on the history of calls": only
  the `γ`/`Z` label does, for Drell–Yan with up to two jets.
- 2026-12-31, section 4: that patch is superseded by the committed one, whose
  records differ.
- 2026-12-31, open questions 1, 2 and 6 are answered above. For 7: copy `b` and
  `t`; the round-robin can be a fixed rule, and **no point has to be left out**
  if topology numbers and particle codes are not compared.

## For downstream sessions

- **Read `_comment` in `points.json` first.** The traps:
  - Do not compare `topology` or the pdg codes in `merges` where `choice` is
    `counter`. Compare everything else there.
  - `sudakov` and `expansion` are raw; the weights use `*_applied`. Raw `Δ > 1`
    is common (36% of one-jet Born points at `ptj = 10`, 49% at 30).
  - In an S record, "partons" of the cut counts the FKS parton at zero momentum.
  - `{"as": "S"}` stands for the Born record of the same call.
  - A nodal scale may carry a factor `1 + 1e-6`.
  - `need_matching` of the two incoming legs is meaningless.
- Compare exponents at 5e-6 absolute, not relative: they pass through zero.
  Everything else can be compared at 1e-9 or better.
- To test the shower scale or the order of the scales, use `gluon_lines`; with
  one jet the wrong rule passes.
- The gluon Sudakov needs `m_b` and `m_t` as inputs, next to four massless
  flavours.
- `ref_H` is banked as `reference_scale` but not checked here; S3 checked it.
- For a new variant add a row to `VARIANTS`; only the named subprocesses are
  compiled.

## Errors in the brief

None that mattered. "Leave out the points chosen by the counter" (item 3) is
stricter than needed, as result 3 shows.

## Found

- **`nn23lo1` is unsafe with `ickkw = 3`.** At NLO MadGraph runs its coupling at
  two loops from 0.130. Evaluating its routine alone gives NaN at 0.6 GeV and
  below and 2.6 at 0.7 GeV, while the Sudakov integrand freezes only at 0.5 GeV.
  A two-gluon channel then looped in the integrator for ten minutes until I
  stopped it; it also did so with the dump off. `nn23nlo` stays finite down to
  0.5 GeV. Points this soft fail the merging cut, so results that do come out
  should be unaffected; I did not test that.
- **MadGraph hangs when a parallel compile job fails.** The pool's main thread
  waits for ever and the error is not printed. The generator therefore has a
  time limit on every step. A driver that watches for a finished run needs one
  too.
- An earlier state of my patch broke the link of `reweight_xsec_events`, which
  only event generation builds. The dump and `--check` could not see it; the
  committed patch has been through two full event runs. `--check` still does not
  cover that step.

# Follow-up: two partons at the Born

Asked for by the manager after X3, in a message. Both banks are done.

| File | Holds |
|---|---|
| `validation/nlo/fxfx/points_two_partons.json` (686 kB) | 45 whole calls, layout of `points.json`, one variant `two_partons`, `ptj = 10` |
| `validation/nlo/fxfx/sectors.json` | the FKS sectors of its five subprocesses, format of `../fks/sectors.json` |
| `validation/nlo/mcatnlo/pp_to_lljj.json` (1.16 MB) | 89 points of the same five Borns in R2's format |

All five were generated by themselves with `[real=QCD]`: no virtuals, no flavour
copies, no types 14 and 15.

**Integrand calls.** Nine per Born: six pass all cuts in S and in every banked H,
and one each fails in S only, in H only and in both. Each Born has types 1 to 6
and 8 to 13; **type 7 never occurs** in any call I dumped.

| Born | Sectors shown | Passing calls with an unmatched S quark | Passing H with one | Passing emissions off an outgoing leg |
|---|---|---|---|---|
| `g u > u g` | 13 of 14 | 2 | 6 | 6 |
| `u u > u u` | 5 of 5 | 4 | 5 | 3 |
| `u ū > g g` | 8 of 8 | none possible: no quark in the final state | 2 | 9 |
| `g g > u ū` | 14 of 16 | 3 | 7 | 2 |
| `u ū > d d̄` | 6 of 6 | 3 | 4 | 3 |

**Matching points.** Every Born has two leading-colour flows. All formulae of
`check_mcatnlo_points.py` hold, and S + H equals the fixed-order program at all 89
points, to 5e-13.

## Deviations

- **A file of its own, not a variant inside `points.json`.** There it made two
  committed tests fail: `fxfx_points` ("particle -4") and
  `calls_with_two_gluons_are_those_of_the_reference` ("a Born"). Both are X3's to
  extend. With the separate file they pass.
- Branch `claude/fxfx-S3`, not `claude/fxfx-R3`: the session may push to no other.
- `g u > u g` in `pp_to_lljj.json` comes from integration channel 5, see Found.

## Gate

```
$ python3 -B validation/madgraph/gen_fxfx_points.py --work <empty dir> --check
real 6m44.671s
exit 0
$ VG_MC_VARIANTS=lljj bash validation/madgraph/gen_mcatnlo_points.sh --check
48229 numbers compared, largest relative difference 0.00e+00      (exit 0)
$ VG_MC_VARIANTS="ll llj" bash validation/madgraph/gen_mcatnlo_points.sh --check
6915 numbers compared, largest relative difference 3.12e-09
29509 numbers compared, largest relative difference 1.72e-09      (exit 0)
$ cargo test --release -p vibegraph-lib --lib nlo::
228 passed; 0 failed; 12 ignored
$ cargo test --release -p vibegraph-lib --test fxfx_points --test fxfx_sudakov
1 passed; 13 passed
$ python3 scripts/kb.py lint
1710 concepts, 610 backlog items; 0 errors, 11 warnings
```

Costs on 4 cores: generation 28 s, compilation about 1 min, all dumps and checks
1.5 min; the matching bank about 4 min cold.

## Oracles

The checks of the first part run on every dumped two-parton point (128461 kinematics,
322282 quark and 87061 gluon steps) and hold. New ones:

| Check | Result | Cannot see |
|---|---|---|
| S kinematics at rest in their frame | 74089 of 74089 | the transverse axes |
| H at rest for an emission off an outgoing leg | 17032 of 17032; with one off a beam, 0 of 37340 | that the frame of a beam emission is the Born's: X1 showed that with the FKS map |

| Mutation of `check_mcatnlo_points.py` | `ll`, `llj` | `lljj` |
|---|---|---|
| only the first leading flow of a partner | passes | fails |
| one colour line shared, whatever the flow says | passes | **passes** |

So the new bank sees a wrong sum over flows, but none of the three has a partner
that shares two lines with its father within one flow.

## Corrections to the first part

- 2026-12-31: "compare exponents at 5e-6 absolute" fails here: two gluon
  exponents are off by 5.4e-6 and 6.2e-6, at `Q` up to 530 GeV. It is the
  quadrature again (their rule on my integrand: 1.3e-7). The goal of `DGAUSS` is
  `1e-7 (1 + |I|)`, so use **5e-6 (1 + |exponent|)**; the worst is then 2.1e-6.
- 2026-12-31: the `_comment` gave the partonic centre of mass as the frame of all
  momenta. X1 is right: it is the Born's. Corrected; nothing else in
  `points.json` changed.
- The counter again changes nothing but `γ` or `Z`, now for all five Borns.
  The round-off ties X1 found are not tested by that statement.

## For the comparing session

- Leg order is MadGraph's: in `g g > e- u ū e+` and `u ū > e- d d̄ e+` the leptons
  are not neighbours. Read `pdg`.
- `fks` counts from 1 in `sectors.json`. No sector sums flavour copies, unlike in a
  hadronic process.
- `u u > u u` and the sectors with equal flavours carry symmetry factors
  (`symmetry`).

## Found

- **aMC@NLO's `x` does not always fix the point.** Where a channel has two
  independent s-channel pairs, `sChan_order` (`setcuts.f`) draws at random which
  invariant is generated first. The replay in the fixed-order program then lands
  elsewhere: in channel 1 of `g u > u g` the same input, evaluated twice in a
  row, gave two answers at 42 of 72 evaluations. With that one draw replaced by a
  constant in a copy, 0 of 74 differ (20 of 74 before, same input). In the six
  other channels I tried, all checks pass. It matters to anyone replaying
  integration variables; `points_two_partons.json` replays nothing.
- The final formula check in `gen_mcatnlo_points.sh` named its two files; a new
  file would have been banked unchecked. It now takes every `pp_to_*.json`.

# Follow-up: the virtual with two partons

Asked for by the manager: the type 14 row had no per-point reference at this
multiplicity. `validation/nlo/fxfx/points_two_partons_virtual.json` (550 kB) has
54 whole calls of seven Borns, the five above with `u d > u d` and
`u ū > u ū`, generated with `[QCD]`. Every call has one usable type 14 row. The
sectors are in `sectors.json` under `two_partons_virtual`.

**The switch.** The driver's input "Exact helicity sum" is 0. Then MadLoop sums
over helicities at every call. aMC@NLO's own runs put 1: the first virtual of a run
is summed, the later ones are one drawn helicity each. That was the reason for one
usable row per run in `points.json`.

**What the rows hold.** Type 14 is the whole finite part, with no logarithm of a scale
(`coefR = coefF = 0`; those are in type 3). aMC@NLO subtracts `a × Born`, divides
by the fraction of calls with a virtual and adds `a × Born` as type 15, but in a first
iteration `a = 0` and the fraction is 1. None of 2880 dumped calls has a type 15 row.

| Born | Rows | Type 14 over type 2, lowest to highest |
|---|---|---|
| `g u > u g` | 7 | −0.80 to 0.52 |
| `u u > u u` | 8 | −0.28 to 1.38 |
| `u ū > g g` | 8 | −0.56 to 0.80 |
| `g g > u ū` | 8 | −0.81 to 0.27 |
| `u ū > d d̄` | 8 | −0.21 to 0.36 |
| `u d > u d` | 7 | −0.03 to 0.92 |
| `u ū > u ū` | 8 | −0.19 to 1.70 |

The calls are spaced evenly through the sampled range, ends included, so their mean
is not a K factor. MadLoop's return code is 211 at all 54 (stable in double
precision); its own accuracy estimate is at worst 6e-8.

| Check, 743 virtuals | Worst | Cannot see |
|---|---|---|
| MadLoop's poles are the subtraction's | 5e-9 | the finite part; but a single helicity would fail it |
| type 14 over type 2 is MadLoop's finite part over the Born | 4e-16 | a wrong finite part: both sides are MadLoop's |

- `prefactors` do not contain the weight of the integration channel: it is multiplied in
  after they are dumped. This holds for every FxFx bank here. It cancels against
  the type 2 row.
- The dump patch now records the provider's answer. `points.json` and
  `points_two_partons.json` came out byte-identical after a full regeneration with it.
- Cost: 1.5 min to generate, about 4 min to compile, under a minute for all dumps.
- Not done: no comparison with the one-loop engine; that needs the Rust test.

```
$ python3 -B validation/madgraph/gen_fxfx_points.py --work <empty dir> --check
real 14m32.249s
exit 0
$ python3 scripts/kb.py lint
1741 concepts, 634 backlog items; 0 errors, 11 warnings
```

# Follow-up: MadLoop close to the limits

Asked for by the manager: X3's 22 two-parton points near a soft or collinear limit
(`validation/oneloop/near_limit_points.json`), which the engine accepts by poles and
rotation, had no outside reference. `validation/madgraph/gen_madloop_near_limit.py`
evaluates MadLoop there and writes `validation/oneloop/near_limit_madloop.json`.

**The engine is right at all 22.** Differences of the finite part, engine minus MadLoop;
the last column is in units of the Born, at the card's `α_s` = 0.118:

| Process | Points | Largest, of the finite part | Largest, in Borns |
|---|---|---|---|
| `u g > g u` | 6 | 3.8e-6 | 6.9e-6 |
| `g u > g u` | 3 | 1.8e-5 | 3.8e-6 |
| `d g > g d` | 3 | 6.2e-5 | 9.8e-5 |
| `g g > u ū` | 5 | 2.0e-9 | 7.8e-10 |
| `u ū > g g` | 3 | 7.2e-8 | 3.9e-8 |
| `u u > u u` | 2 | 2.1e-6 | 2.6e-6 |

The worst point is the closest one, `s_kl/ŝ` = 1.5e-5. The engine's own measured error
covers the difference everywhere, by a factor of 6 or more.

- MadLoop was asked for 1e-10. Ten points needed quadruple precision (code 329), the
  others are stable in double precision (211), with an accuracy of 8e-11 or better.
- Its poles agree with the dipole formula to 5e-10 absolute. The engine's differ from
  MadLoop's by up to 3e-5 (double) and 3e-4 (single), at the same kind of point.
- MadLoop's estimate is made at fixed momenta, so it cannot show what their rounding
  does. Each point was therefore evaluated again turned and boosted: the finite part
  moves by at most 3e-9.
- Cannot see: an error common to both, such as the scheme or the flavour number, which
  `madloop_reference.json` covers at ordinary points; and limits closer than 1.5e-5.
- `madloop_driver.f` can now leave out the single helicities. The reference bank's
  `--check` still passes for `u ū > e+ e- g` and `u g > e+ e- u`; I did not rerun the others.
- MadGraphs must not generate loop output in parallel from one tree: they compile CutTools
  in it at the same time and fail.

```
$ python3 -B validation/madgraph/gen_madloop_near_limit.py --check
validation/oneloop/near_limit_madloop.json: worst difference 0.00 of its bound   (exit 0)
```

2m11s from an empty work area.
