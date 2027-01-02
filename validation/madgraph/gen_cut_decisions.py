#!/usr/bin/env python3
"""Accept or reject decisions of MadEvent's own setcuts.f and cuts.f for the
missing-transverse-energy cut (misset, missetmax) and photon isolation (ptgmin,
R0gamma, xn, epsgamma, isoEM), point by point.

Per case: one partonic process, one run card, and a set of final-state momenta.
The process directory is MadGraph's; `wrappers/cut_decisions_driver.f` takes the
place of its driver.f, and everything else is compiled as MadGraph wrote it from
the run card MadGraph's own `treatcards` read. The decisions go to
`cut_decisions_reference.json`, read by `vibegraph-lib/tests/cut_decisions.rs`.

Each momentum component is rounded to nine significant digits *before* the
Fortran reads it, and the decimal written to the table is the one it read, so no
rounding stands between the two. Only px py pz are kept: the energy is
sqrt(m^2 + p^2) and the incoming partons share the sum of the energies.

`expected` below is a second, independent statement of the rule, in Python. Every
decision must equal it, which is what makes the stated rule (rather than only the
table) a checked claim, and it says how far a point is from every threshold that
decides it. A point closer than MARGIN is not used: cuts.f holds the isolation
distances in single precision, and a comparison inside that rounding says nothing.

`pdgs_as_neutrinos` is a run-card entry of this repository's own: PDG codes to count
beside the neutrinos. MadGraph has no such key, so it is left off its card and becomes
one line per code after setcuts.f's three neutrino lines, `is_a_nu(i)=.true.`, which is
how a gridpack patches MadGraph to count a dark-matter particle.

Usage: pixi run -e madgraph python validation/madgraph/gen_cut_decisions.py [CASE ...]
       (named cases replace their committed entries, the others are kept)
"""
import json
import math
import os
import random
import re
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
WORK = os.path.join(HERE, "work", "cut_decisions")
OUT = os.path.join(HERE, "cut_decisions_reference.json")
DRIVER = os.path.join(HERE, "wrappers", "cut_decisions_driver.f")
POINTS = 240
MARGIN = 2e-6

# Every cut MadGraph turns on by default, off.
OFF = {
    "lpp1": 0, "lpp2": 0, "ebeam1": 6500, "ebeam2": 6500,
    "fixed_ren_scale": True, "fixed_fac_scale": True, "use_syst": False,
    "ptj": 0, "ptb": 0, "pta": 0, "ptl": 0,
    "etaj": -1, "etab": -1, "etaa": -1, "etal": -1,
    "drjj": 0, "drbb": 0, "drll": 0, "draa": 0, "drbj": 0, "draj": 0,
    "drjl": 0, "drab": 0, "drbl": 0, "dral": 0, "maxjetflavor": 4,
}
# draj and pta stay on the card: MadGraph must drop them by itself.
ISO = {"ptgmin": 20, "R0gamma": 0.4, "xn": 1.0, "epsgamma": 1.0, "isoEM": True,
       "draj": 0.4, "pta": 50}

# What isolation replaces: a photon pt and a photon-jet distance.
SEPARATION = {"pta": 20, "draj": 0.4, "ptj": 10, "drjj": 0.4, "etaa": 2.5}

