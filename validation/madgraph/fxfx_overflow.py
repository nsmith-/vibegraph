#!/usr/bin/env python3
"""What aMC@NLO's unweighting loses in an event run, and the same events with it
put back.

The event step accepts a point whose integrand is above the unweighting bound as
one event of the usual weight. With patches/overflow-record.patch every channel
directory holds, beside its events.lhe, the factor max(1, integrand/bound) of each
event. MadGraph overwrites these files in the next run, so `collect` follows each
run. An event is found again in the collected file by its SCALUP and the
energies of its incoming partons.

Usage:
    fxfx_overflow.py collect PROCESS_DIR TAG          writes Events/TAG/overflow.npz
    fxfx_overflow.py table   RUN_DIR [RUN_DIR...]     per multiplicity, all runs
    fxfx_overflow.py restore RUN_DIR [RUN_DIR...]     writes RUN_DIR/restored.npy

`restore` writes what to multiply each event's weight by (nlo_bank.py add
--reweight): its factor over the mean factor of its channel in all the runs given,
which must share their grids. A channel's cross section then stays its integral,
as in the unchanged file.
"""

from __future__ import annotations

import gzip
import sys
from pathlib import Path

import numpy as np


def events(lines):
    """Per event: the key, npNLO as in the tag's attribute, and the weight."""
    for line in lines:
        if not line.lstrip().startswith("<event"):
            continue
        born = line.split("npNLO=")[1].split("'")[1].strip()
        head, a, b = next(lines).split(), next(lines).split(), next(lines).split()
        yield (float(head[3]), float(a[9]), float(b[9])), int(born), float(head[2])


def collect(process: Path, tag: str) -> None:
    factor: dict = {}
    for channel in sorted((process / "SubProcesses").glob("P*/GF*")):
        if not (channel / "overflow.dat").is_file() or not (channel / "events.lhe").is_file():
            continue
        values = [float(x) for x in (channel / "overflow.dat").read_text().split()]
        with open(channel / "events.lhe") as f:
            keys = [k for k, _, _ in events(f)]
        if len(keys) != len(values):
            raise SystemExit(f"{channel}: {len(keys)} events, {len(values)} factors")
        for k, v in zip(keys, values):
            if k in factor:
                raise SystemExit(f"{channel}: two events with the key {k}")
            factor[k] = (v, f"{channel.parent.name}/{channel.name}")
    run = process / "Events" / tag
    with gzip.open(run / "events.lhe.gz", "rt") as f:
        found = [(factor.get(k), n, w) for k, n, w in events(f)]
    lost = sum(x[0] is None for x in found)
    if lost:
        raise SystemExit(f"{lost} of {len(found)} events are in no channel's file")
    np.savez_compressed(run / "overflow.npz", factor=[x[0][0] for x in found], channel=[x[0][1] for x in found],
                        npnlo=[x[1] for x in found], weight=[x[2] for x in found])
    print(f"{tag}: {len(found)} events, {sum(x[0][0] > 1 for x in found)} above the bound")


def load(runs: list[Path]) -> tuple[list[dict], dict[str, float]]:
    data = [dict(np.load(r / "overflow.npz")) for r in runs]
    channel = np.concatenate([d["channel"] for d in data])
    names, index = np.unique(channel, return_inverse=True)
    mean = np.bincount(index, np.concatenate([d["factor"] for d in data])) / np.bincount(index)
    return data, dict(zip(names, mean))


def relative(d: dict, mean: dict[str, float]) -> np.ndarray:
    return d["factor"] / np.array([mean[c] for c in d["channel"]])


def table(runs: list[Path]) -> None:
    data, mean = load(runs)
    print("np   sum|w|   lost     lost signed   signed events     with the loss     renormalised")
    for c in sorted(set(np.concatenate([d["npnlo"] for d in data]).tolist())):
        rows = []
        for d in data:
            n = len(d["weight"])
            w = np.where(d["npnlo"] == c, d["weight"], 0.0)
            rows.append([x for v in (abs(w), abs(w) * (d["factor"] - 1), w * (d["factor"] - 1), w, w * d["factor"],
                                     w * relative(d, mean)) for x in (v.mean(), v.std() / n**0.5)])
        a = np.array(rows)
        v, e = a[:, ::2].mean(0), np.sqrt((a[:, 1::2] ** 2).sum(0)) / len(rows)
        print(f"{c:2d} {v[0]:8.1f} {v[1]:6.1f}+-{e[1]:<4.1f} {v[2]:6.1f}+-{e[2]:<4.1f} "
              + " ".join(f"{v[i]:9.1f}+-{e[i]:<5.1f}" for i in (3, 4, 5)))


def restore(runs: list[Path]) -> None:
    data, mean = load(runs)
    for run, d in zip(runs, data):
        np.save(run / "restored.npy", relative(d, mean))
        print(run / "restored.npy")


if __name__ == "__main__":
    if len(sys.argv) < 3 or sys.argv[1] not in ("collect", "table", "restore"):
        raise SystemExit(__doc__)
    if sys.argv[1] == "collect":
        collect(Path(sys.argv[2]), sys.argv[3])
    else:
        {"table": table, "restore": restore}[sys.argv[1]]([Path(x) for x in sys.argv[2:]])
