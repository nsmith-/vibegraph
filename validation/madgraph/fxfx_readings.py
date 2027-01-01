#!/usr/bin/env python3
"""Three readings of the cross section of an event-mode aMC@NLO run per channel.

Usage: fxfx_readings.py PROCESS_DIR TAG... [--out JSON] [--restore]

TAG names event runs (Events/TAG) made on the grids now in PROCESS_DIR, with
patches/overflow-record.patch and after `fxfx_overflow.py collect`.

* quoted: what MadGraph writes to res_1.dat and normalises the events with. MINT
  averages the iterations of the envelope step with weights of one over their
  error, which reads low where the weights have a long tail.
* points: the same iterations, all of them, weighted by their number of points.
* events: from the event step. A cell is picked in proportion to its bound, so the
  integral is the envelope's volume times the mean of integrand/bound; the mean is
  the sum of the accepted events' factors over the number of points tried. No
  iteration is averaged, and the points are others than those of the envelope
  step; the grids and the envelope are the same.

Signed (`sig`) and absolute (`abs`, with the absolute virtual part, as in
res_1.dat). The script stops if its redone average is not MadGraph's own number.
Initial states are those of the Born process, either beam.

`--restore` writes Events/TAG/restored_channels.npy, what to multiply each event's
weight by (nlo_bank.py add --reweight): its factor over the channel's mean factor, as
in restored.npy, times the channel's absolute integral of the event step over the
quoted one. Each channel then counts with its event-step integral.
"""
import argparse
import json
import math
import re
from collections import defaultdict
from pathlib import Path

import numpy as np

import fxfx_overflow

NUM = r"([-+]?[0-9.]+E[-+][0-9]+)"
READINGS = ("quoted", "points", "events")
CLASSES = ("qg", "gg", "qqbar", "qqbar'", "qq")


def plus(a, b):
    return a[0] + b[0], math.hypot(a[1], b[1])


def iterations(log):
    out, points = [], None
    for block in re.split(r"-{7} iteration +\d+\s", log.read_text(errors="replace"))[1:]:
        n = re.search(r"Update # PS points[^:]*: +\d+ +--> +(\d+)", block)
        points = int(n[1]) if n else points
        it = {"n": points, "kept": "accumulated results ABS integral" in block}
        for key, title in (("abs", "ABS integral"), ("sig", "Integral"), ("virt", "ABS virtual")):
            m = re.search(rf"(?m)^{title} +=\s*{NUM}\s*\+/-\s*{NUM}", block)
            it[key] = (float(m[1]), float(m[2])) if m else (0.0, 0.0)
        out.append(it)
    return out


def as_mint(its, key):
    its = [i for i in its if i["kept"]]
    value, error = its[0][key]
    for v, e in (i[key] for i in its[1:]):
        if error and e:
            value = (value / error + v / e) / (1 / error + 1 / e)
            error = 1 / math.sqrt(1 / error**2 + 1 / e**2)
    return value, error


def by_points(its, key):
    n = sum(i["n"] for i in its)
    return (sum(i["n"] * i[key][0] for i in its) / n,
            math.sqrt(sum((i["n"] * i[key][1]) ** 2 for i in its)) / n)


def envelope(grids):
    """Volume of the bounding envelope, the flat bound of the virtual part, and its integral."""
    rows, virt, total = [], 0.0, None
    for line in grids.read_text().splitlines():
        kind, *v = line.split()
        if kind == "MAX" and len(v) > 1:
            rows.append([float(x) for x in v])
        elif kind == "MAX":
            virt = float(v[0])
        elif kind == "SUM":
            total = [float(x) for x in v]
    rows = np.array(rows)
    return float(np.prod(rows.sum(0) / len(rows))), virt, total[4]


def initial_state(directory):
    a, b = re.findall(r"g|[udscb]x?", re.match(r"P\d_([a-z]+?)_", directory)[1])
    if "g" in (a, b):
        return "gg" if a == b else "qg"
    if a.endswith("x") == b.endswith("x"):
        return "qq"
    return "qqbar" if a[0] == b[0] else "qqbar'"


