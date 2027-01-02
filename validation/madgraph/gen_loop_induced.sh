#!/usr/bin/env bash
# Cross sections of the loop-induced leading orders, and of Higgs plus jet with the
# effective vertex, from MadEvent (the pinned MadGraph) with the committed cards of
# validation/nlo/loop_induced/.
#
# The Higgs rows are run in slices of the Higgs transverse momentum, so that the
# cumulative cross section has the same relative error at every threshold. A slice
# replaces pt_min_pdg and pt_max_pdg of the card, a seed its iseed.
#
# The process directories come from a copy of the pinned tree that carries
# patches/loop-induced-survey.patch, without which they do not compile.
#
# A tree-level run is a survey to a relative accuracy per channel (VG_LI_ACCURACY).
# That of a loop-induced process has VG_LI_ITERATIONS iterations from VG_LI_POINTS points up,
# read by averaging the iterations with their numbers of points. No run makes events.
# Ninja and COLLIER are off, as in nlo_process.sh: MadGraph would download them.
#
# Usage (inside the madgraph environment):
#   bash validation/madgraph/gen_loop_induced.sh generate ROW...
#   bash validation/madgraph/gen_loop_induced.sh run ROW...
#   bash validation/madgraph/gen_loop_induced.sh extract
# ROW: hj_top, hj_eft, hj_eft_mt, aa. VG_LI_SEEDS, VG_LI_SLICES ("400:450 1250:-1")
# and VG_LI_ACCURACY narrow a run; VG_LI_PDF=SET:LHAID replaces the card's density
# set and VG_LI_MT the top's mass and Yukawa mass, for a trial whose result
# `extract` does not read. At a large VG_LI_MT, hj_top has to give hj_eft_mt.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=build.sh
source "$HERE/build.sh"
# shellcheck source=madevent_seeds.sh
source "$HERE/madevent_seeds.sh"
# shellcheck source=nlo_process.sh
source "$HERE/nlo_process.sh"
set -euo pipefail

CARDS="$(cd "$HERE/../nlo/loop_induced" && pwd)"
WORK="$HERE/work/li"
CORES="${VG_LI_CORES:-4}"

row_script() {
  case "$1" in
    hj_top) echo li_pp_to_hj ;;
    hj_eft | hj_eft_mt) echo hjet_pp_to_hj_heft ;;
    aa) echo li_gg_to_aa_not ;;
    *) echo "!!! unknown row $1" >&2; return 1 ;;
  esac
}

row_slices() {
  if [ -n "${VG_LI_SLICES:-}" ]; then echo "$VG_LI_SLICES"; return; fi
  case "$1" in
    hj_*) local lo; for lo in $(seq 400 50 1200); do printf '%s:%s ' "$lo" $((lo + 50)); done; echo "1250:-1" ;;
    *) echo all ;;
  esac
}

generate() {
  local script full dir="$WORK/$1"
  [ -x "$dir/bin/madevent" ] && return 0
  mkdir -p "$WORK"
  script="$(row_script "$1")"
  full="$WORK/$1.mg5"
  {
    printf 'set fastjet %s --no_save\n' "$(command -v fastjet-config || echo None)"
    printf 'set lhapdf %s --no_save\n' "$(command -v lhapdf-config)"
    printf 'set ninja None --no_save\nset collier None --no_save\n'
    sed -E "s#^output [^ ]+#output $dir#; s#sm_hgg#${WORK}/$1_model#g" "$HERE/scripts/$script.mg5"
  } > "$full"
  VG_MG5_ROOT="$(mes_p1d_tree "$WORK/trees" "$HERE/patches/loop-induced-survey.patch")" \
    timeout -k 60 2h bash "$HERE/mg5_pinned.sh" "$full" > "$WORK/$1.generate.log" 2>&1 < /dev/null || true
  [ -x "$dir/bin/madevent" ] || { echo "!!! [$1] no process directory; see $WORK/$1.generate.log" >&2; return 1; }
  mes_configure_dir "$dir" "$CORES"
}

