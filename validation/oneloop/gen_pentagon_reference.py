"""Builds pentagon_reference.json: tensors of massless five-point integrals.

Usage: gen_pentagon_reference.py PENTAGON_EVALUATOR BOX_EVALUATOR [--check]

COLLIER's tensors up to rank five (pentagon_reference.f90), converted like the
tables of gen_collier_reference.py, are measured against a reduction that shares
nothing with COLLIER: the boxes of quad_crosscheck.f90 in quadruple precision
(BOX_EVALUATOR is the compiled collier_reference.f90) and, for each further power
of the loop momentum, q = sum_k (q.p_k) v_k with the dual vectors v_k of the four
offsets. That one divides by their Gram determinant, in fifty digits.

A tensor is tabulated, not its coefficients: in four dimensions the metric is a
combination of the four offset momenta, so those of a pentagon are a choice.
"""

import json
import random
import subprocess
import sys
from collections import defaultdict
from decimal import Decimal, getcontext
from fractions import Fraction
from itertools import combinations
from pathlib import Path

import numpy as np

import gen_collier_reference as base

getcontext().prec = 50
TABLE = base.HERE / "pentagon_reference.json"
RANK = 5
PAIRS = [(1, 0), (2, 1), (3, 2), (4, 3), (4, 0), (2, 0), (3, 1), (4, 2), (3, 0), (4, 1)]
METRIC = np.array([1, -1, -1, -1])


# ------------------------------------------------------------------ points


def add(*vectors):
    return tuple(sum(c) for c in zip(*vectors))


def square(v):
    return base.minkowski(v, v)


def offsets(legs):
    return [add(*legs[: k + 1]) for k in range(4)]


def invariants(mom):
    """Exact, and exactly representable in double precision."""
    p = [(0,) * 4] + mom
    out = []
    for i, j in PAIRS:
        v = square(tuple(Fraction(a) - Fraction(b) for a, b in zip(p[i], p[j])))
        assert Fraction(float(v)) == v, (i, j, v)
        out.append(float(v))
    return out


def smallest_gram(mom, count):
    """The smallest normalised Gram determinant of the integrals over `count` of
    the five propagators."""
    p = [(0,) * 4] + mom
    return min(
        base.gram_ratio([tuple(a - b for a, b in zip(p[k], p[kept[0]])) for k in kept[1:]])
        for kept in combinations(range(5), count)
    )


