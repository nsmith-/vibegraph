#!/usr/bin/env bash
# MadEvent cross sections for decay-chain processes (`p p > t t~, t > w+ b, ...`).
#
# A decay chain is a process whose decaying legs are forced on shell: MadEvent
# flags each decay's propagator `gForceBW = 1` and `cut_bw` (myamp.f) rejects a
# point whose resonance mass lies outside `bwcutoff` widths of its pole. The
# gated quantity is that decay-chain cross section itself, not sigma x BR.
#
# Rows, on `import model sm` (restrict_default) but for the two `_mssm` ones, each over its
# seeds (five by default; one MadEvent run is one draw, and the gate reads the seed spread as
# well as the quoted error):
#
#   zz_emu          e+ e- > z z, z > e+ e-, z > mu+ mu-              ee500
#   zz_emu_cut      the same with cut_decays = T                      ee500_cutdecays
#   ttx_wb          e+ e- > t t~, t > w+ b, t~ > w- b~                ee500
#   ttx_wb_narrow   the same at a top width of 2e-7 of its mass       ee500
#   ttx_nested      e+ e- > t t~, (t > w+ b, w+ > e+ ve), t~ > w- b~  ee500
#   pp_ttx_lep      p p > t t~, t > b e+ ve, t~ > b~ mu- vm~          pp13
#   zz_ee           e+ e- > z z, z > e+ e-                            ee500
#   gg_zuu          g g > z u u~, z > u u~                            gg_zuu
#   gg_zuu_cut      the same with cut_decays = T                      gg_zuu_cutdecays
#   squarks_mssm    p p > ur ur~, ur > u n1, ur~ > u~ n1              pp13
#   x1pn2_mssm      p p > x1+ n2, x1+ > w+ n1, n2 > ta1+ ta-          pp13
#
# The `_mssm` rows are on MadGraph's own `MSSM_SLHA2`: a boson stitched with a Majorana
# fermion in each decay, and two fermions stitched, one of them a Majorana.
#
# `gg_zuu` and `gg_zuu_cut` are banked from an earlier MadEvent run (iseed 1-5,
# hard_survey 2; the rows' notes give its provenance), not from a default run of this
# script; name them in ROWS to run them here.
#
# `zz_emu_cut` is banked over twenty seeds (20260926..20260945, its own list
# below): MadEvent's seeds on it scatter four times wider than they quote, with
# a one-sided low tail, and five of them read χ²/dof 90.
#
# `zz_ee` has identical particles across its two decays. MadGraph keeps one
# pairing of the four leptons and divides by `identical_decay_chain_factor`;
# vibegraph keeps both pairings and their interference, so that row is
# informational.
#
# `ttx_wb_narrow` puts both tops below MadEvent's `small_width_treatment` floor of
# 1e-6, where MadEvent floors the width in the propagator and in the window alike. Its
# cross section is unphysically large, the partial width being the usual one.
#
# The run cards are the committed decay_chain_*_run_card.dat, copied verbatim
# into each process directory, so both sides read the same beams, cuts and
# scales. Only a handful of scalars are committed (decay_chain_sigma_reference.json);
# the process directories and runs stay in DECAY_CHAIN_WORK (default
# validation/madgraph/work/decay_chain_sigma), cached as madevent_seeds.sh
# describes.
#
# Usage: pixi run -e madgraph generate-decay-chain-sigma
#        ROWS="zz_emu ttx_wb" SEEDS="1 2" ... to run a subset; rows not run keep
#        their committed entries, and a row that is run is replaced by the seeds
#        of this invocation.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
. "$HERE/madevent_seeds.sh"
OUT="${DECAY_CHAIN_WORK:-$HERE/work/decay_chain_sigma}"
RESULT_JSON="${RESULT_JSON:-$HERE/decay_chain_sigma_reference.json}"
# SEEDS, when set, replaces every row's list; otherwise a row runs its own list,
# or DEFAULT_SEEDS.
USER_SEEDS="${SEEDS:-}"
DEFAULT_SEEDS="$(seq -f '%.0f' -s " " 20260926 20260930)"

LHAPDF_DATA_PATH="$ROOT/validation/pdf"
if command -v lhapdf-config >/dev/null 2>&1; then
  LHAPDF_DATA_PATH="$LHAPDF_DATA_PATH:$(lhapdf-config --datadir)"
fi
export LHAPDF_DATA_PATH

mkdir -p "$OUT"

