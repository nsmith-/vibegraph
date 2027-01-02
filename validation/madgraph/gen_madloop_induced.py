#!/usr/bin/env python3
"""MadLoop's squared one-loop amplitudes of processes that have no Born.

For each process of a bank this writes the pinned MadGraph's standalone loop
output, runs it through madloop_induced_driver.f at given momenta, and records
|M|^2 summed over colour and helicity, per helicity, and the complex amplitude per
helicity and colour structure:

  photons  validation/oneloop/madloop_gg_aa.json: g g > a a through five massless
           flavours, and with the top as well.
  higgs    validation/oneloop/madloop_higgs_top_loop.json: g g > h, h g, h h, h g g
           and the quark channels of h + jet through the top loop.

The generate line says [sqrvirt=QCD], which is what [noborn=QCD] is called for a
standalone output; `/ b` is generated beside each process of the second bank to show
that the top alone runs in the loop.

Each point is checked before a file is written: the helicities add up to MadLoop's own
sum, the colour structures square to each helicity, no pole is left, opposite
helicities agree at mirrored momenta, and the sum is the same in a turned and boosted
frame. g g > h
and g g > a a through massless quarks are compared with their closed forms.

Usage (inside the madgraph environment):
  python validation/madgraph/gen_madloop_induced.py [--work DIR] [--check]
      [photons] [higgs]

`--check` compares with the committed file instead of writing it. The process
directories under the work area are a cache; delete one to regenerate it.
"""
import argparse
import cmath
import concurrent.futures
import json
import math
import os
import random
import re
import shutil
import subprocess
import sys
from pathlib import Path

from gen_madloop_poles import PARAM_CARD, Checks, decay, dump, rotate_and_boost

HERE = Path(__file__).resolve().parent
DRIVER = HERE / "madloop_induced_driver.f"
OUT = {
    "photons": HERE.parent / "oneloop" / "madloop_gg_aa.json",
    "higgs": HERE.parent / "oneloop" / "madloop_higgs_top_loop.json",
}
MODEL = "loop_sm-no_b_mass"
MT, MH, MU_R = 173.2, 125.0, 91.188
SEED = 20270101

# process: (masses of the final legs, initial spin x colour average times the
# identical-particle factor)
PROCESSES = {
    "g g > a a": ((0.0, 0.0), 512),
    "g g > h": ((MH,), 256),
    "g g > h g": ((MH, 0.0), 256),
    "g u > h u": ((MH, 0.0), 96),
    "u u~ > h g": ((MH, 0.0), 36),
    "g g > h h": ((MH, MH), 512),
    "g g > h g g": ((MH, 0.0, 0.0), 512),
}
SPIN_AVERAGE = 4
# bank: (process, forbidden particles)
RUNS = {
    "photons": [("g g > a a", " / t"), ("g g > a a", "")],
    "higgs": [(p, "") for p in PROCESSES if p != "g g > a a"],
}

# sqrt(s) and the transverse momentum of each final leg (2 -> 2), in GeV. Twice the
# top mass is 346.4.
PHOTONS = [(50, 20), (91.188, 30), (120, 58), (200, 50), (200, 95), (300, 40), (330, 150), (340, 60), (345, 100),
           (346, 50), (346, 170), (347, 50), (347, 170), (348, 100), (355, 60), (370, 180), (400, 100), (450, 30),
           (500, 240), (600, 150), (800, 60), (800, 390), (1000, 300), (1500, 700), (2000, 150), (2500, 1200),
           (3000, 800), (4000, 1900), (5000, 100), (5000, 2400)]
JET = [(130, 3), (200, 50), (250, 60), (300, 50), (340, 100), (346, 50), (346, 140), (347, 50), (347, 140), (355, 120),
       (400, 150), (450, 60), (500, 200), (600, 50), (600, 250), (700, 300), (800, 100), (900, 400), (1000, 200),
       (1000, 470), (1200, 550), (1500, 100), (1500, 700), (2000, 400), (2000, 950), (2500, 1200), (3000, 1450),
       (3500, 50), (4000, 1500), (5000, 1500)]
