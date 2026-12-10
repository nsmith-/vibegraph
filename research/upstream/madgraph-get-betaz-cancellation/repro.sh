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

"$FC" -O -ffixed-line-length-132 -o "$WORK/small_x_scan" "$HERE/small_x_scan.f" "$WORK/get_betaz.f"
echo "small x: largest rapidity move for 1..8 ulps on ebi(0)"
"$WORK/small_x_scan"
