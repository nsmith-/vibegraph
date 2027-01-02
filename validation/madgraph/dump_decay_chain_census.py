#!/usr/bin/env python3
"""Run a corpus of decay-chain proc cards through MadGraph's own generation and
bank the matrix elements it combines them into.

Every card is fed, line by line, to a ``MasterCmd`` exactly as ``mg5_aMC``
feeds a proc card, with diagram generation switched on, and the amplitudes it
holds are turned into matrix elements the way ``output`` does
(``HelasMultiProcess``, whose ``generate_matrix_elements`` hands a
``DecayChainAmplitude`` to ``HelasDecayChainProcess`` and
``combine_decay_chain_processes``). Pure Python: no Fortran, no process
directory. What is banked per card is either the error MadGraph raised or, for
every combined matrix element:

  diagrams                 its number of diagrams: core diagrams times decay
                           diagrams, each decay on the legs it was assigned
                           (no permutation of identical particles between
                           decays);
  identical_particle_factor  the denominator MadGraph divides by, which for
                           identical decay chains is ``identical_decay_chain_
                           factor`` rather than the final state's own factor;
  processes                every (process, decays) combined into it, each with
                           the core's PDG codes, the concrete decays (each with
                           its own), and the final state with every decay
                           substituted in place (``get_legs_with_decays``);

plus the warnings MadGraph logged (a decay without a matching core particle is
discarded with one).

Read back by the hermetic test ``vibegraph-lib/tests/decay_chain_census.rs``.

Usage:
  pixi run dump-decay-chain-census
  python validation/madgraph/dump_decay_chain_census.py

Reads the pinned ``research/refs/mg5amcnlo`` submodule; ``MG5AMCNLO_PATH``
overrides it.
"""

import contextlib
import io
import json
import logging
import os
import shutil
import sys
import tempfile

_here = os.path.dirname(os.path.abspath(__file__))
_out = os.path.join(_here, "decay_chain_census.json")
_root = os.environ.get("MG5AMCNLO_PATH") or os.path.join(
    _here, "..", "..", "research", "refs", "mg5amcnlo"
)
sys.path.insert(0, os.path.abspath(_root))
# Restriction cards this crate bundles for the SM that the pinned tree does not
# ship (`restrict_ckm_no_b_mass.dat`, from CMS genproductions' copy of models/sm).
_sm_assets = os.path.join(_here, "..", "..", "vibegraph-lib", "src", "ufo", "sm_assets")

with contextlib.redirect_stdout(io.StringIO()):
    import madgraph.core.helas_objects as helas_objects  # noqa: E402
    import madgraph.interface.master_interface as master_interface  # noqa: E402


class _Warnings(logging.Handler):
    def __init__(self):
        super().__init__(level=logging.WARNING)
        self.messages = []

    def emit(self, record):
        text = record.getMessage().replace("$RED", "").strip()
        self.messages.append(text.splitlines()[0] if text else text)


def _new_cmd():
    with contextlib.redirect_stdout(io.StringIO()):
        cmd = master_interface.MasterCmd()
    cmd.ask = lambda *args, **kwargs: "no"
    return cmd


def _error(e):
    return f"{type(e).__name__}: {str(e).strip().splitlines()[0]}"


def _decay(process):
    legs = process.get("legs")
    return {
        "initial": [leg.get("id") for leg in legs if not leg.get("state")],
        "final": [leg.get("id") for leg in legs if leg.get("state")],
        "decays": [_decay(d) for d in process.get("decay_chains")],
    }


def _model_line(line, scratch):
    """`import model sm-<r>` for a restriction only this crate bundles, pointed at a
    scratch copy of the pinned `models/sm` that carries it; any other line as is."""
    words = line.split()
    if words[:2] != ["import", "model"] or len(words) < 3 or not words[2].startswith("sm-"):
        return line
    card = f"restrict_{words[2][len('sm-'):]}.dat"
    sm = os.path.join(_root, "models", "sm")
    bundled = os.path.join(_sm_assets, card)
    if os.path.exists(os.path.join(sm, card)) or not os.path.exists(bundled):
        return line
    copy = os.path.join(scratch, "sm")
    if not os.path.isdir(copy):
        shutil.copytree(sm, copy, ignore=shutil.ignore_patterns("*.pkl", "__pycache__"))
        shutil.copy(bundled, copy)
    return " ".join(words[:2] + [f"{copy}-{words[2][len('sm-'):]}"] + words[3:])