PAIR = [(251, 5), (270, 40), (300, 50), (340, 100), (346, 60), (346, 115), (347, 60), (347, 115), (355, 120),
        (400, 50), (400, 150), (450, 180), (500, 50), (500, 210), (600, 250), (700, 100), (800, 350), (900, 200),
        (1000, 450), (1200, 60), (1200, 550), (1500, 700), (1800, 300), (2000, 950), (2500, 500), (2500, 1200),
        (3000, 1450), (3500, 50), (4000, 1500), (5000, 1500)]
# g g > h: the Higgs mass is the only variable.
HIGGS_MASSES = [10, 30, 50, 80, 100, 125, 150, 200, 250, 300, 330, 340, 345, 346, 346.3, 346.5, 347, 348, 355, 370,
                400, 450, 500, 600, 800, 1000, 1500, 2000, 3000, 5000]
# g g > h g g: sqrt(s), the mass of the gluon pair, the Higgs's transverse momentum and,
# if given, the mass of the Higgs and the first gluon.
TWO_JETS = [(300, 90, 50, None), (346, 80, 100, None), (347, 80, 100, None), (360, 120, 50, None), (450, 100, 150, None),
            (500, 150, 50, None), (600, 345, 60, None), (600, 348, 60, None), (600, 100, 200, 346), (600, 100, 200, 347),
            (700, 200, 250, None), (800, 346, 200, None), (800, 347, 200, None), (800, 300, 100, 346),
            (800, 300, 100, 347), (1000, 120, 400, None), (1000, 600, 150, None), (1200, 300, 500, None),
            (1200, 800, 50, None), (1500, 346, 600, 347), (1500, 150, 700, None), (1500, 1000, 300, None),
            (2000, 300, 900, None), (2000, 1400, 100, None), (2500, 500, 1100, None), (3000, 200, 1400, None),
            (3000, 1500, 500, None), (4000, 800, 1500, None), (5000, 1000, 1500, None), (5000, 3500, 400, None)]
MIN_JET_PT, MIN_JET_DISTANCE = 20.0, 0.3


def rapidity_angle(p):
    return math.asinh(p[3] / math.hypot(p[1], p[2])), math.atan2(p[2], p[1])


def resolved(partons):
    (y1, f1), (y2, f2) = map(rapidity_angle, partons)
    turn = abs(f1 - f2)
    return min(math.hypot(*p[1:3]) for p in partons) > MIN_JET_PT and \
        math.hypot(y1 - y2, min(turn, 2 * math.pi - turn)) > MIN_JET_DISTANCE


def mass(*momenta):
    e, x, y, z = (sum(c) for c in zip(*momenta))
    return math.sqrt(e * e - x * x - y * y - z * z)


def points_of(process):
    """(kinematics, momenta) per point: the incoming legs along the z axis."""
    masses = PROCESSES[process][0]
    rng = random.Random(SEED)
    out = []

    def incoming(sqrt_s):
        return [[sqrt_s / 2, 0.0, 0.0, sqrt_s / 2], [sqrt_s / 2, 0.0, 0.0, -sqrt_s / 2]]

    if process == "g g > h":
        return [({"m_h": float(m)}, incoming(float(m)) + [[float(m), 0.0, 0.0, 0.0]]) for m in HIGGS_MASSES]
    three = len(masses) == 3
    rows = TWO_JETS if three else {"g g > a a": PHOTONS, "g g > h h": PAIR}.get(process, JET)
    for i, (sqrt_s, *rest) in enumerate(rows):
        sqrt_s = float(sqrt_s)
        recoil = float(rest[0]) if three else masses[1]
        pt = rest[1] if three else rest[0]
        energy = (sqrt_s**2 + masses[0]**2 - recoil**2) / (2 * sqrt_s)
        cos_theta = (-1)**i * math.sqrt(1 - pt**2 / (energy**2 - masses[0]**2))
        angles = [cos_theta, rng.uniform(0, 2 * math.pi)]
        first, other = decay([sqrt_s, 0.0, 0.0, 0.0], sqrt_s, masses[0], recoil, angles)
        kin = {"sqrt_s": sqrt_s, "pt": float(pt)}
        final = [first, other]
        if three:
            best = None
            for _ in range(20000 if rest[2] else 1000):
                pair = decay(other, recoil, 0.0, 0.0, [rng.uniform(-1, 1), rng.uniform(0, 2 * math.pi)])
                if resolved(pair):
                    off = abs(mass(first, pair[0]) - rest[2]) if rest[2] else 0.0
                    if best is None or off < best[0]:
                        best = off, pair
                    if not rest[2]:
                        break
            assert best and best[0] < 0.4, (process, rows[i], best)
            final = [first, *best[1]]
            kin.update(m_gg=recoil, m_hg=[mass(first, g) for g in best[1]])
        out.append((kin, incoming(sqrt_s) + final))
    return out


