#!/usr/bin/env python3
"""Bank MadGraph standalone per-diagram, per-helicity amplitudes for decay chains and
for process lines with a `$` (forbidden on-shell s-channel) list.

Each row is a `generate` line (and `add process` lines) written with
`output standalone` by the pinned MadGraph. Its `matrix.f` is patched to publish
AMP() and JAMP() and driven exactly as `gen_standalone_jamps.py` does, at
phase-space points built here so that named invariant masses take named values: a
stitched line on its pole and off it, a vetoed line inside its window, outside it
and just either side of the edge.

Per subprocess the table holds, beside MadGraph's AMP(), JAMP() and |M|^2 per
helicity, what each AMP() is built of, read from the `matrix.f` calls that compute
it: every propagator as the external legs it carries, its spin, its mass and width
parameters, whether it is a line a decay was stitched on (`stitched`), and whether
MadGraph gave it the `P1D` propagator of a `$` list (`vetoed`). Standalone output
fixes `bwcutoff = 15`, which the table records.

MadGraph keeps one pairing of identical particles across a chain's decays. Where a
row has such particles, `exchanges` lists the permutations of outgoing positions
that make the other pairings, each with the sign of its fermion exchanges, and the
points come in groups: a point, then its twin under each permutation. The amplitude
of the full final state at the first point of a group, at helicities `h`, is the sum
over the group of sign times the banked amplitude at the twin, at `h` so permuted.

The toy models are read from where `build.sh` stages them, `output/models`, or from
`VG_MODELS_DIR`. `all` leaves out the rows of a model the repository cannot carry while
that model is not staged there; naming such a row runs it.

Usage: pixi run -e madgraph python validation/madgraph/gen_chain_jamps.py KEY|all
       pixi run -e madgraph generate-chain-jamps
"""

import argparse
import json
import math
import os
import random
import re
import subprocess
import sys
from dataclasses import dataclass

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from gen_amplitude import beam_momenta  # noqa: E402
from gen_amplitude_tables import join_continuations  # noqa: E402
from gen_decay_amplitudes import boost, leaves  # noqa: E402
from gen_standalone_jamps import (  # noqa: E402
    MODELS_DIR,
    build_driver,
    edit_card,
    evaluate,
    read_jamp_coefficients,
    read_masses,
    read_matrix,
)

TABLE_DIR = os.path.join(HERE, "chain_jamps")
DEFAULT_WORK = os.path.join(HERE, "output", "chain_jamps")
TOY = "vibegraph_toy_chain_UFO"
DIQUARK = "vibegraph_toy_diquark_UFO"

# The heavy-neutral-lepton model of the CMS gridpacks. Its archive carries no licence,
# so neither the model nor a copy of its text is committed. To regenerate its rows,
# download HNL_SOURCE, check its SHA-256 and copy the archive's `*.py` files, without its
# pickles, into `validation/madgraph/output/models/SM_HeavyN_Gen3Mass_NLO/`.
HNL = "SM_HeavyN_Gen3Mass_NLO"
HNL_SOURCE = {
    "url": "https://cms-project-generators.web.cern.ch/cms-project-generators/"
           "SM_HeavyN_Gen3Mass_NLO.tgz",
    "sha256": "43c9c5b4c45c0c7fd9f34015104a392127974d61c71c4c4e886f7942f16166f5",
}
N3, G = 9900016, 21
HNL_CARD = (("mass", N3, 30.0), ("decay", N3, 0.0))


@dataclass
class Sub:
    """One subprocess of a row: its externals and where its points sit."""

    pdgs_in: tuple
    pdgs_out: tuple
    # Nested pairs of 0-based outgoing positions: the splits the points are built by.
    tree: tuple
    # One entry per point: the mass of every composite node of `tree` but the root,
    # by its leaves.
    masses: list
    # The other pairings of identical particles: exchanges of outgoing positions, each
    # entry a tuple of them, which applied to a point make its twins.
    exchanges: tuple = ()


@dataclass
class Row:
    key: str
    lines: list
    sqrt_s: float
    seed: int
    subs: list
    # The outgoing positions each decay's products take, one tuple per stitched line.
    stitched: tuple = ()
    # `None` for MadGraph's own `sm`.
    model: str | None = TOY
    # `(block, code, value)` lines set on the card MadGraph writes.
    card_edits: tuple = ()

    def import_model(self) -> str:
        return "sm" if self.model is None else os.path.join(MODELS_DIR, self.model)


def near(nodes: dict, offsets: list) -> list:
    """Points with each node at `mass + offset * width`, one offset per node per
    point; an offset given as a string is the mass itself."""
    return [
        {n: float(x) if isinstance(x, str) else m + x * w
         for (n, (m, w)), x in zip(nodes.items(), xs)}
        for xs in offsets
    ]


UT, DT, BT, LT, KT, NT, MT, WT, ZT, DQ = (
    9000002, 9000001, 9000005, 9000011, 9000013, 9000012, 9000014, 9000024, 9000023, 9000006)
# The bosons a row exchanges between decays; every other exchanged particle is a fermion.
BOSONS = (ZT,)
W_POLE, Z_POLE, DQ_POLE = (200.0, 6.0), (90.0, 2.5), (600.0, 8.0)
D3, D6 = 9000061, 9000062
D3_POLE, D6_POLE = (600.0, 8.0), (650.0, 9.0)
M_POLE, K_POLE, B_POLE = (350.0, 3.0), (400.0, 5.0), (300.0, 4.0)
EM, NE, MU, NM, TA, Z = 11, 12, 13, 14, 15, 23

# A `bt` heavy enough to decay to a `d3` on its pole, and the two decays of a pair.
HEAVY_B = (("mass", BT, 1200.0), ("decay", BT, 10.0))
BOTH_NESTED = ("bt bt~, (bt > ut~ d3~, d3~ > ut dt), (bt~ > ut d3, d3 > ut~ dt~)")