def census(card):
    cmd = _new_cmd()
    handler = _Warnings()
    logging.getLogger("madgraph").addHandler(handler)
    try:
        with contextlib.redirect_stdout(io.StringIO()), tempfile.TemporaryDirectory() as scratch:
            for line in card.split("\n"):
                line = line.strip()
                if line:
                    cmd.exec_cmd(_model_line(line, scratch), precmd=True, printcmd=False)
            multi = helas_objects.HelasMultiProcess(cmd._curr_amps)
    except Exception as e:  # MadGraph's refusal is the datum
        return {"error": _error(e), "warnings": handler.messages}
    finally:
        logging.getLogger("madgraph").removeHandler(handler)
    elements = []
    for me in multi.get("matrix_elements"):
        processes = []
        for process in me.get("processes"):
            entry = _decay(process)
            entry["with_decays"] = {
                "initial": [
                    leg.get("id") for leg in process.get_legs_with_decays() if not leg.get("state")
                ],
                "final": [
                    leg.get("id") for leg in process.get_legs_with_decays() if leg.get("state")
                ],
            }
            entry["process"] = process.nice_string().replace("Process: ", "").strip()
            processes.append(entry)
        elements.append(
            {
                "diagrams": len(me.get("diagrams")),
                "identical_particle_factor": me.get("identical_particle_factor"),
                "processes": processes,
            }
        )
    return {"warnings": handler.messages, "matrix_elements": elements}


# ── The corpus ────────────────────────────────────────────────────────────────

