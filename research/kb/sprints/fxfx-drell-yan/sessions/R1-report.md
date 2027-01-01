---
type: Session Report
title: "R1 report: aMC@NLO's FKS subtraction, banked point by point"
description: "What the banked FKS points and sector tables hold, how they were made and checked, what comparing sessions must know, and what xi_min > 0 does under a jet cut."
status: draft
tags: [nlo, fks, subtraction, oracle, madgraph, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: bank, resource: "https://github.com/nsmith-/vibegraph/commit/b3d4b1290cae244726d8ec8f25937d85ce326887", title: "Patch, generator and banked reference"}
  - {id: tol, resource: "https://github.com/nsmith-/vibegraph/commit/cbc2d5dc7ed94053cc55fd463453d38b05c552b6", title: "Tolerances of --check"}
  - {id: mg5, resource: "https://github.com/mg5amcnlo/mg5amcnlo/commit/b7687064", title: "MadGraph5_aMC@NLO 3.7.1, the pinned tree"}
---
> **Corrected on 2026-12-31**, in the last section: the files at `b3d4b12` held wrong
> `born.poles` in 158 points and a wrong event `sigma` in 5, and could not be read by a
> strict JSON parser. Use the current ones. The sizes and counts before that section
> are those of the first version.

No Rust was written, so the Rust gate was not run. All four variants of the brief
are banked, and `--check` reproduces them from an empty work area.

| file | what it is |
|---|---|
| `validation/nlo/fks/points.json` (803 kB) | 319 points in 4 variants; every field is documented under `records`, the traps under `notes` |
| `validation/nlo/fks/sectors.json` (21 kB) | the sectors of all 16 subprocess directories: `ij`, real legs, denominator pairs, symmetry factor, flavour copies |
| `validation/madgraph/patches/fks-point-dump.patch` | the hook |
| `validation/madgraph/gen_fks_points.sh`, `fks_points.py` | the generator; its converter, checks and comparison |
| `validation/madgraph/nlo_process.sh` | PDF staging and generation, moved out of `gen_nlo_sigma.sh` and shared |
| `validation/madgraph/scripts/nlo_pp_to_llj.mg5` | `p p > e+ e- j [QCD]` |

`pixi.toml` has a task `generate-fks-points`, and `research/refs/README.md` a table
with the four FKS papers.

# What each variant holds

13 TeV, `60 < m(e+e−) < 120 GeV`, anti-kT `R = 0.4`, `loop_sm` (four massless
flavours; massive b and t loops are in the virtual), PDF set
`NNPDF23_lo_as_0130_qed` (LHAPDF 247000).

| variant | process, `ptj` | `Q_ES, μ_R, μ_F` | directories | points per sector |
|---|---|---|---|---|
| `ll` | `p p > e+ e-` | 91.188 all | `uux`; `dxd` | 8; 2 |
| `llj` | `p p > e+ e- j`, 20 | 91.188 all | `uux`, `ug`; `dxd`, `gdx` | 8; 2 |
| `llj_scales` | the same, 20 | 120, 70, 45 | `uux`, `ug` | 3 |
| `llj_ptj100` | the same, 100 | 91.188 all | `uux`, `ug` | 4 |

- A sector that repeats another of its directory with other light flavours
  (`u d̄` against `u c̄`) has 2 points everywhere.
- Every directory holds weights of types 1–6 and 14. Type 15, the virtual's
  approximant, does not occur in a first iteration and is not banked.
- Each point has the coefficients without densities and the weight in pb.
- Points are kept in which only the event or only the Born passes the cuts.
  `census` counts all four cases over the whole run, per sector.

# `ξ_min > 0`

It needs no high `ptj`. Counts are over every dumped point.

| run | initial-`j` points | with `ξ_min > 0` | banked |
|---|---|---|---|
| `llj`, `uux` / `ug` | 982 / 1737 | 63 / 124 | 8 / 14 |
| `llj_ptj100`, `uux` / `ug` | 521 / 929 | 29 / 67 | 8 / 14 |

