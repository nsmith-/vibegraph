#!/usr/bin/env python3
"""Collect the runs of gen_nlo_sigma.sh into amcatnlo_sigma_reference.json.

Usage: extract_nlo_sigma.py WORK_DIR OUT_JSON ROW...

Per seed the value is the total of the last integration step as aMC@NLO's
res_N.txt prints it (nine digits); its summary.txt prints the same total to four,
and the two are required to agree. A row WORK_DIR does not hold is kept as OUT_JSON has it.
Per row the seeds combine by unweighted mean,
with the quoted errors in quadrature over the number of seeds, and with the
scatter of the seeds beside it.

Beside aMC@NLO's own totals stand the same iterations averaged by their number of
points ("by_points"), and "gate_reads" says which of the two a gate compares with.
MINT averages its iterations with weights of one over their error
(combine_iterations in SubProcesses/mint_module.f90). An iteration that misses a
peak is low and quotes a small error, so that total is biased, by more than its
error where the weights have a long tail. The iterations are read off the
alllogs_N.html of the runs; a row whose runs have none keeps aMC@NLO's totals.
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
    "ee500_jj_ptj100_etaj15": ("nlo_ee_to_jj", "ee500_jj_ptj100_etaj15_run_card.dat"),
    "dy13_m60_120_mu_mz": ("nlo_pp_to_ll", "dy13_m60_120_mu_mz_run_card.dat"),
    "dy13_m200_400_mu_mz": ("nlo_pp_to_ll", "dy13_m200_400_mu_mz_run_card.dat"),
    "wp13_mlnu50": ("nlo_pp_to_wp_enu", "wp13_mlnu50_run_card.dat"),
    "dy13_4f_j_ptj30": ("nlo_pp_to_llj_nobt", "dy13_4f_jets_ptj30_run_card.dat"),
    "dy13_4f_jj_ptj30": ("nlo_pp_to_lljj_nobt", "dy13_4f_jets_ptj30_run_card.dat"),
    "dy13_5f_j_ptj30": ("nlo_pp_to_llj_5f", "dy13_5f_jets_ptj30_run_card.dat"),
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
    # One line per subprocess directory: "P0_... value error".
    block = res.read_text().split("\nCross section per dir")[1].split("Total ABS")[0]
    dirs = {}
    for line in block.strip().splitlines():
        name, v, e = line.split()
        dirs[name] = (float(v), float(e))
    if abs(sum(v for v, _ in dirs.values()) / value - 1) > 1e-6:
        sys.exit(f"!!! {run}: the directories do not add up to the total")
    return value, error, alphas, dirs


def iterations(log):
    """The iterations of each integration job in one step's log, by (directory, job)."""
    num = r"([-+]?[0-9.]+E[-+][0-9]+)"
    parts = re.split(r"<a name=/(P0_\w+)/(\w+)></a>", log.read_text(errors="replace"))
    jobs = {}
    for name, job, text in zip(parts[1::3], parts[2::3], parts[3::3]):
        found, points = [], None
        for block in re.split(r"-{7} iteration +\d+\s", text)[1:]:
            # Printed where the number changes, the first iteration included.
            n = re.search(r"Update # PS points[^:]*: +\d+ +--> +(\d+)", block)
            points = int(n[1]) if n else points
            value = re.search(rf"(?m)^Integral +=\s*{num}\s*\+/-\s*{num}", block)
            if not value:
                continue
            found.append({"points": points, "value": float(value[1]), "error": float(value[2]),
                          "kept": "accumulated results Integral" in block,
                          "last_three": "Found desired accuracy in last 3" in block})
        if found:
            jobs[name, job] = found
    return jobs


def as_mint(its):
    """The average of `its` as MINT takes it."""
    its = [i for i in its if i["kept"]]
    if its[-1]["last_three"]:
        its = its[-3:]
    value, error = its[0]["value"], its[0]["error"]
    for i in its[1:]:
        value = (value / error + i["value"] / i["error"]) / (1 / error + 1 / i["error"])
        error = 1 / math.sqrt(1 / error**2 + 1 / i["error"] ** 2)
    return value


