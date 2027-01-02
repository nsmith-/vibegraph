#!/usr/bin/env bash
# MadEvent cross sections for cards at the edge of what this crate accepts: no cut on
# s-hat, missing ET, photon isolation, `$` lists on chains and per line, a decay
# without a parent. Each group has a control beside them. The reader
# (vibegraph-cli/tests/cli_refused_card_sigma.rs and, for the proton rows,
# cli_refused_card_sigma_proton.rs) says which rows agree with this crate, which
# deviate and which it refuses.
#
# Groups (one committed table each; GROUPS_TO_RUN picks):
#
#   shat_floor  the lower end of the proton tau draw (shat_floor_sigma_reference.json)
#     w_mmnl_ptl0    p p > e+ ve, 120 < m(l nu) < 200, ptl = 0: only mmnl bounds s-hat
#     w_mmnl_ptl1    the same with ptl = 1
#     znunu_nocut    p p > vl vl~ with no cut at all: nothing bounds s-hat
#     znunu_0j1j_mlm p p > vl vl~ @0 and + j @1, MLM at xqcut = 20, htjmin = 100:
#                    cuts.f fails every point of the 0-jet line (htjmin > 0 and no jet)
#     znunu_1j_mlm   the 1-jet line of that card alone
#     ee_photon_nocut p p > e+ e- / z with no cut: nothing bounds s-hat and no
#                    resonance carries it, so the value is the sampler's own lower
#                    edge (myamp.f's xo = 1 GeV^2 / stot) and no cross section
#   met_isolation  missing ET and photon isolation (met_isolation_sigma_reference.json)
#     wj_met40       p p > e+ ve j, misset = 40
#     wj_met0        the same with misset = 0
#     ajj_iso        p p > a j j, ptgmin = 20 with R0gamma = 0.4, xn = 1,
#                    epsgamma = 1, isoEM = T, and draj = 0.4 left on the card:
#                    banner.py drops draj (and pta) when ptgmin > 0
#     ajj_draj       the same with ptgmin = 0: pta = 20 and draj = 0.4 cut
#     n1n1j_met100   p p > n1 n1 j on MSSM_SLHA2, misset = 100 and the neutralino
#                    counted beside the neutrinos: pdgs_as_neutrinos is this crate's
#                    run-card key, and on MadGraph's side it becomes one line per code
#                    after setcuts.f's three neutrino lines, `is_a_nu(i)=.true.`, which
#                    is how a gridpack patches it
#     n1n1j_met0     the same without the cut
#   smin_above_cuts  cards on which setcuts.f's smin, the scale of MadEvent's tau map,
#                  exceeds the lowest s-hat the cuts allow
#                  (smin_above_cuts_sigma_reference.json). MadEvent draws the
#                  interval between the two with a probability of about smin / s, so the
#                  beams are kept low: at 13 TeV that is 1e-5 and a run ends with a
#                  handful of events there, far from its own quoted error
#     ee_misset_neg  p p > e+ e- at 200 GeV, mmll = 20 and misset = -40: smin = misset^2, sqrt 40 GeV
#     wj_rank_mixed  p p > w+ j, w+ > u d~ at 1 TeV, cut_decays = F, ptj = ptj1min = ptj2min = 100:
#                    the two uncut quarks take the rank minima and the cut jet ptj, so
#                    sqrt(smin) = 300 GeV; the cuts allow about 230
#     hbb_pdg_three  p p > h b b~ at 500 GeV, m_h = 10 GeV, pt_min_pdg = {25: 50, 24: 0, 23: 0}:
#                    setcuts.f counts the Higgs four times when 25 is the third code of
#                    MadGraph's hash-ordered list, which PYTHONHASHSEED = 5 makes it;
#                    sqrt(smin) = 114 GeV against 101
#                  The last two are run twice per seed. Even at these energies the
#                  stock MadEvent reads 0.6% and 1.2% low, by thin sampling below
#                  smin that its quoted error does not show. Their `runs` have one
#                  line before setcuts.f prints smin, `smin=min(smin,(CAP)**2)`, with CAP
#                  below what the cuts allow: it moves the scale of the map and no
#                  cut. `stock` holds the same cards and seeds without it
#   onshell_veto_chain  `$` in a decay, and on a core that shares a particle with one
#                  (onshell_veto_chain_sigma_reference.json)
#     zh_h4l_veto    e+ e- > z h, h > e+ e- mu+ mu- $ z at 500 GeV
#     zh_h4l         the same without the veto
#     zev_veto       u d~ > z e+ ve $ w+, z > e+ e- at 500 GeV, cut_decays = F: one e+
#                    from the decay, uncut, and one from the core
#     zev            the same without the veto
#   onshell_veto_lists  one `$` list per process line
#                  (onshell_veto_lists_sigma_reference.json)
#     dy_two_lists   uu uu > e+ e- $ z and dd dd > e+ e- $ h in one card, with
#                    uu = u u~ and dd = d d~: no diagram holds an h, so the second
#                    line keeps the Z the first one loses. The lists swapped, or
#                    either one applied to both lines, give other cross sections
#     dy_uu_noz      its first line alone
#     dy_dd_noh      its second line alone
#     dy_dd_noz      dd dd > e+ e- $ z: the second line under the first one's list
#   dropped_decay  a decay of a particle its process does not have
#                  (dropped_decay_sigma_reference.json)
#     ttx_dropped_w  e+ e- > t t~, t > w+ b, w+ > e+ ve, t~ > w- b~ at 500 GeV: the W+
#                    decay is not nested in the top's, so MadGraph drops it. Applied to
#                    the top's W+ it would take the cross section down by BR(W > e ve)
#
# Every seed is the first run of its own copy of a process directory that never
# ran, so seeds do not inherit each other's grids. A row's `lines` holds the cross
# section of each P directory, summed over its channels' G*/results.dat, and is
# what shows a process line the cuts zero.
#
# The run card is a committed base card with the row's overrides, `iseed` and
# `hard_survey` applied; the reader applies the same overrides to the same file.
# A row's `compiled` holds the parameters as MadGraph wrote them for its Fortran,
# where banner.py has changed some on its own.
#
# Usage: pixi run -e madgraph bash validation/madgraph/gen_refused_card_sigma.sh
#        ROWS, SEEDS, NB_CORE (2), JOBS (seeds run at once, 2); rows not run keep
#        their committed entries. Needs the NNPDF23 set (pixi run fetch-pdf).
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
. "$HERE/madevent_seeds.sh"
WORK="${REFUSED_WORK:-$HERE/work/refused_card_sigma}"
SEEDS="${SEEDS:-$(seq -f '%.0f' -s " " 20270101 20270105)}"
NB_CORE="${NB_CORE:-2}"
JOBS="${JOBS:-2}"
# banner.py orders the per-PDG cuts by iterating a Python set of strings.
export PYTHONHASHSEED=5
HARD_SURVEY=2
export LHAPDF_DATA_PATH="$ROOT/validation/pdf"
mkdir -p "$WORK/logs"