- S1's formula `ξ_min = 1 − τ̄/τ_low` holds on all 283, to 2e-13, with
  `τ_low = (60 + ptj)²/S`.
- There the soft and soft-collinear configurations do not exist, and the Born
  failed its cuts in all 283. The only weight is the real. The collinear momenta
  exist and are banked, but carry no weight.
- `ξ_min = 0` whenever `j` is in the final state.

This settles S1's open question 4. It never occurs in `ll`, where no point fails a
cut on one side only.

# Gate

| command | result |
|---|---|
| `gen_fks_points.sh --check`, empty work area | passes; 5 min 48 s, of which about 4 min generate the two processes and build the loop libraries |
| `gen_fks_points.sh --check`, processes generated | passes; 55 s: builds and runs all four variants |
| `python3 scripts/kb.py lint` | 0 errors, 11 warnings, all there before |
| `VG_NLO_SEEDS=101 gen_nlo_sigma.sh run dy13_m60_120_mu_mz` | LO 1455.81 ± 0.43 pb (banked mean 1455.83), NLO 1651.51 ± 0.73 pb (1652.04); 7 min 45 s |

The last line of a passing check:

    points.json: 46967 numbers compared, worst relative difference 0.0e+00

Zero is what the same compiler and flags give. The empty-area run preceded the
tolerance change and a renamed field; the 55 s run is of the final files. Both used
a conda gfortran, not the pixi environment (`pixi` is absent here), so **the pixi
task itself was not run**.

# Oracles

| check | against | cannot see |
|---|---|---|
| S1's formulae, coded in Python, on 6933 dumped points of all variants | maps, `S_ij`, soft and collinear limits, integrated terms, weights of types 1, 4, 5, 6; worst 5e-11 (the soft limit, a sum of cancelling eikonals), the rest below 1e-11 | the gluon-mother collinear matrix element and the virtual, which S1 checked on its own points and I did not repeat here; anything the hook and the integrator share, such as the matrix elements |
| the prefactors, same points | `f_n`, `f`, `f_deg`; worst 5e-16 | `f_S`, which sets the normalisation of the others |
| hook on against off, 4 iterations, 3 directories | `results.dat`, the integration grids and the sector grid are byte-identical | an error in what is printed |
| the converter: legs, pairs, symmetry, momentum sums, soft momenta equal to the Born's, frame, `p(sector)` | `fks_info.inc` and kinematics | `S` and `σ̂` |
| `--check` | the committed files | an error present when they were written |

The Python comparison was a scratch script and is not in the repository: K1 and K2
are its replacement.

**Mutations,** each applied to a copy of the `uux` dump or table and each caught:

| mutation | caught by |
|---|---|
| `σ̂` × (1 + 1e-8) | `--check`, collinear and soft |
| event `σ̂` × (1 + 1e-6) | `--check` |
| virtual × (1 + 1e-4) | `--check` |
| a soft momentum moved by 1e-6 | momentum sum |
| sign of the boost | frame |
| `p` replaced by `1/p` | `p(sector)` |
| symmetry factor set to 1 | sector table |
| a denominator pair dropped | sector table |
| `j` exchanged in the generated list | sector table |

**Tolerances** were sized by a second build with `-O3 -march=native -ffast-math`:
the event's matrix element moves by up to 8e-10 (allowed 1e-7), the virtual by 2e-9
(1e-6), everything else by 7e-12 or less (1e-9). A first attempt set the flags
where they had no effect and proved nothing; the numbers here are from the
second. No other compiler or platform was tried.

# For downstream sessions

- **`σ̂` has no flux.** `1/(2ŝ)` is in the Jacobian: for an initial `j`,
  `J_event/J_soft = 1/(1−ξ)` to 2e-13.
- **`probability` is `p(sector)`.** Its inverse is in every Jacobian of `kin`, so in
  `f` and `f_deg`, and not in `f_n`.
- **`enhance` is separate.** `f` and `f_deg` are stored without the multichannel
  factor, `f_n` with it. The integrator applies it to the counterterms only if the
  Born passes, and to the real only if the event does.
