"""Read the MadEvent runs of gen_loop_induced.sh.

    extract_loop_induced.py groups PROCDIR
        cross section of each subprocess group of a finished run, from its channels:
        one line `group integral_of_|weight| signed error` each (pb), then the sum.
    extract_loop_induced.py bank RESULTS CARDS
        write validation/nlo/loop_induced_sigma_reference.json from the saved runs.

A loop-induced channel is the average of its iterations weighted with their numbers
of points, which do not depend on what the points gave; MadGraph's own weights,
(value/error)^2, do. A tree-level channel is MadGraph's result. Seeds are averaged
without weights. The error of a mean is the larger of the quoted one and the one
from the spread of the seeds.
"""
import glob
import json
import math
import os
import re
import subprocess
import sys

SEEDS = 5
ROWS = {
    "hj_top": ("p p > h j [noborn=QCD]", "li_pp_to_hj"),
    "hj_eft": ("p p > h j, effective g g h vertex, heavy-top limit", "hjet_pp_to_hj_heft"),
    "hj_eft_mt": ("p p > h j, effective g g h vertex at the top mass", "hjet_pp_to_hj_heft"),
    "aa": ("g g > a a / t [noborn=QCD]", "li_gg_to_aa_not"),
}


def channel(pdir, name):
    record = f"{pdir}/G{name}.iterations"
    if os.path.exists(record):
        lines = [[float(x) for x in line.split()] for line in open(record)]
        assert [int(l[0]) for l in lines] == list(range(1, len(lines) + 1)), record
        points = sum(l[1] for l in lines)
        weight = [l[1] / points for l in lines]
        value = [sum(w * l[i] for w, l in zip(weight, lines)) for i in (2, 3)]
        error = math.hypot(*(w * l[4] for w, l in zip(weight, lines)))
        for l in lines:
            if l[5]:
                print(f"{record}: iteration {l[0]:.0f} lost {l[5]:.0f} split jobs", file=sys.stderr)
        return value[0], value[1], error
    fields = open(f"{pdir}/G{name}/results.dat").readline().split()
    return float(fields[0]), float(fields[9]), float(fields[1])


def groups(procdir):
    total = [0.0, 0.0, 0.0]
    for pdir in sorted(glob.glob(f"{procdir}/SubProcesses/P*")):
        if not os.path.exists(f"{pdir}/symfact.dat"):  # PV*: the loops themselves
            continue
        sums = [0.0, 0.0, 0.0]
        for line in open(f"{pdir}/symfact.dat"):
            name, factor = line.split()
            factor = float(factor.lower().replace("d", "e"))
            if factor > 0:  # a negative one points at the channel that stands for this one
                absolute, signed, error = channel(pdir, name)
                assert abs(signed) <= absolute * (1 + 1e-4), (pdir, name)
                sums[0] += factor * absolute
                sums[1] += factor * signed
                sums[2] += (factor * error) ** 2
        print(os.path.basename(pdir), "%.8g %.8g" % tuple(sums[:2]), "%.4g" % math.sqrt(sums[2]))
        total = [a + b for a, b in zip(total, sums)]
    print("sum %.8g %.8g" % tuple(total[:2]), "%.4g" % math.sqrt(total[2]))


def combine(values):
    """values: one (sigma, error) per seed"""
    n = len(values)
    mean = sum(v for v, _ in values) / n
    return {
        "sigma_pb": mean,
        "error_pb": math.hypot(*(e for _, e in values)) / n,
        "seed_spread_error_pb": math.sqrt(sum((v - mean) ** 2 for v, _ in values) / (n - 1) / n),
        "chi2_per_dof": sum((v - mean) ** 2 / e**2 for v, e in values) / (n - 1),
    }


def add(pairs):
    return sum(v for v, _ in pairs), math.hypot(*(e for _, e in pairs))


