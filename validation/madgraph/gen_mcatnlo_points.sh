#!/usr/bin/env bash
# Generate validation/nlo/mcatnlo/: aMC@NLO's Monte Carlo counterterms for
# Pythia 8, its shower scales and its S and H contributions, point by point, for
# Drell-Yan without and with a jet at the Born, and for five Borns with two
# partons, generated without their virtuals.
#
# The pinned tree is copied and patches/mc-counterterm-dump.patch applied to the
# copy. Each process is generated and compiled in event mode as a whole; then the
# integration of one channel of a few subprocesses, one per arrangement of the
# Born's partons, runs from flat grids with the dump on. The fixed-order program
# of the same subprocess evaluates the dumped points again, sector by sector.
# No events are generated and no shower is run.
#
# Before a dump is read, the integral is computed three times: by the program
# built without the patch, and by the patched one with the dump off and on. They
# have to agree in every printed digit.
#
# Densities are MadGraph's built-in nn23nlo, so nothing is downloaded. Loop
# reduction uses the CutTools and IREGI sources of the pinned tree; Ninja and
# COLLIER are switched off, which MadGraph would otherwise download.
#
# The work area validation/madgraph/work/mcatnlo is the cache: the patched tree
# and the process directories are kept while the patch and the cards are the
# same. Delete it to start afresh. A cold run takes about nine minutes on four
# cores, a warm one about one.
#
# Usage (inside the madgraph environment):
#   bash validation/madgraph/gen_mcatnlo_points.sh            # write the JSON files
#   bash validation/madgraph/gen_mcatnlo_points.sh --check    # compare fresh dumps with them
# VG_NLO_CORES defaults to 4; VG_MC_VARIANTS picks among "ll llj lljj".
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=build.sh
source "$HERE/build.sh"
# shellcheck source=madevent_seeds.sh
source "$HERE/madevent_seeds.sh"
set -euo pipefail

CHECK=0
case "${1:-}" in
  "") ;;
  --check) CHECK=1 ;;
  *) echo "usage: bash ${BASH_SOURCE[0]} [--check]" >&2; exit 2 ;;
esac

OUT="$HERE/../nlo/mcatnlo"
CARDS="$HERE/../nlo/amcatnlo"
WORK="$HERE/work/mcatnlo"
PATCH="$HERE/patches/mc-counterterm-dump.patch"
CORES="${VG_NLO_CORES:-4}"
VARIANTS="${VG_MC_VARIANTS:-ll llj lljj}"
EDITED="montecarlocounter fks_singular driver_mintMC driver_mintFO"

# Calls of the integrand to try, and how many of the points with a weight to
# print; the points kept are chosen among those.
CALLS=6000
DUMPED=2000

mkdir -p "$WORK"
TREE="$(mes_p1d_tree "$WORK" "$PATCH")"
LDFLAGS="$(mes_ldflags)"
export LDFLAGS

# The variant's subprocesses: one for each arrangement of the Born's partons
# that is not a flavour copy or a charge conjugate already covered.
subprocesses() {
  case "$1" in
    ll) echo "P0_uux_emep_no_bt P0_uxu_emep_no_bt" ;;
    llj) echo "P0_uux_emepg_no_bt P0_ug_uemep_no_bt P0_gux_uxemep_no_bt" ;;
    lljj) echo "P0_gu_uemepg_no_bt P0_uu_uuemep_no_bt P0_uux_emepgg_no_bt P0_gg_emuuxep_no_bt P0_uux_emddxep_no_bt" ;;
  esac
}

per_group() {
  case "$1" in
    ll) echo 5 ;;
    llj) echo 4 ;;
    lljj) echo 2 ;;
  esac
}

# The integration channel. Where two s-channel pairs are independent, sChan_order
# (setcuts.f) draws which invariant is generated first, a random number that no
# integration variable holds, and the fixed-order program cannot repeat the point.
# Channel 1 of g u > u g is of that kind.
channel() {
  case "$1" in
    P0_gu_uemepg_no_bt) echo 5 ;;
    *) echo 1 ;;
  esac
}

