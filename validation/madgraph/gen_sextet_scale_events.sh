#!/usr/bin/env bash
# The scales MadEvent clusters `ut ut > s6 > ut zt ut zt` to, event by event, on
# the public toy vibegraph_toy_diquark_UFO, written to
# sextet_scale_events_reference.json.
#
# The process directory is generated once and run twice at one seed: as MadGraph
# writes it, and with the edit of patches/first-call-unpermuted-momenta.patch made
# in the generated auto_dsig.f, which hands the first `setclscales` call the
# momenta the matrix element reads. The clustering dump of both runs
# (wrappers/ktdump_apply.sh) is paired by sextet_scale_events.py. 450 GeV a beam,
# no densities, 10000 events.
#
# Usage: pixi run -e madgraph generate-sextet-scale-events
#        SEXTET_SCALE_WORK=<dir> holds the process directories.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
. "$HERE/madevent_seeds.sh"
WORK="${SEXTET_SCALE_WORK:-$HERE/work/sextet_scale_events}"
RESULT="${RESULT_JSON:-$HERE/sextet_scale_events_reference.json}"
SEED=11
mkdir -p "$WORK"

run_variant() {
  local name="$1" dir="$WORK/$1"
  rm -rf "$dir"
  cp -R "$WORK/generated" "$dir"
  if [ "$name" = corrected ]; then
    perl -pi -e 's/(call update_scale_coupling\()pp,/${1}p1,/i' "$dir"/SubProcesses/P*/auto_dsig.f
    grep -qi 'call update_scale_coupling(p1,' "$dir"/SubProcesses/P*/auto_dsig.f ||
      { echo "!!! no first call to correct in $dir" >&2; exit 1; }
  fi
  mkdir -p "$dir/ktdump"
  (cd "$dir" && VG_KTDUMP="$dir/ktdump/raw" LDFLAGS="$(mes_ldflags)" \
    ./bin/generate_events -f run_01) > "$WORK/$name.run.log" 2>&1
  python3 "$HERE/gen_kt_cluster_dumps.py" extract --name "$name" \
    --raw-dir "$dir/ktdump" --lhe "$dir/Events/run_01/unweighted_events.lhe.gz" \
    --out "$WORK/$name.jsonl.gz" > "$WORK/$name.extract.log"
}

rm -rf "$WORK/generated"
printf 'import model %s\ngenerate ut ut > s6 > ut zt ut zt\noutput %s -nojpeg\n' \
  "$ROOT/validation/ufo/vibegraph_toy_diquark_UFO" "$WORK/generated" > "$WORK/generate.mg5"
bash "$HERE/mg5_pinned.sh" "$WORK/generate.mg5" > "$WORK/generate.log" 2>&1
mes_configure_dir "$WORK/generated" 2
cp "$WORK/generated/Cards/run_card.dat" "$WORK/generated/Cards/run_card_default.dat"
mes_install_card "$WORK/generated/Cards/run_card_default.dat" "$WORK/generated/Cards/run_card.dat" \
  "lpp1=0;lpp2=0;ebeam1=450;ebeam2=450;nevents=10000;use_syst=False" "$SEED"
bash "$HERE/wrappers/ktdump_apply.sh" "$WORK/generated"

run_variant stock &
stock=$!
run_variant corrected
wait "$stock"
python3 "$HERE/sextet_scale_events.py" "$WORK/stock.jsonl.gz" "$WORK/corrected.jsonl.gz" "$RESULT"