PP="dy13_default_run_card.dat"
EE="onshell_ee_run_card.dat"
MLM="fixed_ren_scale=False;fixed_fac_scale=False;ickkw=1;xqcut=20;ptj=20;drjj=0;drjl=0;htjmin=100;nevents=10000"
DY="ptl=10;etal=2.5;drll=0.4;nevents=20000"
ZEV="ebeam1=250;ebeam2=250;ptl=10;etal=2.5;drll=0.4;cut_decays=False;nevents=20000"
AJJ="ptj=20;etaj=5;pta=20;etaa=2.5;drjj=0.4;draj=0.4;nevents=10000"
ISO="ptgmin=20;R0gamma=0.4;xn=1.0;epsgamma=1.0;isoEM=True"
N1="ptj=20;etaj=5;nevents=10000"
ZH="ebeam1=250;ebeam2=250;ptl=0;etal=-1;drll=0;nevents=10000"

# name|group|proc lines (';'-separated)|base card|overrides|param-card values
# (`block code value`, ';'-separated; may be left out)|cap on sqrt(smin) in GeV
# (may be left out)
ALL_ROWS=(
  "w_mmnl_ptl0|shat_floor|generate p p > e+ ve|$PP|ptl=0;mmnl=120;mmnlmax=200;nevents=20000"
  "w_mmnl_ptl1|shat_floor|generate p p > e+ ve|$PP|ptl=1;mmnl=120;mmnlmax=200;nevents=20000"
  "znunu_nocut|shat_floor|generate p p > vl vl~|$PP|ptl=0;etal=-1;drll=0;nevents=20000"
  "ee_photon_nocut|shat_floor|generate p p > e+ e- / z|$PP|ptl=0;etal=-1;drll=0;nevents=20000"
  "znunu_0j1j_mlm|shat_floor|generate p p > vl vl~ @0;add process p p > vl vl~ j @1|$PP|$MLM"
  "znunu_1j_mlm|shat_floor|generate p p > vl vl~ j @1|$PP|$MLM"
  "wj_met40|met_isolation|generate p p > e+ ve j|$PP|ptj=20;etaj=5;drjl=0.4;misset=40;nevents=20000"
  "wj_met0|met_isolation|generate p p > e+ ve j|$PP|ptj=20;etaj=5;drjl=0.4;misset=0;nevents=20000"
  "ajj_iso|met_isolation|generate p p > a j j|$PP|$AJJ;$ISO"
  "ajj_draj|met_isolation|generate p p > a j j|$PP|$AJJ"
  "n1n1j_met100|met_isolation|import model MSSM_SLHA2;generate p p > n1 n1 j|$PP|$N1;misset=100;pdgs_as_neutrinos=1000022"
  "n1n1j_met0|met_isolation|import model MSSM_SLHA2;generate p p > n1 n1 j|$PP|$N1"
  "ee_misset_neg|smin_above_cuts|generate p p > e+ e-|$PP|ebeam1=100;ebeam2=100;ptl=0;etal=-1;drll=0;mmll=20;misset=-40;nevents=20000"
  "wj_rank_mixed|smin_above_cuts|generate p p > w+ j, w+ > u d~|$PP|ebeam1=500;ebeam2=500;ptj=100;etaj=5;ptj1min=100;ptj2min=100;cut_decays=False;nevents=20000||200"
  "hbb_pdg_three|smin_above_cuts|generate p p > h b b~|$PP|ebeam1=250;ebeam2=250;ptb=20;etab=2.5;drbb=0.4;ihtmin=50;pt_min_pdg={25:50,24:0,23:0};nevents=20000|mass 25 10|100"
  "zh_h4l_veto|onshell_veto_chain|generate e+ e- > z h, h > e+ e- mu+ mu- \$ z|$EE|$ZH"
  "zh_h4l|onshell_veto_chain|generate e+ e- > z h, h > e+ e- mu+ mu-|$EE|$ZH"
  "dy_two_lists|onshell_veto_lists|define uu = u u~;define dd = d d~;generate uu uu > e+ e- \$ z;add process dd dd > e+ e- \$ h|$PP|$DY"
  "dy_uu_noz|onshell_veto_lists|define uu = u u~;generate uu uu > e+ e- \$ z|$PP|$DY"
  "dy_dd_noh|onshell_veto_lists|define dd = d d~;generate dd dd > e+ e- \$ h|$PP|$DY"
  "dy_dd_noz|onshell_veto_lists|define dd = d d~;generate dd dd > e+ e- \$ z|$PP|$DY"
  "ttx_dropped_w|dropped_decay|generate e+ e- > t t~, t > w+ b, w+ > e+ ve, t~ > w- b~|$EE|$ZH"
  "zev_veto|onshell_veto_chain|generate u d~ > z e+ ve \$ w+, z > e+ e-|$EE|$ZEV"
  "zev|onshell_veto_chain|generate u d~ > z e+ ve, z > e+ e-|$EE|$ZEV"
)
GROUPS_TO_RUN="${GROUPS_TO_RUN:-shat_floor met_isolation smin_above_cuts onshell_veto_chain onshell_veto_lists dropped_decay}"
ROWS="${ROWS:-$(printf '%s\n' "${ALL_ROWS[@]}" | cut -d'|' -f1 | tr '\n' ' ')}"

