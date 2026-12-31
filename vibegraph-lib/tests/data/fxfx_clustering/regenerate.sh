#!/bin/sh
# Rewrites output.txt: what the pinned MadGraph5_aMC@NLO's own clustering
# routines return for the topologies and events of input.txt.
#
#   sh regenerate.sh [build directory]
#
# Needs gfortran and the research/refs/mg5amcnlo submodule, which it only reads.
# input.txt is written by the ignored library test
# nlo::fxfx::tests::write_the_pin_input. The driver takes the topologies from
# there, so the comparison says nothing about how they are derived from diagrams.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
nlo=$here/../../../../research/refs/mg5amcnlo/Template/NLO
build=${1:-$(mktemp -d)}
first=$(grep -n 'subroutine iforest_to_list' "$nlo/SubProcesses/cluster.f" | cut -d: -f1)
last=$(grep -n -- '-- SUDAKOV FUNCTIONS --' "$nlo/SubProcesses/cluster.f" | cut -d: -f1)
kinematics=$(grep -n -- '-- KINEMATIC FUNCTIONS --' "$nlo/SubProcesses/cluster.f" | cut -d: -f1)
sed -n "${first},${last}p;${kinematics},\$p" "$nlo/SubProcesses/cluster.f" > "$build/cluster.f"
cp "$nlo/SubProcesses/run.inc" "$nlo/SubProcesses/cuts.inc" "$build/"
for f in 'double precision function dot' 'DOUBLE PRECISION FUNCTION SumDot'; do
  sed -n "/$f(/,/^ *[eE][nN][dD] *\$/p" "$nlo/Source/kin_functions.f"
done > "$build/kin.f"
sed -n '/subroutine boostx/,/^ *end *$/p' \
  "$nlo/../../aloha/template_files/aloha_functions.f" > "$build/boostx.f"
cp "$here/driver.f90" "$here/input.txt" "$build/"
cd "$build"
flags='-O1 -ffixed-line-length-132 -std=legacy -w'
gfortran $flags -c cluster.f kin.f boostx.f
gfortran -O1 -ffree-line-length-none -std=gnu -w -c driver.f90
gfortran -o driver driver.o cluster.o kin.o boostx.o
./driver > "$here/output.txt"
