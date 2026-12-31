"""How much the mass shells of an NLO event file's partons matter to the shower.

aMC@NLO writes every quark and lepton of an event on the mass shell the shower
gives it (`<MonteCarloMasses>` in the header), incoming partons included, though
the matrix elements are massless. This takes its files, writes the same events
in two other ways, and showers all three alike through `nlo_shower.py`:

* `massless`: every light parton and lepton at mass zero. Outgoing three-momenta
  are kept, energies are their moduli, and the incoming partons carry the total
  light-cone momenta, so the event conserves momentum as a massless generator's
  would;
* `reshuffled`: the massless event put back on aMC@NLO's shells by one common
  rescaling of the three-momenta in its centre-of-mass frame, a resonance kept at
  its mass and its daughters boosted with it.

The three files hold the same events with the same weights, so the comparison is
paired: the error is that of the per-event difference, which is much smaller
than two independent samples' and is the sensitivity quoted. The two nulls of
`nlo_shower.py` give the scale: `files`, what two halves of the same generator's
sample differ by, and `seeds`, the same events under two sets of shower seeds,
which is what a paired comparison shows when nothing differs.

Usage:
    pixi run -e pythia python validation/pythia/nlo_masses.py --files F.lhe.gz ... \\
        --pdf validation/pdf/SET --out result.json
"""

from __future__ import annotations

import argparse
import gzip
import json
import math
import os
import sys
from concurrent.futures import ThreadPoolExecutor
from dataclasses import replace
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))

import mlm_match as m  # noqa: E402
import nlo_shower as n  # noqa: E402

VARIANTS = ("massless", "reshuffled")


def light(pid: int) -> bool:
    return pid == 21 or 1 <= abs(pid) <= 5 or 11 <= abs(pid) <= 16


def boost(p: np.ndarray, v: np.ndarray, back: bool = False) -> np.ndarray:
    """`p` = (E, x, y, z) from the rest frame of `v` to the frame `v` is given in,
    or the other way."""
    mass = math.sqrt(v[0] ** 2 - v[1:] @ v[1:])
    u = v[1:] / mass * (-1.0 if back else 1.0)
    gamma = v[0] / mass
    along = u @ p[1:]
    return np.concatenate([[gamma * p[0] + along], p[1:] + u * (p[0] + along / (gamma + 1.0))])


def incoming(total: np.ndarray, masses: tuple[float, float], signs: tuple[float, float]) -> list[np.ndarray]:
    """Two beam partons of these masses along +-z that carry `total`, which has no pT."""
    w = math.sqrt(total[0] ** 2 - total[3] ** 2)
    a, b = masses
    q = math.sqrt((w * w - (a + b) ** 2) * (w * w - (a - b) ** 2)) / (2.0 * w)
    v = np.array([total[0], 0.0, 0.0, total[3]])
    return [boost(np.array([math.hypot(q, mass), 0.0, 0.0, sign * q]), v) for mass, sign in zip(masses, signs)]


def massless(legs: list[dict]) -> list[dict]:
    out = [dict(leg) for leg in legs]
    for leg in out:
        if leg["status"] == 1 and light(leg["pid"]):
            leg["p"] = np.concatenate([[math.sqrt(leg["p"][1:] @ leg["p"][1:])], leg["p"][1:]])
            leg["mass"] = 0.0
    for i, leg in enumerate(out):
        if leg["status"] == 2:
            leg["p"] = sum(d["p"] for d in out if d["mothers"][0] == i + 1)
            leg["mass"] = math.sqrt(leg["p"][0] ** 2 - leg["p"][1:] @ leg["p"][1:])
    set_beams(out, (0.0, 0.0))
    return out


def set_beams(legs: list[dict], masses: tuple[float, float]) -> None:
    beams = [leg for leg in legs if leg["status"] == -1]
    total = sum(leg["p"] for leg in legs if leg["status"] == 1)
    signs = [math.copysign(1.0, leg["p"][3]) for leg in beams]
    if signs[0] == signs[1]:
        raise ValueError("the incoming partons run the same way")
    # The outgoing pT sums to the file's rounding, which the beams cannot carry.
    for leg, mass, p in zip(beams, masses, incoming(total, masses, tuple(signs))):
        leg["p"], leg["mass"] = p, mass


