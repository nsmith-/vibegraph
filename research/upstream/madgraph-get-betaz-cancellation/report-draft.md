---
severity: low
rank: unranked  # for the user to place against the drafts already ranked
severity_reason: "The boost written into each hadron-collider event is off by up to about 6e-6 in rapidity and depends on the host's last-ulp arithmetic, so event files do not reproduce between machines beyond the ninth digit; no cross section or physics distribution moves measurably."
---

# Draft: GitHub issue for mg5amcnlo/mg5amcnlo

For the user to review before posting. The full evidence is in
[`README.md`](README.md).

---

**Title:** `get_betaz` loses ~8 digits: its denominator cancels two ~1e7 GeV² products to the proton mass squared

**Affected versions:** 3.5.17 (LTS) yes, and 3.8.1 yes. Both were tested.

### Summary

`write_leshouche` (`Template/LO/SubProcesses/unwgt.f`) boosts each event from
the partonic centre-of-mass frame to the lab with `get_betaz(ebi, ebo)`. For a
proton beam both four-vectors are given the beam mass (`m1 = 0.938`,
`genps.f`), so `ebi(3) = sqrt(ebi(0)**2 - m**2)` and
`ebo(3) = sqrt(ebeam**2 - m**2)`. The routine's denominator,

```fortran
      denom = pin(0)*pout(0) - pin(3)*pout(3)
```

is then about `m²(E² + F² − m²)/(2·E·F)`, of order `m²`, from two products of
order `E·F ≈ 1e7` GeV² at the LHC. One rounding in either product moves the
boost by about `1e-9` relative, more at large rapidity. The guard
`denom/control > 1d-12` does not trigger, because the ratio is about `1e-8`.

Measured over `(x1, x2)` in `[1e-3, 0.9]`, the written boost's rapidity is off by
`4e-9` at the median and up to `6e-6`. A one-ulp change in `ebi(0)` moves it by
the same amount. At smaller `x` it is worse: at `x1` from 1e-6 to 1e-5 (`x2` = 0.31), a change of one to eight ulps in `ebi(0)` moves the rapidity by up to `2e-3`. So two machines whose `exp` or `log` differ in the last ulp
upstream of it write longitudinal momenta that differ from the sixth to the
ninth significant digit. We saw exactly this in a `p p > e+ e- j` run replayed
with the same cards and seed on x86-64 Linux, against macOS arm64. It produced
the same events in the same order, with each event's particles moved by one
z-boost of up to `5.7e-6` in rapidity.

Nothing physical changes at this size. The cost is that event files don't
reproduce between hosts, and a check that compares printed momenta has to
allow for a boost.

### How to reproduce

The script below takes `get_betaz` verbatim from a MadGraph tree, compiles it
with MadEvent's flags, and drives it with the `(ebi, ebo)` that `write_leshouche`
builds for 6500 GeV proton beams on a grid of `(x1, x2)`. It compares the
result with the intended boost to 60 digits, and with the boost after
`ebi(0)` is moved by one ulp. It also measures the fix proposed below.

```
MG=/path/to/MG5_aMC FC=gfortran ./repro.sh /tmp/betaz
```

Output, identical on 3.5.17, 3.7.1 and 3.8.1:

```
points: 40000 (x1, x2 on a log grid in [1e-3, 0.9]; proton beams of 6500 GeV)
get_betaz's own error, in the boost's rapidity:      50% 4.3e-09  90% 1.0e-07  99% 1.0e-06  max 6.0e-06
  largest at x1 = 0.001035, x2 = 0.5972 (boost rapidity +3.179)
its response to ebi(0) one ulp higher, in rapidity:  50% 3.3e-09  90% 8.6e-08  99% 1.2e-06  max 7.9e-06
proposed_betaz's error, in the boost's rapidity:    50% 1.9e-16  90% 3.1e-15  99% 1.9e-14  max 6.3e-14
its response to ebi(0) one ulp higher, in rapidity:  50% 2.3e-16  90% 3.2e-15  99% 2.3e-14  max 9.4e-14
expected for a well-conditioned boost: both about 1e-16 (one ulp of the rapidity)
```

<details>
<summary><code>repro.sh</code></summary>