# Four points on a stitched line: two on the peak, one on its tail, one far below.
ONE = [[0.1], [-0.7], [4.0], [-10.0]]
TWO = [[0.1, -0.4], [-0.7, 0.9], [4.0, 0.2], [-9.0, 6.0]]

# The Standard Model's Z window at bwcutoff = 15: 91.188 -/+ 15 * 2.441404, that is
# (54.567, 127.809); the W's, 80.419 -/+ 15 * 2.0476, is (49.705, 111.133); the
# Higgs's, 125 -/+ 15 * 6.382339e-3, is (124.904, 125.096). A stitched Higgs sits at
# 125.05: inside the last, and far enough from the pole that `p^2 - M^2` keeps its
# digits.

ROWS = {
    r.key: r
    for r in [
        # ── Chains that stitch only bosons ────────────────────────────────────────
        # The control: no Majorana fermion and no fermion-number violation.
        Row("udx_to_wz_w_udx", ["ut dt~ > wt+ zt, wt+ > ut dt~"], 700.0, 1, [
            Sub((UT, -DT), (UT, -DT, ZT), ((0, 1), 2), near({(0, 1): W_POLE}, ONE))],
            stitched=((0, 1),)),
        # One Majorana fermion inside the decay of a charged vector with a chiral
        # coupling, the stitched line in an s-, t- and u-channel core; each charge.
        Row("udx_to_wz_w_ln", ["ut dt~ > wt+ zt, wt+ > lt+ nt"], 700.0, 2, [
            Sub((UT, -DT), (-LT, NT, ZT), ((0, 1), 2), near({(0, 1): W_POLE}, ONE))],
            stitched=((0, 1),)),
        Row("dux_to_wz_w_ln", ["dt ut~ > wt- zt, wt- > lt- nt"], 700.0, 3, [
            Sub((DT, -UT), (LT, NT, ZT), ((0, 1), 2), near({(0, 1): W_POLE}, ONE))],
            stitched=((0, 1),)),
        # The same decay with a neutral vector off either end of its line, so the
        # Majorana fermion is a propagator of the decay as well.
        Row("udx_to_w_w_lnz", ["ut dt~ > wt+, wt+ > lt+ nt zt"], 200.0, 4, [
            Sub((UT, -DT), (-LT, NT, ZT), ((0, 1), 2),
                [{(0, 1): m} for m in (72.0, 85.0, 95.0, 105.0)])],
            stitched=((0, 1, 2),)),
        # Two Majorana fermions in the core, external and as propagators, beside a
        # decay that carries none.
        Row("uux_to_nnz_z_ll", ["ut ut~ > nt nt zt, zt > lt- lt+"], 800.0, 5, [
            Sub((UT, -UT), (NT, NT, LT, -LT), ((0, 1), (2, 3)),
                [{(0, 1): m, (2, 3): z}
                 for m, z in ((150.0, 90.3), (320.0, 88.2), (500.0, 97.0), (230.0, 40.0))])],
            stitched=((2, 3),)),
        # A vertex pairing two particles in the core and in the decay, a scalar
        # stitched between them; each charge. The unstable `bt` is kept out of the
        # t-channel, where standalone output and MadEvent treat its width differently.
        Row("ud_to_dqz_dq_ud", ["ut dt > dq zt / bt, dq > ut dt"], 1000.0, 6, [
            Sub((UT, DT), (UT, DT, ZT), ((0, 1), 2), near({(0, 1): DQ_POLE}, ONE))],
            stitched=((0, 1),)),
        Row("uxdx_to_dqz_dq_uxdx", ["ut~ dt~ > dq~ zt / bt, dq~ > ut~ dt~"], 1000.0, 7, [
            Sub((-UT, -DT), (-UT, -DT, ZT), ((0, 1), 2), near({(0, 1): DQ_POLE}, ONE))],
            stitched=((0, 1),)),
        # Identical Majorana fermions, one in each of two decays.
        Row("uux_to_ww_w_ln_w_ln", ["ut ut~ > wt+ wt-, wt+ > lt+ nt, wt- > lt- nt"], 600.0, 8, [
            Sub((UT, -UT), (-LT, NT, LT, NT), ((0, 1), (2, 3)),
                near({(0, 1): W_POLE, (2, 3): W_POLE}, TWO), exchanges=(((1, 3),),))],
            stitched=((0, 1), (2, 3))),
        # The CMS heavy-neutral-lepton cards, `p p > w, (w > l hnl)` with no jet and with
        # one, on their own model at a 30 GeV `N3`.
        Row("hnl_udx_to_w_w_tan", ["u d~ > w+, w+ > ta+ n3"], 80.5, 16, [
            Sub((2, -1), (-TA, N3), (0, 1), [{}, {}])],
            stitched=((0, 1),), model=HNL, card_edits=HNL_CARD),
        Row("hnl_udx_to_wg_w_tan", ["u d~ > w+ g, w+ > ta+ n3"], 300.0, 17, [
            Sub((2, -1), (-TA, N3, G), ((0, 1), 2),
                [{(0, 1): m} for m in (80.6, 78.9, 90.0, 60.0)])],
            stitched=((0, 1),), model=HNL, card_edits=HNL_CARD),
        # The same within a decay and across two equal ones: four identical fermions.
        Row("uux_to_zz_z_nn", ["ut ut~ > zt zt, zt > nt nt"], 600.0, 9, [
            Sub((UT, -UT), (NT, NT, NT, NT), ((0, 1), (2, 3)),
                [{(0, 1): a, (2, 3): b}
                 for a, b in ((125.0, 130.0), (160.0, 140.0), (210.0, 180.0))],
                exchanges=(((1, 3),), ((1, 2),)))],
            stitched=((0, 1), (2, 3))),
        # ── Chains that stitch a fermion line ─────────────────────────────────────
        # The Majorana fermion itself, decaying to either charge; in the second the
        # two leptons are identical.
        Row("udx_to_lm_m_lw", ["ut dt~ > lt+ mt, mt > lt- wt+"], 700.0, 10, [
            Sub((UT, -DT), (-LT, LT, WT), (0, (1, 2)), near({(1, 2): M_POLE}, ONE))],
            stitched=((1, 2),)),
        Row("udx_to_lm_m_lxw", ["ut dt~ > lt+ mt, mt > lt+ wt-"], 700.0, 11, [
            Sub((UT, -DT), (-LT, -LT, -WT), (0, (1, 2)), near({(1, 2): M_POLE}, ONE),
                exchanges=(((0, 1),),))],
            stitched=((1, 2),)),
        # A Dirac fermion on a line whose other end is a Majorana fermion.
        Row("udx_to_kn_k_lz", ["ut dt~ > kt+ nt, kt+ > lt+ zt"], 700.0, 12, [
            Sub((UT, -DT), (-LT, ZT, NT), ((0, 1), 2), near({(0, 1): K_POLE}, ONE))],
            stitched=((0, 1),)),
        # A Dirac fermion leaving a vertex that pairs two particles.
        Row("ud_to_ub_b_dz", ["ut dt > ut bt / zt, bt > dt zt"], 800.0, 13, [
            Sub((UT, DT), (UT, DT, ZT), (0, (1, 2)), near({(1, 2): B_POLE}, ONE))],
            stitched=((1, 2),)),
        # The Majorana fermion again, with a neutral vector off every line of the core, so
        # the relative signs of its diagrams are seen; to either charge, the second with
        # the decay's lepton identical to the core's.
        Row("udx_to_lmz_m_lw", ["ut dt~ > lt+ mt zt, mt > lt- wt+"], 900.0, 14, [
            Sub((UT, -DT), (-LT, LT, WT, ZT), ((0, (1, 2)), 3),
                [{(1, 2): m, (0, 1, 2): x}
                 for m, x in ((350.3, 500.0), (347.9, 650.0), (362.0, 420.0), (320.0, 600.0))])],
            stitched=((1, 2),)),
        Row("udx_to_lmz_m_lxw", ["ut dt~ > lt+ mt zt, mt > lt+ wt-"], 900.0, 15, [
            Sub((UT, -DT), (-LT, -LT, -WT, ZT), ((0, (1, 2)), 3),
                [{(1, 2): m, (0, 1, 2): x}
                 for m, x in ((350.3, 500.0), (347.9, 650.0), (362.0, 420.0), (320.0, 600.0))],
                exchanges=(((0, 1),),))],
            stitched=((1, 2),)),
        # A Dirac fermion stitched at one end of a line that exchanges the Majorana `nt`
        # with the core's own `lt+`, identical to the decay's: two diagrams that read
        # the `nt` in opposite senses, and the Fermi exchange over both.
        Row("udx_to_klw_k_lz", ["ut dt~ > kt+ lt+ wt-, kt+ > lt+ zt"], 1000.0, 18, [
            Sub((UT, -DT), (-LT, ZT, -LT, -WT), (((0, 1), 2), 3),
                [{(0, 1): m, (0, 1, 2): x}
                 for m, x in ((400.5, 600.0), (396.5, 700.0), (420.0, 480.0), (350.0, 650.0))],
                exchanges=(((0, 2),),))],
            stitched=((0, 1),)),
        # A Dirac fermion between two vertices that each pair two particles, beside the
        # vector exchange that keeps fermion number, in the core and in the decay. The
        # exchanged `zt` is given no width, which MadGraph's standalone output and this
        # side would treat differently in a t-channel.
        Row("ud_to_ub_b_uxud", ["ut dt > ut bt, bt > ut~ ut dt"], 800.0, 19, [
            Sub((UT, DT), (UT, -UT, UT, DT), (0, ((1, 2), 3)),
                [{(1, 2, 3): m, (1, 2): x}
                 for m, x in ((300.4, 150.0), (297.2, 60.0), (316.0, 200.0), (260.0, 120.0))],
                exchanges=(((0, 2),),))],
            stitched=((1, 2, 3),), card_edits=(("decay", ZT, 0.0),)),
        # Both ends of one line decay, a Dirac and a Majorana fermion, the second to
        # either charge. The decay's `zt` is identical to the core's, and in the second
        # row so are the leptons of the two decays.
        Row("udx_to_kmz_k_lz_m_lw", ["ut dt~ > kt+ mt zt, kt+ > lt+ zt, mt > lt- wt+"],
            1500.0, 20, [
            Sub((UT, -DT), (-LT, ZT, LT, WT, ZT), (((0, 1), (2, 3)), 4),
                [{(0, 1): k, (2, 3): m, (0, 1, 2, 3): x}
                 for k, m, x in ((400.5, 350.3, 1100.0), (420.0, 340.0, 900.0))],
                exchanges=(((1, 4),),))],
            stitched=((0, 1), (2, 3))),
        Row("udx_to_kmz_k_lz_m_lxw", ["ut dt~ > kt+ mt zt, kt+ > lt+ zt, mt > lt+ wt-"],
            1500.0, 30, [
            Sub((UT, -DT), (-LT, ZT, -LT, -WT, ZT), (((0, 1), (2, 3)), 4),
                [{(0, 1): k, (2, 3): m, (0, 1, 2, 3): x}
                 for k, m, x in ((400.5, 350.3, 1100.0),)],
                exchanges=(((0, 2),), ((1, 4),), ((0, 2), (1, 4))))],
            stitched=((0, 1), (2, 3))),
        # A stitched boson below a stitched Majorana fermion, whose own decay starts a
        # second line with a Majorana end and a third identical lepton.
        Row("udx_to_lm_m_lw_w_ln", ["ut dt~ > lt+ mt, (mt > lt- wt+, wt+ > lt+ nt)"],
            700.0, 31, [
            Sub((UT, -DT), (-LT, LT, -LT, NT), (0, (1, (2, 3))),
                [{(1, 2, 3): m, (2, 3): w}
                 for m, w in ((350.3, 200.6), (347.9, 196.0), (362.0, 224.0), (320.0, 150.0))],
                exchanges=(((0, 2),),))],
            stitched=((1, 2, 3), (2, 3))),
        # Two identical Majorana fermions stitched, off one vertex and off the two ends
        # of a scalar exchange. Each is far above its pole, where it has no width.
        Row("uux_to_nn_n_lw", ["ut ut~ > nt nt, nt > lt- wt+"], 900.0, 32, [
            Sub((UT, -UT), (LT, WT, LT, WT), ((0, 1), (2, 3)),
                [{(0, 1): a, (2, 3): b} for a, b in ((250.0, 300.0), (400.0, 230.0))],
                exchanges=(((0, 2),),))],
            stitched=((0, 1), (2, 3))),
        # ── Chains with more than one colour flow ─────────────────────────────────
        # Two identical fermions off one sextet vertex, each decaying, beside the
        # vector exchange that keeps fermion number; each charge. The shape of the
        # CMS `p p > suu > chi chi` cards. Exchanging both daughters at once exchanges the
        # two `xt`, which MadGraph's graphs already hold, so one exchange is all there is.
        Row("uu_to_xx_x_uz_color", ["ut ut > xt xt, xt > ut zt"], 1000.0, 33, [
            Sub((UT, UT), (UT, ZT, UT, ZT), ((0, 1), (2, 3)),
                [{(0, 1): a, (2, 3): b} for a, b in ((350.3, 347.9), (362.0, 320.0))],
                exchanges=(((0, 2),),))],
            stitched=((0, 1), (2, 3)), model=DIQUARK),
        Row("uxux_to_xxxx_xx_uxz_color", ["ut~ ut~ > xt~ xt~, xt~ > ut~ zt"], 1000.0, 34, [
            Sub((-UT, -UT), (-UT, ZT, -UT, ZT), ((0, 1), (2, 3)),
                [{(0, 1): a, (2, 3): b} for a, b in ((350.3, 347.9), (362.0, 320.0))],
                exchanges=(((0, 2),),))],
            stitched=((0, 1), (2, 3)), model=DIQUARK),
        # A diquark stitched, a triplet off two epsilon tensors and a sextet; each
        # charge of the first. The unstable `bt` and `xt` are kept out of the t-channel.
        Row("ud_to_d3z_d3_ud_color", ["ut dt > d3~ zt / bt xt, d3~ > ut dt"], 1000.0, 35, [
            Sub((UT, DT), (UT, DT, ZT), ((0, 1), 2), near({(0, 1): D3_POLE}, ONE))],
            stitched=((0, 1),), model=DIQUARK),
        Row("uxdx_to_d3z_d3_uxdx_color", ["ut~ dt~ > d3 zt / bt xt, d3 > ut~ dt~"],
            1000.0, 36, [
            Sub((-UT, -DT), (-UT, -DT, ZT), ((0, 1), 2), near({(0, 1): D3_POLE}, ONE))],
            stitched=((0, 1),), model=DIQUARK),
        Row("ud_to_d6z_d6_ud_color", ["ut dt > d6 zt / bt xt, d6 > ut dt"], 1000.0, 37, [
            Sub((UT, DT), (UT, DT, ZT), ((0, 1), 2), near({(0, 1): D6_POLE}, ONE))],
            stitched=((0, 1),), model=DIQUARK),
        # A heavy fermion off an epsilon and a sextet vertex and off the vector
        # exchange, decaying to a vector, and through both diquarks: six flows.
        Row("ud_to_ub_b_dz_color", ["ut dt > ut bt, bt > dt zt"], 800.0, 38, [
            Sub((UT, DT), (UT, DT, ZT), (0, (1, 2)), near({(1, 2): B_POLE}, ONE))],
            stitched=((1, 2),), model=DIQUARK),
        Row("ud_to_ub_b_uxud_color", ["ut dt > ut bt, bt > ut~ ut dt"], 800.0, 39, [
            Sub((UT, DT), (UT, -UT, UT, DT), (0, ((1, 2), 3)),
                [{(1, 2, 3): m, (1, 2): x} for m, x in ((300.4, 150.0), (260.0, 120.0))],
                exchanges=(((0, 2),),))],
            stitched=((1, 2, 3),), model=DIQUARK),
        # A pair of heavy fermions off a t-channel diquark of either kind and an
        # s-channel vector, the core of the CMS `p p > tp tp~` cards. The diquarks are
        # given no width, which MadGraph's standalone output keeps in a t-channel.
        Row("uux_to_bbx_b_dz_bx_dxz_color", ["ut ut~ > bt bt~, bt > dt zt, bt~ > dt~ zt"],
            1000.0, 40, [
            Sub((UT, -UT), (DT, ZT, -DT, ZT), ((0, 1), (2, 3)),
                [{(0, 1): a, (2, 3): b} for a, b in ((300.4, 297.2), (316.0, 260.0))],
                exchanges=(((1, 3),),))],
            stitched=((0, 1), (2, 3)), model=DIQUARK,
            card_edits=(("decay", D3, 0.0), ("decay", D6, 0.0))),
        # The same core with one heavy fermion decaying through a vertex that pairs it
        # with a lepton, as `bp > ta+ ta- b` does on those cards.
        Row("uux_to_bbx_b_lld_bx_dxz_color",
            ["ut ut~ > bt bt~, bt > lt+ lt- dt, bt~ > dt~ zt"], 1000.0, 41, [
            Sub((UT, -UT), (-LT, LT, DT, -DT, ZT), ((0, (1, 2)), (3, 4)),
                [{(0, 1, 2): a, (1, 2): x, (3, 4): b}
                 for a, x, b in ((300.4, 150.0, 297.2), (316.0, 250.0, 260.0))])],
            stitched=((0, 1, 2), (3, 4)), model=DIQUARK,
            card_edits=(("decay", D3, 0.0), ("decay", D6, 0.0))),
        # Chains with two or more pairs of epsilon tensors, where the flows depend on
        # which two are reduced first. A heavy fermion decaying through a diquark that
        # decays, beside a stable one and beside one that decays to a vector; both of a
        # pair decaying so, off a vector and off a t-channel diquark of either kind;
        # and a pair of diquarks made by exchange.
        Row("ddx_to_bdx_b_uxd3_d3_ud_color",
            ["dt dt~ > bt dt~, (bt > ut~ d3~, d3~ > ut dt)"], 2000.0, 42, [
            Sub((DT, -DT), (-UT, UT, DT, -DT), ((0, (1, 2)), 3),
                [{(0, 1, 2): a, (1, 2): b} for a, b in ((1201.0, 600.8), (1180.0, 640.0))])],
            stitched=((0, 1, 2), (1, 2)), model=DIQUARK, card_edits=HEAVY_B),
        Row("ddx_to_bbx_b_uxd3_d3_ud_bx_dxz_color",
            ["dt dt~ > bt bt~, (bt > ut~ d3~, d3~ > ut dt), bt~ > dt~ zt"], 3000.0, 43, [
            Sub((DT, -DT), (-UT, UT, DT, -DT, ZT), ((0, (1, 2)), (3, 4)),
                [{(0, 1, 2): 1201.0, (1, 2): 600.8, (3, 4): 1195.0}])],
            stitched=((0, 1, 2), (1, 2), (3, 4)), model=DIQUARK, card_edits=HEAVY_B),
        Row("ddx_to_bbx_both_d3_color", [f"dt dt~ > {BOTH_NESTED}"], 3000.0, 44, [
            Sub((DT, -DT), (-UT, UT, DT, UT, -UT, -DT), ((0, (1, 2)), (3, (4, 5))),
                [{(0, 1, 2): 1201.0, (1, 2): 600.8, (3, 4, 5): 1195.0, (4, 5): 594.0}],
                exchanges=(((1, 3),), ((0, 4),), ((1, 3), (0, 4))))],
            stitched=((0, 1, 2), (1, 2), (3, 4, 5), (4, 5)), model=DIQUARK,
            card_edits=HEAVY_B),
        Row("uux_to_bbx_both_d3_color", [f"ut ut~ > {BOTH_NESTED}"], 3000.0, 45, [
            Sub((UT, -UT), (-UT, UT, DT, UT, -UT, -DT), ((0, (1, 2)), (3, (4, 5))),
                [{(0, 1, 2): 1201.0, (1, 2): 600.8, (3, 4, 5): 1195.0, (4, 5): 594.0}],
                exchanges=(((1, 3),), ((0, 4),), ((1, 3), (0, 4))))],
            stitched=((0, 1, 2), (1, 2), (3, 4, 5), (4, 5)), model=DIQUARK,
            card_edits=(*HEAVY_B, ("decay", D3, 0.0), ("decay", D6, 0.0))),
        Row("uux_to_d3d3x_color", ["ut ut~ > d3 d3~, d3 > ut~ dt~, d3~ > ut dt"],
            1800.0, 46, [
            Sub((UT, -UT), (-UT, -DT, UT, DT), ((0, 1), (2, 3)),
                near({(0, 1): D3_POLE, (2, 3): D3_POLE}, TWO))],
            stitched=((0, 1), (2, 3)), model=DIQUARK,
            # The heavy fermion of the t-channel, given no width as the diquarks above.
            card_edits=(("decay", BT, 0.0), ("decay", 9000008, 0.0))),
        # ── `$` lists ─────────────────────────────────────────────────────────────
        # The control: the same chain with no `$`.
        Row("ee_to_zh_h_eetata", ["e+ e- > z h, h > e+ e- ta+ ta-"], 300.0, 21, [
            Sub((-EM, EM), (Z, -EM, EM, -TA, TA), (0, ((1, 2), (3, 4))),
                [{(1, 2, 3, 4): 125.05, (1, 2): a, (3, 4): b}
                 for a, b in ((91.0, 20.0), (20.0, 91.0), (40.0, 45.0))])],
            stitched=((1, 2, 3, 4),), model=None),
        # `$ z` on the decay, whose one diagram carries two marked lines.
        Row("ee_to_zh_h_eemumu_vetoz", ["e+ e- > z h, h > e+ e- mu+ mu- $ z"], 300.0, 22, [
            Sub((-EM, EM), (Z, -EM, EM, -MU, MU), (0, ((1, 2), (3, 4))),
                [{(1, 2, 3, 4): 125.05, (1, 2): a, (3, 4): b}
                 for a, b in ((91.0, 20.0), (20.0, 91.0), (40.0, 45.0), (60.0, 58.0),
                              (54.6, 30.0), (54.5, 30.0))])],
            stitched=((1, 2, 3, 4),), model=None),
        # `$ z` on a decay whose photon diagrams survive the window.
        Row("ee_to_zh_h_eetata_vetoz", ["e+ e- > z h, h > e+ e- ta+ ta- $ z"], 300.0, 23, [
            Sub((-EM, EM), (Z, -EM, EM, -TA, TA), (0, ((1, 2), (3, 4))),
                [{(1, 2, 3, 4): 125.05, (1, 2): a, (3, 4): b}
                 for a, b in ((91.0, 20.0), (20.0, 91.0), (40.0, 45.0), (60.0, 58.0),
                              (54.6, 30.0), (54.5, 30.0))])],
            stitched=((1, 2, 3, 4),), model=None),
        # `$ z` on the decay alone, the core having a Z of its own on its pole: a
        # marking that reached the core would zero it.
        Row("ee_to_mumuh_h_eetata_vetoz", ["e+ e- > mu+ mu- h, h > e+ e- ta+ ta- $ z"],
            400.0, 24, [
            Sub((-EM, EM), (-MU, MU, -EM, EM, -TA, TA), ((0, 1), ((2, 3), (4, 5))),
                [{(0, 1): c, (2, 3, 4, 5): 125.05, (2, 3): a, (4, 5): b}
                 for c, a, b in ((91.0, 91.0, 20.0), (91.0, 30.0, 40.0), (150.0, 40.0, 60.0))])],
            stitched=((2, 3, 4, 5),), model=None),
        # `$ wt+` on the decay of a stitched Majorana fermion, one of whose leptons is
        # identical to the core's: each point's twin gives the other pairing's vetoed
        # amplitude, and the decay's `wt-` line to the other lepton is left alone.
        Row("udx_to_lm_m_lln_vetow", ["ut dt~ > lt+ mt, mt > lt- lt+ nt $ wt+"],
            700.0, 33, [
            Sub((UT, -DT), (-LT, LT, -LT, NT), (0, (1, (2, 3))),
                [{(1, 2, 3): m, (2, 3): w}
                 for m, w in ((350.3, 200.6), (347.9, 280.0), (420.0, 300.0), (340.0, 105.0))],
                exchanges=(((0, 2),),))],
            stitched=((1, 2, 3),)),
        # The same list one decay deeper, below a stitched line of the vetoed particle.
        Row("udx_to_w_w_lm_m_lln_vetow",
            ["ut dt~ > wt+, (wt+ > lt+ mt, mt > lt- lt+ nt $ wt+)"], 700.0, 34, [
            Sub((UT, -DT), (-LT, LT, -LT, NT), (0, (1, (2, 3))),
                [{(1, 2, 3): m, (2, 3): w}
                 for m, w in ((350.3, 200.6), (347.9, 280.0), (420.0, 300.0), (340.0, 105.0))],
                exchanges=(((0, 2),),))],
            stitched=((0, 1, 2, 3), (1, 2, 3))),
        # Its mirror, `$ z` on the core alone.
        Row("ee_to_mumuh_vetoz_h_eetata", ["e+ e- > mu+ mu- h $ z, h > e+ e- ta+ ta-"],
            400.0, 25, [
            Sub((-EM, EM), (-MU, MU, -EM, EM, -TA, TA), ((0, 1), ((2, 3), (4, 5))),
                [{(0, 1): c, (2, 3, 4, 5): 125.05, (2, 3): a, (4, 5): b}
                 for c, a, b in ((150.0, 91.0, 20.0), (91.0, 30.0, 40.0), (40.0, 40.0, 60.0))])],
            stitched=((2, 3, 4, 5),), model=None),
        # Two process lines, a list each: `$ z` on the muon line and `$ h` on the tau
        # line, whose final-state pair comes from a Z, a photon or a Higgs.
        Row("ee_to_llz_vetoes_per_line",
            ["e+ e- > mu+ mu- z $ z", "e+ e- > ta+ ta- z $ h"], 300.0, 26, [
            Sub((-EM, EM), (-MU, MU, Z), ((0, 1), 2),
                [{(0, 1): m} for m in (91.0, 125.0, 40.0, 150.0, 127.7, 127.9)]),
            Sub((-EM, EM), (-TA, TA, Z), ((0, 1), 2),
                [{(0, 1): m} for m in (91.0, 125.0, 40.0, 150.0, 125.09, 125.1)])],
            model=None),
        # `$ w+` on a core with a positron of its own beside the decay's: the lines to
        # the core's positron and neutrino are marked, whichever positron that is, and
        # each point's twin gives the other pairing's vetoed amplitude.
        Row("mpvm_to_zepve_vetow_z_ee", ["mu+ vm > z e+ ve $ w+, z > e+ e-"], 300.0, 29, [
            Sub((-MU, NM), (-EM, EM, -EM, NE), ((0, 1), (2, 3)),
                [{(0, 1): a, (2, 3): b}
                 for a, b in ((91.0, 80.0), (91.0, 40.0), (92.5, 150.0), (40.0, 85.0))],
                exchanges=(((0, 2),),))],
            stitched=((0, 1),), model=None),
        # `$ z` on a core whose muon pair is identical to the decay's: either pair can
        # be the decay's resonance. Only the core's own pair is marked.
        Row("ee_to_zmumu_vetoz_z_mumu", ["e+ e- > z mu+ mu- $ z, z > mu+ mu-"], 300.0, 27, [
            Sub((-EM, EM), (-MU, MU, -MU, MU), ((0, 1), (2, 3)),
                [{(0, 1): a, (2, 3): b}
                 for a, b in ((91.0, 90.0), (91.0, 40.0), (92.5, 150.0), (88.0, 20.0))],
                exchanges=(((1, 3),), ((0, 2),), ((1, 3), (0, 2))))],
            stitched=((0, 1),), model=None),
        # The same card with no identical particle.
        Row("ee_to_ztata_vetoz_z_mumu", ["e+ e- > z ta+ ta- $ z, z > mu+ mu-"], 300.0, 28, [
            Sub((-EM, EM), (-MU, MU, -TA, TA), ((0, 1), (2, 3)),
                [{(0, 1): a, (2, 3): b}
                 for a, b in ((91.0, 90.0), (91.0, 40.0), (92.5, 150.0), (88.0, 20.0))])],
            stitched=((0, 1),), model=None),
    ]
}