CORPUS = [
    # Identical particles from identical decays: every combination with repetition.
    ("ee_zz_ee", "generate e+ e- > z z, z > e+ e-"),
    # As many decays as decaying legs: in order.
    ("ee_zz_ee_mumu", "generate e+ e- > z z, z > e+ e-, z > mu+ mu-"),
    ("ee_zz_mumu_ee", "generate e+ e- > z z, z > mu+ mu-, z > e+ e-"),
    # A label in a decay: one decay spec, two concrete decays.
    ("ee_zz_ll", "generate e+ e- > z z, z > l+ l-"),
    # More decays than decaying legs.
    ("ee_zz_three", "generate e+ e- > z z, z > e+ e-, z > mu+ mu-, z > ta+ ta-"),
    ("ee_zh", "generate e+ e- > z h, z > e+ e-"),
    # Two identical decays on the two Z slots of the h-Z-Z vertex: permuting the
    # electrons between them reaches every graph a second time with the two Z lines
    # exchanged between the vertex's interchangeable slots.
    ("ee_zh_h_zz_ee", "generate e+ e- > z h, (h > z z, z > e+ e-, z > e+ e-)"),
    ("ee_zh_h_zz_ee_mumu", "generate e+ e- > z h, (h > z z, z > e+ e-, z > mu+ mu-)"),
    # Identical products from decays on the Z and h slots of one vertex, which are not
    # interchangeable: every permutation is a different diagram.
    ("ee_zh_bb_bb", "generate e+ e- > z h, z > b b~, h > b b~"),
    ("ee_ttx", "generate e+ e- > t t~, t > w+ b, t~ > w- b~"),
    # The out-of-order case: one concrete decay each, written in another order.
    ("ee_ttx_reversed", "generate e+ e- > t t~, t~ > w- b~, t > w+ b"),
    ("ee_ttx_t_only", "generate e+ e- > t t~, t > w+ b"),
    ("ee_ttx_nested", "generate e+ e- > t t~, (t > w+ b, w+ > e+ ve), t~ > w- b~"),
    (
        "ee_ttx_nested_both",
        "generate e+ e- > t t~, (t > w+ b, w+ > e+ ve), (t~ > w- b~, w- > e- ve~)",
    ),
    ("ee_ttx_three_body", "generate e+ e- > t t~, t > b e+ ve, t~ > b~ e- ve~"),
    ("ee_ww_jj", "generate e+ e- > w+ w-, w+ > j j, w- > j j"),
    # Colour through a coloured decay, with a gluon in the core.
    ("uux_ttxg", "generate u u~ > t t~ g, t > w+ b"),
    ("gg_ttx", "generate g g > t t~, t > w+ b, t~ > w- b~"),
    # Hadronic labels.
    ("pp_zj", "generate p p > z j, z > l+ l-"),
    ("pp_ttx", "generate p p > t t~, t > w+ b, t~ > w- b~"),
    # Overall orders: each part's orders capped by them with its order search off,
    # and the combined diagrams exceeding them removed.
    ("ee_ttx_qed4", "generate e+ e- > t t~, t > w+ b, t~ > w- b~ @1 QED=4"),
    ("pp_ttx_qed2", "generate p p > t t~, t > w+ b, t~ > w- b~ @1 QED=2"),
    ("pp_ttx_qed4", "generate p p > t t~, t > w+ b, t~ > w- b~ @1 QED=4"),
    ("pp_ttx_qcd0", "generate p p > t t~, t > w+ b, t~ > w- b~ @1 QCD=0"),
    ("ee_zz_qed3", "generate e+ e- > z z, z > e+ e-, z > mu+ mu- @1 QED=3"),
    # One subprocess reached by two decay assignments (`g g > u u~ c c~`: Z > u u~ on
    # the c c~ core, Z > c c~ on the u u~ core): two matrix elements, summed.
    ("gg_zjj_jj", "generate g g > z j j, z > j j"),
    ("ee_zjj_noz_jj", "generate e+ e- > z j j / z, z > j j"),
    ("pp_zjj_jj", "generate p p > z j j, z > j j"),
    # The same, five-flavour, as the CMS Zto2Q-4Jets gridpacks generate it (their
    # `@1` line). The labels are written in the order MadGraph's `define` stores
    # them (`optimize_order`: quarks, then antiquarks), so that both sides list
    # each subprocess's legs alike. Where the b quark meets a lighter flavour, the
    # two assignments have equal tags and are one matrix element with two PDF terms.
    (
        "cms_zto2q_zjj_jj",
        "import model sm-ckm_no_b_mass\n"
        "define p = g u c d s b u~ c~ d~ s~ b~\n"
        "define j = p\n"
        "generate p p > z j j, z > j j @1",
    ),
    # Two assignments of one subprocess on two lines: one matrix element with two PDF
    # terms (equal tags, same process number), and two lines whose resonances differ
    # (W+ > u d~ and W- > d u~ both reach `g g > u d~ d u~`), as the CMS Wto2Q,
    # TTToHcToWA, TpTp and VLLVLL cards do.
    (
        "ee_zuu_cc_two_lines",
        "generate e+ e- > z u u~, z > c c~ @1\nadd process e+ e- > z c c~, z > u u~ @1",
    ),
    (
        "gg_wpjj_wmjj_two_lines",
        "generate g g > w+ j j, w+ > j j @1\nadd process g g > w- j j, w- > j j @2",
    ),
    # A decay whose particle the process one level up does not have: MadGraph drops it
    # with a warning. At the core; two levels; inside parentheses, where the W keeps its
    # decay and the tau loses its own; a parenthesised decay with its own decays; every
    # decay; one particle of a label; and a particle the core holds decayed already.
    ("ee_ttx_unused_w", "generate e+ e- > t t~, t > w+ b, w+ > e+ ve"),
    ("ee_ttx_unused_w_between", "generate e+ e- > t t~, t > w+ b, w+ > e+ ve, t~ > w- b~"),
    ("ee_ttx_unused_w_ta", "generate e+ e- > t t~, t > w+ b, w+ > ta+ vt, ta+ > vt~ e+ ve"),
    (
        "ee_ttx_unused_ta_nested",
        "generate e+ e- > t t~, (t > w+ b, w+ > ta+ vt, ta+ > vt~ e+ ve), t~ > w- b~",
    ),
    ("ee_ttx_unused_w_chain", "generate e+ e- > t t~, t > w+ b, (w+ > ta+ vt, ta+ > vt~ e+ ve)"),
    ("ee_ttx_all_unused", "generate e+ e- > t t~, w+ > e+ ve"),
    (
        "ee_ww_unused_label_member",
        "define wz = w+ z\ndefine ll = e- ve e+ ve~\ngenerate e+ e- > w+ w-, wz > ll ll",
    ),
    ("ee_txbw_unused_wm", "generate e+ e- > t~ b w+, t~ > w- b~, w+ > e+ ve, w- > mu- vm~"),
    # The decays go to legs after the drop: two over two Z, one matrix element, where
    # three would give every combination.
    ("ee_zz_unused_t", "generate e+ e- > z z, t > w+ b, z > e+ e-, z > mu+ mu-"),
    # A particle only the incoming legs hold: not dropped, no warning, decays nothing. It
    # still counts as a decay, so the two Z decays go to legs in every combination.
    ("ttx_zg_incoming_t", "generate t t~ > z g, t > w+ b"),
    ("ttx_zz_incoming_t", "generate t t~ > z z, t > w+ b, z > e+ e-, z > mu+ mu-"),
    ("ee_ww_own_parent", "generate e+ e- > w+ w-, (w+ > e+ ve, w+ > mu+ vm)"),
    # Two lines that give one process: refused under one process number, generated twice
    # under two; the second pair is one process only once its decays are dropped.
    (
        "ee_ttx_twice_one_number",
        "generate e+ e- > t t~, t > w+ b @1\nadd process e+ e- > t t~, t > w+ b @1",
    ),
    (
        "ee_ttx_twice",
        "generate e+ e- > t t~, t > w+ b @1\nadd process e+ e- > t t~, t > w+ b @2",
    ),
    (
        "ee_ttx_twice_dropped",
        "generate e+ e- > t t~, t > w+ b, w+ > e+ ve\n"
        "add process e+ e- > t t~, t > w+ b, w+ > mu+ vm",
    ),
    # A decay with more than one initial particle.
    ("not_a_decay", "generate e+ e- > z z, e+ e- > mu+ mu-"),
]


def main():
    cases = []
    for name, card in CORPUS:
        result = census(card)
        print(
            f"{name}: "
            + (
                result["error"]
                if "error" in result
                else f"{len(result['matrix_elements'])} matrix elements, "
                f"{sum(m['diagrams'] for m in result['matrix_elements'])} diagrams"
            ),
            file=sys.stderr,
        )
        cases.append({"name": name, "card": card, **result})
    doc = {
        "metadata": {
            "generator": "validation/madgraph/dump_decay_chain_census.py",
            "madgraph": "research/refs/mg5amcnlo",
        },
        "cases": cases,
    }
    with open(_out, "w") as f:
        json.dump(doc, f, indent=1, sort_keys=False)
        f.write("\n")
    n_err = sum(1 for c in cases if "error" in c)
    print(f"wrote {_out}: {len(cases)} cards, {n_err} refused by MadGraph")


if __name__ == "__main__":
    main()
