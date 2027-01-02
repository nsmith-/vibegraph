#!/usr/bin/env python3
"""MadLoop at two-parton points close to a soft or collinear limit.

Reads the points of validation/oneloop/near_limit_points.json, which carry the
one-loop engine's values, evaluates the pinned MadGraph's standalone loop output at
them, and writes MadLoop's values to validation/oneloop/near_limit_madloop.json, in
the order of that file and in the same units. MadLoop goes to quadruple precision
wherever its own stability test does not reach 1e-10 in double precision.

Every point is evaluated twice, as given and turned and boosted: so close to a limit
the rounding of the momenta themselves limits any answer, which MadLoop's estimate,
made at fixed momenta, does not show.

Usage (inside the madgraph environment):
  python validation/madgraph/gen_madloop_near_limit.py [--work DIR] [--check]

`--check` compares with the committed file instead of writing it. The process
directories under the work area are a cache; delete one to regenerate it.
"""
import argparse
import concurrent.futures
import json
import os
import sys
from pathlib import Path

from gen_madloop_poles import build_driver, coefficients, dump, evaluate, generate, rotate_and_boost, stable

HERE = Path(__file__).resolve().parent
POINTS = HERE.parent / "oneloop" / "near_limit_points.json"
OUT = HERE.parent / "oneloop" / "near_limit_madloop.json"
KEYS = ("double_pole", "single_pole", "finite")
# The poles against the dipole formula, relative to the largest coefficient.
POLES = 1e-9


def run(process, points, pdir):
    build_driver(pdir)
    given = [(p["momenta"], p["mu_r"]) for p in points]
    turned = [([rotate_and_boost(q, 0.0) for q in moms], mu) for moms, mu in given]
    results = evaluate(pdir, given + turned, sum_only=True)
    out = []
    for p, a, b in zip(points, results, results[len(points):]):
        what = f"{process} at {p['least_invariant']:.2e}"
        for r in (a, b):
            stable(what, r["SUM"])
        c, d = (coefficients(r["SUM"]["ans"], r["ao2pi"]) for r in (a, b))
        size = max(abs(c[k]) for k in KEYS)
        for k in KEYS[:2]:
            want = p["ours"][k + "_from_dipoles"]
            if not abs(c[k] - want) <= POLES * size:
                sys.exit(f"!!! {what}: {k} {c[k]!r}, from the dipoles {want!r}")
        out.append({"mu_r": p["mu_r"], "least_invariant": p["least_invariant"], "born_averaged": a["SUM"]["ans"][0], **c,
                    "finite_turned": d["finite"], "madloop_accuracy": a["SUM"]["accuracy"],
                    "madloop_return_code": a["SUM"]["code"]})
    return {"process": process, "points": out}


def document(work):
    processes = json.loads(POINTS.read_text())["processes"]
    # One after the other: MadGraph builds CutTools inside its own tree.
    pdirs = [generate(p["process"], "nf4", work)[0] for p in processes]
    with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
        rows = list(pool.map(lambda p, d: run(p["process"], p["points"], d), processes, pdirs))
    return {
        "_comment": "MadLoop (pinned MadGraph5_aMC@NLO 3.7.1) at the points of near_limit_points.json, in its order, "
                    "written by validation/madgraph/gen_madloop_near_limit.py.",
        "convention": {
            "coefficients": "double_pole, single_pole and finite as in near_limit_points.json and madloop_reference.json.",
            "born_averaged": "MadLoop's own Born with its averages and symmetry factor.",
            "finite_turned": "finite at the same point turned and boosted; its distance from finite is the error that the "
                             "rounding of the momenta makes.",
            "madloop_accuracy": "MadLoop's relative estimate; 0: beyond double precision after the rescue in quadruple "
                                "precision.",
            "madloop_return_code": "Hundreds: 2 stable, 3 unstable and rescued. Tens: 1 double, 2 quadruple precision. "
                                   "Units: 1 and 9 CutTools in double and quadruple precision, 3 IREGI.",
        },
        "processes": rows,
    }


def differences(old, new):
    """Of each coefficient relative to the largest of its point, in units of what the
    rounding of the momenta makes of the finite part (at least 1e-10)."""
    worst = 0.0
    assert [(p["process"], len(p["points"])) for p in old["processes"]] == [
        (p["process"], len(p["points"])) for p in new["processes"]], "other points"
    for a, b in zip(old["processes"], new["processes"]):
        for p, q in zip(a["points"], b["points"]):
            assert (p["mu_r"], p["least_invariant"]) == (q["mu_r"], q["least_invariant"]), "other points"
            size = max(abs(p[k]) for k in KEYS)
            bound = max(1e-10, 10 * abs(p["finite_turned"] - p["finite"]) / size)
            off = [abs(p[k] - q[k]) / size for k in (*KEYS, "finite_turned")]
            off.append(abs(q["born_averaged"] / p["born_averaged"] - 1))
            worst = max([worst] + [x / bound for x in off])
    return worst


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--work", type=Path, default=HERE / "work" / "nlo")
    parser.add_argument("--check", action="store_true", help="compare with the committed file, write nothing")
    args = parser.parse_args()
    args.work.mkdir(parents=True, exist_ok=True)
    doc = document(args.work.resolve())
    if args.check:
        worst = differences(json.loads(OUT.read_text()), doc)
        print(f"{os.path.relpath(OUT)}: worst difference {worst:.2f} of its bound")
        sys.exit(not worst <= 1)
    OUT.write_text(dump(doc) + "\n")
    print("wrote", os.path.relpath(OUT))


if __name__ == "__main__":
    main()