def run_madgraph(row: Row, work: str) -> list[str]:
    """`output standalone` into `work/<key>`; the subprocess directories, in the
    order of the process lines."""
    out = os.path.join(work, row.key)
    if not os.path.isdir(os.path.join(out, "SubProcesses")):
        os.makedirs(work, exist_ok=True)
        script = os.path.join(work, f"{row.key}.mg5")
        with open(script, "w") as f:
            f.write(f"import model {row.import_model()}\n")
            for i, line in enumerate(row.lines):
                f.write(("generate " if i == 0 else "add process ") + line + "\n")
            f.write(f"output standalone {out}\n")
        with open(os.path.join(work, f"{row.key}.log"), "w") as log:
            subprocess.run(["bash", os.path.join(HERE, "mg5_pinned.sh"), script], check=True,
                           stdout=log, stderr=subprocess.STDOUT)
    sub = os.path.join(out, "SubProcesses")
    dirs = sorted((d for d in os.listdir(sub) if re.match(r"P\d", d)),
                  key=lambda d: int(re.match(r"P(\d+)", d).group(1)))
    assert len(dirs) == len(row.subs), f"{row.key}: {dirs}"
    return [os.path.join(sub, d) for d in dirs]


def draw(tree, masses: dict, sqrt_s: float, leaf: list, rng) -> list:
    """Outgoing momenta from two-body splits of `tree`, isotropic in each mother's rest
    frame, every composite node at its mass in `masses`."""
    out = [None] * len(leaf)

    def mass(node):
        return leaf[node] if isinstance(node, int) else masses[tuple(leaves(node))]

    def go(node, p, m):
        if isinstance(node, int):
            out[node] = p
            return
        m1, m2 = mass(node[0]), mass(node[1])
        assert m > m1 + m2, f"{node}: {m} below {m1} + {m2}"
        k = math.sqrt((m * m - (m1 + m2) ** 2) * (m * m - (m1 - m2) ** 2)) / (2.0 * m)
        c, phi = 2.0 * rng.random() - 1.0, 2.0 * math.pi * rng.random()
        s = math.sqrt(1.0 - c * c)
        n = [k * s * math.cos(phi), k * s * math.sin(phi), k * c]
        beta = [p[i] / p[0] for i in (1, 2, 3)]
        for child, mc, sign in ((node[0], m1, 1.0), (node[1], m2, -1.0)):
            rest = [math.sqrt(mc * mc + k * k)] + [sign * x for x in n]
            go(child, boost(rest, beta), mc)

    go(tree, [sqrt_s, 0.0, 0.0, 0.0], sqrt_s)
    return out


