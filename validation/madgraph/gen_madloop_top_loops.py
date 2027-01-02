#!/usr/bin/env python3
"""MadLoop's one-loop QCD virtuals with five massless flavours and a massive top.

Writes validation/oneloop/madloop_top_loops.json: what madloop_heavy_loops.json does not
have. Processes whose squared Born has another power of alpha_s than it has external
gluons, `u u~ > d d~` and `g g > g g`, where the finite part knows the scale and the
number of flavours of the coupling; and processes with a massless b outside. Each point
at two muR, summed and per helicity, the quadruple precision of MadLoop where double
precision does not reach its threshold.

Checked before the file is written: double poles, and with two or three partons single
poles, against their closed forms; with two partons the finite part; the helicities
against the sum; and the shift of the finite part between the two muR against the poles
and beta_0 with the five massless flavours.

Usage (inside the madgraph environment):
  python validation/madgraph/gen_madloop_top_loops.py [--work DIR] [--check]
"""
import argparse
import json
import math
import os
import re
import sys
from pathlib import Path

from gen_madloop_poles import (MU_R, PARAM_CARD, PROCESSES, VARIANTS, Checks, build_driver, check_closed_forms,
                               check_mu_dependence, coefficients, compare, dump, evaluate, generate, momenta, points_of,
                               stable)

HERE = Path(__file__).resolve().parent
OUT = HERE.parent / "oneloop" / "madloop_top_loops.json"
BANK = ("u u~ > d d~", "g g > g g", "b b~ > e+ e-", "b b~ > e+ e- g", "g b > e+ e- b")
VARIANT = "massive_t"


def run(process, work, checks):
    legs, masses, n, average, identical = PROCESSES[process]
    nf = VARIANTS[VARIANT][2]
    pdir, counts = generate(process, VARIANT, work)
    build_driver(pdir)
    source = "".join(f.read_text() for pattern in ("*coef_construction_*.f", "*helas_calls_*.f")
                     for f in sorted(pdir.glob(pattern)))
    heavy = set(re.findall(r"\bMDL_M([BT])\b", source))
    # The top has no closed loop where the two quarks and the lepton pair are all.
    if heavy != (set() if process == "b b~ > e+ e-" else {"T"}):
        sys.exit(f"!!! {process}: massive quarks in the loops: {heavy or 'none'}")
    given = [(kin, momenta(kin, masses), mu_r) for kin in points_of("reference", process) for mu_r in MU_R]
    points = []
    for (kin, moms, mu_r), r in zip(given, evaluate(pdir, [(moms, mu_r) for _, moms, mu_r in given])):
        what = f"{process} sqrt(s)={kin['sqrt_s']} muR={mu_r}"
        total = r["SUM"]
        stable(what, total)
        c = coefficients(total["ans"], r["ao2pi"])
        check_closed_forms(checks, what, process, nf, moms, mu_r, c)
        born = total["ans"][0] * average * identical
        rows, zeros = [], []
        for hel in r["HEL"]:
            own = hel["ans"][0] * average * identical / 4
            if own < 1e-20 * born:
                zeros.append(hel["h"])
                continue
            stable(f"{what} {hel['h']}", hel)
            ratios = coefficients(hel["ans"], r["ao2pi"])
            check_closed_forms(checks, f"{what} {hel['h']}", process, nf, moms, mu_r, ratios)
            rows.append({"h": hel["h"], "born": own, **ratios, "madloop_accuracy": hel["accuracy"],
                         "madloop_return_code": hel["code"]})
        for k in ("double_pole", "single_pole", "finite"):
            terms = [h["born"] * h[k] for h in rows]
            checks.close("helicity_sum", what, sum(terms), born * c[k], scale=max(born, sum(map(abs, terms))))
        points.append({**kin, "mu_r": mu_r, "momenta": moms, "alpha_s": r["ao2pi"] * 2 * math.pi, "born_summed": born,
                       **c, "madloop_accuracy": total["accuracy"], "madloop_return_code": total["code"],
                       "zero_born_helicities": zeros, "helicities": rows})
    log = 2 * math.log(MU_R[1] / MU_R[0])
    for a, b in zip(points[::2], points[1::2]):
        what = f"{process} sqrt(s)={a['sqrt_s']}"
        for x, y in [(a, b), *zip(a["helicities"], b["helicities"])]:
            check_mu_dependence(checks, what, process, nf, x, y, log)
    print(process, counts, flush=True)
    return {"process": process, "alpha_s_power_of_born": n, "average_and_symmetry_factor": average * identical,
            "diagrams": counts, "points": points}


def document(work):
    checks = Checks()
    entries = [run(process, work, checks) for process in BANK]
    (alpha_s,) = {p.pop("alpha_s") for e in entries for p in e["points"]}
    print("worst deviation of each check:")
    for name, err in sorted(checks.worst.items()):
        print(f"  {name:20s} {err:.1e}")
    return {
        "_comment": "MadLoop (pinned MadGraph5_aMC@NLO 3.7.1) standalone virtuals with u, d, s, c and b massless and "
                    "the massive t in the loops: loop_sm-no_b_mass, nothing excluded. Written by "
                    "validation/madgraph/gen_madloop_top_loops.py.",
        "convention": {
            "coefficients": "double_pole, single_pole, finite, born, born_summed, h, zero_born_helicities and momenta as "
                            "in madloop_reference.json: ratios to the Born beside them in units of alpha_s/2pi, 't "
                            "Hooft-Veltman scheme, no collinear counterterm. muR is inside the coefficients.",
            "renormalisation": "MS-bar alpha_s with five flavours; the top's loops are subtracted at zero momentum.",
            "accuracy": "madloop_accuracy is MadLoop's relative estimate; 0 means beyond double precision.",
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
