#!/usr/bin/env bash
# aMC@NLO's own seed-independent runs of one process of validation/nlo/fxfx/,
# each reduced to the summary that is committed.
#
# Per seed: gen_fxfx_samples.sh integrates from scratch (its own grids) and
# writes one event file; validation/pythia/nlo_shower.py showers it at the
# settings of `showers` below and writes validation/nlo/fxfx/bank/<sample>/s<seed>.json.
# Event files stay in the work area. A seed whose event file exists is not run
# again; its summary is rewritten.
#
# WORK/<sample>.bank.status holds RUNNING, then DONE, STOP or FAILED on every
# exit path, and WORK/<sample>.bank.pid the process id. Each MadGraph call has a
# time limit (VG_NLO_TIMEOUT seconds, default 14400): it waits for ever when one
# of its parallel jobs dies.
#
# Usage: bash validation/madgraph/bank_fxfx_samples.sh PROC SEED [SEED...]
#   PROC      dy4f_0j, dy4f_fxfx01 or dy4f_fxfx012. The last makes only events, on
#             the grids already in its process directory (fxfx_grids.sh restore):
#             its seeds share the integration, so their scatter does not contain
#             the integration's error, which each summary states. Needs GRIDS, a
#             name for that integration.
#             dy4f_0j or dy4f_fxfx01 may carry _foldXYZ (X, Y, Z = 1, 2, 4, 8).
#   NEVENTS   events a run (default 100000)
#   QED_SEED  the one seed also showered with QED radiation, dy4f_0j (default 101)
# It calls pixi itself: the generator runs in the madgraph environment, the
# shower in the pythia one.
set -Eeuo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
export VG_FXFX_WORK="${VG_FXFX_WORK:-$HERE/work/fxfx}"
NEVENTS="${NEVENTS:-100000}"
LIMIT="${VG_NLO_TIMEOUT:-14400}"
[ $# -ge 2 ] || { sed -n 's/^# \{0,1\}//p' "${BASH_SOURCE[0]}" | sed -n '2,25p' >&2; exit 2; }
PROC="$1"
shift

MODE=MC PATCHED=""
# A `_foldXYZ` suffix folds the S events X, Y and Z times in xi_i, y_ij and phi_i,
# in the process directory of the name without it. Give such a sample seeds of
# its own: the grids are set up unfolded, so a seed shared with the unfolded
# sample repeats its first step.
DIR="$PROC" TAG="" EXTRA=()
if [[ "$PROC" =~ ^(.+)_fold([1248])([1248])([1248])$ ]]; then
  DIR="${BASH_REMATCH[1]}"
  TAG="${PROC#"${DIR}_"}_"
  EXTRA=("folding=${BASH_REMATCH[2]}, ${BASH_REMATCH[3]}, ${BASH_REMATCH[4]}")
fi

case "$DIR" in
  dy4f_0j) CARD=dy4f_0j; showers=("qed_off" "qed_on --qed") ;;
  dy4f_fxfx01) CARD=dy4f_fxfx; showers=("qcut20 --qcut 20 --njetmax 1" "qcut30 --qcut 30 --njetmax 1") ;;
  dy4f_fxfx012) CARD=dy4f_fxfx; MODE=EV; PATCHED=" with grid-floor.patch and fxfx-sudakov.patch"; : "${GRIDS:?names the integration}"; showers=("qcut20 --qcut 20 --njetmax 2" "qcut30 --qcut 30 --njetmax 2") ;;
  *) echo "!!! no bank recipe for $PROC" >&2; exit 2 ;;
esac

MG="$ROOT/research/refs/mg5amcnlo"
PROGRAM="MadGraph5_aMC@NLO $(sed -n 's/^version = //p' "$MG/VERSION") at $(git -C "$MG" rev-parse HEAD)$PATCHED"
mkdir -p "$VG_FXFX_WORK"
STATUS="$VG_FXFX_WORK/$PROC.bank.status"
echo $$ > "$VG_FXFX_WORK/$PROC.bank.pid"
echo "RUNNING pid $$" > "$STATUS"
WHY=""
trap 'WHY="line $LINENO"' ERR
trap 'WHY="signal"; exit 143' TERM INT HUP
trap 'rc=$?; if [ $rc = 0 ]; then echo DONE; else echo "FAILED rc=$rc $WHY"; fi > "$STATUS"' EXIT

one_seed() {
  local seed="$1" tag="${TAG}s$1" run bank t0 shower name flags steps
  run="$VG_FXFX_WORK/$DIR/Events/$tag"
  bank="$ROOT/validation/nlo/fxfx/bank/$PROC"
  mkdir -p "$bank"
  if ! [ -s "$run/vg_wall_s.txt" ]; then
    t0=$(date +%s)
    timeout "$LIMIT" pixi run -e madgraph bash "$HERE/gen_fxfx_samples.sh" \
      run "$DIR" "$MODE" "$CARD" "$tag" "iseed=$seed" "nevents=$NEVENTS" ${EXTRA[@]+"${EXTRA[@]}"}
    [ "$(gzip -dc "$run/events.lhe.gz" | grep -c '^ *<event')" = "$NEVENTS" ]
    # MadGraph's own CPU count, over every job of the steps this run made.
    steps="*"; [ "$MODE" != EV ] || steps=2
    # shellcheck disable=SC2086
    cat "$VG_FXFX_WORK/$DIR"/SubProcesses/P*/G*/log_MINT$steps.txt |
      awk '/Time spent in Total/ { t += $NF } END { printf "%.0f\n", t }' > "$run/vg_cpu_s.txt"
    echo $(($(date +%s) - t0)) > "$run/vg_wall_s.txt"
  fi
  for shower in "${showers[@]}"; do
    read -r name flags <<< "$shower"
    [ "$name" != qed_on ] || [ "$seed" = "${QED_SEED:-101}" ] || continue
    # shellcheck disable=SC2086
    timeout "$LIMIT" pixi run -e pythia python "$ROOT/validation/pythia/nlo_bank.py" add \
      --run "$run" --seed "$seed" --program "$PROGRAM" ${GRIDS:+--grids "$GRIDS"} --shower "$name" $flags \
      --pdf "$ROOT/validation/pdf/NNPDF30_nlo_as_0118_nf_4" --out "$bank/s$seed.json"
  done
  echo "$(date +%H:%M:%S) banked $PROC $tag"
}

# On one line, so the whole script is read before the long part starts.
main() { for seed in "$@"; do one_seed "$seed"; done; exit 0; }
main "$@"