- **One `g` per point.** `sigma`, `links` and `me2` use `born.g`; the weights have
  `g^power` divided out.
- **Frame.** Momenta are in the frame where the Born's incoming partons have equal
  energies. For an initial `j` that is not the event's centre of mass.
- **Scales.** `c_1` of the integrated weight holds no scale logarithm; they are all
  in `c_R` and `c_F`. Only `llj_scales` can tell.
- **Missing records.** `links` is empty when `i` is a quark. The soft momenta are
  not stored, being the Born's with a zero for `i`.
- **Symmetry.** The stored factor already covers `g g` in the final state (2, with
  the ½ of identical gluons inside `σ̂`).
- **Precision.** Numbers have 14 digits. Take `ξ` and `y` from their fields, not
  from the momenta, near a limit.

# Deviations

- The file is 803 kB, more than the "few hundred" asked. The momenta and weights
  are most of it; fewer points per sector would be the way to shrink it.
- The hook differs from the text in S1's report. It also dumps points where only
  the event passes, without which `ξ_min > 0` is never seen; it prints the
  prefactors before the multichannel factor, that factor, and the symmetry
  factors.
- `gen_nlo_sigma.sh` was refactored to share two functions rather than copy them.

# Errors in S1's report

- Section 9 calls the first real of `POINT` `1/p(sector)`. It is `p(sector)`.

# Found

- `gen_nlo_sigma.sh` runs the pinned checkout itself, and one run left a file
  `vendor/StdHEP/fail` in the submodule. I removed it. Running on a copy, as the
  generators with a patch do, would avoid it.
- `mes_p1d_tree` names every patched copy `mg5amcnlo-p1d`, whatever the patch.

# Addendum, 2026-12-31: massless-loop variants, and two errors in the first files

## `llj_nobt` and `llj_nobt_scales`

Generated as `p p > e+ e- j / b t [QCD]`, with the cards of `llj` and of
`llj_scales`: `uux` and `ug`, 3 points per sector, 102 points. `heavy_loops_in_virtual`
in each variant says which virtual it holds: **false for these two, true for the other
four**. `points.json` is now 1060 kB (421 points), `sectors.json` 39 kB.

**The random sequence is the same,** so `llj` and `llj_nobt` can be compared line by
line. Over every dumped point (458 thousand lines, both scale choices), the
finite part of the virtual (type 14, `c_1`) is the only thing `/ b t` changes. Every other
number is identical to the last digit:

- the sector tables, after removing the `_no_bt` that MadGraph appends to the
  directory names;
- `c_R` and `c_F` of every weight, zero for type 14 in both;
- the integrated terms (type 3), which have `N_f = 4` in both;
- the poles, and the renormalisation: b and t are decoupled in `loop_sm`.

The heavy loops are not small everywhere: they move the virtual by up to 4 (`uux`) and
40 (`ug`) in units of `(α_s/2π) B`, and by less than 2 below `√ŝ = 150 GeV`.

**Comparing the virtual.** No helicity is drawn at random here, so the helicity-summed
virtual is `c_1 g^power / f_n` of the type-14 weight, normalised as `born.me2`. Between
`Q_ES = 91.188` and 120 it moves as the banked poles and four-flavour `β0` say,

    V(Q') = V(Q) + (α_s/2π) B [(c_−1 + β0) L + c_−2 L²/2],   L = ln(Q'²/Q²),   β0 = 25/6

to 2e-11. Without `β0` it misses by order one, with `N_f = 5` by up to 0.35 of the
virtual. This fixes the scale convention from aMC@NLO's side; it cannot see a constant. The converter
now enforces it for both pairs of variants.

## Errors in the files at `b3d4b12`

Both came from the hook reading the generated code's current sector.

| field | wrong in | why | now |
|---|---|---|---|
| `born.poles` | 158 of 319 points, all in sectors whose `i` is not a gluon; 24 of them `-Infinity`, which is not valid JSON | `getpoles` takes the flavours of the legs from the sector, and was called in the real's sector instead of the n-body one | evaluated in the n-body sector; the double pole is checked to be `−ΣC` |
| `sigma` of the event, and `links` | 5 points: `llj/ug` 692 and 1312, `llj_ptj100/ug` 116 and 435, `llj_ptj100/uux` 106; only the Born passes there | the integrator had left the code in the n-body sector | the hook selects the picked sector and prints it with each `sigma`; the converter compares |

