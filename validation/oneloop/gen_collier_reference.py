"""Builds scalar_reference.json and tensor_reference.json from COLLIER.

Usage: gen_collier_reference.py EVALUATOR [--check]

Defines the points, runs the compiled collier_reference.f90 on them, converts
COLLIER's numbers to the normalisation of vibegraph-lib/src/oneloop/mod.rs, and
measures every value against the independent quadruple-precision sources of
quad_crosscheck.f90. With --check the tables are not written but compared with
the committed ones.
"""

import json
import math
import random
import subprocess
import sys
from collections import defaultdict
from fractions import Fraction
from itertools import combinations, permutations, product
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
PI2_6 = math.pi**2 / 6
LETTER = {1: "A", 2: "B", 3: "C", 4: "D"}
# Positions of the N-point invariants in the evaluator's six box slots
# (p10, p21, p32, p30, p20, p31), listed in the order of the N-point routine.
SLOTS = {1: [], 2: [0], 3: [0, 1, 4], 4: [0, 1, 2, 3, 4, 5]}
# The evaluator moves the quadruple-precision scalars by 1e-16; their own
# relative error is taken as 1e-30, a hundred times the working precision.
QUAD_NUDGE = 1e-30 / 1e-16
# Above this estimated error the quadruple-precision reduction is no oracle.
QUAD_RESOLVES = 1e-10
SCALES = [1.0, 100.0, 2500.0, 8315.25]
# The pairs of propagators the six box invariants belong to.
PAIRS = [(0, 1), (1, 2), (2, 3), (0, 3), (0, 2), (1, 3)]
# OneLOop confirms a COLLIER value of a massive integral if closer than this.
CONFIRMS = 1e-9


# ------------------------------------------------------------------ points


def point(n, inv, m2, mu2, config, rank=0, mom=None, components=False, **extra):
    return dict(
        n=n,
        inv=[float(x) for x in inv],
        m2=[float(x) for x in m2],
        mu2=float(mu2),
        config=config,
        rank=rank,
        mom=mom,
        components=components,
        extra=extra,
    )


def real_kinematics(n, inv):
    """Whether real Minkowski momenta have these invariants: the Gram matrix of
    the offset momenta has at most one positive eigenvalue."""
    full = [0.0] * 6
    for slot, x in zip(SLOTS[n], inv):
        full[slot] = x
    p10, p21, p32, p30, p20, p31 = full
    g = np.array(
        [
            [p10, (p10 + p20 - p21) / 2, (p10 + p30 - p31) / 2],
            [0, p20, (p20 + p30 - p32) / 2],
            [0, 0, p30],
        ]
    )[: n - 1, : n - 1]
    eig = np.linalg.eigvalsh(g + g.T - np.diag(np.diag(g)))
    return bool(np.sum(eig > 1e-12 * max(abs(eig).max(), 1e-300)) <= 1)


def signs(values):
    return "".join("0" if v == 0 else "+" if v > 0 else "-" for v in values)


BOX_LEGS = {
    "0m": (0, 0, 0, 0),
    "1m": (0, 0, 0, 1),
    "2m-easy": (0, 1, 0, 1),
    "2m-hard": (0, 0, 1, 1),
    "3m": (0, 1, 1, 1),
    "4m": (1, 1, 1, 1),
}


