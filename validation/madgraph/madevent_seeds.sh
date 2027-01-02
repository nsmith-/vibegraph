# Shared by the generators that bank a MadEvent reference: the per-seed runs
# (mes_run_seed) and the checks every banked run passes (mes_check_sigma,
# mes_check_events). Sourced, not run.
#
# The caching rule is the madgraph stage's: a process directory that exists is
# never regenerated, and a seed whose run already finished under the same run
# card is read back rather than re-run. Each finished run leaves
# `Events/run_<tag>/vg_seed_result.txt` holding its cross section, error, wall
# time, the SHA-256 of the run card it ran with, and results.dat's two integrals
# by name (`sigma=`, `modulus=`, of the weight and of its modulus); a later call
# with the same tag reuses it only when the card it would install hashes the same,
# so editing a committed run card re-runs every seed that read it. Only a run that
# passes the checks leaves a record. VG_FORCE=1 re-runs every seed regardless.
#
# The caller sets HERE (validation/madgraph) before sourcing.

mes_sha256() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d' ' -f1
  else
    shasum -a 256 "$1" | cut -d' ' -f1
  fi
}

# The LDFLAGS a madevent build needs. A proton run links MadEvent against
# LHAPDF's C++ glue, and the conda activation's own LDFLAGS suppresses the
# `STDLIB` line of MadGraph's make_opts (its `ifeq ($(origin LDFLAGS),undefined)`
# guard sees LDFLAGS as already set), so the C++ runtime is named here: libc++ on
# macOS, libstdc++ on Linux. Naming the other one fails the link (build.sh
# carries the full explanation).
mes_ldflags() {
  case "$(uname -s)" in
    Darwin) printf '%s -lc++\n' "${LDFLAGS:-}" ;;
    *) printf '%s -lstdc++\n' "${LDFLAGS:-}" ;;
  esac
}

# mes_silence_ui CFG — no browser page and no desktop notification from the runs of
# the process directory whose Cards/me5_configuration.txt CFG is. A generated
# directory carries its own copy of MadGraph's settings and `bin/generate_events`
# reads that copy, not the caller's environment; both default to on. The lines are
# rewritten, not uncommented, so the values hold whatever the file arrived with.
mes_silence_ui() {
  local cfg="$1"
  [ -f "$cfg" ] || return 0
  grep -vE '^\s*#?\s*(automatic_html_opening|notification_center)\s*=' "$cfg" > "$cfg.tmp" || true
  printf 'automatic_html_opening = False\nnotification_center = False\n' >> "$cfg.tmp"
  mv "$cfg.tmp" "$cfg"
}

# The run settings of a process directory: no desktop side effects (mes_silence_ui),
# multicore on NB_CORE cores.
mes_configure_dir() {
  local procdir="$1" nb_core="${2:-2}"
  local cfg="$procdir/Cards/me5_configuration.txt"
  mes_silence_ui "$cfg"
  grep -vE '^\s*#?\s*(run_mode|nb_core)\s*=' "$cfg" > "$cfg.tmp" || true
  printf 'run_mode = 2\nnb_core = %s\n' "$nb_core" >> "$cfg.tmp"
  mv "$cfg.tmp" "$cfg"
}

# Generate one process directory unless it exists. `lines` are the proc card's
# lines after `import model sm`, `;`-separated. The generated default run card is
# kept as Cards/run_card_default.dat. VG_MG5_ROOT, when set, names the MadGraph
# tree mg5_pinned.sh runs.
mes_generate_dir() {
  local procdir="$1" lines="$2" nb_core="${3:-2}"
  if [ ! -f "$procdir/bin/generate_events" ]; then
    echo ">>> generating '$lines' into $procdir ..." >&2
    local script
    script="$(mktemp "${TMPDIR:-/tmp}/vg_seeds_XXXXXX")"
    {
      printf 'import model sm\n'
      printf '%s\n' "$lines" | tr ';' '\n'
      printf 'output %s -nojpeg\n' "$procdir"
    } > "$script"
    bash "$HERE/mg5_pinned.sh" "$script" >&2
    rm -f "$script"
    cp "$procdir/Cards/run_card.dat" "$procdir/Cards/run_card_default.dat"
  else
    echo ">>> $procdir exists, not regenerated" >&2
  fi
  mes_configure_dir "$procdir" "$nb_core"
}

