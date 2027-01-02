#!/usr/bin/env bash
# Generate the fixed-order NLO QCD reference cross sections of validation/nlo/:
# aMC@NLO, one run per seed at LO and one at NLO, from the committed cards under
# validation/nlo/amcatnlo/.
#
# A row is a process script (scripts/nlo_*.mg5), a committed aMC@NLO run card and
# the committed parameter card (or the row's own); the card's `iseed` is the first seed and the only
# line a seed replaces, but for the accuracy of some LO runs (row_lo_accuracy).
# Where the row cuts on the lepton-pair mass in a way the
# aMC@NLO card has no field for, it also has a Fortran cut function, which the
# card's `custom_fcts` names as Cards/custom_cuts.f.
#
# Loop reduction uses the CutTools and IREGI sources the pinned tree carries.
# Ninja and COLLIER are switched off: left on, MadGraph downloads and builds both
# at the first loop output of every invocation, and these virtuals are evaluated
# on a small fraction of the points.
#
# The work area is the cache, as for the other generators: a process directory
# that exists is kept, and a run whose stored card hashes the same as the one it
# would install is read back. VG_FORCE=1 re-runs. `extract` replaces the banked
# rows the work area holds and keeps the others as they are committed.
#
# The dy13_4f_* rows need the four-flavour set (pixi run fetch-pdf-4f), dy13_5f_*
# PDF4LHC15_nnlo_mc (pixi run fetch-pdf-5f), the
# other proton rows the leading-order one (pixi run fetch-pdf), the lepton ones
# neither.
#
# Usage (inside the madgraph environment):
#   bash validation/madgraph/gen_nlo_sigma.sh run [ROW...]   # default: every row
#   bash validation/madgraph/gen_nlo_sigma.sh generate ROW...  # the directories alone
#   bash validation/madgraph/gen_nlo_sigma.sh extract        # write the JSON
#   bash validation/madgraph/gen_nlo_sigma.sh loops          # MadLoop's virtuals
# VG_NLO_SEEDS overrides the row's own seed list; VG_NLO_CORES defaults to 2.
# MadGraph waits for ever when a parallel compile job fails, so each of its calls
# has a time limit: VG_NLO_TIMEOUT for a run, VG_NLO_GENERATE_TIMEOUT (2h) for a
# generation. Reaching one is a failure, not a result.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=build.sh
source "$HERE/build.sh"
# shellcheck source=madevent_seeds.sh
source "$HERE/madevent_seeds.sh"
# shellcheck source=nlo_process.sh
source "$HERE/nlo_process.sh"
set -euo pipefail

NLO="$HERE/../nlo"
CARDS="$NLO/amcatnlo"
WORK="$HERE/work/nlo"
CORES="${VG_NLO_CORES:-2}"

ALL_ROWS="ee91_jj dy13_m60_120_mu_mz ee500_jj ee500_jj_ptj100_etaj15 dy13_m200_400_mu_mz wp13_mlnu50 dy13_4f_j_ptj30 dy13_4f_jj_ptj30 dy13_5f_j_ptj30"

row_script() {
  case "$1" in
    ee91_jj | ee500_jj | ee500_jj_ptj100_etaj15) echo nlo_ee_to_jj ;;
    dy13_m60_120_mu_mz | dy13_m200_400_mu_mz) echo nlo_pp_to_ll ;;
    wp13_mlnu50) echo nlo_pp_to_wp_enu ;;
    dy13_4f_j_ptj30) echo nlo_pp_to_llj_nobt ;;
    dy13_4f_jj_ptj30) echo nlo_pp_to_lljj_nobt ;;
    dy13_5f_j_ptj30) echo nlo_pp_to_llj_5f ;;
    *) echo "!!! unknown row $1" >&2; return 1 ;;
  esac
}

# The parameter card of a row: its own where the model restriction asks for one (a
# massless b has no mass or Yukawa entry), the common one otherwise.
row_param_card() {
  if [ -f "$CARDS/${1}_param_card.dat" ]; then echo "$CARDS/${1}_param_card.dat"; else echo "$CARDS/param_card.dat"; fi
}

# The PDF set a row reads, empty for lepton beams.
row_pdf() {
  case "$1" in
    ee*) echo "" ;;
    dy13_4f_*) echo NNPDF30_nlo_as_0118_nf_4 ;;
    dy13_5f_*) echo PDF4LHC15_nnlo_mc ;;
    *) echo NNPDF23_lo_as_0130_qed ;;
  esac
}

# Longest a single run may take, compilation included.
row_timeout() {
  if [ -n "${VG_NLO_TIMEOUT:-}" ]; then
    echo "$VG_NLO_TIMEOUT"
    return
  fi
  case "$1" in
    dy13_4f_jj_*) echo 8h ;;
    *) echo 2h ;;
  esac
}

# The req_acc_FO of a row's LO runs, empty for the card's own. aMC@NLO's total
# comes out low while the grids are coarse: with two jets, five LO seeds at 0.01
# average 77.62 +- 0.09 pb and at 0.001 77.85 +- 0.02, where the tree level is
# 78.01 +- 0.04. An LO run is cheap enough to ask for more.
row_lo_accuracy() {
  case "$1" in
    dy13_4f_j_* | dy13_5f_j_*) echo 0.0007 ;;
    dy13_4f_jj_*) echo 0.001 ;;
    *) echo "" ;;
  esac
}