def write_card(path, m_h):
    """The parameter card with the masses of this bank. No widths for the top and the
    Higgs: MadLoop would put the top's into the loop propagators."""
    text = PARAM_CARD.read_text()
    for pattern, value in ((r"(?mi)^(\s*6\s+)\S+(\s*#\s*MT\b)", MT), (r"(?mi)^(\s*6\s+)\S+(\s*#\s*ymt\b)", MT),
                           (r"(?mi)^(\s*25\s+)\S+(\s*#\s*MH\b)", m_h), (r"(?mi)^(\s*DECAY\s+6\s+)\S+(.*)", 0.0),
                           (r"(?mi)^(\s*DECAY\s+25\s+)\S+(.*)", 0.0)):
        text, n = re.subn(pattern, lambda m, v=value: "%s%.10e%s" % (m[1], v, m[2]), text)
        assert n == 1, pattern
    path.write_text(text)


def parameter(name):
    return float(re.search(rf"(?m)^\s*\d+\s+(\S+)\s*#\s*{name}\b", PARAM_CARD.read_text())[1])


def generate(process, forbidden, work):
    name = "induced_" + re.sub(r"\W+", "_", (process + forbidden).replace("~", "x")).strip("_")
    procdir, log = work / name, work / f"{name}.log"
    if not (procdir / "SubProcesses").is_dir():
        script = work / f"{name}.mg5"
        script.write_text("set ninja None --no_save\nset collier None --no_save\n"
                          f"import model {MODEL}\ngenerate {process}{forbidden} [sqrvirt=QCD]\n"
                          f"output standalone {procdir} -nojpeg\n")
        with open(log, "w") as f:
            subprocess.run(["bash", str(HERE / "mg5_pinned.sh"), str(script)],
                           stdout=f, stderr=subprocess.STDOUT, check=True)
    (pdir,) = [d for d in (procdir / "SubProcesses").glob("P*") if d.is_dir()]
    # A threshold that double precision does not reach, so that everything is done in
    # quadruple precision: its own estimate in double precision has been wrong by a
    # factor of 4000. No helicity filter, so that no helicity is identified with another.
    params = procdir / "Cards" / "MadLoopParams.dat"
    text = params.read_text()
    text, n1 = re.subn(r"(#MLStabThres\n)!?[^\n]*", r"\g<1>1.0d-18", text)
    text, n2 = re.subn(r"(#HelicityFilterLevel\n)!?[^\n]*", r"\g<1>0", text)
    assert (n1, n2) == (1, 1)
    params.write_text(text)
    found = re.search(r"diagrams generated: 0 Born, (\d+)(?:\(\+(\d+)\))? loops, (\d+) R2, (\d+) UV", log.read_text())
    return pdir, dict(zip(("loop", "loop_identified_with_another", "r2", "uv"), (int(x or 0) for x in found.groups())))


