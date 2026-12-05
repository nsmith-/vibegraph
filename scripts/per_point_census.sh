#!/usr/bin/env bash
# Census of the crate functions the per-point integrand executes.
#
# Runs `vibegraph integrate` under callgrind on a fixed set of rows, collecting
# only inside `value_in_channel` (which `value_in_channel_shared` and the
# trial loop of `generate` both reach), and prints every crate function that
# executed there: one demangled path per line, generic hashes stripped, with
# the rows that reached it.
#
# The binary is built at opt-level 0 so that only `#[inline(always)]`
# functions are folded into their callers; those are listed separately by
# grep, since no dynamic census can see them.
#
# Usage: bash scripts/per_point_census.sh <out-dir>
set -euo pipefail

out=${1:?usage: per_point_census.sh <out-dir>}
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
mkdir -p "$out"
cd "$root"

target="$root/target/census"
CARGO_PROFILE_DEV_OPT_LEVEL=0 CARGO_PROFILE_DEV_DEBUG=1 \
  cargo build -p vibegraph --target-dir "$target"
bin="$target/debug/vibegraph"
export LHAPDF_DATA_PATH="${LHAPDF_DATA_PATH:-$root/validation/pdf}"

mg=validation/madgraph
# name | proc card text | run card ('' = MadGraph's default card)
rows=(
  "dy_mmll|import model sm\ngenerate p p > e+ e-|$mg/dy13_mmll_run_card.dat"
  "dy_unequal_beams|import model sm\ngenerate p p > e+ e-|$mg/dy_beams_6500_4000_run_card.dat"
  "llj_mlm_merged|import model sm\ngenerate p p > e+ e- @0\nadd process p p > e+ e- j @1|$mg/pp_to_llj_mlm_run_card.dat"
  "ttx_decay_chain_dyn|import model sm\ngenerate p p > t t~, t > b e+ ve, t~ > b~ mu- vm~|$mg/decay_chain_pp13_dyn_run_card.dat"
  "jj_default|import model sm\ngenerate p p > j j|"
  "ee_mumu|import model sm\ngenerate e+ e- > mu+ mu-|"
  "ee_uuxg|import model sm\ngenerate e+ e- > u u~ g|$mg/config_share_ee_uuxg_run_card.dat"
)

for row in "${rows[@]}"; do
  IFS='|' read -r name proc card <<<"$row"
  dir="$out/$name"
  mkdir -p "$dir"
  printf '%b\n' "$proc" >"$dir/proc_card.dat"
  args=("$dir/proc_card.dat" --out "$dir" --force --fixed-budget --neval 600 --niter 2 --seed 1 -j 1)
  [[ -n "$card" ]] && args+=(--run-card "$card")
  echo ">>> $name"
  valgrind --tool=callgrind --toggle-collect='*value_in_channel*' \
    --callgrind-out-file="$dir/callgrind.out" \
    "$bin" integrate "${args[@]}" >"$dir/run.log" 2>&1 ||
    { echo "!!! $name failed; see $dir/run.log"; tail -5 "$dir/run.log"; continue; }
  callgrind_annotate --inclusive=yes --threshold=100 "$dir/callgrind.out" 2>/dev/null |
    grep -oE '(vibegraph_lib|vibegraph)::[^ ]*' |
    sed -E 's/::h[0-9a-f]{16}$//; s/\[[^]]*\]$//' |
    sort -u >"$dir/functions.txt"
  echo "    $(wc -l <"$dir/functions.txt") crate functions"
done

# Union with the rows reaching each function.
for f in "$out"/*/functions.txt; do
  row=$(basename "$(dirname "$f")")
  sed "s/\$/\t$row/" "$f"
done | sort | awk -F'\t' '{a[$1] = a[$1] ? a[$1] "," $2 : $2} END {for (k in a) print k "\t" a[k]}' |
  sort >"$out/census.tsv"
echo ">>> $(wc -l <"$out/census.tsv") distinct crate functions in $out/census.tsv"