# name|process|run card|seeds (empty: DEFAULT_SEEDS)|model (empty: sm)|widths set in
# the model's default param card, `pdg=GeV ...` (empty: none)
ALL_ROWS=(
  "zz_emu|e+ e- > z z, z > e+ e-, z > mu+ mu-|decay_chain_ee500_run_card.dat|"
  "zz_emu_cut|e+ e- > z z, z > e+ e-, z > mu+ mu-|decay_chain_ee500_cutdecays_run_card.dat|$(seq -f '%.0f' -s " " 20260926 20260945)"
  "ttx_wb|e+ e- > t t~, t > w+ b, t~ > w- b~|decay_chain_ee500_run_card.dat|"
  "ttx_wb_narrow|e+ e- > t t~, t > w+ b, t~ > w- b~|decay_chain_ee500_run_card.dat|||6=3.46e-05"
  "ttx_nested|e+ e- > t t~, (t > w+ b, w+ > e+ ve), t~ > w- b~|decay_chain_ee500_run_card.dat|"
  "pp_ttx_lep|p p > t t~, t > b e+ ve, t~ > b~ mu- vm~|decay_chain_pp13_run_card.dat|"
  "zz_ee|e+ e- > z z, z > e+ e-|decay_chain_ee500_run_card.dat|"
  "gg_zuu|g g > z u u~, z > u u~|decay_chain_gg_zuu_run_card.dat|1 2 3 4 5"
  "gg_zuu_cut|g g > z u u~, z > u u~|decay_chain_gg_zuu_cutdecays_run_card.dat|1 2 3 4 5"
  "squarks_mssm|p p > ur ur~, ur > u n1, ur~ > u~ n1|decay_chain_pp13_run_card.dat|1 2 3 4 5|MSSM_SLHA2"
  "x1pn2_mssm|p p > x1+ n2, x1+ > w+ n1, n2 > ta1+ ta-|decay_chain_pp13_run_card.dat|1 2 3 4 5|MSSM_SLHA2"
)
SELECTED="${ROWS:-zz_emu zz_emu_cut ttx_wb ttx_wb_narrow ttx_nested pp_ttx_lep zz_ee squarks_mssm x1pn2_mssm}"

# install_widths PROCDIR WIDTHS — the directory's default param card with the DECAY
# entry of each `pdg=GeV` in WIDTHS replaced.
install_widths() {
  local cards="$1/Cards"
  [ -f "$cards/param_card_vg_default.dat" ] || cp "$cards/param_card.dat" "$cards/param_card_vg_default.dat"
  python3 - "$cards/param_card_vg_default.dat" "$cards/param_card.dat" "$2" <<'PY'
import re, sys
src, dst, widths = sys.argv[1:4]
text = open(src).read()
for pair in widths.split():
    pdg, width = pair.split("=")
    text, n = re.subn(r"^DECAY\s+%s\s+\S+" % re.escape(pdg), "DECAY %s %s" % (pdg, width), text, flags=re.M)
    assert n == 1, "DECAY %s found %d times in %s" % (pdg, n, src)
open(dst, "w").write(text)
PY
}

RESULTS="$OUT/rows_$$.txt"
: > "$RESULTS"
for row in "${ALL_ROWS[@]}"; do
  IFS='|' read -r name process card row_seeds model widths <<< "$row"
  case " $SELECTED " in *" $name "*) ;; *) continue ;; esac
  # The widths are in the directory's name because a kept run is recognised by its run
  # card alone.
  procdir="$OUT/chain_${name%_cut}${widths:+_${widths//[= ]/_}}"
  mes_generate_dir "$procdir" "${model:+import model $model;}generate $process"
  [ -z "$widths" ] || install_widths "$procdir" "$widths"
  seeds="${USER_SEEDS:-${row_seeds:-$DEFAULT_SEEDS}}"
  for seed in $seeds; do
    mes_install_card "$HERE/$card" "$procdir/Cards/run_card.dat" "" "$seed"
    nev="$(mes_card_nevents "$procdir/Cards/run_card.dat")"
    result="$(mes_run_seed "$procdir" "${name}_$seed" "$OUT/chain_${name}_$seed.log" "$nev")"
    read -r sigma err wall <<< "$result"
    printf '%s|%s|%s|%s|%s|%s|%s|%s|%s\n' "$name" "$process" "$card" "$seed" "$sigma" "$err" "$wall" "$model" "$widths" | tee -a "$RESULTS" >&2
  done
done

python3 - "$RESULTS" "$RESULT_JSON" "$ROOT/research/refs/mg5amcnlo/VERSION" <<'PY'
import json, os, re, sys
rows_path, out_path, version_path = sys.argv[1:4]
old = json.load(open(out_path))["rows"] if os.path.exists(out_path) else {}
rows = {}
for line in open(rows_path):
    name, process, card, seed, sigma, err, wall, model, widths = line.rstrip("\n").split("|")
    row = rows.setdefault(name, {"process": process, **({"model": model} if model else {}),
                                **({"widths": {k: float(v) for k, v in
                                               (w.split("=") for w in widths.split())}}
                                   if widths else {}),
                                "run_card": card, "runs": []})
    row["runs"].append({"iseed": int(seed), "sigma_pb": float(sigma), "err_pb": float(err),
                        "wall_s": int(wall)})
version = re.search(r"version\s*=\s*(\S+)", open(version_path).read()).group(1)
out = {
    "_comment": "MadEvent decay-chain cross sections (pb) on `import model sm`, or on the "
                "row's `model` from the pinned MadGraph's models/, one run per iseed, "
                "at the model's default param card with the row's `widths` (GeV, by PDG code) set, "
                "each of the run card's 10k unweighted events. wall_s is the whole "
                "generate_events call on two cores, survey and refine included. Generated by "
                "validation/madgraph/gen_decay_chain_sigma.sh.",
    "mg_version": version,
    "rows": dict(old, **rows),
}
json.dump(out, open(out_path, "w"), indent=2)
print("wrote", out_path)
PY
rm -f "$RESULTS"
