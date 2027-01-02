---
type: Session Report
title: "RA report: MadLoop points for massive loops and for loop-induced amplitudes"
description: "Three banks in quadruple precision: g g > a a, Higgs production through the top loop, and Z or lepton-pair virtuals with and without b and t loops."
status: draft
tags: [nlo, one-loop, madloop, loop-induced, higgs, oracle, report, sprint-massive-loops-higgs-jet]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: photons, resource: "https://github.com/nsmith-/vibegraph/commit/8c1d8391dd68b2262083c0b019b61add8fe37356", title: "Bank MadLoop's g g > a a with and without the top loop"}
  - {id: higgs, resource: "https://github.com/nsmith-/vibegraph/commit/9002041d102b52d5c42c73eff69255da63b4e85e", title: "Bank MadLoop's Higgs amplitudes through the top loop"}
  - {id: heavy, resource: "https://github.com/nsmith-/vibegraph/commit/c3c6d6b6dcd7f716f80d436dd28c0a3b47b9a7c5", title: "Bank MadLoop's virtuals with massive quarks in the loops"}
---
All four items of the brief are banked, on branch `claude/fxfx-S3` (this session may push
only there). No Rust was written, so none of the Rust gate was run.

| File under `validation/oneloop/` | Content | Generator under `validation/madgraph/` |
|---|---|---|
| `madloop_gg_aa.json` | `g g > a a`, five massless flavours, without and with the top; 30 points | `gen_madloop_induced.py`, `madloop_induced_driver.f` |
| `madloop_higgs_top_loop.json` | `g g > h`, `h g`, `h h`, `h g g`; `g u > h u`; `u u~ > h g`; 30 points each | the same |
| `madloop_heavy_loops.json` | the seven processes of item 1, 20 points each, four variants of the loop quarks | `gen_madloop_heavy_loops.py`, on `gen_madloop_poles.py` |

Each file states its conventions. The loop-induced banks hold \|M\|² summed over colour and
helicity, per helicity, and the complex amplitude per helicity and colour structure, which
is a finer oracle than the brief asked for. The third bank holds Born, poles, finite part
and the R2 share, summed and per helicity. No change to the pinned checkout was needed.

# Where the brief was wrong, and what I did otherwise

- **`[noborn=QCD]` cannot be written out as `standalone`.** MadGraph stops with
  "wavefunction_rank has not been computed" and still exits 0. Its own reweighting module
  replaces it by `[sqrvirt=QCD]` for this purpose; the banks are generated with that.
- **One helicity at a time does not go through the helicity filter.** The driver calls
  `SLOOPMATRIXHEL_THRES` with the number of the configuration, with
  `HelicityFilterLevel = 0` so that none is dropped or identified with another.
- **Everything is in quadruple precision**, by a stability threshold double precision cannot
  meet. MadLoop's own estimate in double precision is not safe: at `g g > a a`,
  √s = 450 GeV, p_T = 30 GeV it stated at most 6e-12 for each helicity, and the helicities
  missed the quadruple-precision sum by 2.4e-8.
- **The masses differ between the banks.** The brief gives `m_t = 173.2` for item 3 only.
  Items 2 and 3 use 173.2 (and the same Yukawa mass); item 1 uses the repository's
  parameter card, `m_t = 173`, `m_b = 4.7`, as the earlier banks with heavy loops do.
- **Widths of the top and the Higgs are zero in items 2 and 3.** The card's top width would
  enter the loop propagators, and the Higgs width the triangle of `g g > h h`.
- `g g > h` has no free kinematics on the mass shell, so its 30 points scan `m_H` from 10 GeV
  to 5 TeV. Near the threshold of `h` + jet a few points have p_T below 50 GeV, where 50 GeV
  is not reachable or hides the threshold.
- `g g > h g g` near thresholds means three invariants (√s, `m_gg`, `m_hg`); the points
  bracket `2 m_t` in each.
