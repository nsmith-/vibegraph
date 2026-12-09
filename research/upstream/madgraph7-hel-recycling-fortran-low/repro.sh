#!/usr/bin/env bash
# MadGraph7's recycled Fortran standalone output
#   output standalone_fortran DIR --hel_recycling=True
# returns a |M|^2 that is low by 1e-4 to 1e-3 for
#   u u~ > c c~ e+ e- mu+ mu- QCD=0
# against the default (unrecycled) Fortran output of the same process. The
# C++ standalone output (helicity recycling on by default) agrees with the
# default Fortran; it is generated here as a third opinion, built in double
# precision (FPTYPE=d): the default FPTYPE=v differs from double by ~1e-7.
#
# Usage:
#   MG7=/path/to/MadGraph7/bin/madgraph ./repro.sh [workdir]
#
#   MG7      command that runs a MadGraph7 script file (default: madgraph on PATH)
#   workdir  scratch directory (default: ./work)
#
# Each output's own check program evaluates |M|^2 at its built-in RAMBO point
# for the sqrt(s) given as its first argument; the point is the same in every
# output. Expected: every column agrees to rounding.
set -euo pipefail

MG7="${MG7:-madgraph}"
WORK="$(mkdir -p "${1:-./work}" && cd "${1:-./work}" && pwd)"
PROCESS='u u~ > c c~ e+ e- mu+ mu- QCD=0'
ENERGIES="300 500 1000 3000"

gen() {  # <name> <output command>
  rm -rf "$WORK/$1"
  printf 'import model sm\ngenerate %s\n%s\n' "$PROCESS" "$2" > "$WORK/$1.mg"
  (cd "$WORK" && $MG7 "$1.mg") > "$WORK/$1.log" 2>&1 || {
    tail -30 "$WORK/$1.log"; exit 1; }
  [ -d "$WORK/$1/SubProcesses" ] || { tail -30 "$WORK/$1.log"; exit 1; }
}

gen f        "output standalone_fortran f"
gen f_hr     "output standalone_fortran f_hr --hel_recycling=True"
gen cpp      "output standalone cpp"

for d in f f_hr; do
  P=$(ls -d "$WORK/$d"/SubProcesses/P*/ | head -1)
  (cd "$P" && make check) >> "$WORK/$d.build.log" 2>&1 || {
    tail -30 "$WORK/$d.build.log"; exit 1; }
done
PC=$(ls -d "$WORK/cpp"/SubProcesses/P*/ | head -1)
(cd "$PC" && make -j4 FPTYPE=d) >> "$WORK/cpp.build.log" 2>&1 || {
  tail -30 "$WORK/cpp.build.log"; exit 1; }

me() {  # <dir> <sqrts>: the "Matrix element =" line of the output's check program
  P=$(ls -d "$WORK/$1"/SubProcesses/P*/ | head -1)
  exe=./check; [ "$1" = cpp ] && exe=./check_sa.exe
  (cd "$P" && $exe "$2") | awk '/Matrix element =/ {print $4; exit}' | tr D E
}

printf '%-6s %-24s %-24s %-24s %-12s %-12s\n' 'sqrts' 'default Fortran' 'recycled Fortran' 'C++ standalone' 'recyc/def-1' 'C++/def-1'
for e in $ENERGIES; do
  a=$(me f "$e"); b=$(me f_hr "$e"); c=$(me cpp "$e")
  awk -v e="$e" -v a="$a" -v b="$b" -v c="$c" \
    'BEGIN {printf "%-6s %-24s %-24s %-24s %+.2e    %+.2e\n", e, a, b, c, b / a - 1, c / a - 1}'
done
echo "expected: both relative differences at rounding level (below ~1e-13)"