def scalar_points():
    rng = random.Random(20261231)

    def size(lo=0.0, hi=4.0):
        return float(f"{10 ** rng.uniform(lo, hi):.4g}")

    pts = []

    for m2 in (0.0, 1.0, 21.5, 100.0, 8315.25, 29929.0):
        pts.append(point(1, [], [m2], 100.0, "tadpole.massive" if m2 else "tadpole.scaleless"))
    pts.append(point(1, [], [29929.0], 1.0, "tadpole.massive"))

    pts.append(point(2, [0], [0, 0], 100.0, "bubble.scaleless"))
    for sign in (-1, 1):
        for _ in range(3):
            pts.append(point(2, [sign * size()], [0, 0], rng.choice(SCALES), "bubble.massless"))
    for masses in ((0, 25), (25, 0), (25, 25), (25, 81), (81, 25)):
        pts.append(point(2, [0], masses, 100.0, "bubble.lightlike"))
    for masses in ((0, 25), (25, 0)):
        for p2 in (-1e4, -7.5, 1e-3, 12.0, 24.99, 25.0, 25.01, 60.0, 1e4):
            pts.append(point(2, [p2], masses, 100.0, "bubble.one-mass"))
    for p2 in (-1e4, -7.5, 1e-3, 60.0, 99.99, 100.0, 100.01, 140.0, 1e4):
        pts.append(point(2, [p2], (25, 25), 100.0, "bubble.equal-mass"))
    for p2 in (-1e4, -7.5, 1e-3, 3.0, 16.0, 25.0, 81.0, 195.0, 196.0, 197.0, 1e4):
        pts.append(point(2, [p2], (25, 81), 2500.0, "bubble.two-mass"))
    pts.append(point(2, [81.0], (81, 25), 2500.0, "bubble.two-mass"))

    pts.append(point(3, [0, 0, 0], [0] * 3, 100.0, "triangle.0m"))
    for off in ((1, 0, 0), (0, 1, 0), (0, 0, 1)):
        for sign in (-1, 1):
            for _ in range(2):
                pts.append(
                    point(
                        3,
                        [sign * size() if o else 0 for o in off],
                        [0] * 3,
                        rng.choice(SCALES),
                        "triangle.1m",
                    )
                )
    for off in ((1, 1, 0), (0, 1, 1), (1, 0, 1)):
        for sg in product((-1, 1), repeat=2):
            for _ in range(2):
                it = iter(sg)
                pts.append(
                    point(
                        3,
                        [next(it) * size() if o else 0 for o in off],
                        [0] * 3,
                        rng.choice(SCALES),
                        "triangle.2m",
                    )
                )
    for sg in product((-1, 1), repeat=3):
        for want in (True, True, False):
            for _ in range(400):
                inv = [s * size() for s in sg]
                if real_kinematics(3, inv) == want:
                    break
            pts.append(point(3, inv, [0] * 3, rng.choice(SCALES), "triangle.3m"))
    for inv in ([0, -40, -40], [0, 40, 40], [-40, 0, -40]):
        pts.append(point(3, inv, [0] * 3, 100.0, "triangle.2m", special="equal virtualities"))
    for inv in ([0, -40, -40.0001], [40.0001, 40, 0]):
        pts.append(
            point(3, inv, [0] * 3, 100.0, "triangle.2m", special="nearly equal virtualities")
        )

    for name, legs in BOX_LEGS.items():
        for sg in product((-1, 1), repeat=2 + sum(legs)):
            for want in (True, True, False) if name != "4m" else (True,):
                for _ in range(400):
                    it = iter(sg)
                    s = [next(it) * size(0.5) for _ in range(2)]
                    p = [next(it) * size(0.5) if leg else 0.0 for leg in legs]
                    inv = p + s
                    if real_kinematics(4, inv) == want:
                        break
                # Any rotation or reflection of the legs is the same integral, and
                # a caller need not know a canonical one.
                turn = rng.randrange(4)
                p = p[turn:] + p[:turn]
                s = s[turn % 2 :] + s[: turn % 2]
                if rng.randrange(2):
                    p = p[::-1]
                pts.append(point(4, p + s, [0] * 4, rng.choice(SCALES), f"box.{name}"))
    for inv, name, why in (
        ([0, -12, 0, -20, -15, -16], "2m-easy", "s t = p1^2 p3^2, spacelike"),
        ([0, 12, 0, -20, 15, -16], "2m-easy", "s t = p1^2 p3^2, mixed signs"),
        ([0, -12, 0, -20, -15, -16.0001], "2m-easy", "s t close to p1^2 p3^2"),
        ([0, 12, -7, -20, 15, -16], "3m", "s t = product of the opposite virtualities"),
        ([0, 0, 0, 50, 50, -30], "1m", "s equal to the virtuality"),
        ([0, 0, 0, 0, 1e4, -1e-3], "0m", "|t| << s"),
        ([0, 0, 0, 1e-3, 1e4, -300], "1m", "virtuality << s"),
    ):
        pts.append(point(4, inv, [0] * 4, 100.0, f"box.{name}", special=why))

    # Massive internal lines.
    for inv, m2 in (
        ([0, 0, 60], [25] * 3),
        ([0, 0, 160], [25] * 3),
        ([0, 0, -160], [25] * 3),
        ([0, 40, 160], [25] * 3),
        ([-10, -20, -35], [25, 9, 4]),
        ([50, 70, 200], [25, 9, 4]),
        ([0, 0, 90], [0, 0, 25]),
        ([0, 0, 90], [25, 0, 0]),
        ([0, 0, -90], [0, 25, 0]),
        ([0, 40, 90], [0, 0, 25]),
        ([0, 25, -90], [0, 0, 25]),
        ([25, 160, 25], [0, 25, 25]),
        ([25, -160, 25], [0, 25, 25]),
        ([25, 300, 81], [0, 25, 81]),
    ):
        pts.append(point(3, inv, m2, 100.0, "triangle.massive"))
    for inv, m2 in (
        ([0, 0, 0, 0, 160, -70], [25] * 4),
        ([0, 0, 0, 0, 60, -20], [25] * 4),
        ([0, 0, 0, 0, -30, -20], [25] * 4),
        ([0, 0, 0, 80, 300, -70], [25] * 4),
        ([-10, -20, -35, -15, -50, -45], [25, 9, 4, 16]),
        ([0, 0, 25, 25, 300, -80], [0, 0, 0, 25]),
        ([0, 25, 0, 25, 300, -80], [0, 0, 25, 25]),
        ([25, 25, 25, 25, 300, -80], [0, 25, 0, 25]),
        ([0, 81, 0, 0, 300, -80], [0, 0, 25, 25]),
    ):
        pts.append(point(4, inv, m2, 100.0, "box.massive"))
    pts += massive_points()
    for p in pts:
        if p["n"] > 1:
            p["extra"]["real_kinematics"] = real_kinematics(p["n"], p["inv"])
    return pts


def massive_points():
    """Triangles and boxes with every propagator massive, at the kinematics of
    the processes that need them and beside the formulae's removable
    singularities. Invariants are rounded to ten figures, so that the list does
    not depend on the platform's libm; the momenta they come from are real."""
    rng = random.Random(20270101)
    figures = lambda x: float(f"{x:.10g}")
    mt, mb, mz, mh = 173.2, 4.7, 91.1876, 125.0
    pts = []

    def add(inv, m2, config, **extra):
        n = {3: 3, 6: 4}[len(inv)]
        m2 = m2 if isinstance(m2, list) else [m2] * n
        pts.append(point(n, map(figures, inv), m2, 100.0, config, **extra))

    def leg_first(x, *rest):
        """The three legs in a random order: a caller need not know a canonical one."""
        legs = [x, *rest]
        rng.shuffle(legs)
        return legs

    def one_leg_boxes(s, t, off_shell, m2, config):
        u = off_shell - s - t
        for a, b in ((s, t), (s, u), (t, u)):
            legs = [0.0, 0.0, 0.0, off_shell]
            turn = rng.randrange(4)
            add(legs[turn:] + legs[:turn] + [a, b], m2, config)

    # g g -> h g, from the threshold s = mh^2 to 5 TeV, central and forward. The
    # triangles are its boxes' with one propagator removed.
    for rs in (125.5, 150.0, 250.0, 340.0, 352.0, 500.0, 1000.0, 2000.0, 5000.0):
        s = rs * rs
        add(leg_first(0.0, 0.0, s), mt * mt, "massive.hg.triangle")
        add(leg_first(0.0, mh * mh, s), mt * mt, "massive.hg.triangle")
        for c in (0.0, -0.8, 0.998, -0.999998):
            t = -(s - mh * mh) * (1 - c) / 2
            one_leg_boxes(s, t, mh * mh, mt * mt, "massive.hg.box")
            add(leg_first(0.0, 0.0, t), mt * mt, "massive.hg.triangle")
            add(leg_first(0.0, mh * mh, t), mt * mt, "massive.hg.triangle")
    add(leg_first(0.0, 0.0, mh * mh), mt * mt, "massive.hg.triangle")
    add([0.0, 0.0, 0.0], mt * mt, "massive.hg.triangle")

    # A Z and a gluon through a loop of top or bottom quarks.
    for mq, name in ((mt, "t"), (mb, "b")):
        for rs in (92.0, 200.0, 1000.0, 5000.0):
            s = rs * rs
            add(leg_first(0.0, mz * mz, s), mq * mq, f"massive.zg.{name}.triangle")
            for c in (0.3, 0.999):
                t = -(s - mz * mz) * (1 - c) / 2
                one_leg_boxes(s, t, mz * mz, mq * mq, f"massive.zg.{name}.box")
                add(leg_first(0.0, mz * mz, t), mq * mq, f"massive.zg.{name}.triangle")

    # What a loop with five legs, four gluons and a Z or a Higgs boson, reduces
    # to: every set of four and of three of its propagators.
    for off_shell, mq, name in ((mh, mt, "h.t"), (mz, mt, "z.t"), (mz, mb, "z.b")):
        for rs in (200.0, 600.0, 2500.0):
            offsets, legs = five_legs(rng, rs, off_shell)
            separation = lambda i, j: (
                legs[i] if j == i + 1 else legs[4] if (i, j) == (0, 4) else square(offsets, i, j)
            )
            for kept in combinations(range(5), 4):
                add(
                    [separation(kept[i], kept[j]) for i, j in PAIRS],
                    mq * mq,
                    f"massive.five.{name}.box",
                )
            for kept in combinations(range(5), 3):
                add(
                    [separation(kept[i], kept[j]) for i, j in ((0, 1), (1, 2), (0, 2))],
                    mq * mq,
                    f"massive.five.{name}.triangle",
                )

    # Both sides of a threshold, and on it.
    for gap in (-1e-2, -1e-6, 0.0, 1e-6, 1e-2):
        s = 100.0 * (1 + gap)
        add([0.0, 0.0, s], 25.0, "massive.threshold.triangle")
        add([0.0, 40.0, s], 25.0, "massive.threshold.triangle")
        add([-20.0, 40.0, s], 25.0, "massive.threshold.triangle")
        add([0.0, 0.0, 0.0, 40.0, s, -30.0], 25.0, "massive.threshold.box")
        add([0.0, -15.0, 0.0, 40.0, s, -30.0], 25.0, "massive.threshold.box")
    # Equal or nearly equal legs, where the three-point formula is 0/0.
    for b in (40.0, 40.0001, 160.0, 160.0001, -40.0, -40.0001):
        add([0.0, {4: 40.0, 1: 160.0}[int(str(abs(b))[0])] * (1 if b > 0 else -1), b], 25.0,
            "massive.degenerate.triangle")
    # Towards a forward box, and towards a heavy quark.
    for t in (-1.0, -1e-3, -1e-6, 0.0):
        add([0.0, 0.0, 0.0, 40.0, 160.0, t], 25.0, "massive.degenerate.box")
    for m2 in (1e3, 1e5):
        add([0.0, 0.0, 0.0, 40.0, 160.0, -70.0], m2, "massive.degenerate.box")
        add([-20.0, 40.0, 160.0], m2, "massive.degenerate.triangle")

    # Four and three different masses, every sign of the invariants.
    def size(lo, hi):
        return figures(10 ** rng.uniform(lo, hi))

    for sg in product((-1, 1), repeat=6):
        if sum(x > 0 for x in sg) in (2, 3, 4) and rng.random() < 0.6:
            inv = [x * size(0, 3) for x in sg]
            add(inv, [size(0, 2.5) for _ in range(4)], "massive.unequal.box")
    for sg in product((-1, 0, 1), repeat=3):
        for _ in range(400):
            inv = [x * size(0, 3) for x in sg]
            if sum(x != 0 for x in inv) > 1 and real_kinematics(3, inv):
                add(inv, [size(0, 2.5) for _ in range(3)], "massive.unequal.triangle")
                break
    return pts


