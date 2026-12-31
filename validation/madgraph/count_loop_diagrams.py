#!/usr/bin/env python3
"""Bank MadLoop's own one-loop diagram counts for a few Born processes.

Runs the diagram generation of the pinned MadGraph (`madgraph/loop`, pure Python: no
compiler, no process directory) on `loop_sm` with the bottom and top forbidden, and
writes `loop_diagram_counts.json`, which the tests of `vibegraph-lib/src/oneloop/diagrams`
read. Three counts per process, at three points of `LoopAmplitude.generate_diagrams`:

  * `by_loop`: after `filter_loop_for_perturbative_orders`, the diagrams that are QCD
    corrections and not zero by colour, keyed `<content>:<loop propagators>`;
  * `after_furry`: after `remove_Furry_loops`;
  * `after_identification`: after `identify_loop_diagrams`, which merges closed loops of
    quarks with the same couplings. This is the "N loops" MadGraph prints.

Usage (a few seconds; needs `six` and `numpy`):
  python validation/madgraph/count_loop_diagrams.py [--mg5 DIR]

MadGraph writes a pickle of the model and byte code beside its sources; point `--mg5` at
a copy of `research/refs/mg5amcnlo` to keep the submodule clean.
"""

import argparse
import collections
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
FORBIDDEN = [5, 6]
PROCESSES = [
    ("e+ e- > u u~", 0, 2),
    ("u u~ > e+ e-", 0, 2),
    ("e+ e- > u u~ g", 1, 2),
    ("u u~ > z g", 1, 1),
    ("u u~ > g g", 2, 0),
    ("u g > u g", 2, 0),
    ("g g > g g", 2, 0),
    ("u u~ > d d~", 2, 0),
    ("u u~ > u u~", 2, 0),
]


def content(diagram, model):
    """What runs in the loop: `gluon`, `ghost`, `quark` or `mixed`."""
    particles = [model.get_particle(tag[0]) for tag in diagram["canonical_tag"]]
    if all(p["name"].startswith("gh") for p in particles):
        return "ghost"
    if all(abs(p["pdg_code"]) == 21 for p in particles):
        return "gluon"
    if all(abs(p["pdg_code"]) <= 6 for p in particles):
        return "quark"
    return "mixed"


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--mg5", default=os.path.join(HERE, "../../research/refs/mg5amcnlo")
    )
    sys.path.insert(0, os.path.abspath(parser.parse_args().mg5))

    import madgraph.core.base_objects as base_objects
    import madgraph.loop.loop_diagram_generation as generation
    import models.import_ufo as import_ufo

    model = import_ufo.import_model("loop_sm", prefix=True)
    codes = {}
    for p in model["particles"]:
        codes[p["name"]] = p["pdg_code"]
        codes[p["antiname"]] = p["pdg_code"] if p["self_antipart"] else -p["pdg_code"]

    amplitude = generation.LoopAmplitude
    stages = {}

    def observe(method, record):
        original = getattr(amplitude, method)

        def observed(self, *args, **kwargs):
            result = original(self, *args, **kwargs)
            record(self["loop_diagrams"])
            return result

        setattr(amplitude, method, observed)

    observe(
        "filter_loop_for_perturbative_orders",
        lambda diagrams: stages.update(
            by_loop=dict(
                sorted(
                    collections.Counter(
                        f"{content(d, model)}:{len(d['canonical_tag'])}"
                        for d in diagrams
                    ).items()
                )
            )
        ),
    )
    observe("remove_Furry_loops", lambda d: stages.update(after_furry=len(d)))
    observe(
        "identify_loop_diagrams",
        lambda d: stages.update(after_identification=len(d)),
    )

    rows = []
    for process, qcd, qed in PROCESSES:
        initial, final = (side.split() for side in process.split(">"))
        legs = base_objects.LegList(
            [base_objects.Leg({"id": codes[n], "state": False}) for n in initial]
            + [base_objects.Leg({"id": codes[n], "state": True}) for n in final]
        )
        stages.clear()
        amplitude(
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
        rows.append({"process": process, "QCD": qcd, "QED": qed, **stages})
        print(json.dumps(rows[-1]))

    with open(os.path.join(HERE, "loop_diagram_counts.json"), "w") as out:
        json.dump({"forbidden": FORBIDDEN, "processes": rows}, out, indent=2)
        out.write("\n")


if __name__ == "__main__":
    main()
