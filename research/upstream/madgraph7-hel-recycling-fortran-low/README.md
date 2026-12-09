# MadGraph7: recycled Fortran standalone reads |M|² low on `u u~ > c c~ e+ e- mu+ mu- QCD=0`

A MadGraph7-only reproducer. It needs a MadGraph7 checkout with its Python
requirements, gfortran and g++, and nothing from vibegraph.

## What it shows

The Fortran standalone output with helicity recycling,
`output standalone_fortran DIR --hel_recycling=True`, returns a matrix element
for `u u~ > c c~ e+ e- mu+ mu- QCD=0` (`sm` model) that is **low by 1e-4 to
1e-3**. The comparison is the default, unrecycled Fortran output of the same
process at the same phase-space point. The C++ standalone output, which recycles
helicities by default, agrees with the default Fortran to rounding.

The deficit is always negative and its size varies with the phase-space point.

## Status

**Not filed.** Filing is the user's step. The draft is
[`report-draft.md`](report-draft.md).

**Present in MadGraph7 `main` at `6d9720fc81`** (2026-12-08), which was run. No
other MadGraph7 commit, and no MadGraph5_aMC@NLO release, has been tested.

## The test

`repro.sh` generates three outputs of the process with the default `sm` param
card:

| output | command | role |
|---|---|---|
| `f` | `output standalone_fortran f` | reference |
| `f_hr` | `output standalone_fortran f_hr --hel_recycling=True` | the defect |
| `cpp` | `output standalone cpp` | independent check (C++, recycled by default) |

It builds each one (the C++ in double precision, `FPTYPE=d`; the default
`FPTYPE=v` differs from double by about 1e-7 here) and runs its single-point check program (`./check <sqrts>` for
Fortran, `./check_sa.exe <sqrts>` for C++). Every output evaluates the same built-in
RAMBO point for a given √s and prints the spin- and colour-averaged |M|².

## Versions tested

| software | version |
|---|---|
| MadGraph7 | `main` at [`6d9720fc81`](https://github.com/MadGraphTeam/MadGraph7/commit/6d9720fc810b228e0bab88a923e9b2533acb6f8a) (2026-12-08) |
| gfortran / g++ | 13.3.0 (Ubuntu 24.04) |
| Python | 3.13 |
| OS | Linux x86-64 |

Run on 2026-12-09 with:

```
MG7="python /path/to/MadGraph7/bin/madgraph" ./repro.sh /tmp/mg7-hr
```

Each run first activates a venv with MadGraph7's requirements. The whole script
took 127 s here, almost all of it generating and compiling the three outputs.

## Expected against actual

**Expected:** both relative differences are at rounding level (below about 1e-13).

**Actual** (`repro.sh` output):

```
sqrts  default Fortran          recycled Fortran         C++ standalone           recyc/def-1  C++/def-1
300    3.8404244300896932E-018  3.8400304740644221E-018  3.8404244300896671e-18   -1.03e-04    -6.77e-15
500    5.4827423867966021E-019  5.4790475547998510E-019  5.4827423867964866e-19   -6.74e-04    -2.11e-14
1000   2.3950146861899672E-022  2.3926930328084294E-022  2.3950146861899324e-22   -9.69e-04    -1.45e-14
3000   4.0609768315462420E-026  4.0603798290220775E-026  4.0609768315461312e-26   -1.47e-04    -2.73e-14
expected: both relative differences at rounding level (below ~1e-13)
```

The recycled Fortran is between 1.03e-4 and 9.69e-4 low. The C++ output agrees with
the default Fortran to ≤ 2.7e-14.

## Other processes

The same three-way comparison at √s = 500 GeV found no disagreement on nine other
processes. Recycled and default Fortran agree to ≤ 2e-16, and C++ to ≤ 2e-14:

- `e+ e- > mu+ mu-`
- `e+ e- > w+ w-`
- `u u~ > u u~`
- `g g > g g`
- `g g > t t~`
- `e+ e- > mu+ mu- a`
- `e+ e- > mu+ mu- ta+ ta- QCD=0`
- `u d > e+ e- u d QCD=0`
- `g g > t t~ g g`

These runs used the outputs of vibegraph's SIMD benchmark (see
`research/kb/performance/simd-speedup-vs-madgraph7.md`), not `repro.sh`.

## Root cause

Not diagnosed. These are hypotheses only:

- An always-negative deficit that varies with the point fits a dropped term
  better than a mis-signed or mis-scaled one.
- The recycled Fortran's warm-up driver, `hel_warmup.f`, classifies helicity
  rows and amplitudes as zero (`Amplitude/ZEROAMP`, `HEL/ZEROAMP`) from sampled
  points before the recycled code is baked. An amplitude that is zero at those
  points, but not everywhere, would be dropped. This process has Z/γ* on several
  lines, which gives it amplitudes that vanish at special points.
- The C++ recycled path filters on its own and gets the right answer. Comparing the
  rows and amplitudes each path keeps should locate the dropped term.