def read_row(results, cards, name):
    runs = {}
    for done in sorted(glob.glob(f"{results}/{name}/*/done")):
        out = os.path.dirname(done)
        seed, low, high = re.fullmatch(r"s(\d+)_(all|-?\d+)(?:_(-?\d+))?", os.path.basename(out)).groups()
        table = [line.split() for line in open(f"{out}/groups.txt")]
        runs.setdefault(low, {})[int(seed)] = {
            "high": high, "wall": int(open(done).read().split()[1]),
            "sigma": {re.sub(r"^P\d+_", "", g): (float(s), float(e)) for g, _, s, e in table},
        }
    seeds = sorted(next(iter(runs.values()))) if runs else []
    if len(seeds) < SEEDS or any(sorted(r) != seeds for r in runs.values()):
        print(f"{name}: not banked, " + (f"slices {({k: sorted(r) for k, r in runs.items()})}" if runs else "no run"))
        return None
    process, script = ROWS[name]
    card = open(f"{cards}/{name}_run_card.dat").read()
    row = {
        "name": name,
        "process": process,
        "mg5_script": f"validation/madgraph/scripts/{script}.mg5",
        "run_card": f"validation/nlo/loop_induced/{name}_run_card.dat",
        "param_card": f"validation/nlo/loop_induced/{name}_param_card.dat",
        "pdf_set": re.search(r"(?m)^# *lhapdf set: *(\S+)", card).group(1),
        "wall_seconds_four_cores": sum(x["wall"] for r in runs.values() for x in r.values()),
    }
    lows = sorted(runs, key=lambda x: 0 if x == "all" else int(x))
    for a, b in zip(lows, lows[1:]):
        assert runs[a][seeds[0]]["high"] == b, f"{name}: slices {a} and {b} do not meet"
    if lows != ["all"]:
        assert runs[lows[-1]][seeds[0]]["high"] == "-1", f"{name}: the last slice has an upper edge"

    def entry(chosen):
        per_seed = {s: {g: add([runs[l][s]["sigma"][g] for l in chosen]) for g in runs[chosen[0]][s]["sigma"]} for s in seeds}
        out = combine([per_seed[s]["sum"] for s in seeds])
        out["by_group"] = {g: combine([per_seed[s][g] for s in seeds]) for g in per_seed[seeds[0]] if g != "sum"}
        out["seeds"] = [{"seed": s, "sigma_pb": per_seed[s]["sum"][0], "error_pb": per_seed[s]["sum"][1]} for s in seeds]
        return out

    if lows == ["all"]:
        row.update(entry(lows))
    else:
        row["above_pt_higgs"] = [{"pt_min_gev": int(l), **entry(lows[i:])} for i, l in enumerate(lows)]
        row["slices"] = [
            {"pt_min_gev": int(l), "pt_max_gev": None if runs[l][seeds[0]]["high"] == "-1" else int(runs[l][seeds[0]]["high"]), **entry([l])}
            for l in lows
        ]
    return row


def bank(results, cards):
    rows = [r for r in (read_row(results, cards, name) for name in ROWS) if r]
    here = os.path.dirname(os.path.abspath(__file__))
    commit = subprocess.run(["git", "-C", f"{here}/../../research/refs/mg5amcnlo", "rev-parse", "HEAD"], capture_output=True, text=True, check=True).stdout.strip()
    target = os.path.normpath(f"{cards}/../loop_induced_sigma_reference.json")
    data = {
        "_comment": "Cross sections of MadEvent (pb), signed, one run per seed; written by validation/madgraph/gen_loop_induced.sh extract. sigma_pb is the unweighted mean of the seeds, error_pb its quoted error, seed_spread_error_pb the error from their spread; use the larger. by_group: initial and final state of the subprocesses, q any light quark or antiquark.",
        "generator": "MadGraph5_aMC@NLO 3.7.1 (research/refs/mg5amcnlo with validation/madgraph/patches/loop-induced-survey.patch), CutTools and IREGI only",
        "generator_commit": commit,
        "rows": rows,
    }
    with open(target, "w") as f:
        json.dump(data, f, indent=1)
        f.write("\n")
    for r in rows:
        for x in r.get("above_pt_higgs", [r]):
            error = max(x["error_pb"], x["seed_spread_error_pb"])
            print(f"{r['name']:10s} {x.get('pt_min_gev', ''):>5} {x['sigma_pb']:.6g} ± {error:.2g} pb  chi2/dof {x['chi2_per_dof']:.2f}")


if __name__ == "__main__":
    if sys.argv[1:2] == ["groups"] and len(sys.argv) == 3:
        groups(sys.argv[2])
    elif sys.argv[1:2] == ["bank"] and len(sys.argv) == 4:
        bank(*sys.argv[2:])
    else:
        sys.exit(__doc__)
