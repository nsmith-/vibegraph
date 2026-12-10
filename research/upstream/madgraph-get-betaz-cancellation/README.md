# MadEvent: the boost to the lab frame cancels to the proton mass

A MadGraph-only reproducer. It needs a MadGraph5_aMC@NLO source tree, a Fortran
compiler and Python 3, and nothing from vibegraph.

## What it shows

`write_leshouche` boosts every hadron-collider event from the partonic
centre-of-mass frame to the lab with `get_betaz`. The boost's denominator
subtracts two products of about `E·E_beam ≈ 1e7` GeV² from each other, leaving
about `m_p² ≈ 0.9` GeV². So the boost written into each event carries a
rapidity error of up to `6e-6` for `x` between `1e-3` and `0.9`. A one-ulp
change in the boost's input moves the rapidity by as much. At smaller `x` it is worse: at `x1` from 1e-6 to 1e-5 (`x2` = 0.31), a change of one to eight ulps in `ebi(0)` moves the rapidity by up to `2e-3`. So two hosts whose libm differs by one ulp upstream of the
boost write longitudinal momenta that disagree from the ninth digit to the
sixth.

Nothing physical depends on a boost error of `1e-6` in rapidity. What it
breaks is reproducibility of the event record between hosts, and any check that
compares written momenta at the precision they are printed with.

## Status

**Not filed.** The draft is [`report-draft.md`](report-draft.md).