def points():
    rng = random.Random(20261231)
    light = sorted(
        (e, x, y, z)
        for x in range(-14, 15)
        for y in range(-14, 15)
        for z in range(-14, 15)
        for e in (-int((x * x + y * y + z * z) ** 0.5), int((x * x + y * y + z * z) ** 0.5))
        if x * y * z and e * e == x * x + y * y + z * z
    )

    def legs(pattern):
        """External momenta, two of them incoming, those marked off shell."""
        while True:
            k = [rng.choice(light) for _ in range(5)]
            for i in [i for i, off in enumerate(pattern) if off][:-1]:
                k[i] = (rng.randint(-20, 20),) + tuple(rng.randint(-9, 9) for _ in range(3))
            last = max([i for i, off in enumerate(pattern) if off], default=4)
            others = [k[i] for i in range(5) if i != last]
            if not any(pattern):
                part = add(*others[:3])
                hits = [v for v in light if square(add(part, v)) == 0 and any(add(part, v))]
                if not hits:
                    continue
                k[3] = rng.choice(hits)
                others[3] = k[3]
            k[last] = tuple(-c for c in add(*others))
            incoming = sum(v[0] > 0 for v in k)
            if incoming in (2, 3) and all((square(v) != 0) == bool(o) for v, o in zip(k, pattern)):
                return k

    pts = []

    def append(k, mu2, config, **extra):
        mom = offsets(k)
        inv = invariants(mom)
        pts.append(dict(mom=mom, inv=inv, mu2=float(mu2), config=config, extra=extra))

    for config, pattern, count in (
        ("pentagon.0m", (0, 0, 0, 0, 0), 4),
        ("pentagon.1m", (0, 0, 0, 0, 1), 4),
        ("pentagon.2m-adjacent", (0, 0, 0, 1, 1), 3),
        ("pentagon.2m-apart", (0, 0, 1, 0, 1), 3),
    ):
        for _ in range(count):
            turn = rng.randrange(5)
            while True:
                k = legs(pattern[turn:] + pattern[:turn])
                mom = offsets(k)
                # Triangles too: two of the light-like momenta may be parallel.
                if all(invariants(mom)[5:]) and all(smallest_gram(mom, n) > 0.01 for n in (3, 4)):
                    break
            append(k, rng.choice(base.SCALES), config)

    # Two light-like legs to two and an off-shell one. The first outgoing leg
    # turns towards an incoming one: three offsets of a box become linearly
    # dependent, those of the pentagon with them.
    def out(w, a, b):
        return (-w * (1 + a * a + b * b), -w * 2 * a, -w * 2 * b, -w * (1 - a * a - b * b))

    incoming = [(8.0, 0.0, 0.0, 8.0), (8.0, 0.0, 0.0, -8.0)]
    for step in (1, 3, 5, 7):
        k = [*incoming, out(3.0, 2.0**-step, 0.0), out(2.0, 0.5, 1.0)]
        append(k, 10, "gram.collinear", step=step)
    # The first outgoing leg turns soft.
    for step in (1, 3, 5, 7):
        k = [*incoming, out(2.0**-step, 0.5, 0.0), out(2.0, 0.5, 1.0)]
        append(k, 10, "gram.soft", step=step)
    # The outgoing legs turn into one plane with the incoming ones: the Gram
    # determinant of the four offsets vanishes, no box's does.
    for step in (3, 7):
        k = [*incoming, out(3.0, 0.75, 2.0**-step), out(2.0, -0.5, 0.0)]
        append(k, 10, "gram.coplanar", step=step)
    for p in pts:
        p["extra"]["smallest_box_gram_ratio"] = smallest_gram(p["mom"], 4)
        p["extra"]["gram_ratio"] = gram_ratio(p["mom"])
    return pts


def gram_ratio(mom):
    z = [[2 * base.minkowski(a, b) for b in mom] for a in mom]
    scale = 1.0
    for row in z:
        scale *= max(abs(float(x)) for x in row)
    return abs(float(determinant(z))) / scale


def determinant(m):
    if len(m) == 1:
        return m[0][0]
    return sum(
        (-1) ** c * m[0][c] * determinant([row[:c] + row[c + 1 :] for row in m[1:]])
        for c in range(len(m))
    )


# ------------------------------------------------- the independent reduction


def solve(matrix, columns):
    """matrix**-1 columns, in rational numbers."""
    n = len(matrix)
    rows = [list(map(Fraction, m)) + list(map(Fraction, c)) for m, c in zip(matrix, columns)]
    for i in range(n):
        pivot = next(r for r in range(i, n) if rows[r][i])
        rows[i], rows[pivot] = rows[pivot], rows[i]
        rows[i] = [x / rows[i][i] for x in rows[i]]
        for r in range(n):
            if r != i:
                rows[r] = [x - rows[r][i] * y for x, y in zip(rows[r], rows[i])]
    return [row[n:] for row in rows]


def decimal(x):
    x = Fraction(x)
    return Decimal(x.numerator) / Decimal(x.denominator)


