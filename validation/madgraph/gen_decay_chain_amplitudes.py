#!/usr/bin/env python3
"""MadGraph's own |M|^2 for decay-chain processes at fixed partonic points.

MadGraph keeps one pairing of identical particles across a chain's decays: each
decay's products sit on the legs that replaced its particle in the final state,
and the matrix element divides by `identical_decay_chain_factor`. This writes the
standalone output of each chain below, compiles its `SMATRIX` against a small
driver, and evaluates it at points drawn here in the partonic centre-of-mass
frame. `SMATRIX` returns the helicity- and colour-summed |M|^2 divided by `IDEN`:
the incoming spin and colour states times that factor. vibegraph's
`identical_decay_pairing = single` must reproduce it point by point.

The final state is built by two nested two-body splits per tree below. Half the
time a composite's mass is drawn from a Breit-Wigner around the Z pole, so the
table samples the peak and the tails; the trees include pairings MadGraph does not
generate (a Z on legs it does not decay into), where its |M|^2 has no resonance.

Writes `decay_chain_amplitudes.json`, read by the hermetic
`vibegraph-lib/tests/decay_chain_amplitudes.rs`.

Usage: pixi run -e madgraph python validation/madgraph/gen_decay_chain_amplitudes.py
"""

import json
import math
import os
import random
import re
import subprocess
import tempfile

from gen_decay_amplitudes import DRIVER, split

HERE = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.dirname(os.path.dirname(HERE))
MG5_ROOT = os.environ.get("VG_MG5_ROOT", os.path.join(REPO_ROOT, "research", "refs", "mg5amcnlo"))
OUT = os.path.join(HERE, "decay_chain_amplitudes.json")
POINTS_PER_TREE = 8
MZ, WZ = 91.188, 2.441404

# (process, partonic sqrt(s), incoming masses, outgoing masses, trees). A tree is a
# nested pair of 0-based outgoing leg indices; MadGraph's own pairing is the first.
CASES = [
    ("e+ e- > z z, z > e+ e-", 500.0, [0.0, 0.0], [0.0] * 4,
     [((0, 1), (2, 3)), ((0, 3), (2, 1))]),
    ("g g > z u u~, z > u u~", 500.0, [0.0, 0.0], [0.0] * 4,
     [((0, 1), (2, 3)), ((0, 3), (2, 1)), ((2, 1), (0, 3)), ((2, 3), (0, 1))]),
    ("e+ e- > z z, z > e+ e-, z > mu+ mu-", 500.0, [0.0, 0.0], [0.0] * 4,
     [((0, 1), (2, 3))]),
]


def main():
    rng = random.Random(20261223)
    rows = []
    work = tempfile.mkdtemp(prefix="vg-chain-amp-")
    for process, sqrt_s, _incoming, masses, trees in CASES:
        outdir = os.path.join(work, re.sub(r"[^a-z0-9]+", "_", process))
        script = os.path.join(work, "gen.mg5")
        with open(script, "w") as fh:
            fh.write(f"import model sm\ngenerate {process}\noutput standalone {outdir}\n")
        subprocess.run(["bash", os.path.join(HERE, "mg5_pinned.sh"), script], check=True,
                       stdout=subprocess.DEVNULL)
        sub = [d for d in os.listdir(os.path.join(outdir, "SubProcesses")) if d.startswith("P1_")]
        assert len(sub) == 1, sub
        pdir = os.path.join(outdir, "SubProcesses", sub[0])
        with open(os.path.join(pdir, "drv.f"), "w") as fh:
            fh.write(DRIVER)
        subprocess.run(["make", "matrix.o"], cwd=pdir, check=True, stdout=subprocess.DEVNULL)
        for lib in ("DHELAS", "MODEL"):
            subprocess.run(["make", "-C", os.path.join(outdir, "Source", lib)], check=True,
                           stdout=subprocess.DEVNULL)
        subprocess.run(["gfortran", "-O", "-o", "drv", "drv.f", "matrix.o", "-L../../lib",
                        "-ldhelas", "-lmodel"], cwd=pdir, check=True)
        e = sqrt_s / 2.0
        beams = [[e, 0.0, 0.0, e], [e, 0.0, 0.0, -e]]
        points = []
        for tree in trees:
            for _ in range(POINTS_PER_TREE):
                out = [None] * len(masses)
                split([sqrt_s, 0.0, 0.0, 0.0], sqrt_s, tree, masses, rng, (MZ, WZ), out)
                points.append(beams + out)
        stdin = f"{len(points)}\n" + "".join(
            "".join("%.17e %.17e %.17e %.17e\n" % tuple(p) for p in point) for point in points
        )
        res = subprocess.run(["./drv"], cwd=pdir, input=stdin, capture_output=True, text=True,
                             check=True)
        values = [float(x.replace("D", "E")) for x in res.stdout.split()]
        assert len(values) == len(points)
        iden = re.search(r"DATA\s+IDEN\s*/\s*(\d+)\s*/",
                         open(os.path.join(pdir, "matrix.f")).read())
        rows.append({"process": process, "iden": int(iden.group(1)), "points": points,
                     "smatrix": values})
        print(f"{process}: {len(points)} points, IDEN {iden.group(1)}")

    version = re.search(r"version\s*=\s*(\S+)", open(os.path.join(MG5_ROOT, "VERSION")).read()).group(1)
    with open(OUT, "w") as fh:
        json.dump(
            {
                "_comment": "MadGraph standalone SMATRIX (|M|^2 summed over helicities and "
                "colours, divided by IDEN, which for a decay chain holds "
                "identical_decay_chain_factor) for decay-chain processes on `import model sm`, "
                "at partonic centre-of-mass points, externals in process order with each "
                "decay's products in its particle's place, momenta [E, px, py, pz]. Generated "
                "by validation/madgraph/gen_decay_chain_amplitudes.py.",
                "mg_version": version,
                "cases": rows,
            },
            fh,
            indent=1,
        )
    print("wrote", OUT)


if __name__ == "__main__":
    main()