SM, MSSM = "sm", "MSSM_SLHA2"
# name: (family, model, process, overrides). The control family holds cards with
# neither cut, on the processes and the point generators of the other two. The
# met_dark_matter family records what MadGraph does where a neutral particle that
# is no neutrino is in the final state, and is not meant to be reproduced; the
# met_listed family counts that particle through pdgs_as_neutrinos.
CASES = {
    "control_evg": ("control", SM, "u d~ > e+ ve g", {"ptl": 25, "etal": 2.5, "ptj": 20}),
    "control_a_jj": ("control", SM, "u u~ > a g g", SEPARATION),
    "met_vvg": ("met", SM, "u u~ > ve ve~ g", {"misset": 50}),
    "met_vvg_band": ("met", SM, "u u~ > vm vm~ g", {"misset": 50, "missetmax": 150}),
    "met_evg": ("met", SM, "u d~ > e+ ve g", {"misset": 40}),
    "met_two_neutrinos_two_leptons": (
        "met", SM, "u u~ > e+ ve mu- vm~", {"misset": 60, "missetmax": 200}),
    "met_tau_neutrino_max_only": ("met", SM, "u d~ > ta+ vt g", {"missetmax": 80}),
    "met_no_neutrino": ("met", SM, "u u~ > e+ e- g", {"misset": 100, "ptl": 25}),
    "met_from_a_decay": ("met", SM, "u d~ > w+ g, w+ > e+ ve",
                         {"misset": 40, "cut_decays": False}),
    "met_dark_matter_only": ("met_dark_matter", MSSM, "u u~ > n1 n1 g", {"misset": 150, "ptj": 60}),
    "met_dark_matter_and_neutrinos": ("met_dark_matter", MSSM, "e+ e- > n1 n1 ve ve~", {"misset": 60}),
    "met_listed": ("met_listed", MSSM, "u u~ > n1 n1 g",
                   {"misset": 150, "ptj": 60, "pdgs_as_neutrinos": "1000022"}),
    "met_listed_pair_and_mass": ("met_listed", MSSM, "u u~ > n1 n1 g", {
        "missetmax": 200, "mmnl": 230, "mmnlmax": 600, "ptllmin": 40, "ptllmax": 250,
        "pdgs_as_neutrinos": "1000022"}),
    "iso_a_j": ("iso", SM, "u u~ > a g", ISO),
    "iso_a_jj": ("iso", SM, "u u~ > a g g", ISO),
    "iso_a_jjj": ("iso", SM, "u u~ > a g g g", ISO),
    "iso_a_jj_xn2": ("iso", SM, "u u~ > a g g",
                     {**ISO, "R0gamma": 0.7, "xn": 2.0, "epsgamma": 0.5}),
    "iso_a_jj_default_cuts": ("iso", SM, "u u~ > a g g", {
        **ISO, "ptj": 20, "etaj": 5, "etaa": 2.5, "drjj": 0.4}),
    "iso_aa_j": ("iso", SM, "u u~ > a a g", ISO),
    # The limit is symmetric between two photons, so at epsgamma <= 1 the formula
    # the run card describes rejects every photon pair inside the cone too. Above 1
    # it accepts some that cuts.f rejects.
    "iso_aa_j_epsgamma4": ("iso", SM, "u u~ > a a g", {**ISO, "epsgamma": 4.0}),
    "iso_aa_jj": ("iso", SM, "u u~ > a a g g", ISO),
    "iso_aa_jj_no_em": ("iso", SM, "u u~ > a a g g", {**ISO, "isoEM": False}),
    "iso_aa_jjj": ("iso", SM, "u u~ > a a u u~ g", ISO),
    "iso_a_ll_j": ("iso", SM, "u u~ > a e+ e- g", ISO),
    "iso_a_ll_j_no_em": ("iso", SM, "u u~ > a e+ e- g", {**ISO, "isoEM": False}),
    "iso_a_bb_j_four_flavours": ("iso", SM, "u u~ > a b b~ g", ISO),
    "iso_a_bb_j_five_flavours": ("iso", SM, "u u~ > a b b~ g", {**ISO, "maxjetflavor": 5}),
    "iso_negative_ptgmin": ("iso", SM, "u u~ > a g g", {**ISO, "ptgmin": -1, "pta": 0}),
}


# ── the rule, restated ───────────────────────────────────────────────────────

def pt(p):
    return math.hypot(p[0], p[1])


def delta_phi(a, b):
    c = (a[0] * b[0] + a[1] * b[1]) / (pt(a) * pt(b))
    return math.acos(max(-1.0, min(1.0, c)))


def pseudorapidity(p):
    return -math.log(math.tan(math.atan2(pt(p), p[2]) / 2))


def rapidity(p, m):
    e = math.sqrt(m * m + sum(x * x for x in p))
    return 0.5 * math.log((e + p[2]) / (e - p[2]))


def listed(card):
    return [int(c) for c in card.get("pdgs_as_neutrinos", "").split(",") if c]


def classes(pdgs, card):
    """setcuts.f:217-237, the class of each leg."""
    out = []
    for pdg in pdgs:
        a = abs(pdg)
        if a <= min(card["maxjetflavor"], 6) or a == 21:
            out.append("j")
        elif a <= 5:
            out.append("b")
        elif a in (11, 13, 15):
            out.append("l")
        elif pdg == 22:
            out.append("a")
        elif a in (12, 14, 16) or a in listed(card):
            out.append("n")
        else:
            out.append("-")
    return out