def five_legs(rng, rs, off_shell):
    """Offset momenta of five legs, in a random order, of a massless pair that
    goes to two massless particles and one of mass `off_shell`; and the legs'
    squares."""
    while True:
        directions = []
        for _ in range(2):
            c, f = rng.uniform(-0.95, 0.95), rng.uniform(0, 2 * math.pi)
            d = math.sqrt(1 - c * c)
            directions.append((d * math.cos(f), d * math.sin(f), c))
        e1 = rng.uniform(0.1, 0.9) * (rs * rs - off_shell**2) / (2 * rs)
        cosine = sum(x * y for x, y in zip(*directions))
        e2 = (rs * rs - off_shell**2 - 2 * rs * e1) / (2 * (rs - e1 * (1 - cosine)))
        if e2 > 0.05 * rs / 2:
            break
    k1 = (e1, *(e1 * x for x in directions[0]))
    k2 = (e2, *(e2 * x for x in directions[1]))
    last = (rs - e1 - e2, *(-x - y for x, y in zip(k1[1:], k2[1:])))
    incoming = [(-rs / 2, 0.0, 0.0, z * rs / 2) for z in (-1, 1)]
    legs = [(p, 0.0) for p in [*incoming, k1, k2]] + [(last, off_shell**2)]
    rng.shuffle(legs)
    offsets = [(0.0,) * 4]
    for p, _ in legs[:-1]:
        offsets.append(tuple(x + y for x, y in zip(offsets[-1], p)))
    return offsets, [m2 for _, m2 in legs]


def square(offsets, i, j):
    e, x, y, z = (a - b for a, b in zip(offsets[i], offsets[j]))
    return e * e - x * x - y * y - z * z


def minkowski(a, b):
    a, b = [Fraction(x) for x in a], [Fraction(x) for x in b]
    return a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3]


def invariants(mom):
    """The invariants of the offset momenta; exact, and exactly representable."""
    p = [(0.0,) * 4] + [tuple(float(x) for x in v) for v in mom]
    pairs = {
        2: [(1, 0)],
        3: [(1, 0), (2, 1), (2, 0)],
        4: [(1, 0), (2, 1), (3, 2), (3, 0), (2, 0), (3, 1)],
    }[len(p)]
    out = []
    for i, j in pairs:
        d = [Fraction(x) - Fraction(y) for x, y in zip(p[i], p[j])]
        v = minkowski(d, d)
        if Fraction(float(v)) != v:
            raise ValueError(f"invariant {v} is not a double")
        out.append(float(v))
    return out


def gram_ratio(mom):
    """|det(2 p_i.p_j)| over the product of its rows' largest entries; for one
    momentum, where that is always 1, |p^2| over the sum of its components' squares."""
    z = [[2 * minkowski(a, b) for b in mom] for a in mom]
    m = [[float(x) for x in row] for row in z]
    scale = math.prod(max(abs(x) for x in row) for row in m)
    if len(z) == 1:
        return scale / 2 / sum(float(x) ** 2 for x in mom[0])
    if len(z) == 2:
        det = z[0][0] * z[1][1] - z[0][1] * z[1][0]
    else:
        det = sum(
            z[0][i]
            * (z[1][(i + 1) % 3] * z[2][(i + 2) % 3] - z[1][(i + 2) % 3] * z[2][(i + 1) % 3])
            for i in range(3)
        )
    return abs(float(det)) / scale


