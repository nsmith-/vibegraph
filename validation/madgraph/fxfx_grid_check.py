#!/usr/bin/env python3
"""What the grids of a finished aMC@NLO event run are worth, channel by channel.

Reads a process directory after `generate_events aMC@NLO` (before the next run
clears it) and reports, per Born multiplicity (the number a process directory's
name starts with, P<n>_...):

* the cross section of the envelope step (MINT step 1), which normalises the
  events, and of the grid step (step 0), with the CPU time of all three steps;
* how many channels were asked for less than 3 % (VG_GRID_FLOOR, patches/grid-floor.patch), and how
  much cross section they hold;
* step 1 against step 0. The two integrate with different random numbers, so in
  each group the summed difference should be zero within its error; a region the
  grid step missed and the next one found shows as a positive pull. Both missing
  the same region is what this cannot see;
* envelope failures: event-step points above the channel's upper envelope, per
  event written. Such a point is kept with too small a probability, so the ratio
  bounds how much of a shape a poor envelope can distort.

Usage: fxfx_grid_check.py PROCESS_DIR [--out FILE.json]
"""

import argparse
import json
import math
import re
from pathlib import Path

FLOOR = "Accuracy asked (VG_GRID_FLOOR)"
FAILURE = re.compile(r"upper bound failure, \w+:\s*(\d+)")
WRITTEN = re.compile(r"events generated, \w+:\s*(\d+)")
CALLS = re.compile(r"another call to the function:\s*(\d+)")


def read_step(directory, step):
    """[sigma_abs, error, sigma, error, iterations, points, cpu seconds] or None."""
    path = directory / f"res_{step}.dat"
    if not path.is_file():
        return None
    values = path.read_text().split()
    return [float(v.replace("D", "E")) for v in values] if len(values) >= 7 else None


def read_channel(directory):
    log = [directory / f"log_MINT{i}.txt" for i in range(3)]
    text = [p.read_text(errors="replace") if p.is_file() else "" for p in log]
    total = lambda pattern, s: sum(map(int, pattern.findall(s)))
    return {
        "process": directory.parent.name,
        "born": directory.parent.name[1:].split("_")[0],
        "channel": directory.name[2:],
        "steps": [read_step(directory, i) for i in range(3)],
        # Written at a stopping test, so only the last iteration's counts.
        "floor": text[0].rfind(FLOOR) > text[0].rfind("accumulated results ABS integral"),
        "rejected_iterations": text[0].count("Large fluctuation"),
        "failures": total(FAILURE, text[2]),
        "written": total(WRITTEN, text[2]),
        "calls": total(CALLS, text[2]),
    }


def cpu(channels, step):
    # Step 2 leaves a res.dat of its own, in which only the time means anything.
    return sum(c["steps"][step][6] for c in channels if c["steps"][step])


def group(channels):
    done = [c for c in channels if c["steps"][0] and c["steps"][1]]
    out = {"channels": len(channels), "with_both_steps": len(done), "cpu_s": [cpu(channels, i) for i in range(3)]}
    for step in (0, 1):
        rows = [c["steps"][step] for c in channels if c["steps"][step]]
        out[f"step{step}"] = {
            "sigma_abs": [sum(r[0] for r in rows), math.sqrt(sum(r[1] ** 2 for r in rows))],
            "sigma": [sum(r[2] for r in rows), math.sqrt(sum(r[3] ** 2 for r in rows))],
        }
    d = [(c["steps"][1][0] - c["steps"][0][0], math.hypot(c["steps"][1][1], c["steps"][0][1])) for c in done]
    error = math.sqrt(sum(e * e for _, e in d))
    pulls = [x / e for x, e in d if e > 0]
    out["step1_minus_step0"] = {
        "sigma_abs": [sum(x for x, _ in d), error],
        "chi2": sum(p * p for p in pulls), "channels": len(pulls),
        "largest": sorted(pulls, key=abs)[-1] if pulls else None}
    written = sum(c["written"] for c in channels)
    out["events"] = {"written": written, "failures": sum(c["failures"] for c in channels),
                     "calls": sum(c["calls"] for c in channels)}
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("directory", type=Path)
    ap.add_argument("--out", type=Path)
    args = ap.parse_args()
    channels = [read_channel(d) for d in sorted(args.directory.glob("SubProcesses/P*/GF*"))
                if d.is_dir() and "_" not in d.name]
    if not channels:
        ap.error("no GF* directories: not an event run, or not run yet")
    groups = {}
    for born in sorted({c["born"] for c in channels}):
        mine = [c for c in channels if c["born"] == born]
        for name, sel in (("all", mine), ("floor", [c for c in mine if c["floor"]]),
                          ("3 %", [c for c in mine if not c["floor"]])):
            if sel:
                groups[f"{born} {name}"] = group(sel)
    groups["all"] = group(channels)
    print(f"{'group':>8}{'chan':>6}{'sigma step 1 (pb)':>21}{'sigma_abs step 1':>21}{'step1-step0 (abs)':>20}"
          f"{'chi2/n':>12}{'max':>6}{'cpu 0/1/2 (s)':>20}{'fail/event':>16}")
    for name, g in groups.items():
        s, a, d = g["step1"]["sigma"], g["step1"]["sigma_abs"], g["step1_minus_step0"]
        e, big = g["events"], d["largest"]
        print(f"{name:>8}{g['channels']:>6}{s[0]:>13.2f} +-{s[1]:>5.2f}{a[0]:>13.2f} +-{a[1]:>5.2f}"
              f"{d['sigma_abs'][0]:>12.2f} +-{d['sigma_abs'][1]:>5.2f}{d['chi2']:>7.0f}/{d['channels']:<4}"
              f"{big if big is not None else float('nan'):>6.1f}"
              f"{'/'.join(f'{t:.0f}' for t in g['cpu_s']):>20}{e['failures']:>8}/{e['written']}")
    if args.out:
        args.out.write_text(json.dumps({"groups": groups, "channels": channels}, indent=1) + "\n")


if __name__ == "__main__":
    main()
