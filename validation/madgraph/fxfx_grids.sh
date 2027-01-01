#!/usr/bin/env bash
# Save the finished grids of an aMC@NLO event run, or put them back into a process
# directory generated and compiled again, so that `generate_events -x -o`
# (gen_fxfx_samples.sh, MODE EV) makes more events without integrating again.
#
# What event generation reads of the integration is, per channel, `mint_grids`
# (grids, upper envelopes and the channel's integrals), `grid.MC_integer` (the grid
# over FKS configurations), `res_1` and `res_1.dat` (the envelope step's result);
# and, for the run, `job_status.pkl` (the list of channels with their cross
# sections, whose paths MadGraph rewrites) and `randinit` (the last seed used).
# Everything else comes back with the process directory itself.
#
# `save` refuses a run with a channel missing. The archive carries the run card and
# the list of process directories; `restore` refuses a directory whose list differs.
#
# Usage: bash validation/madgraph/fxfx_grids.sh save PROCESS_DIR ARCHIVE.tar.xz
#        bash validation/madgraph/fxfx_grids.sh restore PROCESS_DIR ARCHIVE.tar.xz
set -euo pipefail

die() { echo "!!! $*" >&2; exit 1; }
[ $# = 3 ] || { sed -n 's/^# \{0,1\}//p' "${BASH_SOURCE[0]}" | tail -n 3 >&2; exit 2; }
DIR="$(cd "$2" && pwd)"
ARCHIVE="$(cd "$(dirname "$3")" && pwd)/$(basename "$3")"

case "$1" in
  save)
    cd "$DIR"
    [ -s SubProcesses/job_status.pkl ] || die "no job_status.pkl: the envelope step has not finished"
    list="$(mktemp)"
    trap 'rm -f "$list"' EXIT
    for c in SubProcesses/P*/GF*; do
      case "$(basename "$c")" in *_*) continue ;; esac
      for f in mint_grids grid.MC_integer res_0.dat res_1 res_1.dat; do
        [ -s "$c/$f" ] || die "$c has no $f"
        echo "$c/$f"
      done
    done > "$list"
    printf '%s\n' SubProcesses/{job_status.pkl,randinit,subproc.mg} Cards/run_card.dat Cards/param_card.dat >> "$list"
    tar -cJf "$ARCHIVE.part" -T "$list" && mv "$ARCHIVE.part" "$ARCHIVE"
    echo "$(grep -c mint_grids "$list") channels, $(stat -c %s "$ARCHIVE") bytes, sha256 $(sha256sum "$ARCHIVE" | cut -d' ' -f1)"
    ;;
  restore)
    cd "$DIR"
    tar -xJOf "$ARCHIVE" SubProcesses/subproc.mg | cmp -s - SubProcesses/subproc.mg ||
      die "the archive is of another set of process directories"
    tar -xJf "$ARCHIVE"
    echo "$(tar -tJf "$ARCHIVE" | grep -c mint_grids) channels restored"
    ;;
  *) die "save or restore" ;;
esac