def expected(case, pdgs, masses, point, documented=False):
    """(accepted, relative distance to the nearest threshold that was compared).

    `documented` puts each electromagnetic partial sum against the limit at its own
    distance, as the run card describes the cut, and not as cuts.f computes it."""
    _, _, _, overrides = CASES[case]
    card = {**OFF, **overrides}
    cls = classes(pdgs, card)
    ok, margin = True, math.inf

    def check(good, value, threshold):
        nonlocal ok, margin
        ok = ok and good
        margin = min(margin, abs(value - threshold) / max(abs(threshold), 1e-30))

    photon_isolation = card.get("ptgmin", 0) != 0
    # banner.py:4516-4522: a positive ptgmin drops pta and draj.
    if card.get("ptgmin", 0) > 0:
        card["pta"] = card["draj"] = 0
    floors = {"j": card["ptj"], "l": card["ptl"], "b": card["ptb"],
              "a": max(card["pta"], card.get("ptgmin", 0))}
    uncut = CASES[case][2].count(",") > 0
    for p, c, m in zip(point, cls, masses):
        if m > 20 or c in "n-" or (uncut and c == "l"):
            continue
        if floors[c] > 0:
            check(pt(p) >= floors[c], pt(p), floors[c])
        eta = card["eta" + c]
        if eta >= 0:
            check(abs(rapidity(p, m)) <= eta, abs(rapidity(p, m)), eta)

    neutrinos = [p for p, c in zip(point, cls) if c == "n"]
    if neutrinos:
        met = math.hypot(sum(p[0] for p in neutrinos), sum(p[1] for p in neutrinos))
        low, high = card.get("misset", 0), card.get("missetmax", -1)
        if low > 0:
            check(met >= low, met, low)
        if high >= 0:
            check(met <= high, met, high)

    momenta = [[math.sqrt(m * m + sum(x * x for x in p))] + p for p, m in zip(point, masses)]
    low, high = card.get("mmnl", 0), card.get("mmnlmax", -1)
    group = [p for p, c in zip(momenta, cls) if c in "nl"]
    if group and (low > 0 or high >= 0):
        total = [sum(p[k] for p in group) for k in range(4)]
        mass = math.sqrt(total[0] ** 2 - sum(x * x for x in total[1:]))
        if low > 0:
            check(mass >= low, mass, low)
        if high >= 0:
            check(mass <= high, mass, high)

    for i in range(len(point)):
        for j in range(i + 1, len(point)):
            # setcuts.f:473-481; no case here holds a pair of charged leptons beside it.
            if "n" in cls[i] + cls[j] and cls[i] in "nl" and cls[j] in "nl":
                both = pt([a + b for a, b in zip(point[i], point[j])])
                if card.get("ptllmin", 0) > 0:
                    check(both >= card["ptllmin"], both, card["ptllmin"])
                if card.get("ptllmax", -1) >= 0:
                    check(both <= card["ptllmax"], both, card["ptllmax"])
            pair = "".join(sorted(cls[i] + cls[j]))
            r = {"jj": card["drjj"], "aj": card["draj"]}.get(pair, 0)
            if r > 0:
                d = math.hypot(delta_phi(point[i], point[j]),
                               rapidity(point[i], masses[i]) - rapidity(point[j], masses[j]))
                check(d >= r, d, r)

    if photon_isolation:
        r0, eps, n = card["R0gamma"], card["epsgamma"], card["xn"]
        photons = [i for i, c in enumerate(cls) if c == "a"]
        for g in photons:
            check(pt(point[g]) >= card["ptgmin"], pt(point[g]), card["ptgmin"])
            hadronic = [p for p, c in zip(point, cls) if c == "j"]
            electromagnetic = [p for i, (p, c) in enumerate(zip(point, cls))
                               if c in "al" and i != g]
            for partners in [hadronic] + ([electromagnetic] if card["isoEM"] else []):
                near = sorted((math.hypot(delta_phi(point[g], p),
                                          pseudorapidity(point[g]) - pseudorapidity(p)), pt(p))
                              for p in partners)
                total, previous = 0.0, 0.0
                for d, partner_pt in near:
                    margin = min(margin, abs(d - r0) / r0)
                    if d <= r0:
                        total += partner_pt
                        # cuts.f:1189-1204 sorts the photon itself first among the
                        # electromagnetic partners and skips it in the sum but not
                        # in the limit, so each partial sum meets the limit at the
                        # distance before its own: 0 for the nearest partner, whose
                        # limit is then 0. Any partner inside the cone rejects.
                        slipped = partners is electromagnetic and not documented
                        at = previous if slipped else d
                        limit = eps * pt(point[g]) * (
                            (1 - math.cos(at)) / (1 - math.cos(r0))) ** abs(n)
                        check(total <= limit, total, limit if limit else 1.0)
                        previous = d
                for (a, _), (b, _) in zip(near, near[1:]):
                    margin = min(margin, abs(a - b) / r0)
    return ok, margin