# How many seeds, from 101 up, each row is averaged over. The Z-peak rows
# take more: aMC@NLO's quoted NLO error is below the scatter of its seeds there,
# and five seeds do not measure by how much.
row_seeds() {
  if [ -n "${VG_NLO_SEEDS:-}" ]; then
    echo "$VG_NLO_SEEDS"
    return
  fi
  case "$1" in
    ee91_jj) seq -s ' ' 101 120 ;;
    ee500_jj | ee500_jj_ptj100_etaj15 | dy13_m60_120_mu_mz) seq -s ' ' 101 110 ;;
    *) seq -s ' ' 101 105 ;;
  esac
}

# run_seed ROW ORDER SEED — one calculate_xsect, checked by its output: MadGraph
# exits 0 after an internal traceback.
run_seed() {
  local row="$1" order="$2" seed="$3" dir="$WORK/$1" tag="$2_s$3" card hash t0 res lo_acc
  card="$WORK/$row.$tag.run_card.dat"
  sed -E "s/^ *[0-9]+( *= *iseed)/ $seed\1/" "$CARDS/${row}_run_card.dat" > "$card"
  grep -qE "^ $seed *= *iseed" "$card" || { echo "!!! no iseed line in the $row card" >&2; return 1; }
  lo_acc="$(row_lo_accuracy "$row")"
  if [ "$order" = LO ] && [ -n "$lo_acc" ]; then
    sed -E "s/^ *[-0-9.]+( *= *req_acc_FO)/ $lo_acc\1/" "$card" > "$card.tmp" && mv "$card.tmp" "$card"
    grep -qE "^ $lo_acc *= *req_acc_FO" "$card" || { echo "!!! no req_acc_FO line in the $row card" >&2; return 1; }
  fi
  hash="$({
    cat "$card" "$(row_param_card "$row")"
    if [ -f "$CARDS/${row}_cuts.f" ]; then cat "$CARDS/${row}_cuts.f"; fi
  } | sha256sum | cut -d' ' -f1)"
  local done_file="$dir/Events/$tag/vg_done.txt"
  if [ "${VG_FORCE:-0}" != 1 ] && [ -f "$done_file" ] && grep -q "$hash" "$done_file"; then
    echo ">>> [$row] $tag already run"
    return 0
  fi
  rm -rf "$dir/Events/$tag"
  cp "$card" "$dir/Cards/run_card.dat"
  cp "$(row_param_card "$row")" "$dir/Cards/param_card.dat"
  if [ -f "$CARDS/${row}_cuts.f" ]; then cp "$CARDS/${row}_cuts.f" "$dir/Cards/custom_cuts.f"; fi
  echo ">>> [$row] $tag"
  t0=$(date +%s)
  (cd "$dir" && LDFLAGS="$(mes_ldflags)" timeout -k 60 "$(row_timeout "$row")" \
    ./bin/calculate_xsect "$order" -f -n "$tag") > "$WORK/$row.$tag.log" 2>&1 < /dev/null || {
    echo "!!! [$row] $tag: calculate_xsect ended with $? (124: time limit); see $WORK/$row.$tag.log" >&2
    return 1
  }
  # res_N.txt carries the total of integration step N at full precision; the
  # last step is the one the printed summary rounds.
  res="$(find "$dir/Events/$tag" "$dir/SubProcesses" -maxdepth 1 -name 'res_*.txt' -newer "$dir/Cards/run_card.dat" | sort -V | tail -1)"
  [ -s "$dir/Events/$tag/summary.txt" ] && grep -q 'Total cross section' "$dir/Events/$tag/summary.txt" && [ -n "$res" ] || {
    echo "!!! [$row] $tag left no cross section; see $WORK/$row.$tag.log" >&2
    return 1
  }
  [ "$res" = "$dir/Events/$tag/$(basename "$res")" ] || cp "$res" "$dir/Events/$tag/"
  # The coupling aMC@NLO ran with, from the integration logs the next seed
  # overwrites.
  grep -rhiE 'value of alpha_s|alpha_s value used' "$dir"/SubProcesses/P*/*G*/ --include='log*.txt' |
    sed 's/^ *//;s/ *$//' | sort -u > "$dir/Events/$tag/vg_alphas.txt"
  printf '%s %s\n' "$hash" "$(($(date +%s) - t0))" > "$done_file"
  grep 'Total cross section' "$dir/Events/$tag/summary.txt"
  tail -n 1 "$res"
}

stage_rows() {
  local row sets=()
  for row in "$@"; do sets+=("$(row_pdf "$row")"); done
  nlo_stage_pdf "$WORK" "${sets[@]}"
}

case "${1:-}" in
  generate)
    shift
    [ $# -gt 0 ] || { echo "!!! generate ROW..." >&2; exit 2; }
    stage_rows "$@"
    for row in "$@"; do nlo_generate "$WORK" "$row" "$(row_script "$row")" "$CORES"; done
    ;;
  run)
    shift
    # shellcheck disable=SC2086
    [ $# -gt 0 ] || set -- $ALL_ROWS
    stage_rows "$@"
    for row in "$@"; do
      nlo_generate "$WORK" "$row" "$(row_script "$row")" "$CORES"
      for seed in $(row_seeds "$row"); do
        run_seed "$row" LO "$seed"
        run_seed "$row" NLO "$seed"
      done
    done
    ;;
  extract)
    # shellcheck disable=SC2086
    python3 "$HERE/extract_nlo_sigma.py" "$WORK" "$NLO/amcatnlo_sigma_reference.json" $ALL_ROWS
    ;;
  loops)
    python3 "$HERE/gen_madloop_poles.py" --work "$WORK"
    ;;
  *)
    sed -n 's/^# \{0,1\}//p' "${BASH_SOURCE[0]}" | sed -n '2,36p' >&2
    exit 2
    ;;
esac
