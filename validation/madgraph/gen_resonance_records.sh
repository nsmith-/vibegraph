#!/usr/bin/env bash
# The colour lines MadEvent gives the resonances of events with a colour-triplet
# diquark at an epsilon vertex or a colour sextet, event by event, written to
# resonance_records_reference.json.
#
# Each row is one proc card of the public toy vibegraph_toy_diquark_UFO at a fixed
# partonic energy (no densities). `addmothers` is instrumented in the generated
# directory (resonance_record_dump.py), so what is recorded is every event the
# record code saw, unweighted or not, with the configuration it was written in.
#
#   triplet_chain   a d3~ a decay chain forces, decaying at an epsilon vertex
#   sextet_chain    the same with the sextet d6
#   sextet_to_pair  a free s6 above two forced xt
#   free_diquarks   d3~, d6, xt and bt all free in one final state
#   triplet_pair    a d3 d3~ pair produced and decayed at epsilon vertices
#   sextet_pair     a d6 d6~ pair
#   nested          a bt decaying to a d3~ that decays, epsilon below epsilon
#   nested_pair     a bt bt~ pair with both sides decaying so
#   single          an s-channel d3~ or d6 and nothing else
#   leptoquark_pair triplets whose colour their daughters carry
#
# Usage: pixi run -e madgraph generate-resonance-records
#        RESONANCE_RECORDS_WORK=<dir> holds the process directories.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
. "$HERE/madevent_seeds.sh"
OUT="${RESONANCE_RECORDS_WORK:-$HERE/work/resonance_records}"
MODEL="$ROOT/validation/ufo/vibegraph_toy_diquark_UFO"
RESULT="${RESULT_JSON:-$HERE/resonance_records_reference.json}"
SEED=11
mkdir -p "$OUT"

# name | process | half the energy | param-card lines `key=value` by MadGraph's comment
ROWS=(
  "triplet_chain|ut dt > d3~ zt, d3~ > ut dt|500|"
  "sextet_chain|ut dt > d6 zt, d6 > ut dt|500|"
  "sextet_to_pair|ut ut > xt xt, xt > ut zt|500|"
  "free_diquarks|ut dt > ut dt zt|500|"
  "triplet_pair|ut ut~ > d3 d3~, d3 > ut~ dt~, d3~ > ut dt|900|"
  "sextet_pair|ut ut~ > d6 d6~, d6 > ut dt, d6~ > ut~ dt~|900|"
  "nested|dt dt~ > bt dt~, (bt > ut~ d3~, d3~ > ut dt)|1000|MBT=1200 WBT=10"
  "nested_pair|dt dt~ > bt bt~, (bt > ut~ d3~, d3~ > ut dt), (bt~ > ut d3, d3 > ut~ dt~)|1500|MBT=1200 WBT=10"
  "single|ut dt > ut dt|300|"
  "leptoquark_pair|dt dt~ > q4 q4~, q4 > lt- dt, q4~ > lt+ dt~|900|"
)

run_row() {
  local name lines ebeam params
  IFS='|' read -r name lines ebeam params <<< "$1"
  local dir="$OUT/$name"
  rm -rf "$dir"
  printf 'import model %s\ngenerate %s\noutput %s -nojpeg\n' "$MODEL" "$lines" "$dir" > "$OUT/$name.mg5"
  bash "$HERE/mg5_pinned.sh" "$OUT/$name.mg5" > "$OUT/$name.generate.log" 2>&1
  # One core: a parallel make of Source can link an archive before it is indexed.
  mes_configure_dir "$dir" 1
  python3 "$HERE/resonance_record_dump.py" instrument "$dir"
  cp "$dir/Cards/run_card.dat" "$dir/Cards/run_card_default.dat"
  mes_install_card "$dir/Cards/run_card_default.dat" "$dir/Cards/run_card.dat" \
    "lpp1=0;lpp2=0;ebeam1=$ebeam;ebeam2=$ebeam;nevents=2000;use_syst=False" "$SEED"
  local pair
  for pair in $params; do
    sed -E -i "s/^(\s*(DECAY\s+)?[0-9]+\s+)\S+(\s+# ${pair%%=*}\b)/\1${pair##*=}\3/" "$dir/Cards/param_card.dat"
  done
  mkdir -p "$dir/records"
  # From the process directory: a failed generate_events leaves a debug link where
  # it was started.
  (cd "$dir" && VG_RECORD_DUMP="$dir/records" LDFLAGS="$(mes_ldflags)" \
    ./bin/generate_events -f run_01) > "$OUT/$name.run.log" 2>&1
  mes_check_events "$dir/Events/run_01/unweighted_events.lhe.gz" 2000 > /dev/null
}

pids=()
for row in "${ROWS[@]}"; do
  run_row "$row" & pids+=($!)
  while [ "$(jobs -rp | wc -l)" -ge "${JOBS:-3}" ]; do wait -n || true; done
done
for pid in "${pids[@]}"; do wait "$pid"; done

ARGS=()
for row in "${ROWS[@]}"; do
  IFS='|' read -r name lines _ params <<< "$row"
  card=""
  [ -z "$params" ] || card="Block mass;  9000005 1200.0;DECAY 9000005 10.0"
  ARGS+=("$name|$lines|$card|$OUT/$name/records")
done
python3 "$HERE/resonance_record_dump.py" extract "$RESULT" "${ARGS[@]}"