# run_one ROW SLICE SEED
run_one() {
  local row="$1" slice="$2" seed="$3" dir="$WORK/$1" acc="${VG_LI_ACCURACY:-0.002}"
  local points="${VG_LI_POINTS:-1000}" iterations="${VG_LI_ITERATIONS:-4}"
  local tag="s$3_${2/:/_}" card="$WORK/$1.run_card.dat" set="" id="" over="" out t0 hash params="$WORK/$1.param_card.dat"
  out="$WORK/results/$row/$tag"
  if [ -n "${VG_LI_PDF:-}" ]; then
    set="${VG_LI_PDF%%:*}"; id="${VG_LI_PDF##*:}"; over="lhaid=$id;"; out="$WORK/trials/$row/$tag"
  else
    set="$(sed -n 's/^# *lhapdf set: *//p' "$CARDS/${row}_run_card.dat")"
  fi
  cp "$CARDS/${row}_param_card.dat" "$params"
  if [ -n "${VG_LI_MT:-}" ]; then
    sed -E -i "s/^( *6 +)[0-9.e+]+ (# (MT|ymt))/\\1$VG_LI_MT \\2/" "$params"
    [ "$(grep -c "^ *6 *$VG_LI_MT # " "$params")" = 2 ] || { echo "!!! the top's mass is not in $params twice" >&2; return 1; }
    out="$WORK/trials/$row/$tag.mt$VG_LI_MT"
  fi
  nlo_stage_pdf "$WORK" "$set"
  if [ "$slice" != all ]; then
    over="${over}pt_min_pdg={25:${slice%%:*}};"
    [ "${slice##*:}" = -1 ] || over="${over}pt_max_pdg={25:${slice##*:}};"
  fi
  mes_install_card "$CARDS/${row}_run_card.dat" "$card" "$over" "$seed"
  hash="$(cat "$card" "$params" "$CARDS"/*.f <(echo "$acc $points $iterations") | sha256sum | cut -d' ' -f1)"
  if [ -f "$out/done" ] && [ "$(cut -d' ' -f1 "$out/done")" = "$hash" ]; then return 0; fi
  rm -rf "$out"; mkdir -p "$out"
  cp "$card" "$dir/Cards/run_card.dat"
  # A loop-induced run writes run_card.inc twice, and the second time MadGraph takes
  # the density label from the default card.
  cp "$card" "$dir/Cards/run_card_default.dat"
  cp "$params" "$dir/Cards/param_card.dat"
  if [ -f "$dir/Cards/MadLoopParams_default.dat" ]; then cp "$dir/Cards/MadLoopParams_default.dat" "$dir/Cards/MadLoopParams.dat"; fi
  cp "$CARDS"/*.f "$dir/Cards/"
  t0=$(date +%s)
  rm -f "$dir"/SubProcesses/P*/G*.iterations "$dir"/SubProcesses/results.dat "$dir"/SubProcesses/P*/results.dat "$dir/RunWeb"
  # The parallel build of the subprocesses races on this library.
  (cd "$dir/Source" && LDFLAGS="$(mes_ldflags)" make -j1 ../lib/libmodel.a) > "$out/premake.log" 2>&1
  case "$row" in
    # Every iteration runs, each with twice the points of the one before: the
    # accuracy asked is out of reach.
    # MadLoop is initialised on one core: in parallel, the jobs of the subprocesses
    # write one MadLoopParams.dat at the same time and can garble it.
    hj_top | aa) printf 'set nb_core 1 --no_save\ninitMadLoop -r -f\nset nb_core %s --no_save\nsurvey %s --accuracy=1e-9 --points=%s --iterations=%s -f\nexit\n' "$CORES" "$tag" "$points" "$iterations" ;;
    # `refine ACCURACY` is not used: it replaces a channel's result by one run on
    # fewer points, whose error came out larger.
    *) printf 'survey %s --accuracy=%s --points=50000 --iterations=5 -f\nexit\n' "$tag" "$acc" ;;
  esac > "$out/madevent.cmd"
  (cd "$dir" && LDFLAGS="$(mes_ldflags)" timeout -k 60 "${VG_LI_TIMEOUT:-4h}" ./bin/madevent "$out/madevent.cmd") \
    > "$out/log" 2>&1 < /dev/null || { echo "!!! [$row] $tag: madevent ended with $?; see $out/log" >&2; return 1; }
  if grep -qE "not executed|Error " "$out/log" || [ ! -s "$dir/SubProcesses/results.dat" ]; then
    echo "!!! [$row] $tag: no result; see $out/log" >&2
    return 1
  fi
  grep -qiE "^ +PDLABEL = 'lhapdf'" "$dir/Source/run_card.inc" || {
    echo "!!! [$row] $tag: the run did not read the density set of its card" >&2
    return 1
  }
  cp "$card" "$out/run_card.dat"
  cp "$dir/SubProcesses/results.dat" "$out/results.dat"
  python3 "$HERE/extract_loop_induced.py" groups "$dir" > "$out/groups.txt"
  echo "$hash $(($(date +%s) - t0))" > "$out/done"
  echo "[$row] $tag $(tail -1 "$out/groups.txt") pb, $(($(date +%s) - t0)) s"
}

case "${1:-}" in
  generate)
    shift
    for row in "$@"; do generate "$row"; done
    ;;
  run)
    shift
    for row in "$@"; do
      generate "$row"
      for seed in ${VG_LI_SEEDS:-101 102 103 104 105}; do
        for slice in $(row_slices "$row"); do run_one "$row" "$slice" "$seed"; done
      done
    done
    ;;
  extract)
    python3 "$HERE/extract_loop_induced.py" bank "$WORK/results" "$CARDS"
    ;;
  *)
    sed -n 's/^# \{0,1\}//p' "${BASH_SOURCE[0]}" | sed -n '2,31p' >&2
    exit 2
    ;;
esac
