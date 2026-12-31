#!/usr/bin/env bash
# Regenerate scalar_reference.json, tensor_reference.json and
# pentagon_reference.json from COLLIER, with OneLOop and quadruple-precision
# reductions as cross-checks, or compare a regeneration with the committed tables.
#
# Usage: pixi run -e madgraph bash validation/oneloop/gen_collier_reference.sh [--check]
#
# Takes less than a minute. The compiled evaluators live in a temporary directory.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PREFIX="${CONDA_PREFIX:?run under the madgraph pixi environment}"

for need in include/collier.mod lib/libcollier.a include/oneloop/avh_olo_qp.mod lib/libavh_olo.a; do
  if [ ! -f "$PREFIX/$need" ]; then
    echo "$need not found in $PREFIX" >&2
    exit 1
  fi
done

BUILD_DIR="$(mktemp -d)"
trap 'rm -rf "$BUILD_DIR"' EXIT
cd "$BUILD_DIR"

gfortran -O2 -ffree-line-length-none -Wall -Wno-maybe-uninitialized -Wno-integer-division \
  -I"$PREFIX/include" -I"$PREFIX/include/oneloop" \
  "$SCRIPT_DIR/quad_crosscheck.f90" "$SCRIPT_DIR/collier_reference.f90" \
  -L"$PREFIX/lib" -lcollier -lavh_olo \
  -o collier_reference
gfortran -O2 -ffree-line-length-none -Wall -I"$PREFIX/include" \
  "$SCRIPT_DIR/pentagon_reference.f90" -L"$PREFIX/lib" -lcollier \
  -o pentagon_reference

export PYTHONDONTWRITEBYTECODE=1
python3 "$SCRIPT_DIR/gen_collier_reference.py" "$BUILD_DIR/collier_reference" "$@"
python3 "$SCRIPT_DIR/gen_pentagon_reference.py" "$BUILD_DIR/pentagon_reference" \
  "$BUILD_DIR/collier_reference" "$@"