def run_boxes(evaluator, boxes, mu2s):
    """The quadruple-precision coefficients up to rank four, as digits: per box and
    pass (the second with the scalar integrals moved) a table by index string."""
    lines = []
    for mom, mu2 in zip(boxes, mu2s):
        fields = [4, 4, mu2, *base_order(mom), 0.0, 0.0, 0.0, 0.0, 0]
        lines.append(" ".join(repr(f) for f in fields))
    run = subprocess.run(
        [evaluator], input="\n".join(lines) + "\n", text=True, capture_output=True, check=True
    )
    results = []
    for line in run.stdout.splitlines():
        f = line.split()
        if f and f[0] == "POINT":
            results.append({"V": {}, "N": {}})
        elif f and f[0] in ("V", "N"):
            n0, *k = map(int, f[1:5])
            key = "00" * n0 + "".join(str(i + 1) * c for i, c in enumerate(k))
            results[-1][f[0]][key] = np.array([Decimal(x) for x in f[5:]], dtype=object)
    assert len(results) == len(boxes)
    return results


def base_order(mom):
    p = [(0,) * 4] + mom
    pairs = [(1, 0), (2, 1), (3, 2), (3, 0), (2, 0), (3, 1)]
    return [
        float(square(tuple(Fraction(a) - Fraction(b) for a, b in zip(p[i], p[j]))))
        for i, j in pairs
    ]


def tensors(coefficients, mom, shift):
    """The tensors of the box up to rank four, as arrays with one axis per index
    and a last one for the six numbers of a series, for the loop momentum
    q = l - shift where the box's offsets `mom` go with l."""
    vectors = [np.array([decimal(c) for c in v], dtype=object) for v in mom]
    metric = np.array([[Decimal(int(m * (i == j))) for j in range(4)] for i, m in enumerate(METRIC)])

    def own(rank, key=""):
        """Splits off the first index: a momentum, or a metric tensor with another."""
        if rank == 0:
            return coefficients["".join(sorted(key))]
        total = sum(
            np.multiply.outer(v, own(rank - 1, key + str(i + 1))) for i, v in enumerate(vectors)
        )
        if rank > 1:
            pairs = np.multiply.outer(metric, own(rank - 2, key + "00"))
            for partner in range(1, rank):
                total = total + np.moveaxis(pairs, 1, partner)
        return total

    out = [own(rank) for rank in range(RANK)]
    if any(shift):
        minus = np.array([-decimal(c) for c in shift], dtype=object)
        shifted = []
        for rank in range(RANK):
            total = 0
            for subset in range(1 << rank):
                own_axes = [a for a in range(rank) if subset >> a & 1]
                rest = [a for a in range(rank) if not subset >> a & 1]
                term = out[len(own_axes)]
                for _ in rest:
                    term = np.multiply.outer(minus, term)
                order = rest + own_axes
                term = np.transpose(term, [order.index(a) for a in range(rank)] + [rank])
                total = total + term
            shifted.append(total)
        out = shifted
    return out


def reduce_pentagon(p, boxes):
    """The tensors of the pentagon up to rank five from those of its boxes."""
    mom = [tuple(map(Fraction, v)) for v in p["mom"]]
    f = [square(v) for v in mom]
    at = [(Fraction(0),) * 4] + mom
    y = [[-square(tuple(a - b for a, b in zip(u, v))) for u in at] for v in at]
    weights = [row[0] for row in solve(y, [[1]] * 5)]
    lowered = [[c * int(g) for c, g in zip(v, METRIC)] for v in mom]
    dual = solve(lowered, [[int(i == j) for j in range(4)] for i in range(4)])
    dual = np.array([[decimal(x) for x in row] for row in dual], dtype=object).T
    e = [-sum(decimal(w) * box[0] for w, box in zip(weights, boxes))]
    half = Decimal("0.5")
    for rank in range(1, RANK + 1):
        lower = e[rank - 1]
        e.append(
            sum(
                np.multiply.outer(
                    dual[k] * half,
                    boxes[k + 1][rank - 1] - boxes[0][rank - 1] - decimal(f[k]) * lower,
                )
                for k in range(4)
            )
        )
    return e