# Write `src` into `dst` with `overrides` (`key=value;...`) and iseed applied. A
# key the card does not carry is appended.
mes_install_card() {
  python3 - "$1" "$2" "$3" "$4" <<'PY'
import re, sys
src, dst, overrides, seed = sys.argv[1:5]
text = open(src).read()
pairs = [kv.split("=", 1) for kv in overrides.split(";") if kv] + [["iseed", seed]]
for key, value in pairs:
    pat = r"^\s*\S+\s*=\s*%s\b" % re.escape(key)
    text, n = re.subn(pat, "  %s = %s" % (value, key), text, flags=re.M | re.I)
    assert n <= 1, "%s found %d times" % (key, n)
    if n == 0:
        text += "  %s = %s\n" % (value, key)
open(dst, "w").write(text)
PY
}

# What a finished run has to hold. MadGraph exits 0 on runs that computed nothing
# (a failed link, or a parallel compile that lost the `libgammaUPC.a` race and
# left an empty results.dat), so an exit status is not evidence of a result.

# mes_check_sigma RESULTS — the first line of RESULTS holds a positive finite
# cross section and a finite error, which are printed as `<value> <err>`. RESULTS
# is a results.dat, or a seed record, whose line starts the same way.
#
# A results.dat starts with the integral of the weight's modulus and its error, and
# has the cross section itself in its tenth column (sum_html.py's
# write_results_dat). The value printed is the tenth. A run in which the two differ
# by more than a quarter of the error is refused: its process has negative weights,
# and no caller here reads a signed cross section. A smaller difference is MadGraph's
# rounding, or a parton density that dips below zero. mes_integrals prints both.
mes_check_sigma() {
  python3 - "$1" <<'PY'
import math, sys
results = sys.argv[1]
try:
    with open(results) as f:
        fields = f.readline().split()
    modulus, err = (float(f.replace("D", "E")) for f in fields[:2])
    value = float(fields[9].replace("D", "E")) if len(fields) >= 10 else modulus
except (OSError, ValueError) as e:
    sys.exit("!!! no cross section on the first line of %s: %s" % (results, e))
if abs(modulus - value) > max(0.25 * err, 2.5e-5 * modulus):
    sys.exit("!!! not one cross section on the first line of %s: sigma = %r, the integral of the "
             "modulus = %r, +- %r; the process has negative weights" % (results, value, modulus, err))
if not (math.isfinite(value) and value > 0 and math.isfinite(err)):
    sys.exit("!!! %s reports %r +- %r, not a positive finite cross section" % (results, value, err))
print("%.10g %.10g" % (value, err))
PY
}

# mes_integrals RESULTS — `sigma=<value> modulus=<value>` of a results.dat.
mes_integrals() {
  awk 'NR == 1 { gsub(/[dD]/, "E"); printf "sigma=%.10g modulus=%.10g\n", (NF >= 10 ? $10 : $1), $1 }' "$1"
}

# mes_check_events LHE NEVENTS — the gzipped event file LHE holds at least
# NEVENTS events; prints how many.
mes_check_events() {
  python3 - "$1" "$2" <<'PY'
import gzip, re, sys
lhe, nev = sys.argv[1], int(sys.argv[2])
event = re.compile(r"^\s*<event[\s>]")
try:
    with gzip.open(lhe, "rt") as f:
        n = sum(1 for line in f if event.match(line))
except (OSError, EOFError) as e:
    sys.exit("!!! cannot read the event file %s: %s" % (lhe, e))
if n < nev:
    sys.exit("!!! %s holds %d events, the run card asked for %d" % (lhe, n, nev))
print(n)
PY
}

