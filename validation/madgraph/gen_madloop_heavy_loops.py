#!/usr/bin/env python3
"""MadLoop's one-loop QCD virtuals with massive quarks in the loops, and without.

Writes validation/oneloop/madloop_heavy_loops.json: Z + jet, and a lepton pair with one
and two jets, at 20 points each from 150 GeV to 5 TeV. Every point is evaluated in four
variants of the quarks in the loops (see gen_madloop_poles.VARIANTS, whose machinery
this uses): a massive b and t beside four massless flavours, a massive t beside five,
and both again without the massive ones. Summed and per helicity, all in quadruple
precision.

Checked before the file is written: double poles, and with three partons single poles,
against their closed forms; the poles and the ultraviolet counterterms unchanged by the
massive quarks, which are subtracted at zero momentum; the helicities against the sum;
the sum in a turned and boosted frame; and the massive loops of u u~ > z g against those
of d d~ > z g, which are opposite because only the axial coupling of the Z to the loop
survives there.

Usage (inside the madgraph environment):
  python validation/madgraph/gen_madloop_heavy_loops.py [--work DIR] [--check]

`--check` compares with the committed file instead of writing it. The process
directories under the work area are a cache; delete one to regenerate it.
"""
import argparse
import concurrent.futures
import json
import math
import os
import random
import re
import sys
import time
from pathlib import Path

from gen_madloop_poles import (MZ, PARAM_CARD, PROCESSES, VARIANTS, Checks, beta0, build_driver, check_closed_forms,
                               coefficients, compare, dump, evaluate, generate, helicity_rows, momenta,
                               rotate_and_boost, split)

HERE = Path(__file__).resolve().parent
OUT = HERE.parent / "oneloop" / "madloop_heavy_loops.json"
BANK = ("u u~ > z g", "d d~ > z g", "g u > z u", "u u~ > e+ e- g", "g u > e+ e- u", "u u~ > e+ e- g g",
        "g g > e+ e- u u~")
# with the massive quarks: without them
PAIRS = {"massive_b_t": "nf4", "massive_t": "nf5"}
SEED = 20270102

# sqrt(s); transverse momentum, mass of the lepton pair; mass of the two partons where
# there are two. The pair of a Z + jet process is the Z.
POINTS = [(150, 20, 91.188, 40), (200, 50, 91.188, 60), (250, 30, 60, 100), (300, 90, 91.188, 80),
          (340, 60, 120, 100), (350, 100, 91.188, 120), (360, 30, 91.188, 200), (400, 150, 91.188, 80),
          (500, 80, 250, 120), (600, 200, 91.188, 150), (700, 60, 91.188, 345), (700, 90, 91.188, 348),
          (800, 300, 200, 250), (1000, 400, 91.188, 200), (1300, 200, 400, 600), (2000, 900, 91.188, 300),
          (2500, 300, 91.188, 1200), (3000, 1200, 91.188, 900), (4000, 800, 1000, 1500), (5000, 2000, 91.188, 1500)]


def kinematics(process):
    """The points of POINTS in the form gen_madloop_poles.momenta takes. Everything but
    the jets' and the leptons' own masses is the same for every process."""
    legs, masses = PROCESSES[process][:2]
    partons = sum(k is not None for k in legs[2:])
    rng = random.Random(SEED)
    out = []
    for i, (sqrt_s, pt, pair_mass, recoil_mass) in enumerate(POINTS):
        sqrt_s, phi = float(sqrt_s), rng.uniform(0, 2 * math.pi)
        lepton, parton = ([rng.uniform(-0.8, 0.8), rng.uniform(0, 2 * math.pi)] for _ in range(2))
        pair_mass = MZ if masses[0] else float(pair_mass)
        recoil_mass = float(recoil_mass) if partons == 2 else 0.0
        energy = (sqrt_s**2 + pair_mass**2 - recoil_mass**2) / (2 * sqrt_s)
        cos_theta = (-1)**i * math.sqrt(1 - pt**2 / (energy**2 - pair_mass**2))
        kin = {"sqrt_s": sqrt_s, "pair_mass": pair_mass, "pair": [cos_theta, phi], "generic_frame": False}
        if not masses[0]:
            kin["lepton"] = lepton
        if partons == 2:
            kin.update(recoil_mass=recoil_mass, parton=parton)
        out.append((kin, MZ if i % 2 else sqrt_s / 2))
    return out