def independent(evaluator, pts):
    """Per point the pentagon's tensors, and those from the moved scalar integrals."""
    moms, shifts, mu2s = [], [], []
    for p in pts:
        at = [(0.0,) * 4] + [tuple(map(float, v)) for v in p["mom"]]
        for removed in range(5):
            kept = [k for k in range(5) if k != removed]
            first = at[kept[0]]
            moms.append([tuple(a - b for a, b in zip(at[k], first)) for k in kept[1:]])
            shifts.append(first)
            mu2s.append(p["mu2"])
    results = run_boxes(evaluator, moms, mu2s)
    for i, p in enumerate(pts):
        yield tuple(
            reduce_pentagon(
                p,
                [
                    tensors(results[j][which], moms[j], shifts[j])
                    for j in range(5 * i, 5 * i + 5)
                ],
            )
            for which in ("V", "N")
        )


# -------------------------------------------------------------- evaluation


def evaluate(evaluator, pts):
    lines = []
    for p in pts:
        fields = [p["mu2"], *p["inv"], *(float(c) for v in p["mom"] for c in v)]
        lines.append(" ".join(map(repr, fields)))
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
            results.append(dict(X={1: [], 2: []}, F={}))
        elif results and f[0] == "X":
            value = base.to_module(base.pairs(f[3:]), step)
            results[-1]["X"][int(f[1])].append(value)
        elif results and f[0] == "F":
            results[-1]["F"][int(f[1])] = (int(f[2]), int(f[3]))
    if len(results) != len(pts):
        raise RuntimeError(f"{len(results)} results for {len(pts)} points")
    return results


KEYS = base.component_keys(RANK)


def by_key(arrays):
    out = []
    for key in KEYS:
        x = arrays[len(key)][tuple(int(c) for c in key)]
        out.append(tuple(complex(float(x[2 * i]), float(x[2 * i + 1])) for i in range(3)))
    return out


def per_rank(a, b):
    """The largest difference of a rank's components, relative to its largest."""
    out = []
    for rank in range(RANK + 1):
        at = [i for i, key in enumerate(KEYS) if len(key) == rank]
        scale = max(abs(x) for i in at for x in b[i])
        out.append(max(abs(x - y) for i in at for x, y in zip(a[i], b[i])) / scale)
    return out


def entry(p, res, quad, nudged):
    quad, nudged = by_key(quad), by_key(nudged)
    rounded = lambda values: [base.digits(x) for x in values]
    good = [
        b
        for b in (1, 2)
        if res["F"][b][0] == 0 and all(np.isfinite(abs(x)) for c in res["X"][b] for x in c)
    ]
    against = {b: per_rank(res["X"][b], quad) for b in good}
    branch = min(good, key=lambda b: (max(against[b]), b))
    e = {
        "kind": "E",
        "config": p["config"],
        "scope": "core",
        "mu2": p["mu2"],
        "invariants": p["inv"],
        "masses2": [0.0] * 5,
        **p["extra"],
        "rank": RANK,
        "momenta": [[float(x) for x in v] for v in p["mom"]],
        "source": {1: "COLI", 2: "DD"}[branch],
        "quad_rel": rounded(against[branch]),
        "quad_err": rounded(base.QUAD_NUDGE * x for x in per_rank(nudged, quad)),
    }
    if len(good) == 2:
        e["coli_dd_rel"] = rounded(per_rank(res["X"][3 - branch], res["X"][branch]))
    value = res["X"][branch]
    e["components"] = {key or "scalar": base.laurent(c) for key, c in zip(KEYS, value)}
    return e


# ------------------------------------------------------------------ output

FIELDS = {
    "config": "legs are counted by their non-zero virtualities; gram.* approach a kinematic boundary with 2^-step",
    "invariants": "p_jk = (p_j - p_k)^2, p_0 = 0: [p10, p21, p32, p43, p40, p20, p31, p42, p30, p41]",
    "components": "contravariant tensor components keyed by their sorted Lorentz indices ('0' is the energy component), and the scalar integral, from COLLIER's TNten_cll",
    "gram_ratio": "|det(2 p_i.p_j)| of the four offset momenta over the product of its rows' largest entries",
    "smallest_box_gram_ratio": "the same of three offsets, the smallest among the five boxes",
    "source": "COLLIER's branch with the smaller quad_rel, for the whole entry",
    "quad_rel": "per rank from 0: largest difference of a component from an independent reduction in 50 digits on quadruple-precision boxes, relative to the rank's largest component",
    "quad_err": "per rank: that reduction's own relative error, estimated as its response to a change of the scalar integrals by 1e-30",
    "coli_dd_rel": "per rank: the same difference between COLLIER's two branches; absent where one fails with an error flag",
}