# mes_check_run PROCDIR TAG NEVENTS — both checks on the run `run_<tag>` the
# directory made last. The event count is written to
# `Events/run_<tag>/vg_events_written.txt`.
mes_check_run() {
  local procdir="$1" tag="$2" nev="$3"
  local rundir="$procdir/Events/run_$tag" written
  mes_check_sigma "$procdir/SubProcesses/results.dat" > /dev/null || return 1
  written="$(mes_check_events "$rundir/unweighted_events.lhe.gz" "$nev")" || return 1
  echo "$written" > "$rundir/vg_events_written.txt"
}

# mes_card_nevents CARD — the event count a run card asks for.
mes_card_nevents() {
  local nev
  nev="$(awk '$2 == "=" && tolower($3) == "nevents" { print $1; exit }' "$1")"
  case "$nev" in
    '' | *[!0-9]*)
      echo "!!! no whole number for nevents in $1" >&2
      return 1
      ;;
  esac
  echo "$nev"
}

# mes_seed_kept PROCDIR TAG CARD [NEVENTS] — run `run_<tag>` finished under a run
# card byte-identical to CARD, its record holds a positive finite value, and
# (given NEVENTS) its event file is complete. Says why when a record exists and
# does not serve.
mes_seed_kept() {
  local rundir="$1/Events/run_$2" tag="$2" card="$3" nev="${4:-}"
  local record="$rundir/vg_seed_result.txt" sha
  [ "${VG_FORCE:-0}" != 1 ] && [ -s "$record" ] || return 1
  read -r _ _ _ sha _ < "$record"
  if [ "$sha" != "$(mes_sha256 "$card")" ]; then
    echo ">>> [$tag] cached under another run card" >&2
    return 1
  fi
  mes_check_sigma "$record" > /dev/null || return 1
  [ -z "$nev" ] || mes_check_events "$rundir/unweighted_events.lhe.gz" "$nev" > /dev/null
}

# mes_run_seed PROCDIR TAG LOG [NEVENTS] — run madevent once on the card already
# installed in the process directory and echo "<value> <err> <wall_s>" from
# results.dat (pb, or GeV for a decay). A kept run (mes_seed_kept) is read back
# instead. The run is refused, and no record written, unless results.dat holds a
# positive finite value and, given NEVENTS, the event file that many events. A
# caller whose events are read, or whose reference states their number, gives it.
mes_run_seed() {
  local procdir="$1" tag="$2" log="$3" nev="${4:-}"
  local rundir="$procdir/Events/run_$tag"
  local record="$rundir/vg_seed_result.txt"
  local results="$procdir/SubProcesses/results.dat"
  local value err wall card_sha
  # Before the run: MadEvent may rewrite the installed card.
  card_sha="$(mes_sha256 "$procdir/Cards/run_card.dat")"
  if mes_seed_kept "$procdir" "$tag" "$procdir/Cards/run_card.dat" "$nev"; then
    read -r value err wall _ < "$record"
    echo ">>> [$tag] cached: $value +- $err" >&2
    printf '%s %s %s\n' "$value" "$err" "$wall"
    return 0
  fi
  echo ">>> [$tag] madevent ..." >&2
  # The directory's previous run left its results.dat here; a run that wrote none
  # would otherwise report that one's value as its own.
  rm -rf "$rundir" "$results"
  local started scratch status=0
  started="$(date +%s)"
  # From a scratch working directory: a failed generate_events leaves an
  # ME5_debug link in whatever directory it was started from.
  scratch="$(mktemp -d "${TMPDIR:-/tmp}/vg_seed_cwd_XXXXXX")"
  (cd "$scratch" && LDFLAGS="$(mes_ldflags)" "$procdir/bin/generate_events" -f "run_$tag") \
    > "$log" 2>&1 || status=$?
  rm -rf "$scratch"
  if [ "$status" != 0 ]; then
    echo "!!! [$tag] generate_events failed; see $log" >&2
    tail -40 "$log" >&2
    return 1
  fi
  wall=$(($(date +%s) - started))
  [ -d "$rundir" ] || {
    echo "!!! [$tag] madevent wrote no $rundir" >&2
    return 1
  }
  local result
  if ! result="$(mes_check_sigma "$results")" ||
    { [ -n "$nev" ] && ! mes_check_events "$rundir/unweighted_events.lhe.gz" "$nev" > /dev/null; }; then
    echo "!!! [$tag] generate_events exited 0 without a usable run; see $log" >&2
    tail -40 "$log" >&2
    return 1
  fi
  printf '%s %s %s %s\n' "$result" "$wall" "$card_sha" "$(mes_integrals "$results")" > "$record"
  echo "$result $wall"
}