```bash
#!/usr/bin/env bash
# MadEvent's centre-of-mass-to-lab boost, get_betaz (Template/LO/SubProcesses/
# unwgt.f), computes its denominator as
#     denom = pin(0)*pout(0) - pin(3)*pout(3)
# with pin the beam's four-momentum in the partonic centre-of-mass frame and
# pout the beam in the lab. write_leshouche gives both the beam particle's mass
# (0.938 for a proton, genps.f), so pin(3) = sqrt(pin(0)**2 - m**2) and the two
# products, each about E*E_beam ~ 1e7 GeV**2 at the LHC, cancel to about m**2.
# One rounding in either product moves beta by ~1e-9 relative, and the event's
# boost rapidity by ~1e-9 to ~1e-5.
#
# This script takes get_betaz verbatim from a MadGraph checkout, compiles it
# with MadEvent's default flags (-O, fixed-form lines of 132), drives it with
# the (ebi, ebo) write_leshouche builds for proton beams over a grid of
# (x1, x2), and compares the result with the boost it is asked for: the
# energies as given and the momenta they imply at m = 0.938 exactly, in 60-digit
# decimal arithmetic. It also moves ebi(0) by one ulp, the
# size of a last-digit difference between two hosts' exp or log upstream of it
# (x1 = sqrt(tau)*exp(eta), genps.f), and reports how far that moves the boost.
# The same two measurements are made on a rationalised form of the same
# boost (proposed_betaz.f), which avoids the cancellation.
#
# Usage:
#   MG=/path/to/MG5_aMC FC=gfortran PYTHON=python3 ./repro.sh [workdir]
set -euo pipefail

MG="${MG:?set MG to a MadGraph5_aMC@NLO checkout}"
FC="${FC:-gfortran}"
PYTHON="${PYTHON:-python3}"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WORK="$(mkdir -p "${1:-./work}" && cd "${1:-./work}" && pwd)"
UNWGT="$MG/Template/LO/SubProcesses/unwgt.f"

# get_betaz, verbatim: from its first line to the first `end` after it.
sed -n '/double precision function get_betaz/,/^ *end *$/p' "$UNWGT" > "$WORK/get_betaz.f"
grep -q "denom = pin(0)\*pout(0) - pin(3)\*pout(3)" "$WORK/get_betaz.f" ||
  { echo "get_betaz in $UNWGT does not have the expected denominator" >&2; exit 1; }

cat > "$WORK/driver.f" <<'FORTRAN'
      program driver
c     write_leshouche's inputs to get_betaz for a proton beam 1 and a
c     massless parton (unwgt.f, beam_mass = m1 = 0.938 from genps.f), over a
c     log grid of (x1, x2) in [1e-3, 0.9]: p(0,1) = sqrt(x1 x2 s)/2 is the
c     parton's energy in the partonic centre-of-mass frame.
      implicit none
      double precision get_betaz, proposed_betaz
      double precision ebeam, m, x1, x2, p01, beta, beta1, fix, fix1
      double precision ebi(0:3), ebo(0:3), ebi1(0:3)
      integer i, j, n
      parameter (n = 200)
      ebeam = 6500d0
      m = 0.938d0
      do i = 0, n - 1
        do j = 0, n - 1
          x1 = 1d-3 * (0.9d0 / 1d-3) ** (dble(i) / (n - 1))
          x2 = 1d-3 * (0.9d0 / 1d-3) ** (dble(j) / (n - 1))
          p01 = dsqrt(x1 * x2 * 4d0 * ebeam**2) / 2d0
          ebi(0) = p01 / x1
          ebi(1) = 0d0
          ebi(2) = 0d0
          ebi(3) = dsqrt(ebi(0)**2 - m**2)
          ebo(0) = ebeam
          ebo(1) = 0d0
          ebo(2) = 0d0
          ebo(3) = dsqrt(ebo(0)**2 - m**2)
          beta = get_betaz(ebi, ebo)
c         The same, with ebi(0) one ulp higher.
          ebi1(0) = nearest(ebi(0), 1d0)
          ebi1(1) = 0d0
          ebi1(2) = 0d0
          ebi1(3) = dsqrt(ebi1(0)**2 - m**2)
          beta1 = get_betaz(ebi1, ebo)
          fix = proposed_betaz(ebi, ebo)
          fix1 = proposed_betaz(ebi1, ebo)
          write (*, '(10es26.17e3)') x1, x2, ebi(0), ebi(3), ebo(0),
     &      ebo(3), beta, beta1, fix, fix1
        enddo
      enddo
      end
FORTRAN

"$FC" -O -ffixed-line-length-132 -o "$WORK/driver" "$WORK/driver.f" "$WORK/get_betaz.f" \
  "$HERE/proposed_betaz.f"
"$WORK/driver" > "$WORK/boosts.txt"
"$PYTHON" -I "$HERE/compare.py" "$WORK/boosts.txt"
```

</details>

<details>
<summary><code>compare.py</code></summary>