# set_params CARD VALUES: write `block code value` entries into a param card.
set_params() {
  python3 - "$1" "$2" <<'PY'
import sys
path, values = sys.argv[1:3]
lines = open(path).read().split("\n")
for entry in values.split(";"):
    want, code, value = entry.split()
    block, found = None, 0
    for i, line in enumerate(lines):
        words = line.split("#")[0].split()
        if words and words[0].lower() == "block":
            block = words[1].lower()
        elif block == want and words[:-1] == [code]:
            lines[i] = "  %s %s" % (code, value); found += 1
    assert found == 1, "%s found %d times" % (entry, found)
open(path, "w").write("\n".join(lines))
PY
}

# count_as_neutrinos SETCUTS CODES: one line per PDG code (','-separated) after the
# three that mark the neutrinos.
count_as_neutrinos() {
  python3 - "$1" "$2" <<'PY'
import sys
path, codes = sys.argv[1:3]
lines = open(path).read().split("\n")
last, = [i for i, l in enumerate(lines) if "eq.16) is_a_nu(i)=.true." in l]
lines[last + 1:last + 1] = ["         if (abs(idup(i,1,iproc)).eq.%d) is_a_nu(i)=.true." % int(c)
                            for c in codes.split(",")]
open(path, "w").write("\n".join(lines))
PY
}

