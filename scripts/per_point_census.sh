#!/usr/bin/env bash
# Census of the crate functions the per-point integrand executes.
#
# Runs `vibegraph integrate` under callgrind on a fixed set of rows, collecting
# only inside `value_in_channel` (which `value_in_channel_shared` and the
# trial loop of `generate` both reach), and prints every crate function that
# executed there (scripts/callgrind_crate_functions.pl), with the rows that
# reached it.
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
# name | proc card text | run card ('' = MadGraph's default card) | extra integrate arguments
rows=(
  "dy_mmll|import model sm\ngenerate p p > e+ e-|$mg/dy13_mmll_run_card.dat"
  "dy_unequal_beams|import model sm\ngenerate p p > e+ e-|$mg/dy_beams_6500_4000_run_card.dat"
  "llj_mlm_merged|import model sm\ngenerate p p > e+ e- @0\nadd process p p > e+ e- j @1|$mg/pp_to_llj_mlm_run_card.dat"
  "ttx_decay_chain_dyn|import model sm\ngenerate p p > t t~, t > b e+ ve, t~ > b~ mu- vm~|$mg/decay_chain_pp13_dyn_run_card.dat"
  "jj_default|import model sm\ngenerate p p > j j|"
  "ee_mumu|import model sm\ngenerate e+ e- > mu+ mu-|"
  "ee_uuxg|import model sm\ngenerate e+ e- > u u~ g|$mg/config_share_ee_uuxg_run_card.dat"
  "dy_breit_wigner_tau|import model sm\ngenerate p p > e+ e-|$mg/dy13_mmll_run_card.dat|--map-tau breit-wigner"
  "zz_identical_decays|import model sm\ngenerate p p > z z, z > e+ e-, z > e+ e-|$mg/decay_chain_pp13_run_card.dat"
  "onshell_veto|import model sm\ngenerate p p > e+ e- mu+ mu- \$ z|"
  "ud_sde_strategy_2|import model sm\ngenerate u d > e+ e- u d QCD=0|$mg/output/ud_to_epemud_qcd0/Cards/run_card.dat"
  "top_decay|import model sm\ngenerate t > b e+ ve|"
  "zj_closed_form_scale|import model sm\ngenerate p p > z j|$mg/output/pp_to_zj_dsc3/Cards/run_card.dat"
)
# CENSUS_ROWS="a b" runs only the named rows; the union below reads every row
# directory present under <out-dir>.
only=" ${CENSUS_ROWS:-} "

for row in "${rows[@]}"; do
  IFS='|' read -r name proc card extra <<<"$row"
  [[ "$only" == "  " || "$only" == *" $name "* ]] || continue
  dir="$out/$name"
  mkdir -p "$dir"
  printf '%b\n' "$proc" >"$dir/proc_card.dat"
  args=("$dir/proc_card.dat" --out "$dir" --force --fixed-budget --neval 600 --niter 2 --seed 1 -j 1)
  [[ -n "$card" ]] && args+=(--run-card "$card")
  # shellcheck disable=SC2206 # extra arguments are space-separated flags
  [[ -n "${extra:-}" ]] && args+=($extra)
  echo ">>> $name"
  # A run can end in a refusal (too few points carrying weight at this tiny
  # budget) after the integration ran; the profile of the points it evaluated
  # is still the census, so the status is recorded rather than acted on.
  status=0
  valgrind --tool=callgrind --toggle-collect='*value_in_channel*' \
    --callgrind-out-file="$dir/callgrind.out" \
    "$bin" integrate "${args[@]}" >"$dir/run.log" 2>&1 || status=$?
  echo "    exit $status; $(grep -m1 -o 'passed the cuts[^;]*\|[0-9]* of [0-9]* integration points passed the cuts' "$dir/run.log" || true)"
  perl scripts/callgrind_crate_functions.pl "$dir/callgrind.out" >"$dir/functions.txt"
  echo "    $(wc -l <"$dir/functions.txt") crate functions"
done

# Union with the rows reaching each function.
for f in "$out"/*/functions.txt; do
  row=$(basename "$(dirname "$f")")
  sed "s/\$/\t$row/" "$f"
done | sort | awk -F"\t" '{k = $1 "\t" $2; a[k] = a[k] ? a[k] "," $3 : $3} END {for (k in a) print k "\t" a[k]}' |
  sort >"$out/census.tsv"
echo ">>> $(wc -l <"$out/census.tsv") distinct crate functions in $out/census.tsv"