# mes_seed_key CARD TEMPLATE [INPUT...] — what a seed's value depends on beside the
# process directory's own code: the run card CARD, the param card of the directory
# TEMPLATE it is copied from, and each INPUT, a setting the caller applies to the copy.
mes_seed_key() {
  local card="$1" template="$2"
  shift 2
  cat "$card"
  echo "param_card $(mes_sha256 "$template/Cards/param_card.dat")"
  printf 'input %s\n' "$@"
}

# mes_run_fresh_seed TEMPLATE RUN CARD SEED LOG NEVENTS OUT — run SEED under the run card
# CARD as the first run of RUN, a copy of the process directory TEMPLATE that is deleted
# after it, and leave "<value> <err> <wall_s>" in OUT.txt. A seed whose OUT.key is the
# mes_seed_key of this call is kept; VG_FORCE=1 re-runs it.
mes_run_fresh_seed() {
  local template="$1" run="$2" card="$3" seed="$4" log="$5" nev="$6" out="$7"
  mes_seed_key "$card" "$template" > "$out.key.new"
  if [ "${VG_FORCE:-0}" != 1 ] && [ -s "$out.txt" ] && cmp -s "$out.key" "$out.key.new"; then
    echo ">>> [$(basename "$out")] cached" >&2
    return 0
  fi
  rm -rf "$run" "$out.key" "$out.txt"
  cp -a "$template" "$run"
  cp "$card" "$run/Cards/run_card.dat"
  mes_run_seed "$run" "$seed" "$log" "$nev" > "$out.txt" || return 1
  mv "$out.key.new" "$out.key"
  rm -rf "$run"
}

# mes_wait_below N LOGS — wait until fewer than N of the shell's background seeds run.
# Exits when one failed, naming the directory LOGS.
mes_wait_below() {
  while [ "$(jobs -rp | wc -l)" -ge "$1" ]; do
    wait -n || {
      echo "!!! a seed failed; see $2" >&2
      exit 1
    }
  done
}

# The `set` lines of a .mg5 script's launch block, comments dropped, one per
# line as the words after `set`. MadGraph reads `set KEY VALUE` and
# `set run_card KEY VALUE` as run-card settings, and `set BLOCK CODE... VALUE`
# and `set param_card BLOCK CODE... VALUE` (three words or more after `set`) as
# param-card ones.
mes_launch_set_lines() {
  sed -n '/^[[:space:]]*launch[[:space:]]*$/,/^[[:space:]]*done[[:space:]]*$/p' "$1" |
    sed 's/#.*//' | awk '$1 == "set" { $1 = ""; sub(/^ /, ""); print }'
}

# mes_launch_sets SCRIPT — the run-card settings of a .mg5 script's launch
# block, one `key value` per line. Param-card settings are left out: they are
# not run-card keys (mes_launch_param_sets lists them).
mes_launch_sets() {
  mes_launch_set_lines "$1" | awk '
    NF == 2 { print $1, $2 }
    NF == 3 && $1 == "run_card" { print $2, $3 }'
}