# smin_cap_line CAP: the line cap_smin adds.
smin_cap_line() { printf '      smin=min(smin,(%s.d0)**2)' "$1"; }

# cap_smin SETCUTS CAP: hold smin at CAP^2 from where setcuts.f prints it on.
cap_smin() {
  python3 - "$1" "$(smin_cap_line "$2")" <<'PY'
import sys
path, cap = sys.argv[1:3]
lines = open(path).read().split("\n")
at, = [i for i, l in enumerate(lines) if "Define smin to" in l]
lines.insert(at, cap)
open(path, "w").write("\n".join(lines))
PY
}

# run_seed NAME BASE OVERRIDES TEMPLATE SEED PARAMS [CAP] — leaves WORK/results/NAME.SEED.json.
run_seed() {
  local name="$1" base="$2" overrides="$3" tmpl="$4" seed="$5" params="$6" cap="${7:-}" counted=""
  # This crate's own key, which MadGraph's card does not have.
  case ";$overrides" in
    *";pdgs_as_neutrinos="*)
      counted="${overrides##*pdgs_as_neutrinos=}"; counted="${counted%%;*}"
      overrides="${overrides/;pdgs_as_neutrinos=$counted/}" ;;
  esac
  local out="$WORK/results/$name.$seed.json" dir="$WORK/run_${name}_$seed" card="$WORK/results/$name.$seed.card"
  mkdir -p "$WORK/results"
  mes_install_card "$HERE/$base" "$card.new" "$overrides;hard_survey=$HARD_SURVEY" "$seed"
  if [ "${VG_FORCE:-0}" != 1 ] && [ -s "$out" ] && cmp -s "$card" "$card.new"; then
    echo ">>> [$name $seed] cached" >&2
    return 0
  fi
  rm -rf "$dir" "$out"
  cp -a "$tmpl" "$dir"
  cp "$card.new" "$dir/Cards/run_card.dat"
  [ -z "$params" ] || set_params "$dir/Cards/param_card.dat" "$params"
  [ -z "$counted" ] || count_as_neutrinos "$dir/SubProcesses/setcuts.f" "$counted"
  [ -z "$cap" ] || cap_smin "$dir/SubProcesses/setcuts.f" "$cap"
  local nev
  nev="$(sed -n 's/^ *\([0-9]*\) *= *nevents.*/\1/p' "$card.new")"
  mes_run_seed "$dir" "$seed" "$WORK/logs/$name.$seed.log" > "$WORK/results/$name.$seed.txt" || return 1
  mes_check_run "$dir" "$seed" "$nev" || return 1
  python3 - "$dir" "$seed" "$WORK/results/$name.$seed.txt" "$out" <<'PY'
