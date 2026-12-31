#!/usr/bin/env bash
# aMC@NLO's side of the NLO shower comparisons (nlo_shower.py): event files for
# Pythia 8, one per seed, written by the pinned MadGraph without its own shower
# step.
#
#   matched  p p > e+ e- [QCD]                 ickkw = 0, scale H_T/2
#   fxfx     p p > e+ e- [QCD] + 0, 1 jets     ickkw = 3, ptj = 10
#
# Both at 13 TeV with g u d s c massless and no b or t in any loop, a
# four-flavour PDF set, and the pair mass in 60-120 GeV (the lower edge is the
# card's mll_sf, the upper one a cut function). The run card is the one MadGraph
# writes for the process, with the lines of `card_overrides` replaced.
#
# These are small samples: enough to show that the driver takes every path, not
# a reference.
#
# The PDF set is not one the repository pins. Fetch it first (24 MB):
#   bash validation/pdf/fetch.sh NNPDF30_nlo_as_0118_nf_4
# or name one of MadGraph's built-in densities, which needs no download:
#   PDLABEL=nn23nlo (a five-flavour set whose b is not in the beams)
#
# A process directory that exists is kept, and a seed whose event file exists
# under the same run card is skipped. WORK/<sample>.status holds the terminal
# marker of the last invocation, on every exit path.
#
# Usage: pixi run -e madgraph bash validation/pythia/generate_nlo_samples.sh matched|fxfx
#   SEEDS="101 102" NEVENTS=2000 REQ_ACC=0.05 CORES=4 PDLABEL=nn23nlo to override
# Output: target/nlo-pythia-samples/<sample>-s<seed>.lhe.gz
set -euo pipefail

SAMPLE="${1:?usage: generate_nlo_samples.sh matched|fxfx}"
PYTHIA_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$PYTHIA_DIR/../.." && pwd)"
HERE="$ROOT/validation/madgraph"
# shellcheck source=../madgraph/madevent_seeds.sh
source "$HERE/madevent_seeds.sh"

WORK="$HERE/work/nlo-pythia"
DIR="$WORK/$SAMPLE"
OUT="$ROOT/target/nlo-pythia-samples"
PDF_SET=NNPDF30_nlo_as_0118_nf_4
PDF_ID=260400
PDLABEL="${PDLABEL:-lhapdf}"
SEEDS="${SEEDS:-101 102}"
CORES="${CORES:-4}"
mkdir -p "$WORK" "$OUT"

STATUS="$WORK/$SAMPLE.status"
echo "RUNNING pid $$" > "$STATUS"
trap 'rc=$?; if [ $rc = 0 ]; then echo DONE; else echo "FAILED rc=$rc line $LINENO"; fi > "$STATUS"' EXIT

case "$SAMPLE" in
  matched)
    NEVENTS="${NEVENTS:-10000}"
    REQ_ACC="${REQ_ACC:-0.01}"
    PROCESS="generate p p > e+ e- / b t [QCD]"
    MERGING="0 = ickkw;PYTHIA8 = parton_shower"
    ;;
  fxfx)
    NEVENTS="${NEVENTS:-2000}"
    REQ_ACC="${REQ_ACC:-0.05}"
    PROCESS="generate p p > e+ e- / b t [QCD] @0
add process p p > e+ e- j / b t [QCD] @1"
    MERGING="3 = ickkw;PYTHIA8 = parton_shower;10.0 = ptj"
    ;;
  *) echo "!!! unknown sample $SAMPLE" >&2; exit 2 ;;
esac

card_overrides() {
  local kv
  printf 'nevents=%s;req_acc=%s;ebeam1=6500.0;ebeam2=6500.0' "$NEVENTS" "$REQ_ACC"
  printf ';pdlabel=%s;lhaid=%s;mll_sf=60.0;maxjetflavor=4' "$PDLABEL" "$PDF_ID"
  printf ';reweight_scale=False;reweight_PDF=False;custom_fcts=Cards/custom_cuts.f'
  IFS=';' read -ra kv <<< "$MERGING"
  for kv in "${kv[@]}"; do printf ';%s=%s' "${kv#* = }" "${kv% = *}"; done
}