def reshuffled(legs: list[dict], shells: dict[int, float]) -> list[dict]:
    """`legs`, massless, on `shells`."""
    out = [dict(leg) for leg in legs]
    top = [i for i, leg in enumerate(out) if leg["status"] in (1, 2) and leg["mothers"][0] <= 2]
    total = sum(out[i]["p"] for i in top)
    w = math.sqrt(total[0] ** 2 - total[1:] @ total[1:])

    def rescale(indices: list[int], frame: np.ndarray, energy: float) -> None:
        """Put `indices` on shell with the summed energy `energy` in the rest frame
        of `frame`, daughters following their resonance."""
        rest = {i: boost(out[i]["p"], frame, back=True) for i in indices}
        mass = {i: out[i]["mass"] if out[i]["status"] == 2 else shells.get(abs(out[i]["pid"]), 0.0)
                for i in indices}
        square = {i: float(rest[i][1:] @ rest[i][1:]) for i in indices}
        k = 1.0
        for _ in range(60):
            e = {i: math.sqrt(k * k * square[i] + mass[i] ** 2) for i in indices}
            step = (sum(e.values()) - energy) / (k * sum(square[i] / e[i] for i in indices))
            k -= step
            if abs(step) < 1e-15:
                break
        for i in indices:
            before = out[i]["p"]
            p = np.concatenate([[math.sqrt(k * k * square[i] + mass[i] ** 2)], k * rest[i][1:]])
            out[i]["p"], out[i]["mass"] = boost(p, frame), mass[i]
            daughters = [j for j, leg in enumerate(out) if leg["mothers"][0] == i + 1]
            if daughters:
                for j in daughters:
                    out[j]["p"] = boost(boost(out[j]["p"], before, back=True), out[i]["p"])
                rescale(daughters, out[i]["p"], mass[i])

    if len(top) > 1:
        rescale(top, total, w)
    else:
        i = top[0]
        rescale([j for j, leg in enumerate(out) if leg["mothers"][0] == i + 1], out[i]["p"], out[i]["mass"])
    beams = [leg for leg in out if leg["status"] == -1]
    set_beams(out, tuple(shells.get(abs(b["pid"]), 0.0) for b in beams))
    return out


def parse_leg(line: str) -> dict:
    v = line.split()
    x, y, z, e, mass = map(float, v[6:11])
    return {"pid": int(v[0]), "status": int(v[1]), "mothers": (int(v[2]), int(v[3])), "head": v[:6],
            "tail": v[11:], "p": np.array([e, x, y, z]), "mass": mass}


def leg_line(leg: dict) -> str:
    e, x, y, z = leg["p"]
    numbers = " ".join(f"{v:.17e}" for v in (x, y, z, e, leg["mass"]))
    return f" {' '.join(leg['head'])} {numbers} {' '.join(leg['tail'])}\n"


def shells_of(lines: list[str]) -> dict[int, float]:
    a = next(i for i, s in enumerate(lines) if "<MonteCarloMasses>" in s)
    b = next(i for i, s in enumerate(lines) if "</MonteCarloMasses>" in s)
    return {int(k): float(v) for k, v in (s.split() for s in lines[a + 1:b])}


def rewrite(source: Path, targets: dict[str, Path]) -> np.ndarray:
    """Write `source` in the forms `targets` names; which of its events have an
    outgoing charm or bottom, whose masses are the large ones."""
    with m.open_text(source) as f:
        lines = f.readlines()
    shells = shells_of(lines)
    out: dict[str, list[str]] = {k: [] for k in targets}
    heavy = []
    i = 0
    while i < len(lines):
        if not lines[i].lstrip().startswith("<event"):
            for text in out.values():
                text.append(lines[i])
            i += 1
            continue
        count = int(lines[i + 1].split()[0])
        legs = massless([parse_leg(s) for s in lines[i + 2:i + 2 + count]])
        heavy.append(any(leg["status"] == 1 and abs(leg["pid"]) in (4, 5) for leg in legs))
        for kind, text in out.items():
            made = legs if kind == "massless" else reshuffled(legs, shells)
            text.extend(lines[i:i + 2] + [leg_line(leg) for leg in made])
        i += 2 + count
    for kind, path in targets.items():
        path.parent.mkdir(parents=True, exist_ok=True)
        with gzip.open(path, "wt", compresslevel=1) as f:
            f.writelines(out[kind])
    return np.array(heavy)