def read_by_points(run, total):
    """{directory: (value, error)} with iterations weighted by points, or None without logs.

    A channel's result is that of the last step that ran it, summed over the jobs
    the step split it into. MINT's own average of the same numbers has to give
    `total`, which shows that the logs were read as aMC@NLO reads them."""
    channels = {}
    for log in sorted(run.glob("alllogs_*.html"), key=lambda p: int(p.stem.split("_")[1])):
        step = {}
        for (name, job), its in iterations(log).items():
            step.setdefault((name, re.match(r"[a-zA-Z]+_G\d+", job)[0]), []).append(its)
        channels.update(step)
    if not channels:
        return None
    mint = sum(as_mint(its) for jobs in channels.values() for its in jobs)
    # The logs print four digits.
    if abs(mint / total - 1) > 2e-4:
        sys.exit(f"!!! {run}: the iterations in its logs give {mint}, not {total}")
    dirs = {}
    for (name, _), jobs in channels.items():
        for its in jobs:
            n = sum(i["points"] for i in its)
            value, variance = dirs.get(name, (0.0, 0.0))
            dirs[name] = (value + sum(i["points"] * i["value"] for i in its) / n,
                          variance + sum((i["points"] * i["error"]) ** 2 for i in its) / n**2)
    return {name: (v, math.sqrt(e2)) for name, (v, e2) in dirs.items()}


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


def summary(seeds, by_dir):
    """The combinations of one reading of the runs: LO, NLO, K and the directories."""
    lo, nlo = combine(seeds["LO"]), combine(seeds["NLO"])
    k = nlo["sigma_pb"] / lo["sigma_pb"]
    rel = math.hypot(*(max(x["error_pb"], x["seed_spread_error_pb"]) / x["sigma_pb"] for x in (lo, nlo)))
    return {
        "lo": lo, "nlo": nlo,
        "k_factor": k, "k_factor_error": k * rel,
        "by_directory": {o.lower(): {d: combine(r) for d, r in sorted(by_dir[o].items())}
                         for o in by_dir},
        "seeds": seeds,
    }


def describe(what, s):
    lo, nlo = s["lo"], s["nlo"]
    print(f"{what}: LO {lo['sigma_pb']:.6g} +- {lo['error_pb']:.2g} (chi2/dof {lo['chi2_per_dof']:.2f})  "
          f"NLO {nlo['sigma_pb']:.6g} +- {nlo['error_pb']:.2g} (chi2/dof {nlo['chi2_per_dof']:.2f})  "
          f"K {s['k_factor']:.5f} +- {s['k_factor_error']:.5f}")