def build_driver(pdir):
    """Put the driver in the place of MadLoop's own; the colour structures with the
    matrix of their sums over colour."""
    source = (pdir / "loop_matrix.f").read_text()
    source += (pdir / "compute_color_flows.f").read_text()
    dims = {k: int(re.search(rf"\b{k}\s*=\s*(\d+)", source).group(1))
            for k in ("NEXTERNAL", "NCOMB", "NSQUAREDSO", "NLOOPAMPSO", "NLOOPFLOWS")}
    assert dims["NSQUAREDSO"] == dims["NLOOPAMPSO"] == 1, dims
    (pdir / "driver_dims.inc").write_text("".join(
        f"      INTEGER {k}\n      PARAMETER ({k}={v})\n" for k, v in dims.items()))
    shutil.copy(DRIVER, pdir / "check_sa.f")
    for stale in ("check", "check_sa.o"):
        (pdir / stale).unlink(missing_ok=True)
    with open(pdir / "build.log", "w") as f:
        subprocess.run(["make", "check"], cwd=pdir, stdout=f, stderr=subprocess.STDOUT, check=True)
    resources = pdir / "MadLoop5_resources"
    flows = [" ".join(f.split()) for f in re.findall(r"# Coefficient for flow number \d+ with expr\.\s*(.*)",
                                                    (resources / "ML5_0_LoopColorFlowCoefs.dat").read_text())]
    rows = [[int(x) for x in line.split()] for line in
            (resources / "ML5_0_LoopColorFlowMatrix.dat").read_text().replace("EOF", "").splitlines() if line.strip()]
    matrix = [[a / b for a, b in zip(num, den)] for num, den in zip(rows[::2], rows[1::2])]
    assert len(flows) == len(matrix) == dims["NLOOPFLOWS"] and all(f.startswith("1 ") for f in flows), flows
    return [f[2:] for f in flows], matrix


def evaluate_one(pdir, name, job):
    """The driver at one point in a directory of its own; (points, Higgs mass)."""
    points, m_h = job
    d = pdir / "runs" / name
    shutil.rmtree(d, ignore_errors=True)
    shutil.copytree(pdir / "MadLoop5_resources", d / "MadLoop5_resources")
    write_card(d / "param_card.dat", m_h)
    (d / "points.dat").write_text(f"{len(points)}\n" + "".join(
        f"{MU_R!r} {helicities:d}\n" + "".join(" ".join(f"{x:.17e}" for x in p) + "\n" for p in moms)
        for moms, helicities in points))
    with open(d / "run.log", "w") as f:
        subprocess.run([str(pdir / "check")], cwd=d, stdout=f, stderr=subprocess.STDOUT, check=True)
    lines = (d / "points.out").read_text().splitlines()
    assert lines[-1] == "END"
    out = []
    for line in lines[:-1]:
        key, *rest = line.split()
        if key == "FLW":
            v = [float(x) for x in rest]
            out[-1]["HEL"][-1]["flows"].append([complex(*v[k:k + 2]) for k in (1, 3, 5)])
        elif key == "POINT":
            out.append({"alpha_s": float(rest[1]), "HEL": []})
        else:
            row = {"accuracy": float(rest[0]), "code": int(rest[1]), "seconds": float(rest[2]),
                   "ans": [float(x) for x in rest[3:6]]}
            if key == "SUM":
                out[-1]["SUM"] = row
            else:
                out[-1]["HEL"].append(dict(row, h=[int(x) for x in rest[6:]], flows=[]))
    assert len(out) == len(points)
    return out


def triangle(m_h):
    """|M|^2 of g g > h summed over colour and helicity: the heavy-top amplitude
    alpha_s m_h^2 / (6 pi v) per colour and equal helicities, times the form factor."""
    tau = 4 * MT**2 / m_h**2
    if tau >= 1:
        f = math.asin(1 / math.sqrt(tau))**2 + 0j
    else:
        root = math.sqrt(1 - tau)
        # (1 + root) / (1 - root) without the cancellation at small tau
        f = -0.25 * (math.log((1 + root)**2 / tau) - 1j * math.pi)**2
    form = 1.5 * tau * (1 + (1 - tau) * f)
    v = 1 / math.sqrt(math.sqrt(2) * parameter("Gf"))
    return form, 16 * (parameter("aS") * m_h**2 / (6 * math.pi * v))**2 * abs(form)**2


