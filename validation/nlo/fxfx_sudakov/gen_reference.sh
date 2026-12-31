#!/usr/bin/env bash
# Compile the FxFx Sudakov routines of the pinned MadGraph tree with driver.f and
# write reference.csv.
#
# Usage: bash validation/nlo/fxfx_sudakov/gen_reference.sh [TEMPLATE_DIR]
#
# TEMPLATE_DIR is MadGraph's Template/, by default the mg5amcnlo submodule's.
# Needs gfortran. cluster.f cannot be linked whole (its first routines read files
# a process directory generates), so its Sudakov section is cut out by its own
# banner comments, unmodified.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
template="${1:-$here/../../../research/refs/mg5amcnlo/Template}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

sed -n '/-- SUDAKOV FUNCTIONS --/,/-- KINEMATIC FUNCTIONS --/p' \
  "$template/NLO/SubProcesses/cluster.f" > "$work/sudakov.f"
grep -q 'double precision function Gamma' "$work/sudakov.f"

gfortran -O2 -ffp-contract=off -std=legacy -ffixed-line-length-132 \
  -I"$template/NLO/Source" -I"$template/LO/Source" \
  "$work/sudakov.f" "$template/NLO/Source/dgauss.f" \
  "$template/LO/Source/alfas_functions.f" "$here/driver.f" \
  -o "$work/reference"

{
  echo 'light,type1,mass1,type2,mass2,type3,mass3,lowest,lower,upper,exponent,first_order'
  for light in 3 4 5; do "$work/reference" "$light"; done
} > "$work/reference.csv"
mv "$work/reference.csv" "$here/reference.csv"
echo "reference.csv: $(wc -l < "$here/reference.csv") lines"