def main():
    work, out, names = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3:]
    banked = {r["name"]: r for r in json.loads(out.read_text())["rows"]} if out.exists() else {}
    rows = []
    for name in names:
        if not list((work / name / "Events").glob("*_s*/vg_done.txt")):
            print(f"--- {name}: not run, " + ("kept as banked" if name in banked else "left out"))
            rows += [{"gate_reads": "amcatnlo"} | banked[name]] if name in banked else []
            continue
        script, vg_card = ROWS[name]
        seeds, alphas = {"LO": [], "NLO": []}, set()
        by_dir = {"LO": {}, "NLO": {}}
        points_seeds, points_dir = {"LO": [], "NLO": []}, {"LO": {}, "NLO": {}}
        for order in seeds:
            for run in sorted((work / name / "Events").glob(f"{order}_s*")):
                if not (run / "vg_done.txt").exists():
                    sys.exit(f"!!! {run} is unfinished")
                value, error, a, dirs = read_run(run)
                alphas |= a
                for d, (v, e) in dirs.items():
                    by_dir[order].setdefault(d, []).append({"sigma_pb": v, "error_pb": e})
                seeds[order].append({"seed": int(run.name.split("_s")[1]),
                                     "sigma_pb": value, "error_pb": error})
                by_points = read_by_points(run, value)
                if by_points is None:
                    continue
                if by_points.keys() != dirs.keys():
                    sys.exit(f"!!! {run}: its logs hold other directories than its total")
                for d, (v, e) in by_points.items():
                    points_dir[order].setdefault(d, []).append({"sigma_pb": v, "error_pb": e})
                points_seeds[order].append({"seed": seeds[order][-1]["seed"],
                                            "sigma_pb": sum(v for v, _ in by_points.values()),
                                            "error_pb": math.hypot(*(e for _, e in by_points.values()))})
        if [r["seed"] for r in seeds["LO"]] != [r["seed"] for r in seeds["NLO"]]:
            sys.exit(f"!!! {name}: LO and NLO seeds differ")
        if len(alphas) != 1:
            sys.exit(f"!!! {name}: alpha_s is not one number: {alphas}")
        accuracy = {}
        for order in seeds:
            cards = work.glob(f"{name}.{order}_s*.run_card.dat")
            asked = {m[1] for c in cards for m in re.finditer(rf"(?m)^\s*{NUM}\s*=\s*req_acc_FO", c.read_text())}
            if len(asked) != 1:
                sys.exit(f"!!! {name}: the {order} runs asked for not one accuracy: {asked}")
            accuracy[order.lower()] = float(asked.pop())
        cuts = f"{name}_cuts.f"
        own_params = f"{name}_param_card.dat"
        cards_dir = Path(__file__).parent.parent / "nlo" / "amcatnlo"
        row = {
            "name": name,
            "process": next(line.split(None, 1)[1] for line in
                            (Path(__file__).parent / "scripts" / f"{script}.mg5").read_text().splitlines()
                            if line.startswith("generate ")),
            "mg5_script": f"validation/madgraph/scripts/{script}.mg5",
            "amcatnlo_run_card": f"validation/nlo/amcatnlo/{name}_run_card.dat",
            "param_card": "validation/nlo/amcatnlo/"
                          + (own_params if (cards_dir / own_params).exists() else "param_card.dat"),
            "vibegraph_run_card": f"validation/nlo/{vg_card}",
            "alpha_s": alphas.pop(),
            "req_acc_FO": accuracy,
            **summary(seeds, by_dir),
        }
        if (cards_dir / cuts).exists():
            row["amcatnlo_custom_cuts"] = f"validation/nlo/amcatnlo/{cuts}"
        logged = all(len(points_seeds[o]) == len(seeds[o]) for o in seeds)
        row["gate_reads"] = "by_points" if logged else "amcatnlo"
        describe(name, row)
        if logged:
            row["by_points"] = summary(points_seeds, points_dir)
            describe("  by points", row["by_points"])
        rows.append(row)
    doc = {
        "_comment": "Fixed-order LO and NLO QCD cross sections from aMC@NLO, written by "
                    "validation/madgraph/gen_nlo_sigma.sh. The run card names the first seed; "
                    "the others replace its iseed only, except that the LO runs of a row may ask for "
                    "another accuracy: req_acc_FO.lo beside req_acc_FO.nlo, where a row has them.",
        "generator": "MadGraph5_aMC@NLO 3.7.1",
        "generator_commit": "b7687064b9a013317ca164aa1395bc9c0e39ae1e",
        "combination": "unweighted mean of the seeds; error_pb is the quoted errors in quadrature "
                       "over the number of seeds, seed_spread_error_pb the standard error of the "
                       "mean from their scatter; k_factor_error takes the larger of the two",
        "by_directory": "the same sums split by aMC@NLO's subprocess directory. A directory "
                        "holds one incoming order of one quark class: P0_epem_uux is u u~ plus "
                        "c c~, P0_epem_ddx is d d~ plus s s~",
        "by_points": "the same runs with each integration job's iterations averaged by their number "
                     "of points. MINT (combine_iterations in aMC@NLO's mint_module.f90) weights them "
                     "by one over their error instead, which favours iterations that miss a peak, and "
                     "biases the total by more than its error where the weights have a long tail",
        "gate_reads": "which of the two a gate compares with: by_points, or amcatnlo, the row's own "
                      "lo, nlo and k_factor, where the logs of its runs were not kept",
        "rows": rows,
    }
    out.write_text(json.dumps(doc, indent=2) + "\n")
    print("wrote", out)


if __name__ == "__main__":
    main()