- No weight, prefactor, momentum or `S` was affected, nor any cross section. Apart from these
  fields the four first variants are unchanged.
- The oracle table above missed both. The poles were never compared with anything,
  and the event's `sigma` was tested only through its weight, which does not exist
  where the event fails the cuts.
- Undoing either fix in the hook makes the generator fail.
- **For readers of the file:** the 24 `-Infinity` were the single pole, `born.poles[1]`,
  at points of the `q q̄ → e− e+ g` directories. The number exists and is now there. Nothing is `null`
  and no key was renamed, so a reader can drop any substitution. The only new key is
  `heavy_loops_in_virtual`.
- The writer refuses a non-finite number, and so does `--check`, in the dump and in the
  committed file. Before, `--check` passed a file holding `-Infinity`: its relative
  difference is NaN, which is never larger than a tolerance.
- The hook printed in S1's report calls `getpoles` in the same wrong way.

## Gate

| command | result |
|---|---|
| `gen_fks_points.sh --check`, processes generated | passes: 61934 numbers, difference 0.0 |
| the same from an empty work area, `FFLAGS="-O3 -march=native -ffast-math"` | passes; worst difference 8e-10, a real matrix element |
| hook on against off, both `llj_nobt` directories, 4 iterations | results and grids byte-identical |
| S1's formulae on the new dumps of all six variants | worst 5e-11, as before |
| `python3 scripts/kb.py lint` | 0 errors |

The pixi task was still not run.

# Addendum, 2027-01-01: the sectors of `p p > e+ e- j j`

`validation/nlo/fks/sectors_two_jets.json` (104 kB) holds the Borns and FKS sectors of
every directory of the process of `validation/nlo/fxfx/dy4f_2j.mg5`. It is a file of its own
because K1's test runs over every process in `sectors.json`. `processes.lljj` has that
file's layout, so the same test can read it. Each row also has the colour types, the
sector used for the n-body terms, the number of its real matrix element and that
element's average; `borns.lljj` has the flavour copies and averages of the Borns.

| count | ordered beams | unordered |
|---|---|---|
| directories | 46 | |
| Born subprocesses | 116 | 64 |
| real subprocesses | 180 | 96 |
| FKS sectors, as MadGraph lumps them | 364 | |
| FKS sectors, each flavour copy counted | 944 | |

R6's 46, and its 116 with both beam orders, are confirmed. Its 28 classes also join
flavours. Of the 364 sectors, 176 have a gluon `i` and 244 an initial `j`.

**aMC@NLO counts nothing twice and leaves nothing out.**

- An independent enumeration from flavour conservation and the QCD splittings (a scratch
  Python script) gives the same 116 Borns, 180 reals and 944 (real, `i`, `j`, Born), each
  exactly once. It gives 24, 116 and 264 for one jet, also as generated.
- For each of the 180 reals, the symmetry factors of its sectors, summed over all
  directories, equal the number of pairs in the denominator of `S_ij`, and that list is the
  same in every directory. So the partition adds up to one.
- The generator itself requires: the flavours in the parton luminosities to be those of the
  event record, and the densities to be those of the named partons; every average to be
  spins × colours × identical particles; and all copies in a sector to have the same
  pattern of identical particles.

This says nothing about vibegraph's enumeration, which was not run. It also cannot see a
wrong matrix element, density or cut.

| command | result |
|---|---|
| MadGraph, `output` only | 22 min 7 s, 155 MB |
| `gen_fks_sectors.sh --check`, on that directory | as generated; reading takes seconds |
| four alterations (a density, a real's average, a symmetry factor, a repeated sector) | each fails `--check` |

The process was generated once, so `--check` has compared two readings of one directory,
not two generations. `VG_FKS_LLJJ` points the script at an existing directory. The pixi task
`generate-fks-sectors` was not run.
