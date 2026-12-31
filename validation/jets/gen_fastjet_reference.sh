#!/usr/bin/env bash
# Regenerate fastjet_reference.json from FastJet, or compare a regeneration with the
# committed table.
#
# Usage: pixi run -e madgraph bash validation/jets/gen_fastjet_reference.sh [--check]
#
# Takes seconds. The compiled program lives in a temporary directory.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PREFIX="${CONDA_PREFIX:?run under the madgraph pixi environment}"
CONFIG="$PREFIX/bin/fastjet-config"
if [ ! -x "$CONFIG" ]; then
  echo "$CONFIG not found: run under the madgraph pixi environment" >&2
  exit 1
fi

BUILD_DIR="$(mktemp -d)"
trap 'rm -rf "$BUILD_DIR"' EXIT

"${CXX:-c++}" -std=c++17 -O2 -Wall "$SCRIPT_DIR/fastjet_reference.cc" \
  -I"$PREFIX/include" -L"$PREFIX/lib" -Wl,-rpath,"$PREFIX/lib" -lfastjet \
  -o "$BUILD_DIR/fastjet_reference"

python3 "$SCRIPT_DIR/gen_fastjet_reference.py" "$BUILD_DIR/fastjet_reference" \
  "$("$CONFIG" --version)" "$@"