def sub_points(row: Row, sub: Sub, card_masses: dict, rng):
    """The points, incoming legs first, each followed by its twins, and the
    permutation and sign of each twin."""
    m_in = [card_masses.get(abs(p), 0.0) for p in sub.pdgs_in]
    m_out = [card_masses.get(abs(p), 0.0) for p in sub.pdgs_out]
    beams = [list(map(float, p)) for p in beam_momenta(row.sqrt_s, *m_in)]
    pts, exchanges = [], []
    for swaps in sub.exchanges:
        perm = list(range(len(m_out)))
        for i, j in swaps:
            perm[i], perm[j] = perm[j], perm[i]
        fermions = sum(abs(sub.pdgs_out[i]) not in BOSONS for i, _ in swaps)
        exchanges.append({"permutation": perm, "sign": (-1) ** fermions})
    for masses in sub.masses:
        out = draw(sub.tree, masses, row.sqrt_s, m_out, rng)
        pts.append(beams + out)
        pts += [beams + [out[i] for i in e["permutation"]] for e in exchanges]
    return pts, exchanges


CALL = re.compile(r"CALL (\w+)\((.*)\)\s*$")


def split_args(text: str) -> list[str]:
    args, depth, cur = [], 0, ""
    for ch in text:
        if ch == "," and depth == 0:
            args.append(cur.strip())
            cur = ""
            continue
        depth += (ch == "(") - (ch == ")")
        cur += ch
    return args + [cur.strip()]


