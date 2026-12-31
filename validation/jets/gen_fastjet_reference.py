"""Builds fastjet_reference.json: jets of small events, clustered by FastJet.

Usage: gen_fastjet_reference.py EVALUATOR FASTJET_VERSION [--check]

Defines the events and runs the compiled fastjet_reference.cc on each with the kT,
Cambridge/Aachen and anti-kT algorithms. With --check the table is not written but
compared with the committed one.

The constructed events sit next to a decision of the algorithm, by a relative margin
between 1e-3 and 1e-9: well above the rounding of either program, so both have to decide
alike, and far below what a slightly different distance would leave intact.
"""

import json
import math
import random
import subprocess
import sys
from pathlib import Path

TABLE = Path(__file__).resolve().parent / "fastjet_reference.json"
POWERS = {"kt": 1, "cambridge": 0, "antikt": -1}
RADII = [0.4, 0.7, 1.0]
MARGINS = [1e-3, 1e-6, 1e-9]


def momentum(pt, y, phi, mass=0.0):
    mt = math.hypot(pt, mass)
    return [mt * math.cosh(y), pt * math.cos(phi), pt * math.sin(phi), mt * math.sinh(y)]


def scattered(rng, n, mass=0.0, y=2.5):
    """n particles over four decades of transverse momentum."""
    return [
        momentum(
            10 ** rng.uniform(-1, 3),
            rng.uniform(-y, y),
            rng.uniform(-math.pi, math.pi),
            mass and rng.uniform(0, mass),
        )
        for _ in range(n)
    ]


def balanced(rng, energy=500.0):
    """Three massless particles at rest, as e+ e- > q qbar g."""
    x1, x2 = sorted((rng.uniform(0.3, 1), rng.uniform(0.7, 1)))
    if x1 + x2 < 1:
        x1, x2 = 1 - x1, x2
    x3 = 2 - x1 - x2
    cos12 = 1 - 2 * (x1 + x2 - 1) / (x1 * x2)
    p1 = [x1, 0.0, 0.0, x1]
    p2 = [x2, x2 * math.sqrt(1 - cos12**2), 0.0, x2 * cos12]
    p3 = [x3] + [-a - b for a, b in zip(p1[1:], p2[1:])]
    theta, phi, psi = math.acos(rng.uniform(-1, 1)), rng.uniform(0, 6.28), rng.uniform(0, 6.28)

    def turn(p):
        e, x, y, z = p
        x, y = x * math.cos(psi) - y * math.sin(psi), x * math.sin(psi) + y * math.cos(psi)
        x, z = x * math.cos(theta) + z * math.sin(theta), z * math.cos(theta) - x * math.sin(theta)
        x, y = x * math.cos(phi) - y * math.sin(phi), x * math.sin(phi) + y * math.cos(phi)
        return [0.5 * energy * c for c in (e, x, y, z)]

    return [turn(p) for p in (p1, p2, p3)]