def tensor_points():
    rng = random.Random(1604067921)
    light = [
        (e, x, y, z)
        for x in range(-24, 25)
        for y in range(-24, 25)
        for z in range(-24, 25)
        for e in (-math.isqrt(x * x + y * y + z * z), math.isqrt(x * x + y * y + z * z))
        if e and e * e == x * x + y * y + z * z and x * y * z
    ]
    light.sort()

    def leg(off_shell):
        if not off_shell:
            return rng.choice(light)
        while True:
            v = (rng.randint(-30, 30),) + tuple(rng.randint(-14, 14) for _ in range(3))
            if minkowski(v, v) != 0:
                return v

    add = lambda a, b: tuple(x + y for x, y in zip(a, b))
    square = lambda a: a[0] ** 2 - a[1] ** 2 - a[2] ** 2 - a[3] ** 2

    def legs(pattern):
        """External momenta with the given legs off shell, summing to zero."""
        n = len(pattern)
        while True:
            k = [leg(o) for o in pattern[: n - 1]]
            total = tuple(-sum(c) for c in zip(*k))
            if n == 4 and not any(pattern):
                p = add(k[0], k[1])
                hits = [v for v in light if square(add(p, v)) == 0 and any(add(p, v))]
                if not hits:
                    continue
                k[2] = rng.choice(hits)
                total = tuple(-sum(c) for c in zip(*k))
            if (square(total) != 0) == bool(pattern[-1]):
                return k + [total]

    def offsets(k):
        out, p = [], (0,) * 4
        for v in k[:-1]:
            p = add(p, v)
            out.append(p)
        return out

    pts = []

    def channel_points(n, pattern, channels, config, masses=None, components=()):
        """One point for each requested sign pattern of the invariants (None for
        any), with a Gram determinant far from zero."""
        for i, want in enumerate(channels):
            while True:
                turn = rng.randrange(n)
                pat = pattern[turn:] + pattern[:turn]
                mom = offsets(legs(pat))
                inv = invariants(mom)
                invariant_signs = signs(inv[-2:] if n == 4 else [x for x in inv if x])
                if want is not None and invariant_signs != want:
                    continue
                if all(inv[-2:]) and gram_ratio(mom) > 0.03 and max(map(abs, inv)) < 6000:
                    break
                if n == 3 and gram_ratio(mom) > 0.03:
                    break
            pts.append(
                point(
                    n,
                    inv,
                    masses or [0] * n,
                    rng.choice(SCALES),
                    config,
                    rank=n,
                    mom=mom,
                    components=i in components,
                )
            )

    # Two propagators.
    for mom, m2, mu2, config, comp in (
        ((7, 3, -2, 4), (0, 0), 100, "bubble.massless", True),
        ((2, 3, -5, 4), (0, 0), 100, "bubble.massless", False),
        ((3, 2, 1, 2), (0, 0), 100, "bubble.scaleless", False),
        ((3, 2, 1, 2), (25, 25), 100, "bubble.lightlike", False),
        ((3, 2, 1, 2), (25, 81), 100, "bubble.lightlike", False),
        ((9, 3, -2, 4), (0, 25), 100, "bubble.one-mass", False),
        ((9, 3, -2, 4), (25, 0), 100, "bubble.one-mass", False),
        ((2, 3, -5, 4), (0, 25), 100, "bubble.one-mass", False),
        ((6, 3, 0, 1), (25, 25), 100, "bubble.equal-mass", False),
        ((13, 3, 0, 1), (25, 25), 2500, "bubble.equal-mass", False),
        ((17, 3, 0, 1), (25, 81), 2500, "bubble.two-mass", True),
        ((2, 3, -5, 4), (81, 25), 2500, "bubble.two-mass", False),
    ):
        pts.append(point(2, invariants([mom]), m2, mu2, config, rank=2, mom=[mom], components=comp))

    # Three propagators.
    channel_points(3, (0, 0, 1), ["+", "+", "-", "-"], "triangle.1m")
    channel_points(3, (0, 1, 1), ["++", "+-", "-+", "--"], "triangle.2m", components=(1,))
    channel_points(3, (1, 1, 1), ["+++", "---", "+-+", "--+", "-+-"], "triangle.3m")
    channel_points(3, (1, 1, 1), ["+++", "---", "+-+"], "triangle.massive", [25, 9, 4], (0,))
    channel_points(3, (0, 0, 1), ["+", "-"], "triangle.massive", [25] * 3)
    channel_points(3, (0, 1, 1), [None], "triangle.massive", [0, 0, 25])

    # Four propagators; the channels are the signs of (p20, p31).
    channel_points(4, (0, 0, 0, 0), ["+-", "-+", "--", "+-"], "box.0m", components=(0,))
    channel_points(4, (0, 0, 0, 1), ["+-", "-+", "--", "++"], "box.1m", components=(1,))
    channel_points(4, (0, 1, 0, 1), ["+-", "-+", "--"], "box.2m-easy")
    channel_points(4, (0, 0, 1, 1), ["+-", "-+", "--"], "box.2m-hard")
    channel_points(4, (0, 1, 1, 1), ["+-", "-+", "--"], "box.3m")
    channel_points(4, (1, 1, 1, 1), ["+-", "--"], "box.4m")
    channel_points(4, (0, 0, 0, 0), ["+-", "--"], "box.massive", [25] * 4)
    channel_points(4, (0, 0, 0, 1), ["+-", "-+"], "box.massive", [25] * 4)
    channel_points(4, (1, 1, 1, 1), ["+-", "--"], "box.massive", [25, 9, 4, 16], (0,))
    channel_points(4, (0, 1, 1, 1), ["+-"], "box.massive", [0, 0, 25, 25])

    # Approaches to a vanishing Gram determinant. Every momentum component and
    # invariant is a dyadic rational that a double holds exactly.
    for m2 in ((0, 0), (4, 1)):
        for k in (1, 3, 5, 7, 9, 11):
            mom = [(5.0, 3.0, 4.0, 2.0**-k)]
            pts.append(point(2, invariants(mom), m2, 10, "gram.bubble", rank=2, mom=mom, step=k))
    for m2 in ((0, 0, 0), (9, 4, 1)):
        for k in (1, 3, 5, 7, 9, 11):
            mom = [(4.0, 0.0, 0.0, 0.0), (6.0, 2.0**-k, 0.0, 0.0)]
            pts.append(point(3, invariants(mom), m2, 10, "gram.triangle", rank=3, mom=mom, step=k))
    for m2 in ((0, 0, 0, 0), (16, 9, 4, 1)):
        for k in (1, 2, 3, 4, 5, 6, 7, 9, 11):
            # k1 k2 -> q3 q4 massless, q3 at angle ~2 tau from k1, so that
            # u = (k1 - q3)^2 -> 0 and the Gram determinant ~ s t u.
            tau = 2.0**-k
            b = 4 - 4 * tau**2
            mom = [
                (4.0, 0.0, 0.0, 4.0),
                (4 + b, 0.0, 0.0, 4 - b),
                (4 + b - b * (1 + tau**2), -2 * tau * b, 0.0, 4 - b - b * (1 - tau**2)),
            ]
            pts.append(point(4, invariants(mom), m2, 10, "gram.box", rank=4, mom=mom, step=k))
    for p in pts:
        p["extra"]["gram_ratio"] = gram_ratio(p["mom"])
    return pts