def read_graphs(pdir: str, ngraphs: int, n_ext: int, stitched: tuple) -> list[dict]:
    """Per AMP(), the routine that closes it and its propagators, read from the calls
    of `matrix.f` in order: the W() slots are reused between diagrams, so each is
    followed as it stands when the AMP() is computed."""
    with open(os.path.join(pdir, "matrix.f")) as f:
        src = join_continuations(f.read())
    body = src[src.index("REAL*8 FUNCTION MATRIX("):]
    body = body[: body.index("\n      END\n")]
    w: dict[int, dict] = {}
    graphs: list = [None] * ngraphs
    everything = frozenset(range(n_ext))

    def slot(arg):
        m = re.fullmatch(r"W\(1\s*,\s*(\d+)\)", arg)
        return int(m.group(1)) if m else None

    for line in body.splitlines():
        m = CALL.search(line)
        if not m:
            continue
        name, args = m.group(1), split_args(m.group(2))
        if re.fullmatch(r"[IOVSUT]XXXXX", name):
            leg = int(re.fullmatch(r"P\(0,\s*(\d+)\)", args[0]).group(1)) - 1
            w[slot(args[-1])] = {"legs": frozenset([leg]), "props": []}
            continue
        r = re.fullmatch(r"([FVST]+)\d+(\w*)_(\d)", name)
        assert r, f"{pdir}: unread call {name}"
        letters, tags, index = r.group(1), r.group(2), int(r.group(3))
        amp = re.fullmatch(r"AMP\((\d+)\)", args[-1])
        inputs = [w[slot(a)] for a in (args if amp else args[:-1]) if slot(a) is not None]
        legs = frozenset().union(*(i["legs"] for i in inputs))
        props = [p for i in inputs for p in i["props"]]
        if amp:
            assert index == 0 and legs == everything, f"{pdir}: {line}"
            graphs[int(amp.group(1)) - 1] = {
                "routine": name,
                "propagators": sorted(props, key=lambda p: (p["legs"], p["mass"])),
            }
            continue
        # The side away from the first beam, 0-based over every external leg.
        side = sorted(legs if 0 not in legs else everything - legs)
        outgoing = tuple(x - 2 for x in side if x >= 2)
        vetoed = "P1D" in tags
        mass, width = args[-4:-2] if vetoed else args[-3:-1]
        w[slot(args[-1])] = {
            "legs": legs,
            "props": props + [{
                "legs": side,
                "spin": letters[index - 1],
                "mass": mass,
                "width": width,
                "stitched": 1 not in side and outgoing in stitched,
                "vetoed": vetoed,
            }],
        }
    assert all(graphs), f"{pdir}: an AMP() no call writes"
    return graphs