- In the variant `nf5` (five massless flavours, no top) the axial coupling of the Z to the b
  is left without its partner, so its Z amplitudes are anomalous. It is banked only as the
  subtraction for `massive_t`; do not test a physical prediction on it.

# What the numbers show

- **`g g > h` against the closed form** (item 4): 1.9e-13 at worst over 30 masses on both
  sides of `m_H = 2 m_t`. Both numbers are in the file.
- **`/ b` changes nothing in item 3**: the same diagram counts in all six processes.
- **The heavy loops in the sum**, as a percentage of the Born: largest value over the points.

| Process | b and t beside 4 flavours | t beside 5 flavours |
|---|---|---|
| `u u~ > z g` | 0.99 | 1.2 |
| `d d~ > z g` | 0.77 | 0.95 |
| `g u > z u` | 1.3 | 0.87 |
| `u u~ > e+ e- g` | 1.6 | 5.2 |
| `g u > e+ e- u` | 39 | 12 |
| `u u~ > e+ e- g g` | 1.8 | 3.4 |
| `g g > e+ e- u u~` | 8.4 | 37 |

- **The large entries are real.** In `g u > z u` a gluon exchanged between the quark line and
  the heavy triangle gives an amplitude that grows with s/(\|t\| + m_Z²), which the Born does
  not. Over the 20 points the shift of the leading transverse helicities relative to their own
  Born is at most 1.6 times that variable, which runs from 1 to 63. The two gluon helicities
  have opposite signs, so `g u > z u` summed moves by 1% where one helicity moves by 70% of
  the summed Born. At a fixed lepton direction the cancellation is incomplete. I checked this
  for `g u > z u`; that it also explains the 37% of `g g > e+ e- u u~` is an inference.

# Cost and stability

Seconds on one core of this machine, per point, quadruple precision:

| Process | summed | with every helicity |
|---|---|---|
| `g g > a a` without / with top | 3 / 5 | about twice |
| `g g > h` | 0.04 | about twice |
| `g g > h g`; quark channels | 1.0; 0.08 | about twice |
| `g g > h h` | 0.4 | about twice |
| `g g > h g g` | 33–48 | about twice |
| Z or lepton pair + 1 parton | 0.2–0.4 | 0.5–0.8 |
| lepton pair + 2 partons | 5–15 | 15–33 |

No summed point is flagged unstable. Among single helicities, 64 rows carry code 4xx: 60 in
`g g > h`, whose amplitude vanishes, and four in `g g > a a` at 5 TeV and p_T = 100 GeV, each
2e-10 of the sum with a stated accuracy of 2e-13. With the threshold at 1e-10, which the
earlier banks use, 59 of 60 evaluations of `g g > a a` went to quadruple precision anyway.

# Gate

`pixi` is not installed here; commands were run directly. The reproductions started from an
empty work directory.

```
$ python3 -B validation/madgraph/gen_madloop_poles.py --check poles
validation/nlo/madloop_poles.json: reproduced, worst difference 7.5e-12, 0.06 of its bound
exit 0 53s
$ python3 -B validation/madgraph/gen_madloop_poles.py --check --only u u~ > z g --only u u~ > e+ e- g reference
validation/oneloop/madloop_reference.json: reproduced, worst difference 2.5e-11, 0.37 of its bound
exit 0 14s
$ python3 -B validation/madgraph/gen_madloop_heavy_loops.py --check
validation/oneloop/madloop_heavy_loops.json: reproduced, worst difference 0.0e+00, 0.00 of its bound
exit 0 1375s
$ python3 -B validation/madgraph/gen_madloop_induced.py --check
validation/oneloop/madloop_higgs_top_loop.json: worst difference 0 of its bound
exit 0 2123s
$ python3 scripts/kb.py lint
1763 concepts, 641 backlog items; 0 errors, 12 warnings
```

