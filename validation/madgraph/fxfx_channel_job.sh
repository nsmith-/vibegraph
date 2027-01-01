#!/usr/bin/env bash
# Stand-in for MadGraph's `ajob1` that makes a long grid run resumable: MadGraph
# itself starts again from the first channel when it is killed.
#
#   bash validation/madgraph/fxfx_channel_job.sh install PROCESS_DIR
#
# moves each SubProcesses/P*/ajob1 to ajob1.mg and puts this script in its place.
# With VG_CHANNEL_CACHE=<dir> in the environment, a finished grid or envelope job
# (MINT step 0 or 1) is kept there, and the same job asked for again (same input,
# seed, program, floor and, for step 1, the same grids) is put back instead of run.
# Without the variable, and for event generation, it only calls ajob1.mg.
set -uo pipefail

if [ "${1:-}" = install ]; then
  for p in "$2"/SubProcesses/P*/; do
    [ -e "$p/ajob1.mg" ] || mv "$p/ajob1" "$p/ajob1.mg"
    cp "${BASH_SOURCE[0]}" "$p/ajob1.new" && chmod +x "$p/ajob1.new" && mv "$p/ajob1.new" "$p/ajob1"
  done
  exit 0
fi

channel="$1" mode="$2" split="$3" step="$4"
[ -n "${VG_CHANNEL_CACHE:-}" ] && [ "$split" = 0 ] && [ "$step" -lt 2 ] || exec bash ./ajob1.mg "$@"
dir="G$mode$channel"
kept="$VG_CHANNEL_CACHE/$(basename "$PWD")/$dir.$step"
inputs=("$dir/input_app.txt" ../randinit madevent_mintMC)
[ "$step" = 0 ] || inputs+=("$dir/mint_grids" "$dir/grid.MC_integer")
key="$( (cat "${inputs[@]}"; echo "floor ${VG_GRID_FLOOR:-}") | sha256sum | cut -d' ' -f1)"
if [ -s "$kept.$key.tar" ] && tar -xf "$kept.$key.tar"; then
  exit 0
fi
bash ./ajob1.mg "$@"
status=$?
if [ $status = 0 ] && [ -s "$dir/res_$step.dat" ]; then
  mkdir -p "$(dirname "$kept")"
  tar -cf "$kept.part" "$dir" && mv "$kept.part" "$kept.$key.tar"
fi
exit $status