# -------------------------------------------------------------- evaluation


def index_keys(n, rank):
    """The coefficients' index strings in the order of COLLIER's
    one-dimensional arrays: rank by rank, `00` pairs first. "" is rank 0."""
    out = []

    def extend(pre, left):
        if left == 0:
            out.append(pre)
            return
        last = int(pre[-1]) if pre else 0
        if last == 0 and left >= 2:
            extend(pre + "00", left - 2)
        for i in range(max(last, 1), n):
            extend(pre + str(i), left - 1)

    for p in range(rank + 1):
        extend("", p)
    return out


def component_keys(rank):
    out = [""]
    level = [""]
    for _ in range(rank):
        level = [k + str(m) for k in level for m in range(int(k[-1]) if k else 0, 4)]
        out += level
    return out


def pairs(fields):
    v = [float(x) for x in fields]
    return [complex(v[i], v[i + 1]) for i in range(0, len(v), 2)]


def to_module(values, step):
    """COLLIER's T(0,0), T(L,0), T(0,L) to the module's Laurent coefficients.

    COLLIER returns, with c = Gamma(1+eps) (4 pi)^eps absorbed in the Deltas,
      T = T_fin + a2 D2 + a1 D1 + a_UV D_UV,  D2 = c/eps^2, D1 = D_UV = c/eps,
    linear in the Deltas. In units of r_Gamma instead, Gamma(1+eps)/r_Gamma =
    1 + eps^2 pi^2/6 + O(eps^3), so D2 = 1/eps^2 + pi^2/6 and D1 = D_UV = 1/eps.
    """
    base, single, double = values[:3]
    c2 = (double - base) / step
    c1 = (single - base) / step
    return (c2, c1, base + PI2_6 * c2)


def evaluate(evaluator, pts):
    lines = []
    for p in pts:
        inv = [0.0] * 6
        for slot, x in zip(SLOTS[p["n"]], p["inv"]):
            inv[slot] = x
        m2 = p["m2"] + [0.0] * (4 - len(p["m2"]))
        fields = [p["n"], p["rank"], p["mu2"], *inv, *m2, int(p["components"])]
        if p["components"]:
            for v in p["mom"] + [(0.0,) * 4] * (4 - p["n"]):
                fields += [float(x) for x in v]
        lines.append(" ".join(repr(f) for f in fields))
    run = subprocess.run(
        [evaluator], input="\n".join(lines) + "\n", text=True, capture_output=True, check=True
    )
    step, results = None, []
    for line in run.stdout.splitlines():
        f = line.split()
        if not f:
            continue
        if f[0] == "STEP":
            step = float(f[1])
        elif f[0] == "POINT":
            results.append(
                dict(T={1: [], 2: []}, X={1: [], 2: []}, uv={1: [], 2: []}, E={}, F={}, V={}, N={})
            )
        elif not results:
            continue
        elif f[0] == "T":
            v = pairs(f[3:])
            results[-1]["T"][int(f[1])].append(to_module(v, step))
            results[-1]["uv"][int(f[1])].append(v[3])
        elif f[0] == "X":
            results[-1]["X"][int(f[1])].append(to_module(pairs(f[3:]), step))
        elif f[0] == "E":
            results[-1]["E"][int(f[1])] = [float(x) for x in f[2:]]
        elif f[0] == "F":
            results[-1]["F"][int(f[1])] = (int(f[2]), int(f[3]))
        elif f[0] in ("O", "K"):
            results[-1][f[0]] = tuple(pairs(f[1:]))
        elif f[0] in ("V", "N"):
            n0, *k = map(int, f[1:5])
            key = "00" * n0 + "".join(str(i + 1) * c for i, c in enumerate(k))
            results[-1][f[0]][key] = tuple(pairs(f[5:]))
    if len(results) != len(pts):
        raise RuntimeError(f"{len(results)} results for {len(pts)} points")
    return results


def distance(a, b):
    """Largest difference of the three Laurent coefficients relative to the
    largest of them."""
    scale = max(abs(x) for x in b)
    diff = max(abs(x - y) for x, y in zip(a, b))
    if not math.isfinite(diff):
        return math.inf
    return diff / scale if scale else (math.inf if diff else 0.0)


def laurent(c):
    return {k: [x.real + 0.0, x.imag + 0.0] for k, x in zip(("eps-2", "eps-1", "eps0"), c)}


def digits(x):
    return float(f"{x:.2g}") if math.isfinite(x) else None


def usable(res, branch):
    """Finite and without an error flag. The flag alone matters: DD returns
    finite wrong numbers, flagged -10, for some boxes with a pinched triangle
    whose Kallen function is negative."""
    return res["F"][branch][0] == 0 and all(
        math.isfinite(abs(x)) for c in res["T"][branch] for x in c
    )


def scaleless(p):
    return not any(p["inv"]) and not any(p["m2"])


def common(p):
    massless = not any(p["m2"])
    if p["n"] <= 2:
        core = True
    elif massless:
        core = p["config"] != "box.4m"
    else:
        core = all(p["m2"]) and (p["n"] == 4 or real_kinematics(3, p["inv"]))
    e = {
        "kind": f"{LETTER[p['n']]}{'0' if not p['rank'] else ''}",
        "config": p["config"],
        "scope": "core" if core else "extended",
        "mu2": p["mu2"],
        "invariants": p["inv"],
        "masses2": p["m2"],
    }
    e.update(p["extra"])
    return e


def reordered(p, node):
    """The same integral with its propagators in the order `node`."""
    pairs = PAIRS if p["n"] == 4 else [(0, 1), (1, 2), (0, 2)]
    at = lambda a, b: p["inv"][pairs.index((min(a, b), max(a, b)))]
    return dict(
        p,
        inv=[at(node[i], node[j]) for i, j in pairs],
        m2=[p["m2"][i] for i in node],
    )


