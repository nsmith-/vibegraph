---
severity: medium
rank: unranked  # placed by the user against the drafts already ranked
severity_reason: "Silently wrong |M|² (up to 0.1% low, point-dependent) from an opt-in MadGraph7 output mode, well above the 1e-14 agreement of every other output; no warning, and the C++ path of the same option is correct."
---

# Draft: GitHub issue for MadGraphTeam/MadGraph7

For the user to review before posting. The full evidence is in
[`README.md`](README.md).

---

**Title:** `standalone_fortran --hel_recycling=True` underestimates |M|² for `u u~ > c c~ e+ e- mu+ mu- QCD=0` by 1e-4 to 1e-3

**Affected version:** `main` at `6d9720fc81` (2026-12-08). No other commit was tested.

### Summary

For `u u~ > c c~ e+ e- mu+ mu- QCD=0` in the `sm` model, the recycled Fortran
standalone output (`output standalone_fortran DIR --hel_recycling=True`) returns a
matrix element that is **0.010% to 0.097% low**. The error is always negative and its
size depends on the phase-space point. At the same points, the default (unrecycled)
Fortran output and the C++ `output standalone` (recycled by default) agree with each
other to rounding.

Nine other processes checked the same way show no disagreement. They are listed under
"Processes that agree".

### How to reproduce

```text
import model sm
generate u u~ > c c~ e+ e- mu+ mu- QCD=0
output standalone_fortran uux_f
```

```text
import model sm
generate u u~ > c c~ e+ e- mu+ mu- QCD=0
output standalone_fortran uux_f_hr --hel_recycling=True
```

Then, in each output:

```bash
cd SubProcesses/P1_uux_ccxepemmupmum && make check && ./check 500
```

`check` takes √s as its first argument and evaluates the matrix element at its
built-in RAMBO point for that energy. That point is the same in both outputs, and
in the C++ output's `./check_sa.exe 500` (built with `make FPTYPE=d`).

### Observed

| √s [GeV] | default Fortran | `--hel_recycling=True` Fortran | C++ `output standalone` (`FPTYPE=d`) | recycled / default − 1 |
|--:|--:|--:|--:|--:|
| 300 | 3.8404244300896932E-18 | 3.8400304740644221E-18 | 3.8404244300896671E-18 | −1.03e-4 |
| 500 | 5.4827423867966021E-19 | 5.4790475547998510E-19 | 5.4827423867964866E-19 | −6.74e-4 |
| 1000 | 2.3950146861899672E-22 | 2.3926930328084294E-22 | 2.3950146861899324E-22 | −9.69e-4 |
| 3000 | 4.0609768315462420E-26 | 4.0603798290220775E-26 | 4.0609768315461312E-26 | −1.47e-4 |

The C++ output agrees with the default Fortran to ≤ 2.7e-14 at every energy. (Built
with its default `FPTYPE=v`, it differs from double by about 1e-7, which is expected and
unrelated.)

### Expected

The recycled output should agree with the unrecycled one to rounding, as it does
for every other process below and as the C++ recycled output does for this one.

### Environment

- MadGraph7 `main` at `6d9720fc81` (2026-12-08), default param card
- gfortran / g++ 13.3.0, Python 3.13, Linux x86-64

### Where to look

These are hypotheses, not diagnoses:

- A deficit that is always negative and varies with the point fits a dropped term
  better than a mis-signed or mis-scaled one. One candidate is an amplitude or
  helicity row that `hel_warmup` classifies as zero (`Amplitude/ZEROAMP`,
  `HEL/ZEROAMP`) because it vanishes at the warm-up points without vanishing in
  general.
- The process has Z/γ* on several lines, so some of its amplitudes vanish at
  special points.
- The C++ recycled path filters on its own and gets the right answer. Comparing the
  rows and amplitudes each path keeps should locate the dropped term.

### Processes that agree

On all of these, recycled and default Fortran agree to ≤ 2e-16, and the C++ output
to ≤ 2e-14, at √s = 500 GeV:

- `e+ e- > mu+ mu-`
- `e+ e- > w+ w-`
- `u u~ > u u~`
- `g g > g g`
- `g g > t t~`
- `e+ e- > mu+ mu- a`
- `e+ e- > mu+ mu- ta+ ta- QCD=0`
- `u d > e+ e- u d QCD=0`
- `g g > t t~ g g`
