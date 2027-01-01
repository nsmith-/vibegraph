#!/usr/bin/env python3
"""The Born entry of the S-events of an event-mode aMC@NLO run, on its finished grids.

Usage: fxfx_born.py PROCESS_DIR OUT --seed N [--accuracy 0.003] [--jobs 2] [--channels P0_*/GF*]
       fxfx_born.py --read OUT...

Runs MINT step 1 of every channel again with the same program in its `born` mode:
virtual, counterterms and real emission are off, and the Born keeps the FxFx factor,
scales, densities and multichannel weight it has in the full run. In the full run the
printed `Born` counts only points that evaluated the virtual, as few as 0.5 %.

PROCESS_DIR is only read: OUT holds links to it and a copy of each channel directory,
without the envelope that step 1 appends to `mint_grids`. A channel that is done is not
run again. `--accuracy` is relative to 2300 pb, the size of one multiplicity: a channel
of cross section s is asked for accuracy * sqrt(2300 pb / s), at most 5 %.
LHAPDF_DATA_PATH must hold the run's PDF set.

Iterations are averaged by their number of points: MINT's own weights of 1/error read
low where the weights have a long tail. Several OUT are averaged with equal weights.
"""
import argparse
import math
import re
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from fxfx_readings import by_points, iterations

CLASSES = ("", "qg", "qqbar", "gg", "qqbar > gg", "4 quarks, same", "4 quarks, different")


def born_class(directory):
    np_, initial, final = re.match(r"P(\d)_([a-z]+?)_([a-z]+)", directory).groups()
    initial = re.findall(r"g|[udscb]x?", initial)
    final = re.findall(r"g|[udscb]x?", re.sub("e[mp]", "", final))
    if np_ == "0":
        return np_, ""
    if "g" in initial:
        return np_, "gg" if initial == ["g", "g"] else "qg"
    if np_ == "1":
        return np_, "qqbar"
    if "g" in final:
        return np_, "qqbar > gg"
    flavours = {q[0] for q in initial + final}
    return np_, "4 quarks, " + ("same" if len(flavours) == 1 else "different")


def link(source, target, skip):
    target.mkdir(parents=True, exist_ok=True)
    for x in source.iterdir():
        if not skip(x.name) and not (target / x.name).is_symlink():
            (target / x.name).symlink_to(x.resolve())


def run(source, out, accuracy):
    here = out / "SubProcesses" / source.parent.name / source.name
    if (here / "res.dat").exists():
        return None
    shutil.rmtree(here, ignore_errors=True)
    shutil.copytree(source, here, symlinks=True,
                    ignore=shutil.ignore_patterns("log*.txt", "res*", "events.lhe", "overflow.dat", "randinit"))
    (here / "randinit").symlink_to("../../randinit")
    grids = (here / "mint_grids").read_text().splitlines(keepends=True)
    (here / "mint_grids").write_text("".join(x for x in grids if x.split()[0] != "MAX"))
    size = float((source / "res_1.dat").read_text().split()[0])
    request = min(accuracy * math.sqrt(2300 / size), 0.05) if size > 0 else 0.05
    card = (source / "input_app.txt").read_text().splitlines()
    card[:2], card[7:10] = ["-1 12", repr(request)], ["1", "1 1 1", "born"]
    (here / "input_app.txt").write_text("\n".join(card) + "\n")
    with open(here / "input_app.txt") as stdin, open(here / "log.txt", "w") as log:
        status = subprocess.run(["../madevent_mintMC"], cwd=here, stdin=stdin, stdout=log,
                                stderr=subprocess.STDOUT).returncode
    if status:
        (here / "res.dat").unlink(missing_ok=True)
        return f"{source.parent.name}/{source.name}: status {status}"
    return None


def read(out):
    return {(log.parent.parent.name, log.parent.name): by_points(iterations(log), "sig")
            for log in sorted((out / "SubProcesses").glob("P*/GF*/log.txt")) if (log.parent / "res.dat").exists()}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("process", type=Path, nargs="?")
    ap.add_argument("out", type=Path, nargs="?")
    ap.add_argument("--seed", type=int)
    ap.add_argument("--accuracy", type=float, default=0.003)
    ap.add_argument("--jobs", type=int, default=2)
    ap.add_argument("--channels", default="P*/GF*")
    ap.add_argument("--read", type=Path, nargs="+", default=[])
    args = ap.parse_args()
    if not args.read:
        if None in (args.process, args.out, args.seed):
            ap.error("PROCESS_DIR, OUT and --seed are needed to run")
        sub = args.process / "SubProcesses"
        link(args.process, args.out, lambda x: x == "SubProcesses")
        link(sub, args.out / "SubProcesses", lambda x: x == "randinit" or re.match(r"P\d_", x))
        (args.out / "SubProcesses" / "randinit").write_text(f"r={args.seed}\n")
        todo = sorted(x for x in sub.glob(args.channels) if x.is_dir())
        for p in {x.parent for x in todo}:
            link(p, args.out / "SubProcesses" / p.name, lambda x: x.startswith("GF") or x == "randinit")
        with ThreadPoolExecutor(args.jobs) as pool:
            failed = [x for x in pool.map(lambda c: run(c, args.out, args.accuracy), todo) if x]
        if failed:
            sys.exit("!!! failed: " + "; ".join(failed))
    sets = [read(out) for out in args.read or [args.out]]
    if any(s.keys() != sets[0].keys() for s in sets):
        sys.exit("!!! the sets do not hold the same channels")
    for np_ in sorted({c[0][1] for c in sets[0]}):
        for name in CLASSES:
            mine = [c for c in sets[0] if born_class(c[0]) == (np_, name) or (c[0][1] == np_ and not name)]
            if not mine or (np_ == "0" and name):
                continue
            total = [(sum(s[c][0] for c in mine), math.hypot(*(s[c][1] for c in mine))) for s in sets]
            total.append((sum(v for v, _ in total) / len(sets), math.hypot(*(e for _, e in total)) / len(sets)))
            print(f"np{np_} {name:20}" + "".join(f"{v:10.2f} +-{e:5.2f}" for v, e in total))


if __name__ == "__main__":
    main()
