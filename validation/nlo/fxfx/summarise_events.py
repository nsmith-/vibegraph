#!/usr/bin/env python3
"""Summarise an aMC@NLO event file: S and H events, signs, multiplicities, scales.

Reads the text directly, because what is wanted here (the `#aMCatNLO` line, the
attributes of `<event>`, `<scales>`) is what a generic reader drops. The first
number of the `#aMCatNLO` line is 1 for an S event and 2 for an H event.

Usage: summarise_events.py events.lhe[.gz]
"""

import collections
import gzip
import math
import re
import sys


def quantiles(values):
    v = sorted(values)
    return " ".join(f"{v[min(len(v) - 1, int(f * len(v)))]:.4g}" for f in (0, 0.1, 0.5, 0.9, 1))


def main():
    path = sys.argv[1]
    opener = gzip.open if path.endswith(".gz") else open
    rows, lines, tags, init = [], None, collections.Counter(), []
    in_init = False
    with opener(path, "rt") as f:
        for line in f:
            if line.startswith("<init"):
                in_init = True
            elif line.startswith("</init") or line.startswith("  </init"):
                in_init = False
            elif in_init:
                init.append(line.rstrip())
            elif line.startswith("<event") and not line.startswith("<eventgroup"):
                lines = [line]
            elif lines is not None:
                lines.append(line)
                if "</event>" in line:
                    rows.append(read_event(lines, tags))
                    lines = None
    print("init:", *init, sep="\n")
    print("lines beside the particles:", dict(tags))
    print("event attributes:", dict(collections.Counter(r["attr"] for r in rows).most_common(12)))
    print("beams:", dict(collections.Counter(p for r in rows for p in r["beams"]).most_common()))
    print(f"alphas(event): min median max {quantiles([r['alphas'] for r in rows])}")
    header = f"{'np':>4}{'type':>5}{'events':>8}{'neg':>7}{'sum w / N (pb)':>17}{'+-':>8}  SCALUP quantiles 0 .1 .5 .9 1"
    print(header)
    n = len(rows)
    for np_ in sorted({r["np"] for r in rows}) + [None]:
        for kind in ("S", "H", "S+H"):
            sel = [r for r in rows if np_ in (None, r["np"]) and kind in (r["kind"], "S+H")]
            if not sel:
                continue
            w = [r["w"] for r in sel]
            err = math.sqrt(max(sum(x * x for x in w) - sum(w) ** 2 / n, 0.0)) / n
            neg = sum(x < 0 for x in w) / len(w)
            print(
                f"{'all' if np_ is None else np_:>4}{kind:>5}{len(sel):>8}{neg:>7.3f}"
                f"{sum(w) / n:>17.2f}{err:>8.2f}  {quantiles([r['scalup'] for r in sel])}"
            )


def read_event(lines, tags):
    head = lines[1].split()
    nup = int(head[0])
    particles = [l.split() for l in lines[2 : 2 + nup]]
    row = {
        "attr": lines[0].strip(),
        "w": float(head[2]),
        "scalup": float(head[3]),
        "alphas": float(head[5]),
        "beams": [int(p[0]) for p in particles if p[1] == "-1"],
        "kind": "?",
    }
    np_ = re.search(r'npNLO *= *["\' ]*(-?\d+)', lines[0])
    row["np"] = int(np_.group(1)) if np_ else -1
    for line in lines[2 + nup : -1]:
        key = line.split()[0]
        tags[key] += 1
        if key == "#aMCatNLO":
            row["kind"] = {1: "S", 2: "H"}.get(int(line.split()[1]), "?")
    return row


if __name__ == "__main__":
    main()