**Present in 3.8.1 and in the 3.5.17 LTS release** (ran, code level: the
reproducer runs each version's own `get_betaz`), and in 3.7.1. The routine is
identical in all three.

## Where

`Template/LO/SubProcesses/unwgt.f` and `genps.f`:

| version | `get_betaz` | calls in `write_leshouche` | `m1 = 0.938d0` (`genps.f`) |
|---|---|---|---|
| 3.7.1 | 145 | 656, 684 | 662 |
| 3.5.17 | 144 | 640, 655 | 659 |
| 3.8.1 | 145 | 657, 685 | 673 |

```fortran
      denom = pin(0)*pout(0) - pin(3)*pout(3)
      if (denom.ne.0d0) then
         control = pin(0)*pout(0) + pin(3)*pout(3)
         if (denom/control.gt.1d-12)then
            get_betaz = (pin(3) * pout(0) - pout(3) * pin(0)) / denom
```

`write_leshouche` builds `pin` as the beam's four-momentum in the partonic
centre-of-mass frame, `ebi(0) = p(0,1)/xbk(1)` with
`ebi(3) = sqrt(ebi(0)**2 - beam_mass**2)`, and `pout` as the beam in the lab,
`(ebeam(1), 0, 0, sqrt(ebeam(1)**2 - beam_mass**2))`. For a proton beam with a
massless parton, `beam_mass` is `m1`, which `genps.f` sets to `0.938`.

## Root cause

- **Verified** (the reproducer): with `E = pin(0)`, `F = pout(0)`,
  `p = sqrt(E² − m²)` and `q = sqrt(F² − m²)`, the denominator is
  `E·F − p·q = m²(E² + F² − m²)/(E·F + p·q)`. That is about `m²` from two terms
  each about `E·F`. At the LHC (`F = 6500` GeV), one rounding in either product
  is `~1e-9` of the result, and dy/dβ amplifies it further at large boosts. The
  guard `denom/control > 1d-12` does not catch it: the ratio is about `1e-8`.
- **Verified:** the cancellation already happened when `ebi(3)` was rounded.
  `ebi(0)² − ebi(3)²` recovers `m²` only to `~1e-9`, so the routine cannot be
  repaired from `pin` and `pout` by forming `m²` first. It has to avoid the
  difference.
- **Verified** (this machine): MadEvent's default flag `-O`
  (`global_flag`, `common_run_interface.py:4453`) emits no fused multiply-add
  in `get_betaz`, with gfortran 14.3.0 on arm64, even with
  `-ffp-contract=fast`. The error is the routine's own, not a compiler's.
- **Inferred:** the host-to-host difference enters through `get_betaz`'s
  input. `x1 = sqrt(tau)*exp(eta)` (`genps.f`, `GENCMS`) and its relatives go
  through `exp` and `log`, which two libms may round one ulp apart. The
  reproducer shows that one ulp in `ebi(0)` moves the rapidity by the same
  amount as the measured cross-host differences (below).

## The test

`repro.sh` extracts `get_betaz` verbatim from `$MG/Template/LO/SubProcesses/unwgt.f`
and compiles it with MadEvent's flags (`-O -ffixed-line-length-132`). It then
drives it with the `(ebi, ebo)` that `write_leshouche` builds for 6500 GeV
proton beams, at every point of a 200 × 200 log grid of `(x1, x2)` in
`[1e-3, 0.9]`. For each point, `compare.py` computes:

1. `get_betaz`'s error, against the intended boost: `E` and `F` as the driver
   computed them, `p` and `q` from them at `m = 0.938` exactly, evaluated to 60
   digits;
2. the boost's response to `ebi(0)` one ulp higher;
3. the same two quantities for `proposed_betaz.f`, a rationalised form of the
   same boost:
   `β = (E² − F²)(E·F + p·q) / ((p·F + q·E)(E² + F² − m²))`, which forms
   neither difference. `m²` enters only beside `E² + F²`, where its own
   rounding is negligible. At `m = 0` it is `get_betaz`'s massless branch.

All errors are in the boost's rapidity, `atanh(β)`.

## Versions tested

| version | `unwgt.f` from | commit |
|---|---|---|
| 3.7.1 | vibegraph's pinned submodule | `b7687064` |
| 3.5.17 (latest LTS release) | the `v3.5.17` tag, via the GitHub contents API | `4492b3e3` |
| 3.8.1 (latest release) | the `v3.8.1` tag, via the GitHub contents API | `a5b17913` |

All three ran on 2026-12-09 on macOS 15.8.3 arm64, with gfortran 14.3.0 and
Python 3 from vibegraph's `madgraph` pixi environment (conda-forge). The script
needs only `Template/LO/SubProcesses/unwgt.f` under `$MG`. From this directory:

```
MG=/path/to/MG5_aMC FC=gfortran ./repro.sh /tmp/betaz
```

On macOS with a conda gfortran, `LIBRARY_PATH="$(xcrun --show-sdk-path)/usr/lib"`
lets it link. It takes about ten seconds.

## Expected against actual

**Expected:** a boost computed in double precision is right to about one ulp of
its rapidity (`~1e-16`), and moves by about that much when its input moves by
one ulp.

**Actual**, identical on 3.7.1, 3.5.17 and 3.8.1:

```
points: 40000 (x1, x2 on a log grid in [1e-3, 0.9]; proton beams of 6500 GeV)
get_betaz's own error, in the boost's rapidity:      50% 4.3e-09  90% 1.0e-07  99% 1.0e-06  max 6.0e-06
  largest at x1 = 0.001035, x2 = 0.5972 (boost rapidity +3.179)
its response to ebi(0) one ulp higher, in rapidity:  50% 3.3e-09  90% 8.6e-08  99% 1.2e-06  max 7.9e-06
proposed_betaz's error, in the boost's rapidity:    50% 1.9e-16  90% 3.1e-15  99% 1.9e-14  max 6.3e-14
its response to ebi(0) one ulp higher, in rapidity:  50% 2.3e-16  90% 3.2e-15  99% 2.3e-14  max 9.4e-14
expected for a well-conditioned boost: both about 1e-16 (one ulp of the rapidity)
```

`get_betaz` is 7 to 8 orders of magnitude above a double's precision, and as
sensitive to its input. The rationalised form is at the double's precision. Its
residual growth at large `|η|` is dy/dβ acting on β's last ulp.

## Seen in a MadEvent run

vibegraph's kT dump oracle replays banked MadEvent runs on another host and
compares the event files. The bank was made on macOS arm64. On x86-64 Linux
(gfortran 14.4.0, LHAPDF 6.5.6, same cards and seed), the `pp_to_llj` run
(`p p > e+ e- j`, 13 TeV, 10 000 events) came out as the same events in the
same order, with these differences:

- Each event's particles all move by one z-boost.
- 5 912 of 10 000 events move. The fitted `|δy|` is 7.0e-9 at the median,
  9.6e-8 at the 90th percentile, 6.5e-7 at the 99th, and 5.7e-6 at most.
- An `e+ e-` run at fixed beams has no boost, and moves only last-digit noise
  (`≤ 4e-12`).

The cross-host distribution matches the one-ulp response above. vibegraph's
replay check now allows each event a z-boost of up to `1e-4` in rapidity
(vibegraph PR #317; [the kT dump oracle](../../kb/validation/kt-cluster-dump-oracle.md)).

A `p p > b b~` run replayed the same way moves its boosts by up to `1.7e-3`
(1.4e-4 at the 99th percentile; the worst event at `x1` ≈ 2e-6, `y` ≈ 6),
past that allowance, so the check excludes that row off the bank host. The
small-`x` scan above makes this consistent with the same cancellation; it was
not tested per event. Its systematics weights also move between hosts, by up to
`6e-6`. MadGraph's `systematics.py` recomputes the dynamic scales from the
printed lab-frame momenta (`lhe_parser.py`, `get_ht_scale`, `get_et_scale`),
so a boost difference reaches those weights. That explains the HT-scale
weights' movement in part, not the ET-scale weights'.

## Files

- `repro.sh`: extracts `get_betaz`, builds the driver, runs it.
- `compare.py`: the exact reference and the summary.
- `proposed_betaz.f`: the rationalised boost, as a candidate fix.
- `small_x_scan.f`: the small-`x` sensitivity scan, run by `repro.sh` after the summary.
- `report-draft.md`: the issue draft.