import glob, gzip, json, math, os, re, sys
run, seed, result, out = sys.argv[1:5]
value, err = (float(x) for x in open(result).read().split()[:2])
lines = {}
for pdir in sorted(glob.glob(os.path.join(run, "SubProcesses", "P*"))):
    total, var, read = 0.0, 0.0, 0
    for row in open(os.path.join(pdir, "symfact.dat")):
        fields = row.split()
        if len(fields) < 2 or float(fields[1]) <= 0:
            continue
        path = os.path.join(pdir, "G" + fields[0].rstrip("0").rstrip(".") if "." in fields[0]
                            else "G" + fields[0], "results.dat")
        if not os.path.exists(path):
            continue
        first = open(path).readline().replace("D", "E").split()
        if first:
            total += float(first[0]); var += float(first[1]) ** 2; read += 1
    lines[os.path.basename(pdir)] = {"value": total, "err": math.sqrt(var), "channels": read}
# What MadGraph wrote for the Fortran from the card.
inc = open(os.path.join(run, "Source", "run_card.inc")).read()
def compiled(key):
    m = re.search(r"^\s*%s\s*=\s*(\S+)" % key, inc, re.M | re.I)
    return m.group(1) if m else None
smin = set()
for log in glob.glob(os.path.join(run, "SubProcesses", "P*", "G*", "*log*")):
    smin.update(re.findall(r"Define smin to\s+(\S+)", open(log, errors="replace").read()))
# The lowest partonic energy MadEvent kept an event at.
events, = glob.glob(os.path.join(run, "Events", "run_" + seed, "unweighted_events.lhe.gz"))
shat, incoming = math.inf, []
for row in gzip.open(events, "rt"):
    fields = row.split()
    if len(fields) == 13 and fields[1] == "-1":
        incoming.append([float(x) for x in fields[6:10]])
        if len(incoming) == 2:
            px, py, pz, e = (a + b for a, b in zip(*incoming))
            shat, incoming = min(shat, e * e - px * px - py * py - pz * pz), []
json.dump({"iseed": int(seed), "value": value, "err": err, "lines": lines,
           "min_sqrt_shat": round(math.sqrt(shat), 4),
           "compiled": {k: compiled(k) for k in
                        ("PTL", "MMNL", "MISSET", "PTA", "DRAJ", "PTGMIN", "HTJMIN",
                         "BWCUTOFF", "SDE_STRAT", "CUT_DECAYS")},
           "smin": sorted(smin)}, open(out, "w"), indent=1)
PY
  mv "$card.new" "$card"
  rm -rf "$dir"
  echo ">>> [$name $seed] $(cat "$WORK/results/$name.$seed.txt")" >&2
}

wait_for_slot() {
  while [ "$(jobs -rp | wc -l)" -ge "$JOBS" ]; do wait -n || { echo "!!! a seed failed; see $WORK/logs" >&2; exit 1; }; done
}

