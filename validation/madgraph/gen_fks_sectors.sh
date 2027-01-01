#!/usr/bin/env bash
# Generate validation/nlo/fks/sectors_two_jets.json: the Borns, real-emission
# subprocesses and FKS sectors of every subprocess directory aMC@NLO makes for
# p p > e+ e- j j, from the card the two-jet reference runs use
# (validation/nlo/fxfx/dy4f_2j.mg5).
#
# The process is generated and its tables are read; nothing is compiled or
# integrated. A process directory that exists in the work area is kept.
#
# Usage (inside the madgraph environment):
#   bash validation/madgraph/gen_fks_sectors.sh             # write the file
#   bash validation/madgraph/gen_fks_sectors.sh --check     # read afresh, compare
#
# VG_FKS_WORK is the work area (default validation/madgraph/work/fks, shared
# with gen_fks_points.sh); VG_FKS_LLJJ a process directory of that card that
# exists already, to read in place of a new one.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=build.sh
source "$HERE/build.sh"
# shellcheck source=madevent_seeds.sh
source "$HERE/madevent_seeds.sh"
# shellcheck source=nlo_process.sh
source "$HERE/nlo_process.sh"
set -euo pipefail

flag=()
case "${1:-}" in
  "") ;;
  --check) flag=(--check) ;;
  *) sed -n 's/^# \{0,1\}//p' "${BASH_SOURCE[0]}" | sed -n '2,18p' >&2; exit 2 ;;
esac

process="${VG_FKS_LLJJ:-}"
if [ -z "$process" ]; then
  WORK="${VG_FKS_WORK:-$HERE/work/fks}"
  mkdir -p "$WORK"
  WORK="$(cd "$WORK" && pwd)"
  # A copy, since generating writes into the tree. The patch is to a driver
  # template, which generation copies and never reads.
  VG_MG5_ROOT="$(mes_p1d_tree "$WORK" "$HERE/patches/fks-point-dump.patch")"
  export VG_MG5_ROOT
  nlo_generate "$WORK" lljj ../../nlo/fxfx/dy4f_2j "${VG_NLO_CORES:-2}"
  process="$WORK/lljj"
fi
python3 "$HERE/fks_sectors.py" "${flag[@]}" "$process" "$HERE/../nlo/fks/sectors_two_jets.json"
