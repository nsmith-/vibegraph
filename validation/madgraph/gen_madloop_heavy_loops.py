#!/usr/bin/env python3
"""MadLoop's virtuals with massive quarks in the loops, per helicity.

A few points for the closed loops of the bottom and the top:
validation/oneloop/madloop_heavy_loops.json, in the layout and the convention of
validation/oneloop/madloop_reference.json, without that file's split into loops,
R2 and counterterms. Processes, momenta, the driver and the checks are those of
gen_madloop_poles.py.

  massive_b_t  loop_sm: massless u, d, s, c; massive b and t in the loops.
  massive_t    loop_sm-no_b_mass: massless u, d, s, c, b; a massive t.

Usage (inside the madgraph environment):
  python validation/madgraph/gen_madloop_heavy_loops.py [--work DIR] [--check]
      [--jobs N]
"""
import argparse
import json
import os
import re
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import gen_madloop_poles as poles

OUT = poles.HERE.parent / "oneloop" / "madloop_heavy_loops.json"

poles.VARIANTS["massive_t"] = ("loop_sm-no_b_mass", "", 5, True)
RUNS = [
    ("u u~ > z g", "massive_b_t"),
    ("u u~ > z g", "massive_t"),
    ("u u~ > e+ e- g", "massive_b_t"),
    ("d d~ > e+ e- g", "massive_b_t"),
    ("u g > e+ e- u", "massive_b_t"),
    ("g g > g g", "massive_b_t"),
    ("u u~ > e+ e- g g", "massive_b_t"),
    ("g g > e+ e- u u~", "massive_b_t"),
]


def rows_of(checks, what, result, factor, born_sum, total):
    """One row per helicity configuration with a Born; the others are listed."""
    rows, zeros = [], []
    for hel in result["HEL"]:
        label = f"{what} {hel['h']}"
        born = hel["ans"][0] * factor / poles.SPIN_AVERAGE
        if born < 1e-20 * born_sum:
            for x in hel["ans"][1:]:
                checks.close("zero_helicities", label,
                             x * factor / poles.SPIN_AVERAGE / born_sum / result["ao2pi"], 0.0)
            zeros.append(hel["h"])
            continue
        poles.stable(label, hel)
        rows.append({"h": hel["h"], "born": born, **poles.coefficients(hel["ans"], result["ao2pi"]),
                     "madloop_accuracy": hel["accuracy"], "madloop_return_code": hel["code"]})
    for key in ("double_pole", "single_pole", "finite"):
        terms = [row["born"] * row[key] for row in rows]
        checks.close(f"helicity_sum_{key}", what, sum(terms), born_sum * total[key],
                     scale=max(born_sum, sum(map(abs, terms))))
    return rows, zeros


def run(process, variant, work):
    checks = poles.Checks()
    _, masses, n, average, identical = poles.PROCESSES[process]
    model, _, nf, _ = poles.VARIANTS[variant]
    pdir, counts = poles.generate(process, variant, work)
    poles.build_driver(pdir)
    source = "".join(f.read_text() for f in sorted(pdir.glob("coef_construction_*.f")))
    if not re.search(r"\bMDL_MT\b", source):
        sys.exit(f"!!! {process} ({variant}): no top in the loops")
    # Every configuration of momenta, at one scale each in turn: the dependence on the
    # scale is fixed by the poles.
    inputs = [(kin, poles.momenta(kin, masses), poles.MU_R[i % 2])
              for i, kin in enumerate(poles.points_of("reference", process))]
    points = []
    for (kin, moms, mu_r), r in zip(inputs, poles.evaluate(pdir, [(m, mu) for _, m, mu in inputs])):
        what = f"{process} ({variant}) sqrt(s)={kin['sqrt_s']} muR={mu_r}"
        poles.stable(what, r["SUM"])
        c = poles.coefficients(r["SUM"]["ans"], r["ao2pi"])
        poles.check_closed_forms(checks, what, process, nf, moms, mu_r, c)
        born = r["SUM"]["ans"][0] * average * identical
        rows, zeros = rows_of(checks, what, r, average * identical, born, c)
        points.append({**kin, "mu_r": mu_r, "momenta": moms, "born_summed": born, **c,
                       "madloop_accuracy": r["SUM"]["accuracy"],
                       "madloop_return_code": r["SUM"]["code"],
                       "zero_born_helicities": zeros, "helicities": rows,
                       "alpha_s": 2 * poles.math.pi * r["ao2pi"]})
        print(what, c, r["SUM"]["accuracy"], r["SUM"]["code"], flush=True)
    return checks, {
        "process": process, "variant": variant, "n_f": nf,
        "generated_as": f"import model {model}; generate {process} [virt=QCD]",
        "alpha_s_power_of_born": n, "average_and_symmetry_factor": average * identical,
        "diagrams": counts, "points": points,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--work", type=Path, default=poles.HERE / "work" / "nlo")
    parser.add_argument("--jobs", type=int, default=1)
    parser.add_argument("--check", action="store_true",
                        help="compare with the committed file instead of writing it")
    args = parser.parse_args()
    args.work.mkdir(parents=True, exist_ok=True)
    work = args.work.resolve()
    with ThreadPoolExecutor(args.jobs) as pool:
        done = list(pool.map(lambda key: run(*key, work), RUNS))

    alpha_s = {p.pop("alpha_s") for _, process in done for p in process["points"]}
    if len(alpha_s) != 1:
        sys.exit(f"!!! more than one alpha_s: {alpha_s}")
    worst = {}
    for checks, _ in done:
        for name, err in checks.worst.items():
            worst[name] = max(worst.get(name, 0.0), err)
    doc = {
        "_comment": "MadLoop (pinned MadGraph5_aMC@NLO 3.7.1) standalone virtuals with massive "
                    "quarks in the loops, written by validation/madgraph/gen_madloop_heavy_loops.py.",
        "convention": {
            "as": "validation/oneloop/madloop_reference.json, whose definition, normalisation and "
                  "helicity labels these are. There is no split into loops, R2 and counterterms.",
            "renormalisation": "MS-bar alpha_s with n_f massless flavours; the massive quarks are "
                               "subtracted at zero momentum, in the coupling and in the external "
                               "gluons' wavefunction constants.",
            "variants": "massive_b_t: massless u, d, s, c, massive b (4.7 GeV) and t (173 GeV). "
                        "massive_t: b massless too.",
        },
        "param_card": "validation/nlo/amcatnlo/param_card.dat",
        "alpha_s": alpha_s.pop(),
        "checks": dict(sorted(worst.items())),
        "processes": [process for _, process in done],
    }
    for name, err in sorted(worst.items()):
        print(f"  {name:28s} {err:.1e}")
    if args.check:
        err, ratio = poles.compare(json.loads(OUT.read_text()), json.loads(json.dumps(doc)))
        print(f"{os.path.relpath(OUT)}: reproduced, worst difference {err:.1e}, {ratio:.2f} of its bound")
    else:
        OUT.write_text(poles.dump(doc) + "\n")
        print("wrote", os.path.relpath(OUT))


if __name__ == "__main__":
    main()