generate() {
  local v="$1" dir="$WORK/$1" driver stamp
  stamp="$(cat "$PATCH" "$HERE/scripts/nlo_mcatnlo_pp_to_$v.mg5" "$OUT/dy13_run_card.dat" \
    "$CARDS/param_card.dat" "$CARDS/dy13_m60_120_mu_mz_cuts.f" | sha256sum | cut -d' ' -f1)"
  if [ -f "$dir/vg_built" ] && [ "$(cat "$dir/vg_built")" = "$stamp" ]; then
    echo ">>> [$v] process directory kept"
    return
  fi
  rm -rf "$dir"
  driver="$(script_driver "$HERE/scripts/nlo_mcatnlo_pp_to_$v.mg5" "$dir" "$WORK/models")"
  {
    printf 'set fastjet %s --no_save\n' "$(command -v fastjet-config || echo None)"
    printf 'set ninja None --no_save\nset collier None --no_save\n'
    cat "$driver"
  } > "$WORK/$v.mg5"
  rm -f "$driver"
  echo ">>> [$v] generating"
  VG_MG5_ROOT="$TREE" bash "$HERE/mg5_pinned.sh" "$WORK/$v.mg5" > "$WORK/$v.generate.log" 2>&1 < /dev/null
  [ -x "$dir/bin/aMCatNLO" ] || { echo "!!! [$v] no process directory; see $WORK/$v.generate.log" >&2; return 1; }

  local cfg="$dir/Cards/amcatnlo_configuration.txt"
  grep -vE '^\s*#?\s*(automatic_html_opening|notification_center|run_mode|nb_core)\s*=' "$cfg" > "$cfg.tmp"
  printf 'automatic_html_opening = False\nnotification_center = False\nrun_mode = 2\nnb_core = %s\n' "$CORES" >> "$cfg.tmp"
  mv "$cfg.tmp" "$cfg"
  cp "$OUT/dy13_run_card.dat" "$dir/Cards/run_card.dat"
  cp "$CARDS/param_card.dat" "$dir/Cards/param_card.dat"
  cp "$CARDS/dy13_m60_120_mu_mz_cuts.f" "$dir/Cards/custom_cuts.f"

  echo ">>> [$v] compiling"
  (cd "$dir" && printf 'compile MC -f\nquit\n' > vg_compile.cmd && ./bin/aMCatNLO vg_compile.cmd) \
    > "$WORK/$v.compile.log" 2>&1 < /dev/null
  local p f
  for p in $(subprocesses "$v"); do
    [ -x "$dir/SubProcesses/$p/madevent_mintMC" ] || {
      echo "!!! [$v] $p did not compile; see $WORK/$v.compile.log" >&2
      return 1
    }
    # The same program with the four files as MadGraph ships them.
    for f in $EDITED; do
      rm "$dir/SubProcesses/$p/$f.f" "$dir/SubProcesses/$p/$f.o" 2> /dev/null || true
      cp "$HERE/../../research/refs/mg5amcnlo/Template/NLO/SubProcesses/$f.f" "$dir/SubProcesses/$p/$f.f"
    done
    (
      cd "$dir/SubProcesses/$p"
      mv madevent_mintMC madevent_mintMC.patched
      make madevent_mintMC
      mv madevent_mintMC madevent_mintMC.unpatched
      for f in $EDITED; do
        rm -f "$f.f" "$f.o"
        ln -s "../$f.f" "$f.f"
      done
      # Not in one call: make deletes an object both need as an intermediate file.
      make madevent_mintMC
      make madevent_mintFO
    ) >> "$WORK/$v.compile.log" 2>&1
    grep -q vg_mc_dump.dat "$dir/SubProcesses/$p/madevent_mintMC"
    if grep -q vg_mc_dump.dat "$dir/SubProcesses/$p/madevent_mintMC.unpatched"; then
      echo "!!! [$v] $p: the program without the patch has it" >&2
      return 1
    fi
  done
  echo "$stamp" > "$dir/vg_built"
}

