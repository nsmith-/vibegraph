#!/usr/bin/env bash
# aMC@NLO reference runs for Drell-Yan plus jets at NLO QCD in the four-flavour
# setup of validation/nlo/fxfx/: fixed order with jets, MC@NLO events for
# Pythia 8, and FxFx-merged events, all without a b or a t in any loop.
#
# The strong coupling and the partons come from NNPDF30_nlo_as_0118_nf_4 (lhaid
# 260400), fetched with
#   bash validation/pdf/fetch.sh NNPDF30_nlo_as_0118_nf_4
# Its `.info` gives AlphaS_MZ = 0.2228, the coupling at the b threshold; the
# table MadGraph and LHAPDF read has alphas(91.188) = 0.11227.
#
# Usage (inside the madgraph environment):
#   bash validation/madgraph/gen_fxfx_samples.sh generate PROC
#   bash validation/madgraph/gen_fxfx_samples.sh run PROC MODE CARD TAG [KEY=VALUE...]
#
#   bash validation/madgraph/gen_fxfx_samples.sh patch PROC
#
# PROC is a script of validation/nlo/fxfx/ (dy4f_0j, dy4f_1j, dy4f_2j, dy4f_fxfx01,
# dy4f_fxfx012); MODE is NLO (fixed order) or MC (events, not showered) or EV (more
# events on the grids a finished MC run left in the directory; an MC run with
# nevents=0 and a req_acc stops after the upper envelopes and writes none); CARD is
# a run card there, without `_run_card.dat`; KEY=VALUE replaces a value of the
# card. `run` compiles what is not compiled yet. Every log line carries the time
# it was written, so build and run are separated afterwards.
# `patch` applies three patches to the generated directory (not to the MadGraph
# tree). patches/grid-floor.patch does nothing until VG_GRID_FLOOR=<pb> is in the
# environment of an MC run; it then asks less than 3 % of the small channels in the
# grid step. patches/fxfx-sudakov.patch halves the time of the two-jet channels and
# moves the Sudakov factors in the sixth digit. patches/overflow-record.patch
# changes no event; it writes what fxfx_overflow.py reads.
# VG_FXFX_WORK is the work area, VG_NLO_CORES the number of cores (default 4),
# VG_FXFX_REUSE=1 skips compilation in an MC run (the run card is compiled in, so
# only iseed, nevents, nevt_job and req_acc may differ from the compiled run's),
# VG_FXFX_LIMIT the time limit of one MadGraph call in seconds (default a day):
# MadGraph waits for ever when a parallel compile job fails.
set -Eeuo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=madevent_seeds.sh
source "$HERE/madevent_seeds.sh"
set -Eeuo pipefail

CARDS="$HERE/../nlo/fxfx"
WORK="${VG_FXFX_WORK:-$HERE/work/fxfx}"
CORES="${VG_NLO_CORES:-4}"
LIMIT="${VG_FXFX_LIMIT:-86400}"
SET=NNPDF30_nlo_as_0118_nf_4
mkdir -p "$WORK"
WORK="$(cd "$WORK" && pwd)"