def event_step(process, tags):
    """Per channel: points tried and events accepted (without, with virtual), factors, signs."""
    counts, factors = defaultdict(lambda: np.zeros(4)), defaultdict(list)
    for tag in tags:
        run = process / "Events" / tag
        parts = re.split(r"<a name=/(P\d_\w+/GF[\d.]+)></a>", (run / "alllogs_2.html").read_text(errors="replace"))
        for name, text in zip(parts[1::2], parts[2::2]):
            def count(what):
                m = re.search(rf"{what}: +(\d+)", text)
                return int(m[1]) if m else 0
            virt = count("events generated, virt")
            efficiency = float(re.search(r"Generation efficiencies: +\S+ +(\S+)", text)[1])
            tried = round(virt / efficiency) if virt else 0
            counts[name] += [count("another call to the function") - tried, tried, count("events generated, novi"), virt]
        d = np.load(run / "overflow.npz")
        order = np.argsort(d["channel"], kind="stable")
        names, first = np.unique(d["channel"][order], return_index=True)
        split = lambda x: np.split(x[order], first[1:])
        for name, f, s in zip(names, split(d["factor"]), split(np.sign(d["weight"]))):
            factors[str(name)].append((f, s))
    return counts, factors


def channels(process, tags):
    counts, factors = event_step(process, tags)
    out = {}
    for log in sorted((process / "SubProcesses").glob("P*/GF*/log_MINT1.txt")):
        name = f"{log.parent.parent.name}/{log.parent.name}"
        its = iterations(log)
        res = [float(x) for x in (log.parent / "res_1.dat").read_text().split()[:4]]
        quoted = {"abs": plus(as_mint(its, "abs"), as_mint(its, "virt")), "sig": as_mint(its, "sig")}
        # The logs print four digits.
        if any(abs(quoted[k][0] - v) > 2e-3 * res[0] for k, v in (("abs", res[0]), ("sig", res[2]))):
            raise SystemExit(f"!!! {name}: the iterations give {quoted}, not {res}")
        points = {"abs": plus(by_points(its, "abs"), by_points(its, "virt")), "sig": by_points(its, "sig")}
        events = points  # a channel too small to have an event
        if name in factors:
            f, s = (np.concatenate(x) for x in zip(*factors[name]))
            tried, tried_virt, n, n_virt = counts[name]
            if n + n_virt != len(f):
                raise SystemExit(f"!!! {name}: {n + n_virt} events in the logs, {len(f)} factors")
            volume, bound_virt, virt = envelope(log.parent / "mint_grids")
            # Points are tried until a given number of events is found: (n-1)/n
            # removes the bias of one over the number tried. The factors of the
            # rare virtual events are taken as one.
            fair = lambda m: (m - 1) / m if m > 1 else 1.0
            total = volume * (f.sum() - n_virt) / tried * fair(n) if tried else 0.0
            total += bound_virt * n_virt / tried_virt * fair(n_virt) if tried_virt else virt
            error = total * math.sqrt((f**2).sum()) / f.sum()
            events = {"abs": (total, error), "sig": (total * float((s * f).sum() / f.sum()), error)}
        out[name] = {"np": name[1], "initial": initial_state(name),
                     "quoted": {"abs": res[:2], "sig": res[2:]}, "points": points, "events": events}
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("process", type=Path)
    ap.add_argument("tags", nargs="+")
    ap.add_argument("--out", type=Path)
    ap.add_argument("--restore", action="store_true")
    args = ap.parse_args()
    found = channels(args.process, args.tags)
    if args.restore:
        runs = [args.process / "Events" / tag for tag in args.tags]
        data, mean = fxfx_overflow.load(runs)
        for run, d in zip(runs, data):
            scale = np.array([found[c]["events"]["abs"][0] / found[c]["quoted"]["abs"][0] for c in d["channel"]])
            np.save(run / "restored_channels.npy", fxfx_overflow.relative(d, mean) * scale)
    rows = {}
    for np_ in sorted({c["np"] for c in found.values()}):
        for state in ("all", *CLASSES):
            mine = [c for c in found.values() if c["np"] == np_ and state in ("all", c["initial"])]
            if mine:
                rows[f"np{np_} {state}"] = {k: {r: (sum(c[r][k][0] for c in mine), math.hypot(*(c[r][k][1] for c in mine)))
                                               for r in READINGS} for k in ("sig", "abs")}
    for k in ("sig", "abs"):
        print(f"{k:13}" + "".join(f"{r:>18}" for r in READINGS))
        for name, row in rows.items():
            print(f"{name:13}" + "".join(f"{v:9.2f} +-{e:6.2f}" for v, e in row[k].values()))
    if args.out:
        args.out.write_text(json.dumps({"runs": args.tags, "pb": rows}, indent=1) + "\n")


if __name__ == "__main__":
    main()