TERM = re.compile(r"([+-]?)(?:\(([^()]*)\)\*)?(AMP|TMP_JAMP)\((\d+)\)")


def read_flow_coefficients(pdir: str, ngraphs: int, ncolor: int) -> list[list[float]]:
    """Per AMP(), its coefficient in each JAMP(): the statements of `matrix.f` followed
    in order, its TMP_JAMP() sums expanded."""
    with open(os.path.join(pdir, "matrix.f")) as f:
        src = join_continuations(f.read())
    temps, flows = {}, {}
    for m in re.finditer(r"\n *(TMP_JAMP|JAMP)\((\d+)\) *=([^!\n]*)", src):
        text, pos, total = m.group(3).replace(" ", ""), 0, [0.0] * ngraphs
        while pos < len(text):
            t = TERM.match(text, pos)
            assert t and (pos == 0 or t.group(1)), f"{pdir}: unread term {text[pos:pos + 40]!r}"
            pos = t.end()
            c = float((t.group(2) or "1").replace("D", "E")) * (-1.0 if t.group(1) == "-" else 1.0)
            i = int(t.group(4))
            for k, x in enumerate([float(k == i - 1) for k in range(ngraphs)]
                                  if t.group(3) == "AMP" else temps[i]):
                total[k] += c * x
        (temps if m.group(1) == "TMP_JAMP" else flows)[int(m.group(2))] = total
    assert sorted(flows) == list(range(1, ncolor + 1)), f"{pdir}: JAMP() {sorted(flows)}"
    return [[flows[f][k] for f in range(1, ncolor + 1)] for k in range(ngraphs)]


