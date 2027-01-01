#!/usr/bin/env python3
"""The NLO cross section of each Born against aMC@NLO's subprocess directories.

    python3 validation/nlo/compare_by_directory.py RUN/nlo.json... [--row NAME]
        [--directories]

The arguments are the records of `vibegraph integrate` over FKS sectors, one for
each seed. Of `amcatnlo_sigma_reference.json` it reads `by_points.by_directory` of
the row where it is there, else `by_directory`. Without `--directories` the Borns are
summed by class. Errors are the larger of the quoted one and that of the seeds'
scatter. `--row none` prints the records alone.
"""

import argparse
import json
import math
import re
from pathlib import Path

PDG = {"d": 1, "u": 2, "s": 3, "c": 4, "b": 5, "g": 21, "e": 11, "m": 11}
PARTS = ["virtual", "integrated", "real_minus_counterevents", "remnants"]
REFERENCE = Path(__file__).with_name("amcatnlo_sigma_reference.json")


def content(pdg):
    """A subprocess up to the order of its outgoing legs."""
    return tuple(pdg[:2]), tuple(sorted(pdg[2:]))


def of_directory(name):
    """The subprocess a directory is named after, such as P0_gu_uemepg_no_bt."""
    incoming, outgoing = re.sub(r"^P\d+_|_no_\w+$", "", name).split("_")
    legs = [
        -PDG[letter] if bar else PDG[letter]
        for letter, bar in re.findall(r"([a-z])(x?)", incoming)
    ]
    for letter, sign, bar in re.findall(r"(e(?=[mp])|[a-z])([mp]?)(x?)", outgoing):
        legs.append(-PDG[letter] if bar or sign == "p" else PDG[letter])
    return content(legs)


def class_of(subprocess):
    """Which kind of Born it is, by its partons."""
    incoming, outgoing = subprocess
    partons = [*incoming, *(p for p in outgoing if abs(p) < 7 or p == 21)]
    gluons = partons.count(21)
    if 21 in incoming:
        return "g g > q q~" if incoming == (21, 21) else "q g"
    if gluons or len(partons) == 2:
        return " > ".join(["q q~", " ".join(["g"] * gluons)][: 1 + (gluons > 0)])
    flavours = {abs(p) for p in partons}
    return "4 quarks, one flavour" if len(flavours) == 1 else "4 quarks, two flavours"


def mean(values):
    """The unweighted mean of (value, error), with the larger of two errors."""
    n = len(values)
    average = sum(v for v, _ in values) / n
    quoted = math.sqrt(sum(e * e for _, e in values)) / n
    spread = 0.0
    if n > 1:
        variance = sum((v - average) ** 2 for v, _ in values) / (n - 1)
        spread = math.sqrt(variance / n)
    return average, max(quoted, spread)


def total(values):
    """The sum of independent (value, error)."""
    return sum(v for v, _ in values), math.sqrt(sum(e * e for _, e in values))


def pair(sigma):
    return sigma["sigma"], sigma["sigma_err"]


def of_record(path):
    """Each Born's subprocesses, and its numbers by name."""
    result = json.loads(Path(path).read_text())["result"]
    if not result.get("by_born"):
        raise SystemExit(f"{path} has no by_born")
    found = []
    for born in result["by_born"]:
        numbers = {"nlo": pair(born)}
        if "lo" in born:
            numbers["lo"] = pair(born["lo"])
        for part, sigma in born.get("parts", {}).items():
            numbers[part] = pair(sigma)
        found.append(([content(s) for s in born["subprocesses"]], numbers))
    return found


def of_reference(row):
    rows = {r["name"]: r for r in json.loads(REFERENCE.read_text())["rows"]}
    row = rows[row]
    tables = row.get("by_points", {}).get("by_directory") or row["by_directory"]
    found = {}
    for order in ("lo", "nlo"):
        for name, sigma in tables[order].items():
            error = max(sigma["error_pb"], sigma.get("seed_spread_error_pb") or 0.0)
            found.setdefault(name, {})[order] = (sigma["sigma_pb"], error)
    return found


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("records", nargs="+")
    parser.add_argument("--row", default="dy13_4f_jj_ptj30")
    parser.add_argument("--directories", action="store_true")
    arguments = parser.parse_args()

    records = [of_record(path) for path in arguments.records]
    borns = [born for born, _ in records[0]]
    if any([born for born, _ in record] != borns for record in records):
        raise SystemExit("the records are not of one process")
    reference = {} if arguments.row == "none" else of_reference(arguments.row)
    directory_of = {}
    for name in reference:
        matching = [n for n, born in enumerate(borns) if of_directory(name) in born]
        if len(matching) != 1 or matching[0] in directory_of:
            raise SystemExit(f"{name} is not one Born of the records")
        directory_of[matching[0]] = name
    if reference and len(directory_of) != len(borns):
        raise SystemExit("a Born of the records has no directory")

    groups = {}
    for n, born in enumerate(borns):
        label = class_of(born[0])
        if arguments.directories:
            (a, b), outgoing = born[0]
            label = directory_of.get(n, f"{a} {b} > {' '.join(map(str, outgoing))}")
        groups.setdefault(label, []).append(n)
    groups["all"] = range(len(borns))

    # A record holds the leading order and the parts only if its version wrote them.
    parts = [p for p in PARTS if all(p in r[0][1] for r in records)]
    orders = [o for o in ("lo", "nlo") if all(o in r[0][1] for r in records)]
    beside = ["aMC@NLO", "pull"] if reference else []
    header = [h for order in orders for h in (order, *beside)]
    if "lo" in orders:
        header += ["nlo - lo", *beside[:1]]
    width = max(len(label) for label in groups) + 1
    print(f"{'pb':{width}}" + "".join(f"{h:>18}" if h != "pull" else f"{h:>7}" for h in header))

    def cell(value):
        return f"{value[0]:>9.3f} ± {value[1]:<6.3f}"

    for label, members in groups.items():
        line = f"{label:{width}}"
        of_parts = []
        ours, theirs = {}, {}
        for order in orders:
            ours[order] = mean([total([r[n][1][order] for n in members]) for r in records])
            line += cell(ours[order])
            if reference:
                theirs[order] = total([reference[directory_of[n]][order] for n in members])
                difference = ours[order][0] - theirs[order][0]
                pull = difference / math.hypot(ours[order][1], theirs[order][1])
                line += cell(theirs[order]) + f"{pull:>+7.2f}"
        for numbers in (ours, theirs):
            if "lo" in numbers:
                line += f"{numbers['nlo'][0] - numbers['lo'][0]:>+18.3f}"
        print(line)
    if parts:
        print(f"\n{'pb':{width}}" + "".join(f"{p[:17]:>18}" for p in parts))
        for label, members in groups.items():
            sums = [mean([total([r[n][1][p] for n in members]) for r in records]) for p in parts]
            print(f"{label:{width}}" + "".join(cell(s) for s in sums))


if __name__ == "__main__":
    main()