def photons_massless(moms, h):
    """|M|^2 of g g > a a through five massless flavours for the given physical
    helicities, summed over colour: 8 (4 alpha alpha_s sum Q^2)^2 |A|^2."""
    s = 2 * moms[0][0] * moms[1][0] * 2
    t = -2 * (moms[0][0] * moms[2][0] - sum(a * b for a, b in zip(moms[0][1:], moms[2][1:])))
    u = -s - t
    # all legs incoming: the final helicities flip
    plus = sum(x > 0 for x in (h[0], h[1], -h[2], -h[3]))

    def unequal(a, b, c):
        # helicities equal on the two legs of invariant a
        log = cmath.log(abs(b / c)) + (0 if b * c > 0 else 1j * math.pi * (1 if b > 0 else -1) * -1)
        return -0.5 * (b * b + c * c) / a**2 * (log**2 + math.pi**2) - (b - c) / a * log - 1
    if plus in (0, 1, 3, 4):
        a = 1.0
    elif h[0] == h[1]:
        a = unequal(s, t, u)
    elif h[0] == -h[2]:
        a = unequal(t, s, u)
    else:
        a = unequal(u, t, s)
    charges = 3 * 1 / 9 + 2 * 4 / 9
    return 8 * (4 * parameter("aS") / parameter("aEWM1") * charges)**2 * abs(a)**2


def check_point(checks, what, average, r, turned, mirrored, matrix):
    total, size = r["SUM"]["ans"][0] * average, r["SUM"]["ans"][0]
    for name, rows in (("sum", [r["SUM"], turned["SUM"]]), ("helicity", r["HEL"] + mirrored["HEL"])):
        for row in rows:
            # A helicity whose amplitude vanishes has no relative accuracy, and the
            # threshold is far below what a comparison in double precision needs.
            if not (row["accuracy"] <= 1e-12 or abs(row["ans"][0]) < 1e-20 * size):
                sys.exit(f"!!! {what}: {name}: accuracy {row['accuracy']}, return code {row['code']}")
            for pole in row["ans"][1:]:
                checks.close("poles", what, pole / size, 0.0, 1e-9)
    checks.close("turned_and_boosted", what, turned["SUM"]["ans"][0] / size, 1.0, 1e-8)
    rows = []
    for hel in r["HEL"]:
        square = hel["ans"][0] * average / SPIN_AVERAGE
        flows = [f[0] for f in hel["flows"]]
        from_flows = sum((a * matrix[i][j] * b.conjugate()).real
                         for i, a in enumerate(flows) for j, b in enumerate(flows))
        checks.close("colour_structures", f"{what} {hel['h']}", from_flows / total, square / total, 1e-9)
        rows.append({"h": hel["h"], "squared": square, "flows": [[f.real, f.imag] for f in flows],
                     "madloop_accuracy": hel["accuracy"], "madloop_return_code": hel["code"]})
    by_h = {tuple(row["h"]): row["squared"] for row in rows}
    checks.close("helicity_sum", what, sum(by_h.values()) / total, 1.0, 1e-9)
    # With three final legs and an absorptive part, opposite helicities differ at one
    # point; parity relates them at mirrored ones.
    for hel in mirrored["HEL"]:
        checks.close("parity", what, hel["ans"][0] * average / SPIN_AVERAGE / total,
                     by_h[tuple(-y for y in hel["h"])] / total, 1e-8)
    return total, rows