def only(s: n.Sample, masks: list[np.ndarray]) -> n.Sample:
    """`s` with every other event at weight zero."""
    return n.Sample([replace(f, weights=f.weights * k) for f, k in zip(s.files, masks)], s.runs)


def print_paired(title: str, c: dict) -> None:
    n.print_comparison(title, c)
    for name, h in c["histograms"].items():
        rows = [(lo[0] if isinstance(lo[0], (list, tuple)) else lo, b[0] / a[0] - 1, math.hypot(a[1], b[1]) / a[0])
                for lo, a, b in zip(h["bins"], h["shape_a"], h["shape_b"])]
        print(f"    {name}: " + "  ".join(f"{lo} {100 * d:+.2f}+-{100 * e:.2f}%" for lo, d, e in rows))


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--files", nargs="+", type=Path, required=True, help="aMC@NLO files, ickkw = 0")
    ap.add_argument("--pdf", type=Path, required=True, help="as nlo_shower.py --pdf")
    ap.add_argument("--seeds", nargs="+", type=int, default=n.DEFAULT_SEEDS)
    ap.add_argument("--min-count", type=float, default=50.0)
    ap.add_argument("--jobs", type=int, default=os.cpu_count() or 1)
    ap.add_argument("--work", type=Path, default=n.BUILD / "masses")
    ap.add_argument("--out", type=Path, default=n.BUILD / "masses.json")
    args = ap.parse_args()

    variants = {k: [args.work / f"{p.name.split('.')[0]}-{k}.lhe.gz" for p in args.files] for k in VARIANTS}
    heavy = [rewrite(source, {k: variants[k][i] for k in VARIANTS}) for i, source in enumerate(args.files)]
    files = {"written": [n.read_nlo(p) for p in args.files],
             **{k: [n.read_nlo(p) for p in v] for k, v in variants.items()}}
    everything = [f for fs in files.values() for f in fs]
    if n.check_inputs(everything) != "matched":
        sys.exit("the masses are compared on unmerged files only")
    settings = n.settings_table("matched", args.pdf, everything[0].masses)
    exe = m.build_driver(n.SOURCE, n.BUILD)
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        futures = {k: n.shower(fs, k, settings, args.seeds, exe, args.work, pool) for k, fs in files.items()}
        runs = {k: [[f.result() for f in row] for row in rows] for k, rows in futures.items()}
    for k, fs in files.items():
        for f, row in zip(fs, runs[k]):
            for r in row:
                n.check_run(f, r, True, "matched")
    samples = {k: n.Sample(fs, [[r["data"] for r in row] for row in runs[k]]) for k, fs in files.items()}
    out: dict = {"seeds": args.seeds, "events": sum(f.n_events for f in files["written"]),
                 "outgoing_c_or_b": int(sum(k.sum() for k in heavy)),
                 "settings": settings, "nulls": n.nulls(samples["written"], args.min_count),
                 "files": {k: [[str(f.path), f.sha256] for f in fs] for k, fs in files.items()},
                 "paired": {}, "paired_c_or_b": {}, "independent": {}}
    print(f"{out['events']} events ({out['outgoing_c_or_b']} with an outgoing c or b), {len(args.seeds)} seeds")
    for name, null in out["nulls"].items():
        if null:
            n.print_comparison(f"null ({name})", null)
    for k in VARIANTS:
        out["paired"][k] = n.compare(samples["written"], samples[k], args.min_count, paired=True)
        print_paired(f"{k} against written, event by event", out["paired"][k])
        out["paired_c_or_b"][k] = n.compare(only(samples["written"], heavy), only(samples[k], heavy),
                                            args.min_count, paired=True)
        print_paired(f"{k} against written, events with an outgoing c or b", out["paired_c_or_b"][k])
        out["independent"][k] = n.compare(samples["written"], samples[k], args.min_count)
        n.print_comparison(f"{k} against written, as if independent samples", out["independent"][k])
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(out, indent=1) + "\n")
    print(f"wrote {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