def confirm_massive(evaluator, pts, results):
    """Replaces OneLOop's value of a massive integral by that of the first
    ordering of its propagators that COLLIER's value confirms.

    OneLOop 3.7.2 returns a wrong finite part, with no precision lost, for some
    orderings of some boxes with four masses and of triangles with a light-like
    leg and two equal ones. Every such integral has orderings at which it agrees
    with COLLIER."""
    wrong = lambda p, r: distance(r["O"], r["T"][1][0]) > CONFIRMS
    for n in (3, 4):
        todo = [
            (p, r)
            for p, r in zip(pts, results)
            if p["n"] == n and p["config"].startswith("massive.") and usable(r, 1) and wrong(p, r)
        ]
        if not todo:
            continue
        nodes = list(permutations(range(n)))
        again = evaluate(evaluator, [reordered(p, node) for p, _ in todo for node in nodes])
        for i, (p, r) in enumerate(todo):
            orders = list(zip(nodes, again[i * len(nodes) : (i + 1) * len(nodes)]))
            right = [(o, x["O"]) for o, x in orders if distance(x["O"], r["T"][1][0]) < CONFIRMS]
            if right:
                p["extra"]["oneloop_ordering"], r["O"] = list(right[0][0]), right[0][1]
                p["extra"]["oneloop_orderings_wrong"] = len(nodes) - len(right)


def scalar_entry(p, res):
    e = common(p)
    if p["n"] == 4:
        e["channel"] = f"legs {signs(p['inv'][:4])} p20,p31 {signs(p['inv'][4:])}"
    good = [b for b in (1, 2) if usable(res, b)]
    if scaleless(p):
        value, e["source"] = (0j, 0j, 0j), "zero by the module's convention"
    elif not good:
        # Both branches fail with an error flag, and OneLOop does not.
        value, e["source"] = res["O"], "OneLOop"
    else:
        # COLI is COLLIER's default; both branches are measured below.
        b = good[0]
        value, e["source"] = res["T"][b][0], {1: "COLI", 2: "DD"}[b]
    e["value"] = laurent(value)
    e["coli_dd_rel"] = digits(distance(res["T"][2][0], res["T"][1][0])) if len(good) == 2 else None
    # A value taken from OneLOop has no OneLOop comparison, only the closed form's.
    e["oneloop_rel"] = None if e["source"] == "OneLOop" else digits(distance(value, res["O"]))
    if p["config"].startswith("massive."):
        e["quad"] = [res["O"][2].real, res["O"][2].imag]
        if not good:
            e["coli_flagged_rel"] = digits(distance(res["T"][1][0], res["O"]))
    if "K" in res:
        e["closed_form_rel"] = digits(distance(value, res["K"]))
    return e


def by_rank(keys, rank, f):
    out = [0.0] * (rank + 1)
    for i, k in enumerate(keys):
        out[len(k)] = max(out[len(k)], f(i, k))
    return out


def tensor_entry(p, res):
    e = common(p)
    n, rank = p["n"], p["rank"]
    e["rank"] = rank
    e["momenta"] = [[float(x) for x in v] for v in p["mom"]]
    keys = index_keys(n, rank)
    name = lambda k: k or "0"
    if scaleless(p):
        # COLLIER's branches agree on zero only for the two-point function.
        value = [(0j, 0j, 0j)] * len(keys)
        e["source"] = "zero by the module's convention"
        branch = None
    else:
        good = [b for b in (1, 2) if usable(res, b)]
        ranked = lambda f: [digits(x) for x in by_rank(keys, rank, f)]
        quad_err = ranked(lambda i, k: QUAD_NUDGE * distance(res["N"][k], res["V"][k]))
        against_quad = {
            b: [
                x if err < QUAD_RESOLVES else None
                for x, err in zip(
                    ranked(lambda i, k: distance(res["T"][b][i], res["V"][k])), quad_err
                )
            ]
            for b in good
        }
        # COLLIER's own estimates do not rank the branches: COLI's can be small
        # beside a much larger error. The measured difference does.
        worst = lambda b: max(x for x in against_quad[b] if x is not None)
        branch = min(good, key=lambda b: (worst(b), b))
        value = res["T"][branch]
        e["source"] = {1: "COLI", 2: "DD"}[branch]
        e["quad_rel"] = against_quad[branch]
        e["quad_err"] = quad_err
        e["collier_abs_err"] = [digits(x) for x in res["E"][branch]]
        other = 3 - branch
        if other in good:
            e["other_branch"] = {
                "quad_rel": against_quad[other],
                "collier_abs_err": [digits(x) for x in res["E"][other]],
            }
            e["coli_dd_rel"] = ranked(lambda i, k: distance(res["T"][other][i], value[i]))
    e["coefficients"] = {name(k): laurent(c) for k, c in zip(keys, value)}
    if p["components"]:
        names = component_keys(rank)
        e["components"] = {k: laurent(c) for k, c in zip(names, res["X"][branch]) if k}
        assembled = assemble(p, dict(zip(keys, value)))
        worst = [0.0] * (rank + 1)
        for q in range(1, rank + 1):
            at = [i for i, k in enumerate(names) if len(k) == q]
            scale = max(abs(x) for i in at for x in res["X"][branch][i])
            worst[q] = (
                max(
                    abs(x - y) for i in at for x, y in zip(res["X"][branch][i], assembled[names[i]])
                )
                / scale
            )
        e["assembly_rel"] = [digits(x) for x in worst[1:]]
    return e


def assemble(p, coeff):
    """T^{mu1...muP} from the coefficients by the decomposition the tables'
    header states, written as an explicit sum over the ways to pair indices."""
    mom = [(0.0,) * 4] + [tuple(map(float, v)) for v in p["mom"]]
    metric = (1.0, -1.0, -1.0, -1.0)

    def terms(slots):
        """All (metric pairs, remaining slots)."""
        yield [], slots
        for i in range(len(slots)):
            for j in range(i + 1, len(slots)):
                rest = slots[i + 1 : j] + slots[j + 1 :]
                for g, left in terms(rest):
                    yield [(slots[i], slots[j])] + g, slots[:i] + left

    out = {}
    for key in component_keys(p["rank"]):
        mu = [int(c) for c in key]
        total = [0j, 0j, 0j]
        for g, left in terms(list(range(len(mu)))):
            weight = 1.0
            for i, j in g:
                weight *= metric[mu[i]] if mu[i] == mu[j] else 0.0
            if weight == 0.0:
                continue
            for idx in product(range(1, p["n"]), repeat=len(left)):
                w = weight
                for slot, i in zip(left, idx):
                    w *= mom[i][mu[slot]]
                c = coeff["00" * len(g) + "".join(map(str, sorted(idx)))]
                total = [t + w * x for t, x in zip(total, c)]
        out[key] = total
    return out


# ------------------------------------------------------------------ output