# ── the points ───────────────────────────────────────────────────────────────

def offset(rng):
    return rng.choice((-1, 1)) * 10 ** rng.uniform(-5.3, -2)


def direction(transverse, eta, phi):
    return [transverse * math.cos(phi), transverse * math.sin(phi), transverse * math.sinh(eta)]


def balanced(legs):
    return legs + [[-sum(p[k] for p in legs) for k in range(3)]]


def scaled(point, factor):
    return [[x * factor for x in p] for p in point]


def draw_met(rng, case, pdgs, masses):
    card = {**OFF, **CASES[case][3]}
    legs = [direction(math.exp(rng.uniform(math.log(8), math.log(300))),
                      rng.uniform(-2.5, 2.5), rng.uniform(-math.pi, math.pi)) for _ in pdgs[1:]]
    point = balanced(legs)
    if "," in CASES[case][2]:
        # e+ ve on the W's mass shell, so the forced line is inside its window.
        mass = 80.419 + rng.uniform(-10, 10)
        w = [point[0][k] + point[1][k] for k in range(3)]
        energy = math.sqrt(mass ** 2 + sum(x * x for x in w))
        c, phi = rng.uniform(-1, 1), rng.uniform(-math.pi, math.pi)
        s = math.sqrt(1 - c * c)
        rest = [mass / 2 * x for x in (s * math.cos(phi), s * math.sin(phi), c)]
        along = sum(a * b for a, b in zip(w, rest)) / mass
        lepton = [r + b * (along / (energy + mass) + 0.5)
                  for r, b in zip(rest, w)]
        return [lepton, [w[k] - lepton[k] for k in range(3)], [-x for x in w]]
    cls = classes(pdgs, card)
    nu = [p for p, c in zip(point, cls) if c == "n"]
    thresholds = [card[k] for k in ("misset", "missetmax") if card.get(k, 0) > 0]
    if nu and thresholds and rng.random() < 0.6:
        met = math.hypot(sum(p[0] for p in nu), sum(p[1] for p in nu))
        near = offset(rng) if rng.random() < 0.6 else rng.uniform(-0.6, 0.6)
        point = scaled(point, rng.choice(thresholds) * (1 + near) / met)
    return point


def draw_iso(rng, case, pdgs, masses):
    card = {**OFF, **CASES[case][3]}
    r0, eps, n = card.get("R0gamma", 0.4), card.get("epsgamma", 1), card.get("xn", 1)
    floor = abs(
        card.get("ptgmin", card["pta"]))
    cls = classes(pdgs, card)
    legs = []
    first = direction(math.exp(rng.uniform(math.log(max(floor, 20)), math.log(250))),
                      rng.uniform(-2, 2), rng.uniform(-math.pi, math.pi))
    budget = {"j": 0.0, "l": 0.0, "b": 0.0, "a": 0.0}
    for index, c in enumerate(cls[:-1]):
        if index == 0:
            legs.append(first)
            continue
        if rng.random() < (0.75 if c != "a" else 0.35):
            style = rng.random()
            d = r0 * (1 + offset(rng)) if style < 0.3 else r0 * rng.uniform(0.15, 1.15)
            angle = rng.uniform(-math.pi, math.pi)
            limit = eps * pt(first) * ((1 - math.cos(d)) / (1 - math.cos(r0))) ** abs(n)
            room = max(limit - budget[c], 0.02 * limit)
            share = 1 + offset(rng) if rng.random() < 0.3 else rng.uniform(0.05, 1.5)
            transverse = max(room * share, 1e-2)
            budget[c] += transverse
            eta = pseudorapidity(first) + d * math.cos(angle)
            phi = math.atan2(first[1], first[0]) + d * math.sin(angle)
            legs.append(direction(transverse, eta, phi))
        else:
            legs.append(direction(math.exp(rng.uniform(math.log(5), math.log(250))),
                                  rng.uniform(-2.5, 2.5), rng.uniform(-math.pi, math.pi)))
    point = balanced(legs)
    if rng.random() < (0.9 if len(pdgs) == 2 else 0.12):
        near = offset(rng) if rng.random() < 0.5 else rng.uniform(-0.6, 0.6)
        point = scaled(point, floor * (1 + near) / pt(point[0]))
    return point


