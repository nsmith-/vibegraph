#!/usr/bin/env bash
# MadEvent's `checkbw` (cluster.f) clears the on-shell flag `isbw` only for the
# leg sets of the current configuration's own propagators. `isbw` is a common
# block, so a flag another configuration set stays set for the events that
# follow, and their default dynamical scale clusters a pair as a resonance that
# the event's own configuration does not have.
#
# Usage:
#   MG5=/path/to/bin/mg5_aMC ./repro.sh [workdir]
#
#   MG5      command that runs an MG5 script file (default: mg5_aMC on PATH)
#   workdir  scratch directory (default: ./work)
#   SEED     iseed of both runs (default: 21)
#   NB_CORE  cores per madevent run (default: 4)
#
# One process, two directories run at the same seed:
#   stock    as generated
#   cleared  SubProcesses/cluster.f clears every `isbw` entry at the top of
#            `checkbw` (the fix in report-draft.md, applied to the generated file)
#
# At lpp = 0 and QCD = 0 nothing in the cross section reads the scale, so the
# flag can only move SCALUP and AQCDUP. Events present in both files (same
# momenta) must therefore carry the same SCALUP. The script counts those that
# do not, and prints both cross sections.
set -euo pipefail

MG5="${MG5:-mg5_aMC}"
WORK="$(mkdir -p "${1:-./work}" && cd "${1:-./work}" && pwd)"
SEED="${SEED:-21}"
NB_CORE="${NB_CORE:-4}"

cat > "$WORK/proc.mg5" <<EOF
set automatic_html_opening False --no_save
set notification_center False --no_save
generate u u~ > c c~ e+ e- mu+ mu- QCD=0
output $WORK/stock -nojpeg
EOF
rm -rf "$WORK/stock" "$WORK/cleared"
(cd "$WORK" && $MG5 "$WORK/proc.mg5") > "$WORK/gen.log" 2>&1 || {
  tail -20 "$WORK/gen.log"; exit 1; }

card="$WORK/stock/Cards/run_card.dat"
setcard() { perl -pi -e "s/^(\s*)\S+(\s*=\s*$1\b)/\${1}$2\${2}/" "$card"; grep -qE "^\s*$2\s*=\s*$1\b" "$card"; }
setcard lpp1 0; setcard lpp2 0; setcard ebeam1 250; setcard ebeam2 250
setcard use_syst False; setcard iseed "$SEED"
cat >> "$WORK/stock/Cards/me5_configuration.txt" <<EOF
automatic_html_opening = False
notification_center = False
run_mode = 2
nb_core = $NB_CORE
EOF

cp -r "$WORK/stock" "$WORK/cleared"
perl -0pi -e 's/(      nbw=0\n      do i=1,nexternal\n        icl\(i\)=ishft\(1,i-1\)\n)/      do i=1,ishft(1,nexternal)-1\n        isbw(i)=.false.\n      enddo\n$1/' \
  "$WORK/cleared/SubProcesses/cluster.f"
cmp -s "$WORK/stock/SubProcesses/cluster.f" "$WORK/cleared/SubProcesses/cluster.f" && {
  echo "the fix did not apply" >&2; exit 1; }

for v in stock cleared; do
  "$WORK/$v/bin/generate_events" -f run_01 > "$WORK/$v.log" 2>&1
  [ -s "$WORK/$v/Events/run_01/unweighted_events.lhe.gz" ] || {
    tail -20 "$WORK/$v.log"; exit 1; }
done

python3 - "$WORK" <<'EOF'
import gzip, re, sys

def read(path):
    text = gzip.open(path, "rt").read()
    sigma = re.search(r"Integrated weight \(pb\)\s*:\s*(\S+)", text).group(1)
    events = {}
    for block in re.findall(r"<event>\n(.*?)</event>", text, re.S):
        rows = [l.split() for l in block.split("\n") if l and l[0] not in "<#"]
        key = tuple((r[0], round(float(c), 4) + 0.0)
                    for r in rows[1:] if r[1] != "2" for c in r[6:9])
        events[key] = rows[0][3]
    return sigma, events

runs = {v: read(f"{sys.argv[1]}/{v}/Events/run_01/unweighted_events.lhe.gz")
        for v in ("stock", "cleared")}
for v, (sigma, events) in runs.items():
    print(f"{v:8s} sigma {sigma} pb, {len(events)} events")
a, b = runs["stock"][1], runs["cleared"][1]
common = [k for k in a if k in b]
moved = [(float(a[k]), float(b[k])) for k in common
         if abs(float(a[k]) / float(b[k]) - 1) > 2e-7]
print(f"events in both files: {len(common)}; SCALUP differs on {len(moved)}")
for s, c in moved[:5]:
    print(f"  SCALUP stock {s:10.4f}  cleared {c:10.4f}")
print("expected: 0. The scale is a function of the event and its configuration")
EOF