# mes_launch_param_sets SCRIPT — the param-card settings of a .mg5 script's
# launch block, one `block code... value` per line.
mes_launch_param_sets() {
  mes_launch_set_lines "$1" | awk '
    $1 == "param_card" { $1 = ""; sub(/^ /, ""); if (NF >= 3) print; next }
    NF >= 3 && $1 != "run_card" { print }'
}

# mes_check_param_card SCRIPT CARD — every param-card setting of SCRIPT's launch
# block is what the param card CARD says (block case-insensitive, `DECAY` widths
# included), so a run made on CARD is at the point SCRIPT describes. A script
# with no param-card setting passes: its card is the model's default one.
mes_check_param_card() {
  mes_launch_param_sets "$1" | python3 -c '
import sys
card, block, values = sys.argv[1], None, {}
for raw in open(card):
    words = raw.split("#")[0].split()
    if not words:
        continue
    head = words[0].lower()
    if head == "block":
        block = words[1].lower() if len(words) > 1 else None
    elif head == "decay":
        block = None
        if len(words) >= 3:
            values[("decay", words[1])] = words[2]
    elif block is not None:
        values[(block, " ".join(words[:-1]))] = words[-1]
bad = []
for line in sys.stdin:
    words = line.split()
    key = (words[0].lower(), " ".join(words[1:-1]))
    got = values.get(key)
    try:
        same = got is not None and float(got) == float(words[-1])
    except ValueError:
        same = got is not None and got.lower() == words[-1].lower()
    if not same:
        bad.append("%s %s: script %s, card %s" % (key[0], key[1], words[-1], got))
if bad:
    sys.exit("param card disagrees with the script launch block: " + "; ".join(bad))
' "$2"
}

# mes_check_card SCRIPT CARD [KEYS] — every launch-block setting of SCRIPT is
# what the run card CARD says, so a run made on CARD is the run SCRIPT describes.
# KEYS (space-separated) are left out: the ones the caller sets per run itself.
# A script with no setting left to compare is refused: the check would hold
# whatever CARD says.
mes_check_card() {
  mes_launch_sets "$1" | awk -v skip=" ${3:-} " 'index(skip, " " $1 " ") == 0' | python3 -c '
import re, sys
card = open(sys.argv[1]).read()
bad = []
compared = 0
for line in sys.stdin:
    key, want = line.split()
    compared += 1
    m = re.search(r"^\s*(\S+)\s*=\s*%s\b" % re.escape(key), card, re.M | re.I)
    got = m.group(1) if m else None
    try:
        same = got is not None and float(got) == float(want)
    except ValueError:
        same = got is not None and got.lower() == want.lower()
    if not same:
        bad.append("%s: script %s, card %s" % (key, want, got))
if not compared:
    sys.exit("no launch-block setting to compare (a bare `launch` line, then `set key value`)")
if bad:
    sys.exit("run card disagrees with the script launch block: " + "; ".join(bad))
' "$2"
}

# mes_p1d_tree WORK PATCH — a copy of the pinned MadGraph tree with PATCH
# applied, made once under WORK and printed. A copy that exists is reused only
# if it was made from this patch; the pinned checkout itself is never modified.
mes_p1d_tree() {
  local work="$1" patch_file="$2" tree stamp root
  root="$(cd "$HERE/../.." && pwd)"
  tree="$work/mg5amcnlo-p1d"
  stamp="$(mes_sha256 "$patch_file")"
  if [ ! -f "$tree/.vg_patch" ] || [ "$(cat "$tree/.vg_patch")" != "$stamp" ]; then
    echo ">>> copying the pinned MadGraph tree and applying $(basename "$patch_file")" >&2
    rm -rf "$tree"
    mkdir -p "$work"
    cp -a "$root/research/refs/mg5amcnlo" "$tree"
    rm -rf "$tree/aloha/__pycache__"
    find "$tree/models" -name aloha.pkl -delete
    patch -p1 -s -d "$tree" < "$patch_file"
    echo "$stamp" > "$tree/.vg_patch"
  fi
  echo "$tree"
}