# MadGraph installs a missing set into the first directory of LHAPDF_DATA_PATH
# that holds a pdfsets.index, so this one holds the index beside a link.
stage_pdf() {
  local data="$WORK/lhapdf-$SAMPLE" set="$ROOT/validation/pdf/$PDF_SET"
  [ -d "$set" ] || { echo "!!! no PDF set at $set (validation/pdf/fetch.sh $PDF_SET)" >&2; return 1; }
  mkdir -p "$data"
  cp -f "$(lhapdf-config --datadir)"/{lhapdf.conf,pdfsets.index} "$data/"
  ln -sfn "$set" "$data/$PDF_SET"
  export LHAPDF_DATA_PATH="$data"
}

generate_dir() {
  local cfg="$DIR/Cards/amcatnlo_configuration.txt"
  if [ ! -f "$cfg" ]; then
    # A directory without its configuration is what a failed output leaves.
    rm -rf "$DIR"
    {
      printf 'set fastjet %s --no_save\n' "$(command -v fastjet-config)"
      printf 'set lhapdf %s --no_save\n' "$(command -v lhapdf-config)"
      printf 'set ninja None --no_save\nset collier None --no_save\n'
      printf 'import model loop_sm\ndefine p = g u c d s u~ c~ d~ s~\ndefine j = p\n'
      printf '%s\noutput %s -nojpeg\n' "$PROCESS" "$DIR"
    } > "$WORK/$SAMPLE.mg5"
    echo ">>> [$SAMPLE] generating"
    # The first loop output compiles CutTools and IREGI inside the MadGraph tree
    # itself, so two outputs at once would build into the same files.
    flock "$WORK/mg5.lock" bash "$HERE/mg5_pinned.sh" "$WORK/$SAMPLE.mg5" > "$WORK/$SAMPLE.generate.log" 2>&1
    [ -f "$cfg" ] || {
      echo "!!! no process directory; see $WORK/$SAMPLE.generate.log" >&2
      return 1
    }
  fi
  [ -f "$DIR/Cards/run_card_generated.dat" ] ||
    cp "$DIR/Cards/run_card.dat" "$DIR/Cards/run_card_generated.dat"
  grep -vE '^\s*#?\s*(automatic_html_opening|notification_center|run_mode|nb_core)\s*=' "$cfg" > "$cfg.tmp"
  printf 'automatic_html_opening = False\nnotification_center = False\nrun_mode = 2\nnb_core = %s\n' "$CORES" >> "$cfg.tmp"
  cp "$cfg.tmp" "$cfg"
}

run_seed() {
  local seed="$1" tag="s$1" card="$WORK/$SAMPLE.s$1.run_card.dat" events t0
  mes_install_card "$DIR/Cards/run_card_generated.dat" "$card" "$(card_overrides)" "$seed"
  if [ -f "$OUT/$SAMPLE-$tag.lhe.gz" ] && cmp -s "$card" "$OUT/$SAMPLE-$tag.run_card.dat"; then
    echo ">>> [$SAMPLE] $tag already run"
    return 0
  fi
  rm -rf "$DIR/Events/$tag"
  cp "$card" "$DIR/Cards/run_card.dat"
  cp "$ROOT/validation/nlo/amcatnlo/param_card.dat" "$DIR/Cards/param_card.dat"
  cp "$ROOT/validation/nlo/amcatnlo/dy13_m60_120_mu_mz_cuts.f" "$DIR/Cards/custom_cuts.f"
  t0=$(date +%s)
  echo ">>> [$SAMPLE] $tag"
  (cd "$DIR" && LDFLAGS="$(mes_ldflags)" ./bin/generate_events aMC@NLO -p -f -n "$tag") \
    > "$WORK/$SAMPLE.$tag.log" 2>&1 < /dev/null
  # The exit code is 0 after an internal traceback too, so the file is the test.
  events="$DIR/Events/$tag/events.lhe.gz"
  [ -s "$events" ] && gzip -t "$events" &&
    [ "$(gzip -dc "$events" | grep -c '^ *<event')" = "$NEVENTS" ] || {
    echo "!!! [$SAMPLE] $tag left no complete event file; see $WORK/$SAMPLE.$tag.log" >&2
    return 1
  }
  cp "$events" "$OUT/$SAMPLE-$tag.lhe.gz"
  cp "$card" "$OUT/$SAMPLE-$tag.run_card.dat"
  echo ">>> [$SAMPLE] $tag: $(($(date +%s) - t0)) s"
}

# On one line, so the whole script is read before the long part starts.
main() { [ "$PDLABEL" != lhapdf ] || stage_pdf; generate_dir; for seed in $SEEDS; do run_seed "$seed"; done; exit 0; }
main
