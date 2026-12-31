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
---
Brief: [R3](R3.md). No Rust.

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