# run_dir PDIR NAME — a fresh working directory below PDIR with its data files.
run_dir() {
  rm -rf "${1:?}/$2"
  mkdir "$1/$2"
  (cd "$1/$2" && ln -s ../*.dat ../MadLoop5_resources .)
}

# integrate PDIR NAME PROGRAM DUMPED — one channel from flat grids, one iteration.
integrate() {
  run_dir "$1" "$2"
  (
    cd "$1/$2"
    printf '%s 1\n0.03\n1 -0.1\n-1 -0.1\n1\n0\n%s\n0\n1 1 1\nall\n' "$CALLS" "$(channel "$(basename "$1")")" > input.txt
    VG_MC_DUMP="$4" "../$3" < input.txt > log.txt 2>&1
    # integral of the modulus, its error, the integral, its error
    awk 'NR==1{print $1, $2, $3, $4}' res.dat
  )
}

replay() {
  (
    cd "$1"
    cat > input_app.txt <<EOF
NPOINTS = 1000000
NITERATIONS = 1
ACCURACY = 0.01
ADAPT_GRID = 2
MULTICHANNEL = 1
SUM_HELICITY = 0
NCHANS = 1
CHANNEL = $(channel "$(basename "$(dirname "$1")")")
SPLIT = 0
WGT_MULT= 1
RUN_MODE = all
RESTART = 0
EOF
    VG_MC_REPLAY=1 ../madevent_mintFO > log_replay.txt 2>&1
    [ -s vg_mc_replay.out ] || { echo "!!! $1: no replayed points; see log_replay.txt" >&2; exit 1; }
  )
}

status=0
for v in $VARIANTS; do
  generate "$v"
  runs=()
  n="$(per_group "$v")"
  for p in $(subprocesses "$v"); do
    dir="$WORK/$v/SubProcesses/$p"
    plain="$(integrate "$dir" vg_plain madevent_mintMC.unpatched 0)"
    off="$(integrate "$dir" vg_off madevent_mintMC 0)"
    on="$(integrate "$dir" vg_on madevent_mintMC "$DUMPED")"
    echo ">>> [$v] $p  |integral| error integral error: $plain"
    if [ -z "$plain" ] || [ "$plain" != "$off" ] || [ "$plain" != "$on" ]; then
      echo "!!! the patch changes the run: off $off, on $on" >&2
      exit 1
    fi
    python "$HERE/extract_mcatnlo_points.py" replay --per-group "$n" "$dir/vg_on"
    replay "$dir/vg_on"
    runs+=("$dir/vg_on")
  done
  cat > "$WORK/$v.meta.json" <<EOF
{
  "_comment": "Written by validation/madgraph/gen_mcatnlo_points.sh; fields and traps in README.md beside this file.",
  "generator": "MadGraph5_aMC@NLO 3.7.1 (pinned submodule) with patches/mc-counterterm-dump.patch",
  "process": "$(sed -n 's/^generate //p' "$HERE/scripts/nlo_mcatnlo_pp_to_$v.mg5")",
  "run_card": "validation/nlo/mcatnlo/dy13_run_card.dat",
  "param_card": "validation/nlo/amcatnlo/param_card.dat",
  "cuts": "validation/nlo/amcatnlo/dy13_m60_120_mu_mz_cuts.f",
  "densities": "nn23nlo (NNPDF23_nlo_as_0119_qed, member 0, MadGraph's own grid)"
}
EOF
  fresh="$WORK/pp_to_$v.json"
  python "$HERE/extract_mcatnlo_points.py" extract --per-group "$n" --meta "$WORK/$v.meta.json" \
    --output "$fresh" "${runs[@]}"
  if [ "$CHECK" = 1 ]; then
    echo ">>> [$v] committed file against the fresh dump"
    python "$HERE/extract_mcatnlo_points.py" compare "$OUT/pp_to_$v.json" "$fresh" || status=1
  else
    cp "$fresh" "$OUT/pp_to_$v.json"
    ls -l "$OUT/pp_to_$v.json"
  fi
done
echo ">>> the matching formulae against the files"
python "$HERE/check_mcatnlo_points.py" "$OUT"/pp_to_*.json || status=1
exit "$status"
