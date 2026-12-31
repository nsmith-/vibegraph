# shellcheck shell=bash
# What the aMC@NLO generators share. Sourced after build.sh, by a script that
# sets HERE to this directory.

# nlo_stage_pdf WORK [SET...] — point LHAPDF at pinned sets (default: the one
# pinned leading-order set; an empty SET is skipped, for a run without a PDF).
#
# MadGraph installs a missing set into the first directory of LHAPDF_DATA_PATH
# that holds a pdfsets.index, and looks for the set nowhere else. The set index
# lives in the environment's own data directory, so naming that directory would
# make a run download a second copy into it. This one holds the index beside
# links to the pinned sets.
nlo_stage_pdf() {
  local data="$1/lhapdf" name set
  shift
  [ $# -gt 0 ] || set -- NNPDF23_lo_as_0130_qed
  mkdir -p "$data"
  cp "$(lhapdf-config --datadir)"/{lhapdf.conf,pdfsets.index} "$data/"
  for name in "$@"; do
    [ -n "$name" ] || continue
    set="$(cd "$HERE/../pdf" && pwd)/$name"
    [ -d "$set" ] || { echo "!!! no PDF set at $set (validation/pdf/fetch.sh $name)" >&2; return 1; }
    ln -sfn "$set" "$data/$name"
  done
  export LHAPDF_DATA_PATH="$data"
}

# nlo_generate WORK NAME SCRIPT CORES — generate scripts/SCRIPT.mg5 into
# WORK/NAME unless it exists, set up to run on CORES cores without a browser and
# to fill no histogram. Ninja and COLLIER are off (left on, MadGraph downloads
# and builds both at every loop output).
nlo_generate() {
  local work="$1" name="$2" script="$3" cores="$4" dir driver full cfg
  dir="$work/$name"
  [ -x "$dir/bin/calculate_xsect" ] && return 0
  mkdir -p "$work"
  driver="$(script_driver "$HERE/scripts/$script.mg5" "$dir" "$work/models")"
  full="$work/$name.mg5"
  {
    printf 'set fastjet %s --no_save\n' "$(command -v fastjet-config || echo None)"
    printf 'set lhapdf %s --no_save\n' "$(command -v lhapdf-config)"
    printf 'set ninja None --no_save\nset collier None --no_save\n'
    cat "$driver"
  } > "$full"
  rm -f "$driver"
  echo ">>> [$name] generating"
  timeout -k 60 "${VG_NLO_GENERATE_TIMEOUT:-2h}" \
    bash "$HERE/mg5_pinned.sh" "$full" > "$work/$name.generate.log" 2>&1 || {
    echo "!!! [$name] MadGraph ended with $? (124: time limit); see $work/$name.generate.log" >&2
    rm -rf "$dir"  # half written, and the next call would take it for finished
    return 1
  }
  [ -x "$dir/bin/calculate_xsect" ] || {
    echo "!!! [$name] no process directory; see $work/$name.generate.log" >&2
    return 1
  }
  cfg="$dir/Cards/amcatnlo_configuration.txt"
  grep -vE '^\s*#?\s*(automatic_html_opening|notification_center|run_mode|nb_core)\s*=' "$cfg" > "$cfg.tmp"
  printf 'automatic_html_opening = False\nnotification_center = False\nrun_mode = 2\nnb_core = %s\n' "$cores" >> "$cfg.tmp"
  mv "$cfg.tmp" "$cfg"
  cat > "$dir/Cards/FO_analyse_card.dat" <<'EOF'
FO_ANALYSIS_FORMAT = none
FO_EXTRALIBS =
FO_EXTRAPATHS =
FO_INCLUDEPATHS =
FO_ANALYSE =
EOF
}