def run(process, variant, work, checks):
    """The points of one process in one variant: Born, coefficients, helicity rows."""
    legs, masses, n, average, identical = PROCESSES[process]
    _, _, nf, massive = VARIANTS[variant]
    pdir, counts = generate(process, variant, work)
    # A threshold that double precision does not reach: everything in quadruple.
    params = pdir.parent.parent / "Cards" / "MadLoopParams.dat"
    text, found = re.subn(r"(#MLStabThres\n)[^\n]*", r"\g<1>1.0d-18", params.read_text())
    assert found == 1
    params.write_text(text)
    build_driver(pdir)
    source = "".join(f.read_text() for f in sorted(pdir.glob("*coef_construction_*.f")))
    heavy = set(re.findall(r"\bMDL_M([BT])\b", source))
    want = {"massive_b_t": {"B", "T"}, "massive_t": {"T"}}.get(variant, set())
    if heavy != want:
        sys.exit(f"!!! {process} ({variant}): massive quarks in the loops: {heavy or 'none'}")
    given = [(kin, momenta(kin, masses), mu_r) for kin, mu_r in kinematics(process)]

    def one(k):
        _, moms, mu_r = given[k]
        turned = [rotate_and_boost(p, m) for p, m in zip(moms, (0.0, 0.0, *masses))]
        start = time.time()
        (r,) = evaluate(pdir, [(moms, mu_r)], run_dir=pdir / "runs" / f"point_{k}")
        middle = time.time()
        (t,) = evaluate(pdir, [(turned, mu_r)], sum_only=True, run_dir=pdir / "runs" / f"turned_{k}")
        return r, t, (time.time() - middle, middle - start)

    with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
        results = list(pool.map(one, range(len(given))))
    points, uv = [], -n * beta0(nf)
    for (kin, moms, mu_r), (r, turned, _) in zip(given, results):
        what = f"{process} ({variant}) sqrt(s)={kin['sqrt_s']}"
        s, factor = r["SUM"], average * identical
        for row in (s, turned["SUM"], *r["HEL"]):
            if not (row["accuracy"] <= 1e-12 or row["ans"][0] <= 1e-20 * s["ans"][0]):
                sys.exit(f"!!! {what}: accuracy {row['accuracy']}, return code {row['code']}")
        c = coefficients(s["ans"], r["ao2pi"])
        other = coefficients(turned["SUM"]["ans"], r["ao2pi"])
        for k in c:
            checks.close("turned_and_boosted", what, other[k], c[k])
        born = s["ans"][0] * factor
        check_closed_forms(checks, what, process, nf, moms, mu_r, c)
        split(checks, what, c, r["CTS"], born, r["ao2pi"], uv)
        rows, zeros = helicity_rows(checks, what, r, factor, c, born, uv)
        for h in rows:
            with checks.of_share(h["born"] / born):
                check_closed_forms(checks, f"{what} {h['h']}", process, nf, moms, mu_r, h)
        points.append({"kin": kin, "mu_r": mu_r, "momenta": moms, "alpha_s": r["ao2pi"] * 2 * math.pi, "born": born,
                       "c": c, "accuracy": s["accuracy"], "code": s["code"], "rows": rows, "zeros": zeros})
    codes = [p["code"] for p in points] + [h["madloop_return_code"] for p in points for h in p["rows"]]
    alone, full = zip(*(t for _, _, t in results))
    print(f"{process} ({variant}): {counts}; seconds per point {min(alone):.1f} to {max(alone):.1f} summed, "
          f"{min(full):.1f} to {max(full):.1f} with every helicity; {sum(c // 10 % 10 == 2 for c in codes)} of "
          f"{len(codes)} numbers in quadruple precision, {sum(c // 100 == 4 for c in codes)} unstable", flush=True)
    return counts, points


def numbers(c):
    return {k: c[k] for k in ("double_pole", "single_pole", "finite", "r2_finite")}


def process_entry(process, runs, checks):
    """The variants of one process beside one another."""
    _, _, n, average, identical = PROCESSES[process]
    first = runs["nf4"][1]
    points = []
    for i, p in enumerate(first):
        what = f"{process} sqrt(s)={p['kin']['sqrt_s']}"
        entry = {**{k: v for k, v in p["kin"].items() if k != "generic_frame"}, "mu_r": p["mu_r"],
                 "momenta": p["momenta"], "born_summed": p["born"], "zero_born_helicities": p["zeros"], "variants": {}}
        for variant, (_, points_v) in runs.items():
            q = points_v[i]
            assert (q["momenta"], q["mu_r"], q["zeros"]) == (p["momenta"], p["mu_r"], p["zeros"])
            checks.close("born_in_every_variant", what, q["born"] / p["born"], 1.0)
            out = {**numbers(q["c"])}
            light = runs[PAIRS[variant]][1][i] if variant in PAIRS else None
            if light:
                for a, b in [(q["c"], light["c"]), *zip(q["rows"], light["rows"])]:
                    with checks.of_share(a.get("born", q["born"]) / q["born"]):
                        for k in ("double_pole", "single_pole"):
                            checks.close("poles_as_without_massive_quarks", what, a[k], b[k])
                out["finite_from_massive_quarks"] = q["c"]["finite"] - light["c"]["finite"]
            out["madloop_accuracy"], out["madloop_return_code"] = q["accuracy"], q["code"]
            out["helicities"] = [{"h": h["h"], "born": h["born"], **numbers(h),
                                  "madloop_accuracy": h["madloop_accuracy"],
                                  "madloop_return_code": h["madloop_return_code"]} for h in q["rows"]]
            entry["variants"][variant] = out
        points.append(entry)
    return {"process": process, "alpha_s_power_of_born": n, "average_and_symmetry_factor": average * identical,
            "diagrams": {v: counts for v, (counts, _) in runs.items()}, "points": points}