```python
"""Measure get_betaz's error, and its response to a one-ulp change in its input.

Each input line is x1 x2 ebi(0) ebi(3) ebo(0) ebo(3) beta beta1 fix fix1,
printed to 17 significant digits, which round-trips every double exactly:
beta is get_betaz on (ebi, ebo), beta1 the same with ebi(0) one ulp higher, and
fix, fix1 the same two for proposed_betaz. The boost's rapidity is
atanh(beta)."""
import sys
from decimal import Decimal, getcontext

getcontext().prec = 60


# The beam mass write_leshouche gives both beams: the double nearest 0.938.
M = Decimal(0.938)


def exact(e0, e3, o0, o3):
    """The boost get_betaz is asked for, to 60 digits: the beam's energy in
    either frame as the driver computed it (ebi(0), ebo(0)), and the momentum
    each energy implies at mass M, not the rounded ebi(3) and ebo(3)."""
    e0, o0 = Decimal(float(e0)), Decimal(float(o0))
    p, q = (e0 * e0 - M * M).sqrt(), (o0 * o0 - M * M).sqrt()
    return (p * o0 - q * e0) / (e0 * o0 - p * q)


def atanh(b):
    return (((1 + b) / (1 - b)).ln()) / 2


def quantiles(v):
    v = sorted(v)
    q = lambda p: v[min(len(v) - 1, int(p * (len(v) - 1)))]
    return "50% {:.1e}  90% {:.1e}  99% {:.1e}  max {:.1e}".format(q(.5), q(.9), q(.99), v[-1])


error, response, fix_error, fix_response = [], [], [], []
worst = (0.0, None)
for line in open(sys.argv[1]):
    f = line.split()
    x1, x2 = float(f[0]), float(f[1])
    y_exact = atanh(exact(*f[2:6]))
    y = atanh(Decimal(float(f[6])))
    y1 = atanh(Decimal(float(f[7])))
    d = abs(float(y - y_exact))
    error.append(d)
    response.append(abs(float(y1 - y)))
    yf = atanh(Decimal(float(f[8])))
    fix_error.append(abs(float(yf - y_exact)))
    fix_response.append(abs(float(atanh(Decimal(float(f[9]))) - yf)))
    if d > worst[0]:
        worst = (d, (x1, x2, float(y_exact)))

print(f"points: {len(error)} (x1, x2 on a log grid in [1e-3, 0.9]; proton beams of 6500 GeV)")
print(f"get_betaz's own error, in the boost's rapidity:      {quantiles(error)}")
x1, x2, y = worst[1]
print(f"  largest at x1 = {x1:.4g}, x2 = {x2:.4g} (boost rapidity {y:+.3f})")
print(f"its response to ebi(0) one ulp higher, in rapidity:  {quantiles(response)}")
print(f"proposed_betaz's error, in the boost's rapidity:    {quantiles(fix_error)}")
print(f"its response to ebi(0) one ulp higher, in rapidity:  {quantiles(fix_response)}")
print("expected for a well-conditioned boost: both about 1e-16 (one ulp of the rapidity)")
```

</details>

<details>
<summary><code>proposed_betaz.f</code></summary>

```fortran
      double precision function proposed_betaz(pin, pout)
c     The z-boost taking pin to pout, both along the beam axis with one mass m:
c     get_betaz's main branch, (pin(3)*pout(0) - pout(3)*pin(0)) / (pin(0)*pout(0)
c     - pin(3)*pout(3)), rationalised. With E = pin(0), p = pin(3), F = pout(0),
c     q = pout(3) and p**2 = E**2 - m**2, q**2 = F**2 - m**2:
c       E*F - p*q = m**2 (E**2 + F**2 - m**2) / (E*F + p*q)
c       p*F - q*E = m**2 (E**2 - F**2)        / (p*F + q*E)
c     so the m**2 in front cancels and neither difference is formed. m**2 is
c     needed only beside E**2 + F**2, where its own rounding does not matter.
c     At m = 0 this is get_betaz's massless branch, (E**2 - F**2)/(E**2 + F**2).
      implicit none
      double precision pin(0:3), pout(0:3)
      double precision m2
      m2 = (pin(0) - pin(3)) * (pin(0) + pin(3))
      proposed_betaz = (pin(0)**2 - pout(0)**2)
     &     * (pin(0)*pout(0) + pin(3)*pout(3))
     &     / ((pin(3)*pout(0) + pout(3)*pin(0))
     &        * (pin(0)**2 + pout(0)**2 - m2))
      return
      end
```

</details>

### Proposed fix

The difference can't be repaired inside `get_betaz` by first forming `m²` from
its arguments: `ebi(0)**2 - ebi(3)**2` has already lost the same digits. Both
differences can be rationalised away instead. With `E = pin(0)`, `p = pin(3)`,
`F = pout(0)`, `q = pout(3)` and one mass `m` on both:

- `E·F − p·q = m²(E² + F² − m²) / (E·F + p·q)`
- `p·F − q·E = m²(E² − F²) / (p·F + q·E)`

so

```
beta = (E² − F²)(E·F + p·q) / ((p·F + q·E)(E² + F² − m²))
```

`m²` survives only beside `E² + F²`, where an error of `1e-9` in `m²` is
negligible. At `m = 0` this is the routine's existing massless branch,
`(E² − F²)/(E² + F²)`. `proposed_betaz.f` above implements it, with `m²` taken
as `(pin(0) − pin(3))(pin(0) + pin(3))`. Across the same grid it is right to
`2e-16` at the median and `6e-14` at most, and a one-ulp input change moves it
by as little. Passing `beam_mass` in from `write_leshouche` would be cleaner
still. The written events would change at the `1e-9` level, once.

### Environment

macOS 15.8.3 arm64, gfortran 14.3.0 (conda-forge), Python 3. The routine is
host-independent arithmetic, so the reproducer's numbers should not depend on
the machine.
