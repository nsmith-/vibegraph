#!/usr/bin/env bash
# Generate the fixed-order NLO QCD reference cross sections of validation/nlo/:
# aMC@NLO, one run per seed at LO and one at NLO, from the committed cards under
# validation/nlo/amcatnlo/.
#
# A row is a process script (scripts/nlo_*.mg5), a committed aMC@NLO run card and
# the committed parameter card; the card's `iseed` is the first seed and the only
# line a seed replaces. Where the row cuts on the lepton-pair mass in a way the
# aMC@NLO card has no field for, it also has a Fortran cut function, which the
# card's `custom_fcts` names as Cards/custom_cuts.f.
#
# Loop reduction uses the CutTools and IREGI sources the pinned tree carries.
# Ninja and COLLIER are switched off: left on, MadGraph downloads and builds both
# at the first loop output of every invocation, and these virtuals are
# four-point functions at most, evaluated on a small fraction of the points.
#
# The work area is the cache, as for the other generators: a process directory
# that exists is kept, and a run whose stored card hashes the same as the one it
# would install is read back. VG_FORCE=1 re-runs.
#
# Usage (inside the madgraph environment):
#   bash validation/madgraph/gen_nlo_sigma.sh run [ROW...]   # default: every row
#   bash validation/madgraph/gen_nlo_sigma.sh extract        # write the JSON
#   bash validation/madgraph/gen_nlo_sigma.sh loops          # MadLoop's virtuals
# VG_NLO_SEEDS overrides the row's own seed list; VG_NLO_CORES defaults to 2.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=build.sh
source "$HERE/build.sh"
# shellcheck source=madevent_seeds.sh
source "$HERE/madevent_seeds.sh"
set -euo pipefail

NLO="$HERE/../nlo"
CARDS="$NLO/amcatnlo"
WORK="$HERE/work/nlo"
CORES="${VG_NLO_CORES:-2}"

ALL_ROWS="ee91_jj dy13_m60_120_mu_mz ee500_jj ee500_jj_ptj100_etaj15 dy13_m200_400_mu_mz wp13_mlnu50"

row_script() {
  case "$1" in
    ee91_jj | ee500_jj | ee500_jj_ptj100_etaj15) echo nlo_ee_to_jj ;;
    dy13_m60_120_mu_mz | dy13_m200_400_mu_mz) echo nlo_pp_to_ll ;;
    wp13_mlnu50) echo nlo_pp_to_wp_enu ;;
    *) echo "!!! unknown row $1" >&2; return 1 ;;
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

# MadGraph installs a missing set into the first directory of LHAPDF_DATA_PATH
# that holds a pdfsets.index, and looks for the set nowhere else. The set index
# lives in the environment's own data directory, so naming that directory would
# make a run download a second copy into it. This one holds the index beside a
# link to the pinned set.
stage_pdf() {
  local data="$WORK/lhapdf" set
  set="$(cd "$HERE/../pdf" && pwd)/NNPDF23_lo_as_0130_qed"
  [ -d "$set" ] || { echo "!!! no PDF set at $set (validation/pdf/fetch.sh)" >&2; return 1; }
  mkdir -p "$data"
  cp "$(lhapdf-config --datadir)"/{lhapdf.conf,pdfsets.index} "$data/"
  ln -sfn "$set" "$data/$(basename "$set")"
  export LHAPDF_DATA_PATH="$data"
}

generate_row() {
  local row="$1" dir="$WORK/$1" script driver full cfg
  [ -x "$dir/bin/calculate_xsect" ] && return 0
  script="$(row_script "$row")"
  mkdir -p "$WORK"
  driver="$(script_driver "$HERE/scripts/$script.mg5" "$dir" "$WORK/models")"
  full="$WORK/$row.mg5"
  {
    printf 'set fastjet %s --no_save\n' "$(command -v fastjet-config)"
    printf 'set lhapdf %s --no_save\n' "$(command -v lhapdf-config)"
    printf 'set ninja None --no_save\nset collier None --no_save\n'
    cat "$driver"
  } > "$full"
  rm -f "$driver"
  echo ">>> [$row] generating"
  bash "$HERE/mg5_pinned.sh" "$full" > "$WORK/$row.generate.log" 2>&1
  [ -x "$dir/bin/calculate_xsect" ] || {
    echo "!!! [$row] no process directory; see $WORK/$row.generate.log" >&2
    return 1
  }
  cfg="$dir/Cards/amcatnlo_configuration.txt"
  grep -vE '^\s*#?\s*(automatic_html_opening|notification_center|run_mode|nb_core)\s*=' "$cfg" > "$cfg.tmp"
  printf 'automatic_html_opening = False\nnotification_center = False\nrun_mode = 2\nnb_core = %s\n' "$CORES" >> "$cfg.tmp"
  mv "$cfg.tmp" "$cfg"
  # No histograms are read, so none are filled.
  cat > "$dir/Cards/FO_analyse_card.dat" <<'EOF'
FO_ANALYSIS_FORMAT = none
FO_EXTRALIBS =
FO_EXTRAPATHS =
FO_INCLUDEPATHS =
FO_ANALYSE =
EOF
}

# run_seed ROW ORDER SEED — one calculate_xsect, checked by its output: MadGraph
# exits 0 after an internal traceback.
run_seed() {
  local row="$1" order="$2" seed="$3" dir="$WORK/$1" tag="$2_s$3" card hash t0 res
  card="$WORK/$row.$tag.run_card.dat"
  sed -E "s/^ *[0-9]+( *= *iseed)/ $seed\1/" "$CARDS/${row}_run_card.dat" > "$card"
  grep -qE "^ $seed *= *iseed" "$card" || { echo "!!! no iseed line in the $row card" >&2; return 1; }
  hash="$({
    cat "$card" "$CARDS/param_card.dat"
    if [ -f "$CARDS/${row}_cuts.f" ]; then cat "$CARDS/${row}_cuts.f"; fi
  } | sha256sum | cut -d' ' -f1)"
  local done_file="$dir/Events/$tag/vg_done.txt"
  if [ "${VG_FORCE:-0}" != 1 ] && [ -f "$done_file" ] && grep -q "$hash" "$done_file"; then
    echo ">>> [$row] $tag already run"
    return 0
  fi
  rm -rf "$dir/Events/$tag"
  cp "$card" "$dir/Cards/run_card.dat"
  cp "$CARDS/param_card.dat" "$dir/Cards/param_card.dat"
  if [ -f "$CARDS/${row}_cuts.f" ]; then cp "$CARDS/${row}_cuts.f" "$dir/Cards/custom_cuts.f"; fi
  echo ">>> [$row] $tag"
  t0=$(date +%s)
  (cd "$dir" && LDFLAGS="$(mes_ldflags)" ./bin/calculate_xsect "$order" -f -n "$tag") \
    > "$WORK/$row.$tag.log" 2>&1 < /dev/null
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

case "${1:-}" in
  run)
    shift
    stage_pdf
    # shellcheck disable=SC2086
    [ $# -gt 0 ] || set -- $ALL_ROWS
    for row in "$@"; do
      generate_row "$row"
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
    sed -n 's/^# \{0,1\}//p' "${BASH_SOURCE[0]}" | sed -n '2,30p' >&2
    exit 2
    ;;
esac
