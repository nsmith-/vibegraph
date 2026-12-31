#!/usr/bin/env python3
"""Bank which counterterms MadLoop attaches to the loops of a few Born processes.

Runs the diagram generation of the pinned MadGraph (`madgraph/loop`, pure Python: no
compiler, no process directory) on `loop_sm` without the bottom, the top and the
Higgs boson, and writes `loop_counterterms.json`, which the tests of
`vibegraph-lib/src/oneloop/color` read. One entry per external structure and type of
counterterm vertex, as `LoopAmplitude.set_LoopCT_vertices` leaves them on the loop
diagrams:

  * `trees`: the external legs (numbered from 1, incoming first) of each tree attached
    to the loop;
  * `type`: `R2`, `UVloop` or `UVmass`;
  * `couplings`: how often each coupling of `CT_couplings.py` is counted, over the
    vertex's colour structures and its loop contents. A coupling's finite part and pole
    are one coupling here, and so are the Lorentz structures that share one coupling and
    one colour structure, which MadGraph merges when it reads the model.

The unrestricted model is used: a restriction renames couplings of equal value, and drops
those that vanish.

Usage (a few seconds; needs `six` and `numpy`):
  python validation/madgraph/bank_loop_counterterms.py [--mg5 DIR]

MadGraph writes a pickle of the model and byte code beside its sources; point `--mg5` at
a copy of `research/refs/mg5amcnlo` to keep the submodule clean.
"""

import argparse
import collections
import json
import os
import re
import sys

from count_loop_diagrams import HERE, PROCESSES

# The bottom, the top, and the Higgs boson: in the unrestricted model the electron couples
# to it.
FORBIDDEN = [5, 6, 25]


def attached(amplitude, model):
    """`(type, trees)` to the number of times each coupling is counted there."""
    found = collections.defaultdict(dict)
    repository = amplitude["structure_repository"]
    for diagram in amplitude["loop_diagrams"]:
        structures = [s for tag in diagram["canonical_tag"] for s in tag[1]]
        trees = sorted(
            sorted(leg["number"] for leg in repository[s]["external_legs"])
            for s in structures
        )
        for vertex in diagram["CT_vertices"]:
            interaction = model.get_interaction(vertex["id"])
            kind = re.sub(r"\deps$", "", interaction["type"])
            pole = interaction["type"] != kind
            counts = found[(kind, json.dumps(trees))]
            for name in interaction["couplings"].values():
                key = (re.sub(r"_\deps$", "", name), pole)
                counts[key] = counts.get(key, 0) + 1
    rows = []
    for (kind, trees), counts in sorted(found.items()):
        couplings = {}
        for (name, _), n in sorted(counts.items()):
            assert couplings.get(name, n) == n, "a finite part without its pole"
            couplings[name] = n
        rows.append({"trees": json.loads(trees), "type": kind, "couplings": couplings})
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--mg5", default=os.path.join(HERE, "../../research/refs/mg5amcnlo")
    )
    sys.path.insert(0, os.path.abspath(parser.parse_args().mg5))

    import madgraph.core.base_objects as base_objects
    import madgraph.loop.loop_diagram_generation as generation
    import models.import_ufo as import_ufo

    model = import_ufo.import_model("loop_sm-full", prefix=True)
    codes = {}
    for p in model["particles"]:
        codes[p["name"]] = p["pdg_code"]
        codes[p["antiname"]] = p["pdg_code"] if p["self_antipart"] else -p["pdg_code"]

    # Merging the loops of equal quarks comes after the counterterms are attached, and
    # drops the diagrams it merges together with what is attached to them.
    generation.LoopAmplitude.identify_loop_diagrams = lambda self: 0

    rows = []
    for process, qcd, qed in PROCESSES:
        initial, final = (side.split() for side in process.split(">"))
        legs = base_objects.LegList(
            [base_objects.Leg({"id": codes[n], "state": False}) for n in initial]
            + [base_objects.Leg({"id": codes[n], "state": True}) for n in final]
        )
        amplitude = generation.LoopAmplitude(
            base_objects.Process(
                {
                    "legs": legs,
                    "model": model,
                    "orders": {"QCD": qcd, "QED": qed},
                    "squared_orders": {},
                    "perturbation_couplings": ["QCD"],
                    "NLO_mode": "virt",
                    "forbidden_particles": FORBIDDEN,
                    "has_born": True,
                }
            )
        )
        rows.append({"process": process, "counterterms": attached(amplitude, model)})
        print(process, len(rows[-1]["counterterms"]))

    with open(os.path.join(HERE, "loop_counterterms.json"), "w") as out:
        lines = ",\n".join(
            '    {{"process": {}, "counterterms": [\n{}\n    ]}}'.format(
                json.dumps(row["process"]),
                ",\n".join("      " + json.dumps(c) for c in row["counterterms"]),
            )
            for row in rows
        )
        out.write(
            '{{\n  "forbidden": {},\n  "processes": [\n{}\n  ]\n}}\n'.format(
                json.dumps(FORBIDDEN), lines
            )
        )


if __name__ == "__main__":
    main()
