#!/usr/bin/env python3
"""Collect the runs of gen_nlo_sigma.sh into amcatnlo_sigma_reference.json.

Usage: extract_nlo_sigma.py WORK_DIR OUT_JSON ROW...

Per seed the value is the total of the last integration step as aMC@NLO's
res_N.txt prints it (nine digits); its summary.txt prints the same total to four,
and the two are required to agree. Per row the seeds combine by unweighted mean,
with the quoted errors in quadrature over the number of seeds, and with the
scatter of the seeds beside it.
"""
import json
import math
import re
import sys
from pathlib import Path

NUM = r"([-+0-9.eE]+)"
ROWS = {
    "ee91_jj": ("nlo_ee_to_jj", "ee91_jj_run_card.dat"),
    "ee500_jj": ("nlo_ee_to_jj", "ee500_jj_run_card.dat"),
    "dy13_m60_120_mu_mz": ("nlo_pp_to_ll", "dy13_m60_120_mu_mz_run_card.dat"),
    "dy13_m200_400_mu_mz": ("nlo_pp_to_ll", "dy13_m200_400_mu_mz_run_card.dat"),
    "wp13_enu": ("nlo_pp_to_wp_enu", "wp13_enu_run_card.dat"),
}


def read_run(run):
    res = max(run.glob("res_*.txt"), key=lambda p: int(p.stem.split("_")[1]))
    total = res.read_text().rstrip().splitlines()[-1]
    m = re.match(rf"\s*{NUM} \+- {NUM}\s", total)
    summary = (run / "summary.txt").read_text()
    s = re.search(rf"Total cross section: {NUM} \+- {NUM} pb", summary)
    if not m or not s:
        sys.exit(f"!!! {run}: no cross section")
    value, error = float(m[1]), float(m[2])
    if f"{value:8.3e}" != s[1] or f"{error:6.1e}" != s[2]:
        sys.exit(f"!!! {run}: res file {value} +- {error} against summary {s[0]}")
    alphas = {float(x) for x in re.findall(r"used for the virtuals[^:]*:\s*([0-9.E+-]+)",
                                           (run / "vg_alphas.txt").read_text())}
    return value, error, alphas


def combine(runs):
    n = len(runs)
    values = [r["sigma_pb"] for r in runs]
    mean = sum(values) / n
    chi2 = sum(((r["sigma_pb"] - mean) / r["error_pb"]) ** 2 for r in runs)
    return {
        "sigma_pb": mean,
        "error_pb": math.sqrt(sum(r["error_pb"] ** 2 for r in runs)) / n,
        "seed_spread_error_pb": math.sqrt(sum((v - mean) ** 2 for v in values) / (n - 1) / n),
        "chi2_per_dof": chi2 / (n - 1),
    }


def main():
    work, out, names = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3:]
    rows = []
    for name in names:
        if not (work / name).is_dir():
            print(f"--- {name}: not run, left out")
            continue
        script, vg_card = ROWS[name]
        seeds, alphas = {"LO": [], "NLO": []}, set()
        for order in seeds:
            for run in sorted((work / name / "Events").glob(f"{order}_s*")):
                if not (run / "vg_done.txt").exists():
                    sys.exit(f"!!! {run} is unfinished")
                value, error, a = read_run(run)
                alphas |= a
                seeds[order].append({"seed": int(run.name.split("_s")[1]),
                                     "sigma_pb": value, "error_pb": error})
        if [r["seed"] for r in seeds["LO"]] != [r["seed"] for r in seeds["NLO"]]:
            sys.exit(f"!!! {name}: LO and NLO seeds differ")
        if len(alphas) != 1:
            sys.exit(f"!!! {name}: alpha_s is not one number: {alphas}")
        lo, nlo = combine(seeds["LO"]), combine(seeds["NLO"])
        k = nlo["sigma_pb"] / lo["sigma_pb"]
        rel = math.hypot(nlo["error_pb"] / nlo["sigma_pb"], lo["error_pb"] / lo["sigma_pb"])
        cuts = f"{name}_cuts.f"
        row = {
            "name": name,
            "process": next(line.split(None, 1)[1] for line in
                            (Path(__file__).parent / "scripts" / f"{script}.mg5").read_text().splitlines()
                            if line.startswith("generate ")),
            "mg5_script": f"validation/madgraph/scripts/{script}.mg5",
            "amcatnlo_run_card": f"validation/nlo/amcatnlo/{name}_run_card.dat",
            "param_card": "validation/nlo/amcatnlo/param_card.dat",
            "vibegraph_run_card": f"validation/nlo/{vg_card}",
            "alpha_s": alphas.pop(),
            "lo": lo, "nlo": nlo,
            "k_factor": k, "k_factor_error": k * rel,
            "seeds": seeds,
        }
        if (Path(__file__).parent.parent / "nlo" / "amcatnlo" / cuts).exists():
            row["amcatnlo_custom_cuts"] = f"validation/nlo/amcatnlo/{cuts}"
        rows.append(row)
        print(f"{name}: LO {lo['sigma_pb']:.6g} +- {lo['error_pb']:.2g} (chi2/dof {lo['chi2_per_dof']:.2f})  "
              f"NLO {nlo['sigma_pb']:.6g} +- {nlo['error_pb']:.2g} (chi2/dof {nlo['chi2_per_dof']:.2f})  "
              f"K {k:.5f} +- {k * rel:.5f}  alpha_s {row['alpha_s']}")
    doc = {
        "_comment": "Fixed-order LO and NLO QCD cross sections from aMC@NLO, written by "
                    "validation/madgraph/gen_nlo_sigma.sh. The run card names the first seed; "
                    "the others replace its iseed only.",
        "generator": "MadGraph5_aMC@NLO 3.7.1",
        "generator_commit": "b7687064b9a013317ca164aa1395bc9c0e39ae1e",
        "combination": "unweighted mean of the seeds; error_pb is the quoted errors in quadrature "
                       "over the number of seeds, seed_spread_error_pb the standard error of the "
                       "mean from their scatter",
        "rows": rows,
    }
    out.write_text(json.dumps(doc, indent=2) + "\n")
    print("wrote", out)


if __name__ == "__main__":
    main()
