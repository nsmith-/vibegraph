#!/usr/bin/env bash
# Exercises the results checks of validation/madgraph/madevent_seeds.sh, and of
# the generators that source it, against a stub MadGraph that exits 0 whatever
# it left behind.
#
# Usage: bash scripts/test-madevent-checks.sh
#
# The generators run from a throwaway copy of validation/madgraph/*.sh, so what
# is tested is each script's own handling of a bad run. No MadGraph, no data.
set -uo pipefail

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
export TMPDIR="$work/tmp"
mkdir -p "$TMPDIR"
failures=0

fail() {
  echo "FAIL: $1"
  failures=$((failures + 1))
}

# The tree the generators run in: their scripts and cards, a stub mg5_pinned.sh.
root="$work/repo"
mg="$root/validation/madgraph"
mkdir -p "$mg/scripts" "$mg/patches" "$mg/wrappers" "$root/research/refs/mg5amcnlo" \
  "$root/validation/pdf" "$work/bin"
cp "$repo"/validation/madgraph/*.sh "$repo"/validation/madgraph/*_run_card.dat \
  "$repo"/validation/madgraph/*.py "$mg/"
cp "$repo"/validation/madgraph/scripts/{pp_to_llj_mlm,ee_to_mumua}.mg5 "$work/"
echo 'version = 0.0.0' > "$root/research/refs/mg5amcnlo/VERSION"
echo 'exit 0' > "$mg/wrappers/ktdump_apply.sh"

# What a stubbed launch leaves, per STUB_RUN: `good`, or one defect. `short` is
# one event fewer than the installed run card asks for.
export STUB="$work/stub_run.sh"
cat > "$STUB" <<'S'
#!/usr/bin/env bash
d="$1" run="$2"
echo run >> "$d/launches"
mkdir -p "$d/Events/$run" "$d/SubProcesses"
results="$d/SubProcesses/results.dat"
events="$(awk '$3 == "nevents" { print $1 }' "$d/Cards/run_card.dat")"
# MadGraph's columns: the modulus and its error first, the cross section tenth.
line() { echo "$1 $2 0.0 1000 100 0 25 0.0 0.0 $3 0.0 0.0 0" > "$results"; }
case "$STUB_RUN" in
  good) line 1.5D+00 2.0e-02 1.5D+00 ;;
  rounded) line 0.35846E+01 0.5E-02 0.35845E+01 ;;
  signed) line 0.92843E-01 0.22213E-03 0.36759E-01 ;;
  cancelled) line 0.92843E-01 0.22213E-03 -0.1E-01 ;;
  none) ;;
  empty) : > "$results" ;;
  blank) echo > "$results" ;;
  nan) echo 'NaN NaN' > "$results" ;;
  zero) echo '0.0 0.0' > "$results" ;;
  negative) echo '-1.5 0.1' > "$results" ;;
  inf) echo 'Infinity 0.1' > "$results" ;;
  short) echo '1.5 0.02' > "$results"; events=$((events - 1)) ;;
  noevents) echo '1.5 0.02' > "$results"; events=0 ;;
esac
if [ "$events" -gt 0 ]; then
  awk -v n="$events" 'BEGIN { for (i = 0; i < n; i++) print "<event>\n</event>" }' |
    gzip > "$d/Events/$run/unweighted_events.lhe.gz"
fi
exit 0
S

# A process directory holding what the generators read from one, whose
# bin/generate_events is the stub. It finds its own directory, so that a copy of
# the directory runs itself.
export STUB_DIR="$work/stub_dir.sh"
cat > "$STUB_DIR" <<'S'
#!/usr/bin/env bash
d="$1"
mkdir -p "$d/bin" "$d/Cards" "$d/SubProcesses/P1" "$d/Events" "$d/Source"
printf '  25 = nevents ! events\n  0 = iseed\n  1 = sde_strategy\n' > "$d/Cards/run_card.dat"
echo 'nb_core = 1' > "$d/Cards/me5_configuration.txt"
echo "${STUB_VERSION:-3.7.1}" > "$d/MGMEVersion.txt"
printf '      dummy_cuts=.true.\n' > "$d/SubProcesses/dummy_fct.f"
printf 'DATA (IDUP(I,1,1),I=1,5)/ -11, 11, -13, 13, 22/\nDATA (IDUP(I,1,1),I=1,6)/ -11, 11, -13, 13, -15, 15/\n' \
  > "$d/SubProcesses/P1/leshouche.inc"
: > "$d/SubProcesses/P1/configs.inc"
: > "$d/SubProcesses/P1/matrix1_orig.f"
: > "$d/SubProcesses/P1/symfact.dat"
echo '  127 1.0 # cleQt1Re' > "$d/Cards/param_card.dat"
: > "$d/SubProcesses/proc_characteristics"
: > "$d/Source/run_card.inc"
cat > "$d/bin/generate_events" <<'G'
#!/usr/bin/env bash
bash "$STUB" "$(cd "$(dirname "$0")/.." && pwd)" "$2"
G
chmod +x "$d/bin/generate_events"
S

# The stub generator: writes the directory the script's `output` line names, and
# runs it once when the script has a launch. Also the packaged mg5_aMC on PATH.
cat > "$mg/mg5_pinned.sh" <<'S'
#!/usr/bin/env bash
out="$(awk '$1 == "output" { print $2 }' "$1")"
bash "$STUB_DIR" "$out"
if grep -q '^launch' "$1"; then bash "$STUB" "$out" run_01; fi
exit 0
S
cp "$mg/mg5_pinned.sh" "$work/bin/mg5_aMC"
chmod +x "$work/bin/mg5_aMC"
export PATH="$work/bin:$PATH"

SIGMA_DEFECTS="none empty blank nan zero negative inf signed cancelled"
EVENT_DEFECTS="short noevents"

# ── mes_run_seed ─────────────────────────────────────────────────────────────

HERE="$mg"
# shellcheck source=../validation/madgraph/madevent_seeds.sh
. "$mg/madevent_seeds.sh"

seed_dir="$work/seed"
run_seed() { # stub-run tag [nevents]
  STUB_RUN="$1" mes_run_seed "$seed_dir" "$2" "$work/log" ${3:+"$3"} 2>"$work/err"
}
launches() { wc -l < "$1/launches" 2>/dev/null | tr -d ' ' || echo 0; }

bash "$STUB_DIR" "$seed_dir"
out="$(run_seed good a 25)" || fail "mes_run_seed refused a good run: $(cat "$work/err")"
[[ "$out" =~ ^1\.5\ 0\.02\ [0-9]+$ ]] || fail "mes_run_seed printed '$out' for 1.5D+00 2.0e-02"
grep -q ' sigma=1.5 modulus=1.5$' "$seed_dir/Events/run_a/vg_seed_result.txt" || fail "the record names no integrals"
before="$(launches "$seed_dir")"
run_seed good a 25 >/dev/null || fail "mes_run_seed did not read a good run back"
[ "$(launches "$seed_dir")" = "$before" ] || fail "mes_run_seed re-ran a kept run"

out="$(run_seed rounded r)" || fail "a difference in the last digit was refused: $(cat "$work/err")"
[[ "$out" =~ ^3\.5845\ 0\.005\  ]] || fail "mes_run_seed printed '$out', not the cross section column"
grep -q ' sigma=3.5845 modulus=3.5846$' "$seed_dir/Events/run_r/vg_seed_result.txt" || fail "the record does not name both integrals"

for defect in $SIGMA_DEFECTS; do
  # The directory holds the good run's results.dat, which `none` must not read.
  out="$(run_seed "$defect" "$defect")" && fail "mes_run_seed accepted a run with $defect: '$out'"
  grep -q 'cross section' "$work/err" || fail "$defect was refused for another reason: $(cat "$work/err")"
  [ ! -e "$seed_dir/Events/run_$defect/vg_seed_result.txt" ] || fail "mes_run_seed recorded a run with $defect"
  run_seed good "$defect" >/dev/null || fail "a good run after $defect was refused"
done
for defect in $EVENT_DEFECTS; do
  run_seed "$defect" "$defect" 25 >/dev/null && fail "mes_run_seed accepted $defect with an event count"
  grep -q 'event' "$work/err" || fail "$defect was refused for another reason: $(cat "$work/err")"
  [ ! -e "$seed_dir/Events/run_$defect/vg_seed_result.txt" ] || fail "mes_run_seed recorded a run with $defect"
  run_seed "$defect" "${defect}_sigma" >/dev/null || fail "$defect was refused without an event count"
done

# A record an unusable run left earlier is not read back.
card_sha="$(mes_sha256 "$seed_dir/Cards/run_card.dat")"
mkdir -p "$seed_dir/Events/run_old"
echo "0 0 12 $card_sha" > "$seed_dir/Events/run_old/vg_seed_result.txt"
# (No event count: the missing event file would refuse it too.)
out="$(run_seed good old)"
[[ "$out" =~ ^1\.5\  ]] || fail "a zero-valued record was read back: '$out'"
echo "ok: mes_run_seed"

# ── mes_check_run and mes_card_nevents ───────────────────────────────────────

for defect in good $SIGMA_DEFECTS $EVENT_DEFECTS; do
  rm -rf "$seed_dir"
  bash "$STUB_DIR" "$seed_dir"
  STUB_RUN="$defect" bash "$STUB" "$seed_dir" run_c
  if mes_check_run "$seed_dir" c 25 2>/dev/null; then got=good; else got=bad; fi
  if [ "$defect" = good ]; then want=good; else want=bad; fi
  [ "$got" = "$want" ] || fail "mes_check_run read a $defect run as $got"
  if [ "$defect" = good ] && [ "$(cat "$seed_dir/Events/run_c/vg_events_written.txt")" != 25 ]; then
    fail "mes_check_run did not record the event count"
  fi
done
[ "$(mes_card_nevents "$mg/dy13_default_run_card.dat")" -gt 0 ] || fail "no nevents in a committed card"
echo '  x = nevents' > "$work/card"
mes_card_nevents "$work/card" >/dev/null 2>&1 && fail "mes_card_nevents accepted a non-number"
echo "ok: mes_check_run, mes_card_nevents"

# ── mes_run_fresh_seed ───────────────────────────────────────────────────────

fresh="$work/fresh" # its template, card, and results
mkdir -p "$fresh"
bash "$STUB_DIR" "$fresh/template"
echo '  25 = nevents' > "$fresh/card"
fresh_seed() { # stub-run — prints what the call says, and leaves whether it ran in $fresh/ran
  rm -f "$fresh/ran"
  sed "s|^bash |touch '$fresh/ran'; bash |" "$work/generate_events" > "$fresh/template/bin/generate_events"
  STUB_RUN="$1" mes_run_fresh_seed "$fresh/template" "$fresh/run" "$fresh/card" 7 "$work/log" 25 \
    "$fresh/seed" 2>"$work/err"
}
cp "$fresh/template/bin/generate_events" "$work/generate_events"
fresh_seed good || fail "mes_run_fresh_seed refused a good run: $(cat "$work/err")"
[[ "$(cat "$fresh/seed.txt")" =~ ^1\.5\ 0\.02\  ]] || fail "mes_run_fresh_seed left '$(cat "$fresh/seed.txt")'"
[ ! -e "$fresh/run" ] || fail "mes_run_fresh_seed kept its copy of the process directory"
fresh_seed good
[ ! -e "$fresh/ran" ] || fail "mes_run_fresh_seed re-ran a kept seed"
echo '  127 2.0 # cleQt1Re' > "$fresh/template/Cards/param_card.dat"
fresh_seed good
[ -e "$fresh/ran" ] || fail "mes_run_fresh_seed read a seed back under another param card"
echo '  26 = nevents' > "$fresh/card"
fresh_seed none && fail "mes_run_fresh_seed accepted a run without a result"
[ -e "$fresh/ran" ] || fail "mes_run_fresh_seed read a seed back under another run card"
fresh_seed good || fail "a good run after a failed one was refused: $(cat "$work/err")"
[ -e "$fresh/ran" ] || fail "mes_run_fresh_seed kept a failed seed"
[ "$(mes_seed_key "$fresh/card" "$fresh/template" a '')" != "$(mes_seed_key "$fresh/card" "$fresh/template" '' a)" ] ||
  fail "mes_seed_key does not tell its inputs apart"
echo "ok: mes_run_fresh_seed"

# ── build.sh ─────────────────────────────────────────────────────────────────

printf 'generate e+ e- > mu+ mu-\noutput row -nojpeg\nlaunch\n  set ebeam1 45\n  done\n' > "$mg/scripts/row.mg5"
build() { STUB_RUN="$1" bash "$mg/build.sh" > "$work/out" 2>&1; }
for defect in $SIGMA_DEFECTS $EVENT_DEFECTS; do
  rm -rf "$mg/output"
  build "$defect" && fail "build.sh accepted a launch with $defect"
  grep -q 'row.mg5 exited 0 without a usable run' "$work/out" || fail "build.sh stopped for another reason on $defect: $(cat "$work/out")"
  grep -q 'Completed: row.mg5' "$work/out" && fail "build.sh reported $defect as completed"
  [ ! -e "$mg/output/row" ] || fail "build.sh left a $defect row where the next build skips it"
  [ -f "$mg/output/failed/row/build.log" ] || fail "build.sh kept no log of a $defect row"
done
build good || fail "build.sh refused the row's good run after a failed one: $(cat "$work/out")"
grep -q 'Completed: row.mg5' "$work/out" || fail "build.sh did not build the row after a failed one"

# A script that only writes a process directory has no run to check.
rm -rf "$mg/output"
printf 'generate e+ e- > mu+ mu-\noutput row -nojpeg\n' > "$mg/scripts/row.mg5"
build none || fail "build.sh refused a row without a launch: $(cat "$work/out")"

# The rows build.sh expects no run from: accepted without a result, and exactly
# the manifest's fixed-beam 2 -> 1 rows that have a launch.
rm -rf "$mg/output" "$mg"/scripts/*
no_run="$(sed -n 's/^NO_RUN_ROWS=(\(.*\))$/\1/p' "$mg/build.sh")"
for row in $no_run; do
  printf 'generate g g > h\noutput %s -nojpeg\nlaunch\n  done\n' "$row" > "$mg/scripts/$row.mg5"
done
build none || fail "build.sh refused a row that has no phase space: $(cat "$work/out")"
python3 - "$repo" $no_run <<'PY' || fail "NO_RUN_ROWS is not the manifest's list"
import pathlib, re, sys, tomllib
repo, listed = pathlib.Path(sys.argv[1]), set(sys.argv[2:])
expected = set()
for row in tomllib.loads((repo / "validation/manifest.toml").read_text())["process"]:
    if row.get("n_final") != 1 or "script" not in row:
        continue
    script = (repo / row["script"]).read_text()
    if re.search(r"^\s*launch\b", script, re.M) and re.search(r"^\s*set lpp1 0\b", script, re.M):
        expected.add(row["key"])
        assert row["categories"]["integrals"]["tier"] == "uncovered", row["key"]
if listed != expected:
    sys.exit(f"listed {sorted(listed)}, manifest {sorted(expected)}")
PY
echo "ok: build.sh"

# ── extract_sigma.py ─────────────────────────────────────────────────────────

# A directory an earlier build left, which build.sh skips.
for defect in good rounded $SIGMA_DEFECTS; do
  rm -rf "$mg/output" "$mg/sigma_reference.json"
  : > "$mg/scripts/row.mg5"
  bash "$STUB_DIR" "$mg/output/row"
  printf '  0 = lpp1\n  0 = lpp2\n' >> "$mg/output/row/Cards/run_card.dat"
  echo 'generate e+ e- > mu+ mu-' > "$mg/output/row/Cards/proc_card_mg5.dat"
  STUB_RUN="$defect" bash "$STUB" "$mg/output/row" run_01
  python3 "$mg/extract_sigma.py" > "$work/out" 2>&1 && got=banked || got=refused
  case "$defect" in
    good | rounded) want=banked ;;
    *) want=refused ;;
  esac
  [ "$got" = "$want" ] || fail "extract_sigma.py $got a $defect run: $(cat "$work/out")"
  if [ "$got" = refused ]; then
    grep -qE 'cross section on the first line|not a positive finite' "$work/out" ||
      fail "extract_sigma.py stopped for another reason on $defect: $(cat "$work/out")"
    [ ! -e "$mg/sigma_reference.json" ] || fail "extract_sigma.py wrote a reference from a $defect run"
  fi
  if [ "$defect" = rounded ] && ! grep -q '"sigma_pb": 3.5845' "$mg/sigma_reference.json"; then
    fail "extract_sigma.py did not bank the cross section column"
  fi
done
rm -rf "$mg/output" "$mg"/scripts/*
echo "ok: extract_sigma.py"

# ── the generators ───────────────────────────────────────────────────────────

SIGMA_REFUSAL='cross section on the first line|not a positive finite'
EVENT_REFUSAL='events, the run card asked|cannot read the event file'

# What the generators that replay or re-card a banked run read from it.
banked_ee_to_mumua() {
  bash "$STUB_DIR" "$1/output/ee_to_mumua"
  cp "$work/ee_to_mumua.mg5" "$1/scripts/"
  : > "$1/output/ee_to_mumua/Cards/param_card.dat"
  mkdir -p "$1/output/ee_to_mumua/Events/run_01"
  echo ' 7 = iseed ' > "$1/output/ee_to_mumua/Events/run_01/run_01_tag_1_banner.txt"
}
banked_higgs() { banked_ee_to_mumua "$1"; mv "$1/output/ee_to_mumua" "$1/output/ee_to_mumu_tata_qcd0"; }
smeft_model() {
  mkdir -p "$1/../ufo/SMEFTsim_topU3l_MwScheme_UFO" "$1/cards/smeft"
  : > "$1/cards/smeft/restrict_vg_cleQt13.dat"
}
mlm_script() { cp "$work/pp_to_llj_mlm.mg5" "$1/scripts/"; }

# one_case NAME DEFECT SETUP GENERATOR [VAR=VALUE...] — run GENERATOR in a tree
# of its own. On a defect it has to fail with the message of the check that sees
# the defect and write no reference; on `good` no check may speak.
one_case() {
  local name="$1" defect="$2" setup="$3" generator="$4" want rc=0
  shift 4
  local tree="$work/gen/$name.$defect"
  mkdir -p "$tree"
  cp -R "$root" "$tree/repo"
  local here="$tree/repo/validation/madgraph" out="$tree/out"
  rm -rf "$here/output" "$here"/scripts/*
  [ "$setup" = - ] || "$setup" "$here"
  # SC2086: GENERATOR is a script name and its arguments.
  # shellcheck disable=SC2086
  env STUB_RUN="$defect" RESULT_JSON="$tree/ref.json" SEEDS=1 "$@" \
    bash "$here/"$generator > "$out" 2>&1 || rc=$?
  case " $SIGMA_DEFECTS " in *" $defect "*) want="$SIGMA_REFUSAL" ;; *) want="$EVENT_REFUSAL" ;; esac
  if [ "$defect" = good ]; then
    grep -qE "$SIGMA_REFUSAL|$EVENT_REFUSAL" "$out" && echo "FAIL: $name refused a good run: $(tail -5 "$out")"
    # A generator that deletes its process directories shows the run by its reference.
    find "$tree" -name launches -o -name '*_sigma_reference.json' | grep -q . || echo "FAIL: $name launched nothing: $(tail -5 "$out")"
  elif [ "$rc" = 0 ]; then
    echo "FAIL: $name accepted a run with $defect"
  elif ! grep -qE "$want" "$out"; then
    echo "FAIL: $name stopped for another reason on $defect: $(tail -5 "$out")"
  elif [ -e "$tree/ref.json" ] || compgen -G "$here/*_sigma_reference.json" > /dev/null; then
    echo "FAIL: $name wrote a reference from a run with $defect"
  fi
  rm -rf "$tree"
}

# generator NAME DEFECTS SETUP SCRIPT [VAR=VALUE...] — every case of one
# generator, in the background; `report` collects them.
generator() {
  local name="$1" defects="$2" defect
  shift 2
  names+=("$name")
  for defect in good $defects; do
    while [ "$(jobs -rp | wc -l)" -ge "$jobs_max" ]; do wait -n; done
    one_case "$name" "$defect" "$@" > "$work/results/$name.$defect" 2>&1 &
  done
}

jobs_max="$(getconf _NPROCESSORS_ONLN 2>/dev/null || echo 2)"
names=()
mkdir -p "$work/results" "$work/gen"
ALL_DEFECTS="$SIGMA_DEFECTS $EVENT_DEFECTS"
generator decay_widths_sample "$ALL_DEFECTS" - gen_decay_widths.sh ROWS=t_bev
generator decay_widths "$SIGMA_DEFECTS" - gen_decay_widths.sh ROWS=t_wb
generator decay_chain_sigma "$ALL_DEFECTS" - gen_decay_chain_sigma.sh ROWS=zz_emu
generator decay_chain_events "$ALL_DEFECTS" - gen_decay_chain_events.sh ROWS=zz_ee
generator grammar_sigma "$ALL_DEFECTS" - gen_grammar_sigma.sh ROWS=ee_mumu
generator onshell_veto "$ALL_DEFECTS" - gen_onshell_veto.sh ROWS=ee_z_200
generator config_share "$SIGMA_DEFECTS" - gen_config_share.sh ROWS=ee_mumu
generator hadronic_sigma "$ALL_DEFECTS" - gen_hadronic_sigma.sh
generator mlm_references "$ALL_DEFECTS" mlm_script gen_mlm_references.sh ROWS=pp_to_llj_mlm MLM_STAGE=runs
generator higgs_window "$SIGMA_DEFECTS" banked_higgs gen_higgs_window.sh STUB_VERSION=3.5.7
generator kt_cluster_dumps "$SIGMA_DEFECTS" banked_ee_to_mumua "gen_kt_cluster_dumps.sh ee_to_mumua" VG_KT_STAGE=run
generator pta_windows "$SIGMA_DEFECTS" banked_ee_to_mumua "gen_pta_windows.sh --stage control-371"
# One seed at a time: the tree is deleted once the generator has stopped.
generator mssm_sigma "$ALL_DEFECTS" - gen_mssm_sigma.sh JOBS=1
generator smeft_contact_sigma "$ALL_DEFECTS" smeft_model gen_smeft_contact_sigma.sh JOBS=1
generator refused_card_sigma "$ALL_DEFECTS" - gen_refused_card_sigma.sh ROWS=wj_met40 JOBS=1
wait
for name in "${names[@]}"; do
  if cat "$work/results/$name".* | grep .; then
    failures=$((failures + 1))
  else
    echo "ok: $name ($(ls "$work/results/$name".* | wc -l | tr -d ' ') cases)"
  fi
done

[ "$failures" -eq 0 ] || { echo "$failures failure(s)"; exit 1; }
echo "all MadEvent results cases passed"
