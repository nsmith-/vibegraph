#!/usr/bin/env bash
# MadEvent's photon isolation from leptons and other photons (`isoEM = T`, cuts.f)
# compares each partial sum of transverse momentum with the limit at the wrong
# distance: the one of the partner before it in the sorted list. The photon itself
# is first in that list, at distance 0, where the limit is 0, so the nearest lepton
# or photon inside the cone always rejects the event, however soft it is.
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
#   fixed    SubProcesses/cuts.f reads the limit at the partner's own distance (the
#            fix in report-draft.md, applied to the generated file)
#
# The script recomputes the isolation on every written event, with the formula of
# the run card, and counts the events with a lepton inside the cone. The formula
# allows a soft one, so some are expected. It also prints both cross sections.
set -euo pipefail

MG5="${MG5:-mg5_aMC}"
WORK="$(mkdir -p "${1:-./work}" && cd "${1:-./work}" && pwd)"
SEED="${SEED:-21}"
NB_CORE="${NB_CORE:-4}"

cat > "$WORK/proc.mg5" <<EOF
set automatic_html_opening False --no_save
set notification_center False --no_save
generate u u~ > a e+ e-
output $WORK/stock -nojpeg
EOF
rm -rf "$WORK/stock" "$WORK/fixed"
(cd "$WORK" && $MG5 "$WORK/proc.mg5") > "$WORK/gen.log" 2>&1 || {
  tail -20 "$WORK/gen.log"; exit 1; }

cat > "$WORK/stock/Cards/run_card.dat" <<EOF
  0 = lpp1
  0 = lpp2
  250 = ebeam1
  250 = ebeam2
  True = fixed_ren_scale
  True = fixed_fac_scale
  False = use_syst
  20000 = nevents
  $SEED = iseed
  0 = ptl
  -1 = etal
  2.5 = etaa
  0 = drll
  0 = dral
  20 = mmll
  20 = ptgmin
  0.4 = R0gamma
  1.0 = xn
  1.0 = epsgamma
  True = isoEM
EOF
cat >> "$WORK/stock/Cards/me5_configuration.txt" <<EOF
automatic_html_opening = False
notification_center = False
run_mode = 2
nb_core = $NB_CORE
EOF

cp -r "$WORK/stock" "$WORK/fixed"
python3 - "$WORK/fixed/SubProcesses/cuts.f" <<'EOF'
import sys
path = sys.argv[1]
text = open(path).read()
head, mark, tail = text.partition("c Isolate from EM energy")
wrong = "chi_gamma_iso(dble(drlist(isorted(i))),"
assert mark and tail.count(wrong) == 1, "the fix did not apply"
open(path, "w").write(head + mark + tail.replace(
    wrong, "chi_gamma_iso(dble(drlist(isorted(i+1))),"))
EOF

for v in stock fixed; do
  "$WORK/$v/bin/generate_events" -f run_01 > "$WORK/$v.log" 2>&1
  [ -s "$WORK/$v/Events/run_01/unweighted_events.lhe.gz" ] || {
    tail -20 "$WORK/$v.log"; exit 1; }
done

python3 - "$WORK" <<'EOF'
import gzip, math, re, sys

R0, N, EPS = 0.4, 1.0, 1.0

def pt(p):
    return math.hypot(p[0], p[1])

def distance(a, b):
    eta = [math.asinh(p[2] / pt(p)) for p in (a, b)]
    c = (a[0] * b[0] + a[1] * b[1]) / (pt(a) * pt(b))
    return math.hypot(math.acos(max(-1.0, min(1.0, c))), eta[0] - eta[1])

def limit(photon, r):
    return EPS * pt(photon) * ((1 - math.cos(r)) / (1 - math.cos(R0))) ** N

for v in ("stock", "fixed"):
    text = gzip.open("%s/%s/Events/run_01/unweighted_events.lhe.gz" % (sys.argv[1], v), "rt").read()
    log = open("%s/%s.log" % (sys.argv[1], v)).read()
    sigma, error = re.findall(r"Cross-section :\s*(\S+) \+- (\S+) pb", log)[-1]
    events = inside = failing = 0
    for block in re.findall(r"<event>\n(.*?)</event>", text, re.S):
        rows = [l.split() for l in block.split("\n") if l and l[0] not in "<#"]
        legs = [(int(r[0]), [float(x) for x in r[6:9]]) for r in rows[1:] if r[1] == "1"]
        photon, = [p for pdg, p in legs if pdg == 22]
        near = sorted((distance(photon, p), pt(p)) for pdg, p in legs if abs(pdg) == 11)
        near = [(r, x) for r, x in near if r <= R0]
        events += 1
        inside += bool(near)
        total = 0.0
        for r, x in near:
            total += x
            failing += total > limit(photon, r) * (1 + 1e-6)
    print("%-6s sigma %s +- %s pb, %d events, %d with a lepton inside the cone, "
          "%d of them outside the formula" % (v, sigma, error, events, inside, failing))
print("expected: the same two numbers from both. The formula lets a soft lepton into the cone")
EOF