def draw_points(case, pdgs, masses):
    rng = random.Random("cut decisions " + case)
    draw = draw_iso if "> a " in CASES[case][2] else draw_met
    points = []
    while len(points) < POINTS:
        text = [["%.9g" % x for x in p] for p in draw(rng, case, pdgs, masses)]
        point = [[float(x) for x in p] for p in text]
        # cuts.f's DELTA_PHI and iso_getdr need real directions.
        if min(pt(p) for p in point) < 1e-2 or max(abs(pseudorapidity(p)) for p in point) > 8:
            continue
        ok, margin = expected(case, pdgs, masses, point)
        if margin < MARGIN:
            continue
        points.append((text, ok, margin))
    return points


# ── MadGraph ─────────────────────────────────────────────────────────────────

def run(args, cwd, log, **kwargs):
    with open(log, "a") as handle:
        code = subprocess.run(args, cwd=cwd, stdout=handle, stderr=subprocess.STDOUT, **kwargs)
    if code.returncode:
        sys.exit("%s failed; see %s\n%s" % (args, log, open(log).read()[-3000:]))


def process_directory(model, process):
    name = re.sub(r"[^a-zA-Z0-9]+", "_", "%s %s" % (model, process)).strip("_")
    directory = os.path.join(WORK, name)
    if not os.path.exists(os.path.join(directory, "bin", "madevent")):
        script = os.path.join(WORK, name + ".mg5")
        with open(script, "w") as handle:
            handle.write("set group_subprocesses False\nimport model %s\ngenerate %s\n"
                         "output %s -nojpeg\n" % (model, process, directory))
        run(["bash", os.path.join(HERE, "mg5_pinned.sh"), script], HERE,
            os.path.join(WORK, name + ".log"))
    return directory


def run_card(case, own_keys=True):
    card = {**OFF, **CASES[case][3]}
    if not own_keys:
        card.pop("pdgs_as_neutrinos", None)
    return "".join("  %s = %s\n" % (value, key) for key, value in card.items())


def count_as_neutrinos(directory, codes):
    """MadGraph's setcuts.f with one more neutrino line per code of `codes`."""
    path = os.path.join(directory, "SubProcesses", "setcuts.f")
    original = path + ".orig"
    if not os.path.exists(original):
        shutil.copy(path, original)
    lines = open(original).read().split("\n")
    last, = [i for i, line in enumerate(lines) if "eq.16) is_a_nu(i)=.true." in line]
    lines[last + 1:last + 1] = [
        "         if (abs(idup(i,1,iproc)).eq.%d) is_a_nu(i)=.true." % c for c in codes]
    with open(path, "w") as handle:
        handle.write("\n".join(lines))