die() { echo "!!! $*" >&2; exit 1; }
stamp() { python3 -uc '
import sys, time
for line in sys.stdin: print(time.strftime("%H:%M:%S"), line, end="", flush=True)'; }

# One directory with the set index and the one set, so MadGraph neither
# downloads a set nor finds another.
stage_pdf() {
  local data="$WORK/lhapdf" set="$HERE/../pdf/$SET"
  [ -d "$set" ] || die "no PDF set at $set (validation/pdf/fetch.sh $SET)"
  mkdir -p "$data"
  cp "$(lhapdf-config --datadir)"/{lhapdf.conf,pdfsets.index} "$data/"
  ln -sfn "$(cd "$set" && pwd)" "$data/$SET"
  export LHAPDF_DATA_PATH="$data"
}

generate() {
  local proc="$1" dir="$WORK/$1" t0
  [ -x "$dir/bin/generate_events" ] && return 0
  {
    printf 'set fastjet %s --no_save\n' "$(command -v fastjet-config)"
    printf 'set lhapdf %s --no_save\n' "$(command -v lhapdf-config)"
    printf 'set ninja None --no_save\nset collier None --no_save\n'
    sed "s|^output [^ ]*|output $dir|" "$CARDS/$proc.mg5"
  } > "$WORK/$proc.driver.mg5"
  t0=$(date +%s)
  timeout -k 30 "$LIMIT" bash "$HERE/mg5_pinned.sh" "$WORK/$proc.driver.mg5" > "$WORK/$proc.generate.log" 2>&1
  [ -x "$dir/bin/generate_events" ] || die "[$proc] no process directory; see $WORK/$proc.generate.log"
  echo "[$proc] generate_s=$(($(date +%s) - t0)) P=$(find "$dir/SubProcesses" -maxdepth 1 -name 'P*' -type d | wc -l) V=$(find "$dir/SubProcesses" -maxdepth 2 -path '*/P*/V*' -type d | wc -l) du=$(du -sh "$dir" | cut -f1)"
}

configure() {
  local cfg="$1/Cards/amcatnlo_configuration.txt"
  grep -vE '^\s*#?\s*(automatic_html_opening|notification_center|run_mode|nb_core)\s*=' "$cfg" > "$cfg.tmp"
  printf 'automatic_html_opening = False\nnotification_center = False\nrun_mode = 2\nnb_core = %s\n' "$CORES" >> "$cfg.tmp"
  mv "$cfg.tmp" "$cfg"
  printf 'FO_ANALYSIS_FORMAT = none\nFO_EXTRALIBS =\nFO_EXTRAPATHS =\nFO_INCLUDEPATHS =\nFO_ANALYSE =\n' \
    > "$1/Cards/FO_analyse_card.dat"
}

run() {
  local proc="$1" mode="$2" card="$3" tag="$4" dir="$WORK/$1" log="$WORK/$1.$4.log" kv out
  shift 4
  configure "$dir"
  out="$dir/Cards/run_card.dat"
  cp "$CARDS/${card}_run_card.dat" "$out"
  for kv in "$@"; do
    grep -qE "^[^#]*= *${kv%%=*}( |\$)" "$out" || die "no ${kv%%=*} in the $card card"
    sed -i.bak -E "/^ *#/! s|^[^=]*(= *${kv%%=*})( .*)?\$| ${kv#*=} \1\2|" "$out"
  done
  cp "$HERE/../nlo/amcatnlo/param_card.dat" "$dir/Cards/param_card.dat"
  cp "$CARDS/m60_120_cuts.f" "$dir/Cards/custom_cuts.f"
  rm -rf "$dir/Events/$tag"
  # `-p`: stop at the event file, no shower.
  case "$mode" in
    NLO) set -- ./bin/calculate_xsect NLO -f -n "$tag" ;;
    MC) set -- ./bin/generate_events aMC@NLO -p -f ${VG_FXFX_REUSE:+-x} -n "$tag" ;;
    EV) set -- ./bin/generate_events aMC@NLO -p -f -x -o -n "$tag" ;;
    *) die "MODE is NLO, MC or EV" ;;
  esac
  echo "$(date +%H:%M:%S) start [$proc] $tag" > "$log"
  (cd "$dir" && LDFLAGS="$(mes_ldflags)" timeout -k 30 "$LIMIT" "$@" < /dev/null 2>&1) | stamp >> "$log" || true
  echo "$(date +%H:%M:%S) end [$proc] $tag" >> "$log"
  # MadGraph exits 0 after an internal traceback: only the output counts.
  grep -q 'Total cross section' "$dir/Events/$tag/summary.txt" 2> /dev/null || die "[$tag] no cross section; see $log"
  [ "$mode" = NLO ] || grep -qE '^[[:space:]]*0[[:space:]]*=[[:space:]]*nevents' "$out" || [ -s "$dir/Events/$tag/events.lhe.gz" ] || die "[$tag] no event file; see $log"
  echo "[$proc] $tag $(sed -n '1p;$p' "$log" | cut -d' ' -f1 | paste -sd'-') du=$(du -sh "$dir" | cut -f1)"
  grep 'Total cross section\|absolute cross' "$dir/Events/$tag/summary.txt"
}

patch_process() {
  local sub="$WORK/$1/SubProcesses" patch file mark
  while read -r patch file mark; do
    grep -q "$mark" "$sub/$file" && continue
    patch -s "$sub/$file" "$HERE/patches/$patch" || die "[$1] $patch does not apply"
  done <<'END'
grid-floor.patch mint_module.f90 VG_GRID_FLOOR
overflow-record.patch mint_module.f90 overflow.dat
fxfx-sudakov.patch cluster.f vg_log_gauss
END
  # Rebuilt by the next run, whatever the time stamps say.
  rm -f "$sub"/P*/{mint_module.o,mint_module.mod,cluster.o,madevent_mintMC}
}

stage_pdf
case "${1:-}" in
  generate) shift; for p in "$@"; do generate "$p"; done ;;
  patch) shift; for p in "$@"; do patch_process "$p"; done ;;
  run) shift; [ $# -ge 4 ] || die "run PROC MODE CARD TAG [KEY=VALUE...]"; run "$@" ;;
  *) sed -n 's/^# \{0,1\}//p' "${BASH_SOURCE[0]}" | sed -n '2,35p' >&2; exit 2 ;;
esac