def run(process, forbidden, work, checks):
    masses, average = PROCESSES[process]
    pdir, counts = generate(process, forbidden, work)
    flows, matrix = build_driver(pdir)
    given = points_of(process)
    jobs = []
    for kin, moms in given:
        m_h = kin.get("m_h", MH)
        final = (m_h,) if process == "g g > h" else masses
        turned = [rotate_and_boost(p, x) for p, x in zip(moms, (0.0, 0.0, *final))]
        mirrored = [[e, x, -y, z] for e, x, y, z in moms]
        jobs.append(([(moms, True), (turned, False), (mirrored, True)], m_h))
    with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
        results = list(pool.map(lambda k: evaluate_one(pdir, f"point_{k}", jobs[k]), range(len(jobs))))
    points, seconds = [], []
    for (kin, m), (r, turned, mirrored) in zip(given, results):
        what = f"{process}{forbidden} {kin}"
        total, rows = check_point(checks, what, average, r, turned, mirrored, matrix)
        entry = {**kin, "momenta": m, "squared_summed": total,
                 "madloop_accuracy": r["SUM"]["accuracy"], "madloop_return_code": r["SUM"]["code"]}
        if process == "g g > h":
            form, closed = triangle(kin["m_h"])
            # Next to the threshold the form factor has a square root.
            checks.close("triangle_closed_form", what, total / closed, 1.0, 1e-8)
            entry.update(form_factor=[form.real, form.imag], closed_form=closed)
        if process == "g g > a a" and forbidden:
            for row in rows:
                checks.close("massless_closed_form", f"{what} {row['h']}", row["squared"] / total,
                             photons_massless(m, row["h"]) / total, 1e-8)
        entry["helicities"] = rows
        points.append(entry)
        seconds.append(r["SUM"]["seconds"])
    quad = sum(p["madloop_return_code"] // 10 % 10 == 2 for p in points)
    codes = [row["madloop_return_code"] for p in points for row in p["helicities"]]
    print(f"{process}{forbidden}: {counts}; seconds per helicity-summed point {min(seconds):.3f} to {max(seconds):.3f}, "
          f"{quad} of {len(points)} points and {sum(c // 10 % 10 == 2 for c in codes)} of {len(codes)} helicities in "
          f"quadruple precision, {sum(c // 100 == 4 for c in codes)} unstable", flush=True)
    return {"process": process, "generated_as": f"import model {MODEL}; generate {process}{forbidden} [sqrvirt=QCD]",
            "average_and_symmetry_factor": average, "diagrams": counts, "colour_structures": flows,
            "colour_matrix": matrix, "points": points}


CONVENTION = {
    "squared_summed": "|M|^2, M the one-loop amplitude with all its couplings and factors of 1/(16 pi^2), summed over all "
                      "colours and helicities; no average, no symmetry factor. GeV^(8 - 2n) for n legs. MadLoop's own "
                      "value is this over average_and_symmetry_factor.",
    "helicities": "One row per configuration. squared: |M|^2 summed over colour. h: one label per leg in the order of the "
                  "process string, the physical helicity of a vector, twice that of a fermion, 0 for the Higgs "
                  "(HELAS NHEL). Opposite configurations are equal with two final legs; with three they "
                  "differ where the loop has an absorptive part, and are equal at mirrored momenta.",
    "flows": "[re, im] of the coefficient of each of colour_structures in M, so that squared = sum_ij flow_i "
             "colour_matrix_ij conj(flow_j). MadLoop's own phases: HELAS wave functions at these momenta and MadGraph's "
             "overall factor; only ratios of flows within a helicity are free of them.",
    "colour_structures": "Traces and strings of T^a = lambda^a / 2; the numbers are legs, counted from 1. colour_matrix is "
                         "their product summed over colour.",
    "momenta": "[E, px, py, pz] in GeV, in the order of the process string, incoming first.",
    "pt": "Transverse momentum of the first final leg, GeV.",
    "accuracy": "madloop_accuracy is MadLoop's relative estimate, from reducing with two loop directions; 0 means beyond "
                "double precision after the rescue in quadruple precision. madloop_return_code: hundreds 2 stable, 3 "
                "rescued, 4 not within MLStabThres; the accuracy is then still below 1e-12, or the amplitude vanishes; tens 1 "
                "double, 2 quadruple precision. Quadruple precision was asked for everywhere (MLStabThres = 1e-18).",
    "helicity_by_helicity": "SLOOPMATRIXHEL_THRES is called with the number of one configuration (-1 for the sum), with "
                            "HelicityFilterLevel = 0 in MadLoopParams.dat.",
}


def document(bank, work):
    checks = Checks()
    processes = [run(p, f, work, checks) for p, f in RUNS[bank]]
    if bank == "higgs":
        for entry in processes:
            _, counts = generate(entry["process"], " / b", work)
            if counts != entry["diagrams"]:
                sys.exit(f"!!! {entry['process']}: not the top alone: {counts} without the b quark")
    print("worst deviation of each check:")
    for name, err in sorted(checks.worst.items()):
        print(f"  {name:28s} {err:.1e}")
    convention = dict(CONVENTION)
    if bank == "higgs":
        convention["triangle"] = (
            "g g > h has the Higgs mass m_h as its only variable. closed_form = 16 (alpha_s m_h^2 / (6 pi v))^2 |F|^2 with "
            "form_factor F = 3/2 tau (1 + (1 - tau) f(tau)), tau = 4 m_t^2 / m_h^2, f = arcsin^2(1/sqrt(tau)) or, below "
            "tau = 1, -1/4 (ln((1 + r)/(1 - r)) - i pi)^2 with r = sqrt(1 - tau).")
        convention["two_jets"] = ("m_gg: mass of the two final gluons; m_hg: of the Higgs with each of them. Every final "
                                  "gluon has a transverse momentum above 20 GeV and the two are 0.3 apart.")
    return {
        "_comment": "MadLoop (pinned MadGraph5_aMC@NLO 3.7.1) standalone amplitudes of processes without a Born, written "
                    "by validation/madgraph/gen_madloop_induced.py.",
        "convention": convention,
        "parameters": {"alpha_s": parameter("aS"), "alpha": 1 / parameter("aEWM1"), "G_F": parameter("Gf"),
                       "m_Z": parameter("MZ"), "m_t": MT, "m_h": MH, "top_yukawa_mass": MT, "top_width": 0.0,
                       "higgs_width": 0.0, "massless_flavours": 5,
                       "note": "alpha_s does not run; nothing depends on mu_R. v = (sqrt(2) G_F)^(-1/2)."},
        "checks": dict(sorted(checks.worst.items())),
        "processes": processes,
    }


def compare(old, new):
    """Worst difference: squares relative to the sum of their point, flows to its root,
    the rest exactly; in units of 1e-8."""
    worst = 0.0
    for key in ("convention", "parameters"):
        assert old[key] == new[key], key
    assert len(old["processes"]) == len(new["processes"])
    for a, b in zip(old["processes"], new["processes"]):
        for key in a:
            assert key == "points" or a[key] == b[key], (a["process"], key)
        assert len(a["points"]) == len(b["points"]), a["process"]
        for p, q in zip(a["points"], b["points"]):
            total = p["squared_summed"]
            off = [abs(q["squared_summed"] / total - 1)]
            off += [abs(x - y) / abs(max(map(abs, k))) for k, l in zip(p["momenta"], q["momenta"]) for x, y in zip(k, l)]
            assert [h["h"] for h in p["helicities"]] == [h["h"] for h in q["helicities"]]
            for h, k in zip(p["helicities"], q["helicities"]):
                off.append(abs(h["squared"] - k["squared"]) / total)
                off += [abs(x - y) / math.sqrt(total) for f, g in zip(h["flows"], k["flows"]) for x, y in zip(f, g)]
            worst = max(worst, *(x / 1e-8 for x in off))
    return worst


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("banks", nargs="*", help="photons, higgs; both if none is named")
    parser.add_argument("--work", type=Path, default=HERE / "work" / "nlo")
    parser.add_argument("--check", action="store_true", help="compare with the committed files, write nothing")
    args = parser.parse_args()
    if not set(args.banks) <= set(OUT):
        parser.error(f"unknown bank in {args.banks}")
    args.work.mkdir(parents=True, exist_ok=True)
    for bank in args.banks or OUT:
        doc = document(bank, args.work.resolve())
        path = OUT[bank]
        if args.check:
            worst = compare(json.loads(path.read_text()), json.loads(dump(doc)))
            print(f"{os.path.relpath(path)}: worst difference {worst:.2g} of its bound")
            if not worst <= 1:
                sys.exit("!!! not reproduced")
        else:
            path.write_text(dump(doc) + "\n")
            print("wrote", os.path.relpath(path))


if __name__ == "__main__":
    main()