def tolerance(e, rank):
    return max([1e-12] + [100 * e[k][rank] for k in ("quad_rel", "coli_dd_rel") if k in e])


def check(entries):
    committed = json.loads(TABLE.read_text())["entries"]
    if len(committed) != len(entries):
        return [f"{TABLE.name}: {len(entries)} entries, {len(committed)} committed"]
    values = lambda e: [
        tuple(complex(*e["components"][k or "scalar"][o]) for o in ("eps-2", "eps-1", "eps0"))
        for k in KEYS
    ]
    bad, worst = [], 0.0
    for i, (new, old) in enumerate(zip(entries, committed)):
        for k in ("config", "mu2", "invariants", "momenta"):
            if new[k] != old[k]:
                bad.append(f"{TABLE.name}[{i}]: {k} {new[k]} != {old[k]}")
        for rank, d in enumerate(per_rank(values(new), values(old))):
            worst = max(worst, d)
            if not d <= tolerance(old, rank):
                bad.append(f"{TABLE.name}[{i}] rank {rank}: {d:.1e} > {tolerance(old, rank):.1e}")
    print(f"{TABLE.name}: {len(entries)} entries, largest relative change {worst:.1e}")
    return bad


def main():
    pentagons, boxes = (str(Path(a).resolve()) for a in sys.argv[1:3])
    pts = points()
    entries = [
        entry(p, res, *quad)
        for p, res, quad in zip(pts, evaluate(pentagons, pts), independent(boxes, pts))
    ]
    print("configuration, Gram ratios of the pentagon and its worst box, branch; per rank from 0:")
    print("  against quadruple precision | its own error | DD - COLI")
    show = lambda values: " ".join("-" if x is None else f"{x:.0e}" for x in values)
    for e in entries:
        print(
            f"  {e['config']:20s} {e['gram_ratio']:.0e} {e['smallest_box_gram_ratio']:.0e} "
            f"{e['source']:4s} {show(e['quad_rel'])} | {show(e['quad_err'])} | "
            f"{show(e.get('coli_dd_rel', []))}"
        )
    bad = [
        f"{e['config']} {e['invariants']}: {e['quad_rel']}"
        for e in entries
        if not (max(e["quad_rel"]) < 1e-8 and max(e["quad_err"]) < 1e-12)
    ]
    if bad:
        sys.exit("independent evaluations disagree; no table written:\n" + "\n".join(bad))
    if "--check" in sys.argv[3:]:
        bad = check(entries)
        print("\n".join(bad) or "committed table reproduced")
        sys.exit(bool(bad))
    counts = defaultdict(int)
    for p in pts:
        counts[p["config"]] += 1
    libraries = dict(base.LIBRARIES)
    libraries["collier"] = libraries["collier"].replace("Init_cll(4, 4, '')", "Init_cll(5, 5, '')")
    convention = {k: v for k, v in base.CONVENTION.items() if k not in ("invariants", "scaleless")}
    head = {
        "title": "Tensors of massless five-point integrals, rank <= 5",
        "generator": "validation/oneloop/gen_collier_reference.sh",
        "convention": convention,
        "conversion": base.CONVERSION,
        "libraries": libraries,
        "fields": FIELDS,
        "counts": dict(counts),
    }
    TABLE.write_text(base.dump(head, entries))
    print(f"wrote {TABLE.name}: {len(entries)} entries, {TABLE.stat().st_size} bytes")


if __name__ == "__main__":
    main()