CONVENTION = {
    "integral": "T^N_{mu1..muP} = mu^(2 eps) / (i pi^(D/2) r_Gamma) * Int d^D q q_mu1..q_muP / (D_0 .. D_{N-1})",
    "propagators": "D_0 = q^2 - m0^2 + i0, D_k = (q + p_k)^2 - m_k^2 + i0; p_k are offset momenta, not legs",
    "r_gamma": "Gamma(1-eps)^2 Gamma(1+eps) / Gamma(1-2 eps), D = 4 - 2 eps",
    "metric": "(+,-,-,-), momenta [E, px, py, pz]",
    "laurent": "value = {eps-2, eps-1, eps0}: [re, im] of the coefficients of eps^-2, eps^-1, eps^0",
    "poles": "ultraviolet and infrared poles are added in one eps; the scales are equal, mu_UV^2 = mu_IR^2 = mu2",
    "scaleless": "zero, all three coefficients: A0(0), B0(0;0,0) and the triangle with no scale. COLLIER returns D_UV - D_IR1 for B0(0;0,0), zero once both are the one 1/eps, and refuses the triangle (error flags -6 and -10)",
    "invariants": "p_jk = (p_j - p_k)^2, p_0 = 0; B: [p10]; C: [p10, p21, p20]; D: [p10, p21, p32, p30, p20, p31]",
    "masses2": "[m0^2, .., m_{N-1}^2]",
    "zeros": "an invariant or a mass written 0.0 is exactly zero; every number is the double the libraries were given",
}
CONVERSION = {
    "collier": "COLLIER factors c(eps) = Gamma(1+eps) (4 pi)^eps and returns T = T_fin + a2 D_IR2 + a1 D_IR1 + a_UV D_UV",
    "eps-2": "(T(D_IR2 = L) - T(0)) / L",
    "eps-1": "(T(D_UV = D_IR1 = L) - T(0)) / L",
    "eps0": "T(0) + pi^2/6 * eps-2, since Gamma(1+eps)/r_Gamma = 1 + eps^2 pi^2/6 + O(eps^3)",
    "L": "16",
    "rounding": "a coefficient that vanishes analytically may be a rounding remainder, below 1e-13 of the entry's largest",
}
LIBRARIES = {
    "collier": "1.2.10 (arXiv:1604.06792); Init_cll(4, 4, ''), SetReqAcc_cll(1d-15), no cache; COLI (mode 1) and DD (mode 2) run separately",
    "oneloop": "3.7.2 (arXiv:1007.4716), quadruple precision, olo_onshell(0)",
}


def header(title, fields, pts):
    counts = defaultdict(int)
    for p in pts:
        counts[p["config"]] += 1
    return {
        "title": title,
        "generator": "validation/oneloop/gen_collier_reference.sh",
        "convention": CONVENTION,
        "conversion": CONVERSION,
        "libraries": LIBRARIES,
        "fields": fields,
        "counts": dict(counts),
    }


SCALAR_FIELDS = {
    "config": "integral family; legs are counted by their non-zero virtualities, whatever their position",
    "scope": "core: tadpoles, bubbles, triangles and boxes with massless internal lines and at most three off-shell legs, and those with every internal line massive (triangles: with real momenta); extended: the rest",
    "real_kinematics": "whether real Minkowski momenta have these invariants; if not, the point is the i0 continuation only",
    "special": "a removable singularity of the closed form (closed_form_rel is then against its two-sided limit), or a strong hierarchy",
    "source": "COLLIER's branch the value is from; OneLOop where both branches fail with an error flag",
    "quad": "the finite part from OneLOop in quadruple precision, for the massive.* points; it is the closer oracle, since COLLIER loses digits in forward boxes",
    "oneloop_ordering": "the order of the propagators OneLOop's value is from, where its value for the order of the entry is wrong; oneloop_orderings_wrong of the 24 (box) or 6 (triangle) orders disagree with COLLIER, the rest agree",
    "coli_flagged_rel": "where both branches fail with an error flag, the difference of COLI's flagged number from OneLOop",
    "coli_dd_rel": "null where DD fails with an error flag (triangles whose Kallen function is negative, and some boxes with such a pinched triangle)",
    "coli_dd_rel, oneloop_rel, closed_form_rel": "largest difference of the three Laurent coefficients from DD (or COLI), from OneLOop, and from the closed form of arXiv:0712.1851, relative to the largest coefficient",
}
TENSOR_FIELDS = {
    "coefficients": "keyed by the index string of T^N_{i1..iP}, sorted, metric pairs first: '0' is the scalar integral T_0, '00' multiplies g^{mu nu}, '0012' multiplies {g p p}_{12}",
    "decomposition": "T^{mu1..muP} = sum_n sum_{i's = 1..N-1} {g..g(n) p..p}^{mu1..muP}_{i_{2n+1}..iP} T_{0..0(2n) i_{2n+1}..iP}; the braces sum over the ways to put the metric tensors on pairs of indices, the free indices taking p_{i_{2n+1}}..p_{iP} in order; the i sums run over all values, so T_{12} enters twice (12 and 21). arXiv:1604.06792, eqs. (4)-(9)",
    "array layout": "COLLIER's TN(n0, n1, ..) is the coefficient whose string has n0 pairs '00', n1 times '1', ..",
    "components": "contravariant tensor components keyed by their sorted Lorentz indices ('0' is the energy component, not the scalar), from COLLIER's TNten_cll",
    "assembly_rel": "per rank from 1: largest difference between components and the decomposition above evaluated in double precision, relative to the rank's largest component",
    "gram_ratio": "|det(2 p_i.p_j)| over the product of its rows' largest entries (N = 2: |p^2| over the sum of the squares of p's components); the gram.* configurations drive it to zero",
    "step": "the approach parameter is 2^-step",
    "source": "COLLIER's branch with the smaller quad_rel, for the whole entry",
    "collier_abs_err": "per rank from 0: COLLIER's own estimate of the absolute error (of the coefficients without metric tensors); it can understate the error by many orders, quad_rel is the measurement",
    "coli_dd_rel": "per rank: largest relative difference between COLLIER's two branches over the rank's coefficients; absent where one branch fails with an error flag",
    "quad_rel": "per rank: largest relative difference from a quadruple-precision Passarino-Veltman reduction on OneLOop's scalar integrals; null where that reduction has itself lost its precision (quad_err >= 1e-10)",
    "other_branch": "the same two measures for the branch not used; absent where it fails with an error flag",
    "quad_err": "per rank: that reduction's own relative error, estimated as its response to a change of its scalar integrals by 1e-30",
    "scope": SCALAR_FIELDS["scope"],
}


def dump(head, entries):
    body = ",\n".join("    " + json.dumps(e) for e in entries)
    top = json.dumps(head, indent=2)
    return top[:-2] + ',\n  "entries": [\n' + body + "\n  ]\n}\n"