`gen_madloop_induced.py` covers both loop-induced banks and exits 0 only if both are reproduced; the
line of `madloop_gg_aa.json` is above the excerpt. None of the lint warnings is about this report.

# Oracles

| Test | Compares MadLoop against | Cannot see |
|---|---|---|
| `triangle_closed_form` | the closed form, 30 masses | anything beyond one form factor |
| `massless_closed_form` | the closed form of `g g > a a`, every helicity | the phase; the top's part |
| `colour_structures` | the squared helicity, from the complex flows | a phase common to all flows; a wrong amplitude |
| `helicity_sum`, `poles` | MadLoop's own sum; zero | a consistent error |
| `parity` | the opposite helicity at mirrored momenta | a parity-even error |
| `turned_and_boosted` | the same point in another frame | a Lorentz-invariant error |
| `double_pole`, `single_pole` | the Casimir formula; single poles up to three partons | the finite part |
| `poles_as_without_massive_quarks` | the variant without them | finite parts |
| `up_against_down` | `u u~ > z g` against `d d~ > z g`: massive loops opposite | a common factor; the other five processes |

By hand, not in the generator: `g g > h g` at √s = 130 GeV, p_T = 3 GeV is 1.0653 times the
effective theory with an infinitely heavy top. The square of the `g g > h` form factor is
1.0652.

Mutations, one or more per oracle that can be reached without MadGraph:

| Mutation | Outcome |
|---|---|
| `m_t` = 173.0 in the closed form | caught, `triangle_closed_form`, 1.5e-4 |
| sign of the off-diagonal colour element | caught, `colour_structures`, 6.4e-2 |
| one R2 vertex doubled, `g g > h` and `g g > h g` | caught, `turned_and_boosted`, 0.33 and 3.7e-2 |
| the same in the double-precision source only | **not caught**: that source is not used for the numbers |
| one helicity changed by 1e-6 | caught, `colour_structures` |
| turned momenta larger by 1e-3 | caught, `turned_and_boosted` |
| parity at the same momenta instead of mirrored ones | caught at `g g > h g g`, 347 GeV, 1e-3 |
| light variants swapped | caught, `poles_as_without_massive_quarks` |
| finite part of one variant changed by 1e-6 of the Born | caught, `helicity_sum_finite` |
| the same in the helicities and every frame | caught, `up_against_down` |
| one banked flow changed by 1e-5 | caught by `--check`, 245 and 342 times its bound |

The closed forms of the generators were mutated as well, each caught by its own check: the sign
of one logarithm and the label of one photon's helicity (`massless_closed_form`), `C_A` = 3.001
(`double_pole`), one flavour more in γ_g (`single_pole`).

# For downstream sessions

- `squared_summed` carries no average and no symmetry factor; `average_and_symmetry_factor`
  takes it to MadLoop's own value. The couplings are inside: α_s = 0.118, 1/α and G_F as in the
  file's `parameters`.
- Compare `flows` as ratios within one helicity: the overall phase is that of the HELAS wave
  functions. Gluon polarisations are `VXXXXX` at the given momenta.
- **`g g > h g g` above `2 m_t`: opposite helicities differ at the same point**, by up to 12% of
  the sum. This is the absorptive part, not an error; below the threshold the difference is zero.
- Test the heavy loops per helicity. In the sum most of `g u > z u` cancels.
- Ratios to a helicity whose Born is a tiny share of the sum carry more rounding; the generator
  allows them 1e-7 where it holds the rest to 1e-9.

# Found

- MadLoop's double-precision accuracy estimate can be wrong by a factor of 4000 (see above).
  `madloop_reference.json` accepts double precision below 1e-10; its helicity sums hold to 2e-10,
  so nothing there is known to be wrong, but a disagreement at the 1e-8 level with one of its
  helicity rows should first be repeated in quadruple precision.
- `madloop_heavy_loops.json` is 1.9 MB, the largest file in `validation/oneloop/`.