selected=()
for row in "${ALL_ROWS[@]}"; do
  IFS='|' read -r name group proc base overrides params cap <<< "$row"
  case " $GROUPS_TO_RUN " in *" $group "*) ;; *) continue ;; esac
  case " $ROWS " in *" $name "*) ;; *) continue ;; esac
  selected+=("$row")
  tmpl="$WORK/template_$(printf '%s' "$proc" | tr -c 'a-zA-Z0-9' '_' | tr -s '_')"
  mes_generate_dir "$tmpl" "$proc" "$NB_CORE" > "$WORK/logs/$name.generate.log" 2>&1 ||
    { tail -30 "$WORK/logs/$name.generate.log" >&2; exit 1; }
  for seed in $SEEDS; do
    wait_for_slot
    run_seed "$name" "$base" "$overrides" "$tmpl" "$seed" "$params" "$cap" &
    [ -n "$cap" ] || continue
    wait_for_slot
    run_seed "$name.stock" "$base" "$overrides" "$tmpl" "$seed" "$params" &
  done
done
while [ -n "$(jobs -rp)" ]; do wait -n || { echo "!!! a seed failed; see $WORK/logs" >&2; exit 1; }; done

[ "${#selected[@]}" -gt 0 ] || { echo "!!! no row selected" >&2; exit 1; }
printf '%s\n' "${selected[@]}" | python3 -c '
import json, os, re, sys
here, work, seeds, version_file, cap_line = sys.argv[1], sys.argv[2], sys.argv[3].split(), *sys.argv[4:6]
version = re.search(r"version\s*=\s*(\S+)", open(version_file).read()).group(1)
notes = {"ee_photon_nocut": "Not a reference: no cut and no resonance bounds s-hat, so the value "
         "is set by the lower edge of MadEvent sampling at 1 GeV."}
groups = {}
for line in sys.stdin:
    name, group, proc, base, overrides, params, cap = (line.rstrip("\n").split("|") + ["", ""])[:7]
    def read(name):
        runs = [json.load(open("%s/results/%s.%s.json" % (work, name, s))) for s in seeds]
        keep = [runs[0][k] for k in ("compiled", "smin")]
        assert all([r[k] for k in ("compiled", "smin")] == keep for r in runs), name
        return keep, [{k: r[k] for k in ("iseed", "value", "err", "min_sqrt_shat", "lines")} for r in runs]
    keep, runs = read(name)
    stock = {}
    if cap:
        (stock_compiled, stock_smin), stock_runs = read(name + ".stock")
        assert stock_compiled == keep[0], name
        stock = {"setcuts_line": cap_line.replace("CAP", cap), "stock": {
            "note": "The same cards and seeds on the unpatched setcuts.f. They read low: MadEvent "
                    "draws almost no point between what the cuts allow and its smin.",
            "smin": stock_smin, "runs": stock_runs}}
    groups.setdefault(group, {})[name] = {
        "proc_lines": proc.split(";"), "run_card": base, "overrides": overrides,
        **({"params": params.split(";")} if params else {}),
        **({"note": notes[name]} if name in notes else {}),
        "compiled": {k: v for k, v in keep[0].items() if v is not None}, "smin": keep[1],
        "runs": runs, **stock}
for group, rows in groups.items():
    path = "%s/%s_sigma_reference.json" % (here, group)
    old = json.load(open(path))["rows"] if os.path.exists(path) else {}
    old.update(rows)
    json.dump({"_comment": "MadEvent cross sections in pb, one run per iseed, each in a process "
               "directory of its own; `lines` is the cross section per P directory, `min_sqrt_shat` the "
               "lowest partonic energy in GeV among its unweighted events, `compiled` what "
               "MadGraph wrote into run_card.inc, `smin` what setcuts.f printed. "
               "A row with `setcuts_line` ran with that line before setcuts.f prints smin. "
               "Generated by validation/madgraph/gen_refused_card_sigma.sh.",
               "mg_version": version, "hard_survey": 2,
               "rows": dict(sorted(old.items()))}, open(path, "w"), indent=1)
    print("wrote", path)
' "$HERE" "$WORK" "$SEEDS" "$ROOT/research/refs/mg5amcnlo/VERSION" "$(smin_cap_line CAP)"