def tolerance(entry, rank=None):
    """The scale of the values' own error, measured, with room for another
    compiler's rounding."""
    seen = [entry.get("oneloop_rel"), entry.get("quad_rel")]
    if "quad" not in entry:
        # DD is off by more than its value in some of the massive forward boxes.
        seen.append(entry.get("coli_dd_rel"))
    flat = [x if rank is None or not isinstance(x, list) else x[rank] for x in seen]
    return max([1e-12] + [100 * x for x in flat if x is not None])


def check(path, entries):
    committed = json.loads(path.read_text())["entries"]
    if len(committed) != len(entries):
        return [f"{path.name}: {len(entries)} entries, {len(committed)} committed"]
    bad, worst = [], 0.0
    as_tuple = lambda v: tuple(complex(*v[k]) for k in ("eps-2", "eps-1", "eps0"))
    for i, (new, old) in enumerate(zip(entries, committed)):
        for k in ("kind", "config", "mu2", "invariants", "masses2"):
            if new[k] != old[k]:
                bad.append(f"{path.name}[{i}]: {k} {new[k]} != {old[k]}")
        tables = (
            [("value", {"": new["value"]}, {"": old["value"]})]
            if "value" in new
            else [("coefficients", new["coefficients"], old["coefficients"])]
        )
        for what, a, b in tables:
            for key in b:
                rank = 0 if key in ("", "0") else len(key)
                d = distance(as_tuple(a[key]), as_tuple(b[key]))
                worst = max(worst, d)
                if d > tolerance(old, rank):
                    bad.append(
                        f"{path.name}[{i}] {what} {key}: {d:.1e} > {tolerance(old, rank):.1e}"
                    )
    print(f"{path.name}: {len(entries)} entries, largest relative change {worst:.1e}")
    return bad


def summary(scalars, tensors):
    lines = [
        "scalar: configuration, points, largest relative difference from "
        "DD, OneLOop, closed form (arXiv:0712.1851)"
    ]
    groups = defaultdict(list)
    for e in scalars:
        groups[e["config"]].append(e)
    worst = lambda g, k: max((x[k] for x in g if x.get(k) is not None), default=None)
    show = lambda x: "-" if x is None else f"{x:.1e}"
    for name, g in groups.items():
        lines.append(
            f"  {name:20s} {len(g):4d}  "
            + "  ".join(
                f"{show(worst(g, k)):>8s}"
                for k in ("coli_dd_rel", "oneloop_rel", "closed_form_rel")
            )
        )
    lines.append(
        "tensor: configuration, points, largest relative difference from quadruple precision, per rank"
    )
    groups = defaultdict(list)
    for e in tensors:
        groups[e["config"]].append(e)
    for name, g in groups.items():
        if name.startswith("gram") or "quad_rel" not in g[0]:
            continue
        w = [max(e["quad_rel"][r] or 0.0 for e in g) for r in range(g[0]["rank"] + 1)]
        lines.append(f"  {name:20s} {len(g):4d}  " + "  ".join(f"{x:.1e}" for x in w))
    lines.append(
        "gram sequences at the highest rank: gram ratio, COLLIER estimate (relative to the "
        "rank's largest coefficient), DD-COLI, quadruple precision, its own error, the other branch against it"
    )
    for e in tensors:
        if e["config"].startswith("gram"):
            top = [
                abs(complex(*v))
                for k, c in e["coefficients"].items()
                if len(k) == e["rank"] and "0" not in k
                for v in c.values()
            ]
            lines.append(
                f"  {e['config']:14s} m2={e['masses2']} {e['source']:4s} {e['gram_ratio']:.1e}  "
                f"{e['collier_abs_err'][-1] / max(top):.1e}  "
                f"{show(e.get('coli_dd_rel', [None])[-1])}  {show(e['quad_rel'][-1])}  {show(e['quad_err'][-1])}  "
                f"{show(e.get('other_branch', dict(quad_rel=[None]))['quad_rel'][-1])}"
            )
    lines.append("assembly of components from coefficients, per rank from 1")
    for e in tensors:
        if "assembly_rel" in e:
            lines.append(f"  {e['config']:20s} {e['assembly_rel']}")
    return "\n".join(lines)


def disagreements(scalars, tensors):
    """Entries whose cross-checks exceed what the method explains: rounding, times
    the cancellation in COLLIER's reduction (below 1e-9 over the whole table)."""
    bad = []
    for e in scalars:
        for k in ("oneloop_rel", "closed_form_rel", "coli_flagged_rel"):
            if e.get(k) is not None and e[k] > 1e-10:
                bad.append(f"{e['config']} {e['invariants']} {e['masses2']}: {k} {e[k]:.1e}")
        independent = ("oneloop_rel", "closed_form_rel", "coli_flagged_rel")
        if all(e.get(k) is None for k in independent):
            bad.append(f"{e['config']} {e['invariants']}: no finite independent comparison")
    for e in tensors:
        worst = max((x for x in e.get("quad_rel", []) if x is not None), default=0.0)
        if worst > 1e-8 or max(e.get("assembly_rel", [0.0])) > 1e-13:
            bad.append(
                f"{e['config']} {e['invariants']} {e['masses2']}: {e['quad_rel']} {e.get('assembly_rel')}"
            )
    return bad


def main():
    evaluator = str(Path(sys.argv[1]).resolve())
    spts, tpts = scalar_points(), tensor_points()
    sres = evaluate(evaluator, spts)
    confirm_massive(evaluator, spts, sres)
    scalars = [scalar_entry(p, r) for p, r in zip(spts, sres)]
    tensors = [tensor_entry(p, r) for p, r in zip(tpts, evaluate(evaluator, tpts))]
    print(summary(scalars, tensors))
    if bad := disagreements(scalars, tensors):
        sys.exit("independent evaluations disagree; no table written:\n" + "\n".join(bad))
    tables = (
        (
            HERE / "scalar_reference.json",
            scalars,
            header("Scalar one-loop integrals A0, B0, C0, D0", SCALAR_FIELDS, spts),
        ),
        (
            HERE / "tensor_reference.json",
            tensors,
            header(
                "Covariant coefficients of one-loop tensor integrals, N <= 4, rank <= N",
                TENSOR_FIELDS,
                tpts,
            ),
        ),
    )
    if "--check" in sys.argv[2:]:
        bad = [b for path, entries, _ in tables for b in check(path, entries)]
        print("\n".join(bad) or "committed tables reproduced")
        sys.exit(bool(bad))
    for path, entries, head in tables:
        path.write_text(dump(head, entries))
        print(f"wrote {path.name}: {len(entries)} entries, {path.stat().st_size} bytes")


if __name__ == "__main__":
    main()
