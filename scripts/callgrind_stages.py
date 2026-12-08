"""Split the Ir of a VEGAS phase into pipeline stages, from a callgrind.out.

Reads the raw callgrind output (Ir only, `--separate-threads=no`, the default)
rather than `callgrind_annotate`, whose per-inlined-file entries of one function
overlap. Every function is aggregated by name: its self Ir, and for each call
edge callgrind's exact inclusive Ir of that call site.

The point is the subtree of the stage map's `root` frame (the integrand's
`PointEval` method, reached only from VEGAS, so survey and maxima-scan calls of
the same code are excluded). Stage 1 is the iteration's inclusive Ir minus
the root's. The iteration is every frame `waves` matches (with `waves_contains`
in its name), summed less their calls to each other: where the waves function is
inlined, its frames are its caller and the closures a worker thread runs. Below the root, a function whose name matches a stage's pattern
takes its subtree into that stage, unless a deeper function matches another;
an unmatched function inherits its caller's stage, and the root's own stage is
the map's `other`.

Approximation: below the first call edge, a callee's own callees are split
among its callers in proportion to the edges' Ir (gprof-style). This is exact
where a function is reached from one calling context. Inlined code is charged to
the function it was inlined into; `other_top` lists what `other` holds.

Usage: python3 scripts/callgrind_stages.py <stage-map.json> <callgrind.out> [...]

The stage map is JSON: {"root": regex, "waves": regex, "waves_contains": str,
"other": name, "stages": [[name, regex], ...], "order": [name, ...]}. The first pattern that
matches a function name wins. `scripts/callgrind_stages/fixed_beam.json` is the
map for `FixedBeamIntegrand`, `scripts/callgrind_stages/proton.json` for the
collider rows (`ProtonIntegrand` behind `MultiplicitySum`).
"""

import json
import re
import sys
from collections import defaultdict


def parse(path):
    """`(self_ir, edges, incl)` of every function in a callgrind.out."""
    names = {}
    self_ir = defaultdict(int)
    edges = defaultdict(lambda: defaultdict(int))
    fn = cfn = None
    pending_call = False

    def name_of(tok):
        m = re.match(r"\((\d+)\)(?:\s+(.*))?$", tok)
        if not m:
            return tok
        if m.group(2) is not None:
            names[m.group(1)] = m.group(2)
        return names[m.group(1)]

    with open(path, errors="replace") as f:
        for line in f:
            line = line.rstrip("\n")
            if not line:
                continue
            if line.startswith("fn="):
                fn = name_of(line[3:])
            elif line.startswith("cfn="):
                cfn = name_of(line[4:])
            elif line.startswith("calls="):
                pending_call = True
            elif line[0].isdigit() or line[0] in "+-*":
                parts = line.split()
                if len(parts) < 2:
                    continue
                ir = int(parts[1])
                if pending_call:
                    edges[fn][cfn] += ir
                    pending_call = False
                else:
                    self_ir[fn] += ir
    incl = {f: self_ir[f] + sum(v for c, v in edges[f].items() if c != f)
            for f in set(self_ir) | set(edges)}
    return self_ir, edges, incl


def walk(self_ir, edges, incl, root, classify, other):
    """Self Ir of the root's subtree by `(stage, function)`."""
    self_by = defaultdict(float)

    def visit(f, w, stage, stack):
        s = classify(f) or stage
        self_by[(s, f)] += self_ir.get(f, 0) * w
        for c, ir in edges.get(f, {}).items():
            if c == f or c in stack or incl.get(c, 0) <= 0:
                continue
            visit(c, w * ir / incl[c], s, stack | {c})

    visit(root, 1.0, other, frozenset([root]))
    return self_by


def breakdown(stage_map, path):
    self_ir, edges, incl = parse(path)
    rules = [(name, re.compile(p)) for name, p in stage_map["stages"]]

    def classify(name):
        return next((s for s, p in rules if p.search(name)), None)

    roots = [f for f in incl if re.search(stage_map["root"], f)]
    waves = [f for f in incl if re.search(stage_map["waves"], f)
             and stage_map.get("waves_contains", "") in f]
    if len(roots) != 1 or not waves:
        raise SystemExit(f"{path}: expected one root and a waves frame, got {roots} and {waves}")
    root = roots[0]
    # Where the iteration function is inlined, its frames are the caller and
    # the closures a worker thread runs, which no frame of the main thread
    # calls: the iteration is their summed inclusive Ir, less the calls they
    # make to each other.
    waves_ir = sum(incl[w] for w in waves) - sum(
        ir for w in waves for c, ir in edges.get(w, {}).items() if c in waves and c != w)
    other_stage = stage_map["other"]
    self_by = walk(self_ir, edges, incl, root, classify, other_stage)
    stages = {k: 0.0 for k in stage_map["order"]}
    for (s, _), v in self_by.items():
        stages[s] = stages.get(s, 0.0) + v
    stages[stage_map["order"][0]] = waves_ir - incl[root]
    other = sorted(((v, f) for (s, f), v in self_by.items() if s == other_stage), reverse=True)[:8]
    matched = sorted({f for (s, f) in self_by if s != other_stage and classify(f) == s})
    return {
        "waves_ir": waves_ir,
        "point_ir": incl[root],
        "stages": stages,
        "other_top": [[round(v), f] for v, f in other],
        "matched_frames": matched,
    }


if __name__ == "__main__":
    stage_map = json.load(open(sys.argv[1]))
    for path in sys.argv[2:]:
        r = breakdown(stage_map, path)
        print(f"== {path}: VEGAS phase {r['waves_ir']:,} Ir, point subtree {r['point_ir']:,}")
        for name in stage_map["order"]:
            v = r["stages"].get(name, 0.0)
            print(f"  {name:44s} {v / 1e6:10.2f}M  {100 * v / r['waves_ir']:5.1f}%")
        print("  other, top self frames:")
        for v, f in r["other_top"]:
            print(f"    {v / 1e6:8.2f}M  {f[:150]}")