def check_flow_coefficients(pdir: str, coefs: list, per_point: list) -> None:
    """Every JAMP() the driver printed is the sum the coefficients say."""
    entries = [h for point in per_point for h in point]
    scale = max(abs(complex(*j)) for h in entries for j in h["jamps"])
    for h in entries:
        for f, jamp in enumerate(h["jamps"]):
            total = sum(c[f] * complex(*a) for c, a in zip(coefs, h["amps"]))
            assert abs(total - complex(*jamp)) < 1e-12 * scale, f"{pdir}: JAMP({f + 1})"


def bank(row: Row, args) -> None:
    dirs = run_madgraph(row, os.path.abspath(args.work))
    rng = random.Random(20270101 + row.seed)
    subs = []
    for line, sub, pdir in zip(row.lines, row.subs, dirs):
        ngraphs, ncolor, hels = read_matrix(pdir)
        card = os.path.abspath(os.path.join(pdir, "..", "..", "Cards", "param_card.dat"))
        if row.card_edits:
            card = edit_card(card, row.card_edits)
        exe = build_driver(pdir, ngraphs, ncolor)
        pts, exchanges = sub_points(row, sub, read_masses(card), rng)
        per_point = evaluate(exe, card, pts, hels)
        with open(os.path.join(pdir, "matrix.f")) as f:
            src = f.read()
        graphs = read_graphs(pdir, ngraphs, 2 + len(sub.pdgs_out), row.stitched)
        if ncolor == 1:
            for k, c in enumerate(read_jamp_coefficients(pdir, ngraphs)):
                graphs[k]["jamp_coefficient"] = c
        else:
            coefs = read_flow_coefficients(pdir, ngraphs, ncolor)
            check_flow_coefficients(pdir, coefs, per_point)
            for k, c in enumerate(coefs):
                graphs[k]["jamp_coefficients"] = c
        subs.append({
            "process": line,
            "directory": os.path.basename(pdir),
            "iden": int(re.search(r"DATA\s+IDEN\s*/\s*(\d+)\s*/", src).group(1)),
            "pdgs_in": sub.pdgs_in,
            "pdgs_out": sub.pdgs_out,
            "graphs": graphs,
            "helicities": hels,
            "exchanges": exchanges,
            "points": [
                {"momenta": pt,
                 "m2": [h["m2"] for h in per_point[i]],
                 **({"jamp": [h["jamps"][0] for h in per_point[i]]} if ncolor == 1
                    else {"jamps": [h["jamps"] for h in per_point[i]]}),
                 "amps": [h["amps"] for h in per_point[i]]}
                for i, pt in enumerate(pts)
            ],
        })
    with open(card) as f:
        card_lines = f.read().splitlines()
    table = {
        "key": row.key,
        "lines": row.lines,
        "ufo": None if row.model in (None, HNL) else f"validation/ufo/{row.model}",
        **({"external_ufo": {"name": HNL, **HNL_SOURCE}} if row.model == HNL else {}),
        "bwcutoff": 15.0,
        "param_card": card_lines,
        "subprocesses": subs,
    }
    path = args.out or os.path.join(TABLE_DIR, f"{row.key}.json")
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    with open(path, "w") as f:
        json.dump(table, f, separators=(",", ":"))
        f.write("\n")
    for s in subs:
        print(f"{row.key}: {s['directory']}: {len(s['graphs'])} graphs, {len(s['points'])} "
              f"points, {len(s['helicities'])} helicities, IDEN {s['iden']}")
        for k, g in enumerate(s["graphs"]):
            print(f"  AMP({k + 1}) {g['routine']} " + "; ".join(
                f"{p['spin']}{p['legs']} {p['mass']}" + (" stitched" if p["stitched"] else "")
                + (" VETOED" if p["vetoed"] else "") for p in g["propagators"]))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("key", nargs="+", help="row keys, or `all`")
    ap.add_argument("--work", default=DEFAULT_WORK)
    ap.add_argument("--out", help="write the one table here instead of the committed location")
    args = ap.parse_args()
    keys = args.key
    if keys == ["all"]:
        keys = sorted(ROWS)
        if not os.path.isdir(os.path.join(MODELS_DIR, HNL)):
            print(f"{HNL} is not staged under {MODELS_DIR}: its rows keep their committed "
                  "tables", file=sys.stderr)
            keys = [k for k in keys if ROWS[k].model != HNL]
    unknown = [k for k in keys if k not in ROWS]
    if unknown:
        ap.error(f"no row {unknown}")
    if args.out and len(keys) != 1:
        ap.error("--out names one table")
    for key in keys:
        bank(ROWS[key], args)


if __name__ == "__main__":
    main()