def document(work):
    checks = Checks()
    runs = {}
    for process in BANK:
        runs[process] = {v: run(process, v, work, checks) for pair in PAIRS.items() for v in pair}
    entries = [process_entry(p, runs[p], checks) for p in BANK]
    up, down = (next(e for e in entries if e["process"] == p)["points"] for p in ("u u~ > z g", "d d~ > z g"))
    for a, b in zip(up, down):
        assert a["momenta"] == b["momenta"]
        for v in PAIRS:
            x, y = (e["born_summed"] * e["variants"][v]["finite_from_massive_quarks"] for e in (a, b))
            checks.close("up_against_down", f"{v} sqrt(s)={a['sqrt_s']}", x / a["born_summed"], -y / a["born_summed"])
    alpha_s = entries and runs[BANK[0]]["nf4"][1][0]["alpha_s"]
    for variants in runs.values():
        for _, points in variants.values():
            for p in points:
                checks.close("alpha_s", "one value", p["alpha_s"], alpha_s, 1e-14)
    print("worst deviation of each check:")
    for name, err in sorted(checks.worst.items()):
        print(f"  {name:32s} {err:.1e}")
    return {
        "_comment": "MadLoop (pinned MadGraph5_aMC@NLO 3.7.1) standalone virtuals with and without massive quarks in the "
                    "loops, written by validation/madgraph/gen_madloop_heavy_loops.py.",
        "convention": {
            "coefficients": "double_pole, single_pole, finite, r2_finite, born, h, zero_born_helicities and momenta as in "
                            "madloop_reference.json: 2 Re<M0|M1> = (alpha_s/2pi) * (4pi)^eps/Gamma(1-eps) * B * "
                            "(double_pole/eps^2 + single_pole/eps + finite), ratios to the Born beside them, 't "
                            "Hooft-Veltman scheme, no collinear counterterm. muR is inside the coefficients.",
            "renormalisation": "MS-bar alpha_s with the massless flavours of the variant; the massive quarks' loops are "
                               "subtracted at zero momentum. At these processes' powers of alpha_s and numbers of gluons "
                               "the massive quarks leave no ultraviolet counterterm in the sum.",
            "variants": {
                "massive_b_t": "u, d, s, c massless, b and t massive: loop_sm",
                "nf4": "u, d, s, c: loop_sm, / b t",
                "massive_t": "u, d, s, c, b massless, t massive: loop_sm-no_b_mass",
                "nf5": "u, d, s, c, b: loop_sm-no_b_mass, / t. The b alone leaves its axial coupling to the Z "
                       "without the t's: an anomalous amplitude, here only to be compared with massive_t",
            },
            "finite_from_massive_quarks": "finite minus that of nf4 (massive_b_t) or nf5 (massive_t). For massive_b_t it is "
                                          "the sum of the b and the t loops.",
            "z_couplings": "Z + jet: the Z on its shell, summed over its polarisations. Lepton pairs: photon and Z with its "
                           "width, the loops in which both couple to a closed quark line included.",
            "accuracy": "madloop_accuracy is MadLoop's relative estimate, from reducing with two loop directions; 0 means "
                        "beyond double precision. madloop_return_code: hundreds 2 stable, 3 rescued, 4 not within "
                        "MLStabThres = 1e-18, the accuracy then still below 1e-12; tens 1 double, 2 quadruple precision.",
            "kinematics": "sqrt_s; pair_mass: mass of the lepton pair, or of the Z; recoil_mass: of the two final partons. "
                          "pair, lepton, parton: [cos theta, phi] as in madloop_reference.json. GeV.",
        },
        "param_card": os.path.relpath(PARAM_CARD, HERE.parent.parent),
        "alpha_s": alpha_s,
        "checks": dict(sorted(checks.worst.items())),
        "processes": entries,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--work", type=Path, default=HERE / "work" / "nlo")
    parser.add_argument("--check", action="store_true", help="compare with the committed file, write nothing")
    args = parser.parse_args()
    args.work.mkdir(parents=True, exist_ok=True)
    doc = document(args.work.resolve())
    if args.check:
        err, ratio = compare(json.loads(OUT.read_text()), json.loads(dump(doc)))
        print(f"{os.path.relpath(OUT)}: reproduced, worst difference {err:.1e}, {ratio:.2f} of its bound")
    else:
        OUT.write_text(dump(doc) + "\n")
        print("wrote", os.path.relpath(OUT))


if __name__ == "__main__":
    main()