def events():
    rng = random.Random(20261231)

    def direction():
        return rng.uniform(-1.5, 1.5), rng.uniform(-math.pi, math.pi)

    for n in (1, 2, 3, 4, 5, 6, 8):
        for _ in range(4):
            yield f"massless, {n}", rng.choice(RADII), scattered(rng, n)
        for _ in range(2):
            yield f"massive, {n}", rng.choice(RADII), scattered(rng, n, mass=50.0)
    for _ in range(4):
        yield "forward", rng.choice(RADII), scattered(rng, 5, y=9.0)
    for _ in range(12):
        yield "three at rest", rng.choice(RADII), balanced(rng)
    for size in (1e-3, 1e-6):
        for _ in range(3):
            event = scattered(rng, 3)
            y, phi = direction()
            yield f"soft {size:g}", rng.choice(RADII), event + [momentum(size, y, phi)]
            y, phi = direction()
            z = rng.uniform(0.05, 0.95)
            pair = [momentum(80 * z, y, phi), momentum(80 * (1 - z), y + size, phi - size)]
            yield f"collinear {size:g}", rng.choice(RADII), event + pair
    for margin in MARGINS:
        for sign in (1, -1):
            off = 1 + sign * margin
            # A pair at the radius, across the seam of the azimuth.
            radius = rng.choice(RADII)
            angle = rng.uniform(0, 2 * math.pi)
            y, phi = rng.uniform(-1, 1), math.pi - 0.01
            dy, dphi = radius * off * math.cos(angle), radius * off * math.sin(angle)
            pair = [momentum(40, y, phi), momentum(25, y + dy, phi + dphi)]
            yield f"at the radius, {sign * margin:g}", radius, pair
            # A particle between two others: which of them takes it.
            y, phi = direction()
            triple = [momentum(30, y, phi), momentum(30, y + 0.6 * off, phi)]
            triple.append(momentum(3, y + 0.3, phi))
            yield f"shared, {sign * margin:g}", 0.4, triple
            # The same between a pair as hard as each other but for the margin.
            pair = [momentum(30, y, phi), momentum(30 * off, y + 0.7, phi)]
            pair += [momentum(7, y - 0.3, phi), momentum(7, y + 1.0, phi)]
            yield f"equal momenta, {sign * margin:g}", 0.4, pair
            # The softer of two against the beam: d_ij close to another d_iB.
            soft = 10 * math.sqrt(off) * 0.5 / 0.7
            y, phi = direction()
            event = [momentum(10, y, phi), momentum(60, y + 0.5, phi)]
            event.append(momentum(soft, y, phi + math.pi / 2))
            yield f"beam or pair, {sign * margin:g}", 0.7, event


def cluster(evaluator, cases):
    text = "".join(
        f"{power} {radius!r} {len(event)}\n"
        + "".join(" ".join(map(repr, p)) + "\n" for p in event)
        for power, radius, event in cases
    )
    out = subprocess.run([evaluator], input=text, capture_output=True, text=True, check=True)
    lines = iter(out.stdout.splitlines())
    for _ in cases:
        word, count = next(lines).split()
        assert word == "jets"
        jets = []
        for _ in range(int(count)):
            numbers, members = next(lines).split(":")
            *p, y, eta = map(float, numbers.split())
            jets.append(dict(p=p, y=y, eta=eta, constituents=[int(i) for i in members.split()]))
        distances = {}
        for name in ("dmerge", "dmergemax"):
            word, *values = next(lines).split()
            assert word == name
            distances[name] = [float(x) for x in values]
        yield dict(jets=jets, **distances)
    assert next(lines, None) is None


def close(a, b):
    if isinstance(a, dict):
        return a.keys() == b.keys() and all(close(a[k], b[k]) for k in a)
    if isinstance(a, list):
        return len(a) == len(b) and all(map(close, a, b))
    if isinstance(a, float):
        return math.isclose(a, b, rel_tol=1e-10, abs_tol=1e-10)
    return a == b


def main():
    evaluator, version, *flags = sys.argv[1:]
    table = [dict(name=n, radius=r, particles=e) for n, r, e in events()]
    for name, power in POWERS.items():
        cases = [(power, row["radius"], row["particles"]) for row in table]
        for row, result in zip(table, cluster(evaluator, cases), strict=True):
            row[name] = result
    if flags == ["--check"]:
        committed = json.loads(TABLE.read_text())
        if not close(table, committed["events"]):
            sys.exit(f"{TABLE.name} differs from this FastJet {version}")
        print(f"{len(table)} events agree with FastJet {version}")
        return
    assert not flags, flags
    rows = ",\n".join(json.dumps(row) for row in table)
    head = json.dumps(
        "Regenerate with: pixi run -e madgraph bash validation/jets/gen_fastjet_reference.sh"
    )
    TABLE.write_text(
        f'{{"about": {head},\n"fastjet": {json.dumps(version)},\n"events": [\n{rows}\n]}}\n'
    )
    print(f"{len(table)} events written")


if __name__ == "__main__":
    main()