def decide(case):
    _, model, process, overrides = CASES[case]
    directory = process_directory(model, process)
    log = os.path.join(WORK, case + ".log")
    open(log, "w").close()
    with open(os.path.join(directory, "Cards", "run_card.dat"), "w") as handle:
        handle.write(run_card(case, own_keys=False))
    count_as_neutrinos(directory, listed(overrides))
    environment = dict(os.environ)
    environment["LDFLAGS"] = environment.get("LDFLAGS", "") + (
        " -lc++" if sys.platform == "darwin" else " -lstdc++")
    environment["VG"] = "1"
    run([sys.executable, os.path.join(directory, "bin", "madevent"), "treatcards"], directory, log,
        env=environment, stdin=subprocess.DEVNULL)
    subdirectory, = [d for d in sorted(os.listdir(os.path.join(directory, "SubProcesses")))
                     if re.match(r"P\d", d)]
    subdirectory = os.path.join(directory, "SubProcesses", subdirectory)
    shutil.copy(DRIVER, os.path.join(subdirectory, "driver.f"))
    for stale in ("driver.o", "madevent", "setcuts.o", "cuts.o"):
        path = os.path.join(subdirectory, stale)
        if os.path.exists(path):
            os.remove(path)
    run(["make", "-j4"], os.path.join(directory, "Source"), log, env=environment)
    run(["make", "-j4", "madevent"], subdirectory, log, env=environment)

    def fortran(points):
        text = "%d\n" % len(points)
        for point in points:
            text += "".join(" ".join(p) + "\n" for p in point)
        done = subprocess.run(["./madevent"], cwd=subdirectory, input=text, text=True,
                              capture_output=True, env=environment)
        if done.returncode:
            sys.exit("%s: driver failed\n%s%s" % (case, done.stdout[-2000:], done.stderr[-2000:]))
        return done.stdout

    legs = [line.split() for line in fortran([]).splitlines() if line.startswith("LEG")]
    pdgs, masses = [int(f[2]) for f in legs], [float(f[3].replace("D", "E")) for f in legs]
    points = draw_points(case, pdgs, masses)
    output = fortran([p for p, _, _ in points])
    decisions = [f.split()[2] == "T" for f in output.splitlines() if f.startswith("DECISION")]
    if len(decisions) != len(points):
        sys.exit("%s: %d decisions for %d points" % (case, len(decisions), len(points)))
    wrong = [i for i, (d, (_, ok, _)) in enumerate(zip(decisions, points)) if d != ok]
    if wrong:
        for i in wrong[:10]:
            print(case, i, "cuts.f", decisions[i], "rule", points[i][1:], points[i][0])
        sys.exit("%s: cuts.f disagrees with the stated rule at %d points" % (case, len(wrong)))
    include = open(os.path.join(directory, "Source", "run_card.inc")).read()
    compiled = {}
    for key in ("MISSET", "MISSETMAX", "PTGMIN", "R0GAMMA", "XN", "EPSGAMMA", "ISOEM", "PTA",
                "DRAJ", "CUT_DECAYS", "MAXJETFLAVOR"):
        found = re.search(r"^\s*%s\s*=\s*(\S+)" % key, include, re.M | re.I)
        if found:
            compiled[key] = found.group(1)
    accepted = sum(decisions)
    near = sum(1 for _, _, m in points if m < 1e-3)
    print("%-32s %3d accepted, %3d rejected, %3d within 1e-3 of a threshold, nearest %.1e  %s" % (
        case, accepted, len(points) - accepted, near, min(m for _, _, m in points), compiled))
    documented = sum(expected(case, pdgs, masses, [[float(x) for x in p] for p in text],
                              documented=True)[0] != d
                     for d, (text, _, _) in zip(decisions, points))
    if documented:
        print("%-32s %3d decided otherwise by the documented formula" % ("", documented))
    return {
        "documented_formula_differs_at": documented,
        "family": CASES[case][0], "model": model, "process": process,
        "run_card": run_card(case).splitlines(),
        "madgraph_run_card_inc": compiled,
        "legs": [{"pdg": a, "mass": m} for a, m in zip(pdgs, masses)],
        "points": ["%d %s" % (d, " ".join(" ".join(p) for p in text))
                   for d, (text, _, _) in zip(decisions, points)],
    }


def main():
    os.makedirs(WORK, exist_ok=True)
    names = sys.argv[1:] or list(CASES)
    table = {"cases": {}}
    if os.path.exists(OUT):
        table = json.load(open(OUT))
    for name in names:
        table["cases"][name] = decide(name)
        version = open(os.path.join(ROOT, "research/refs/mg5amcnlo/VERSION")).read()
        table = {
            "_comment": "MadEvent's own accept (1) or reject (0) decision per point, each followed "
                        "by px py pz of the final-state legs in order. "
                        "Generated by validation/madgraph/gen_cut_decisions.py.",
            "mg_version": re.search(r"version\s*=\s*(\S+)", version).group(1),
            "cases": {k: table["cases"][k] for k in CASES if k in table["cases"]},
        }
        with open(OUT, "w") as handle:
            json.dump(table, handle, indent=0)
            handle.write("\n")


if __name__ == "__main__":
    main()
