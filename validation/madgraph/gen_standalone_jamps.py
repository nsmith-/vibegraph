#!/usr/bin/env python3
"""Bank MadGraph standalone per-helicity, per-flow JAMPs for processes that sit
outside the MadEvent-backed amplitude rows.

`gen_amplitude_tables.py` banks its tables from a MadEvent work area: a
`launch`ed process directory, its unweighted events and its channel mapping.
Some of what the amplitude gate has to see needs none of that — a process whose
only question is its colour-ordered amplitudes at a few phase-space points —
and a MadEvent integration of it would be the expensive part of the reference
for no gain. This script generates such a process with `output standalone`,
compiles its `MATRIX` against a small Fortran driver, and writes, per point and
per helicity in MadGraph's own NHEL table:

  * the colour-summed |M|^2 of that helicity (MATRIX's own return value), and
  * JAMP(1..NCOLOR), the per-flow amplitudes, copied out of MATRIX by a COMMON
    block patched in after MadGraph builds them.

`--amps` adds the per-diagram AMP() to the table for diagnosis, and the Rust
gate does not read them: where a contact vertex has several colour structures
MadGraph writes one AMP() per structure, so its graph list is not our diagram
list, while its JAMP order is the colour basis the Rust gate already pairs flow
by flow. A row that sets `bank_amps` always carries the AMP(), with JAMP(1)'s
coefficient on each beside them, at the points and NHEL entries `amp_points` and
`amp_helicity_stride` select. It is a single-flow row whose graphs the Rust gate
pairs with groups of its own diagrams.

The table carries the param card the numbers were computed with, so the Rust
side binds the same parameters rather than re-deriving them.

Usage:
  python validation/madgraph/gen_standalone_jamps.py gg_to_ggg
  python validation/madgraph/gen_standalone_jamps.py gg_to_ggg --work DIR --amps --out FILE
  python validation/madgraph/gen_standalone_jamps.py all    # every table, in key order

The generated process directory is a build product; `--work` (default
`validation/madgraph/output/standalone`) says where it goes. The committed
table lands in `validation/madgraph/standalone/<key>.json`.

Prerequisites: the pinned MadGraph (`mg5_pinned.sh`) and gfortran on PATH, as
`pixi run -e madgraph` provides; for a SMEFTsim row, the models `build.sh`
stages under `output/models` (or `VG_MODELS_DIR`).
"""

import argparse
import json
import os
import re
import subprocess
import sys
from dataclasses import dataclass

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from gen_amplitude import beam_momenta, rambo  # noqa: E402
from gen_amplitude_tables import join_continuations, parse_jamp_coefficients  # noqa: E402

TABLE_DIR = os.path.join(HERE, "standalone")
DEFAULT_WORK = os.path.join(HERE, "output", "standalone")


# Where `build.sh` stages the vendored UFO models with this repository's restrict
# cards; `VG_MODELS_DIR` points elsewhere (a work area outside the checkout).
MODELS_DIR = os.environ.get("VG_MODELS_DIR", os.path.join(HERE, "output", "models"))
SMEFT = "SMEFTsim_topU3l_MwScheme_UFO"


@dataclass
class Row:
    key: str
    # The MadGraph `generate` line, which is also the process the Rust side
    # enumerates from.
    process: str
    pdgs_in: tuple
    pdgs_out: tuple
    sqrt_s: float
    npoints: int
    seed: int
    # `None` for MadGraph's own `sm`; otherwise the staged model directory and
    # restrict card, `import model <MODELS_DIR>/<model>-<restrict>`.
    model: str | None = None
    restrict: str | None = None
    # The manifest row whose model and restrict card the Rust side loads for a
    # non-`sm` table. A row with a model and no `model_row` names the model
    # directory and restrict card in its table instead.
    model_row: str | None = None
    # Every width set to zero on both sides. MadEvent zeroes the width of a
    # spacelike propagator and this crate follows it; standalone output keeps it,
    # so a process with a massive t-channel line is compared at zero width.
    zero_widths: bool = False
    # Bank AMP(1..NGRAPHS) and their JAMP(1) coefficients. Single-flow rows only.
    bank_amps: bool = False
    # Bank the AMP() at the first `amp_points` points only, and at every
    # `amp_helicity_stride`-th entry of the NHEL table; the JAMPs at every point and
    # helicity. A table with hundreds of graphs and helicities is a few MB a point.
    amp_points: int | None = None
    amp_helicity_stride: int = 1
    # `(block, code, value)` entries set in the param card both sides evaluate.
    card_edits: tuple = ()
    # Evaluate at the parameters MadEvent's Fortran reads rather than the ones
    # standalone output reads: MadGraph's own `write_inc_file` writes
    # `Source/param_card.inc` from the card, and the model's `param_read.inc`
    # includes it, as `output madevent` writes it (`export_v4.py`,
    # `create_param_read`). The two differ for a negative mass: `write_inc_file`
    # negates the width at the mass's code, standalone output only a Majorana
    # fermion's.
    madevent_params: bool = False
    # The model ships with the pinned MadGraph (`research/refs/mg5amcnlo/models/`)
    # rather than being staged by `build.sh`: MadGraph imports it by name, and the
    # Rust side reads it from the submodule with the model's own restrict card.
    bundled: bool = False

    def ufo_paths(self) -> dict:
        """The committed model directory and restrict card, repository-relative,
        looked up the way `build.sh` stages them: an authored card under
        `cards/` first, then the model's own."""
        if self.restrict is None:
            return {"dir": f"validation/ufo/{self.model}", "restrict_card": None}
        if self.bundled:
            model_dir = f"research/refs/mg5amcnlo/models/{self.model}"
            return {"dir": model_dir,
                    "restrict_card": f"{model_dir}/restrict_{self.restrict}.dat"}
        model_dir = f"validation/ufo/{self.model}"
        card_dir = "smeft" if self.model.startswith("SMEFTsim_") else self.model
        card = f"validation/madgraph/cards/{card_dir}/restrict_{self.restrict}.dat"
        if not os.path.isfile(os.path.join(HERE, "..", "..", card)):
            card = f"{model_dir}/restrict_{self.restrict}.dat"
        return {"dir": model_dir, "restrict_card": card}

    def import_model(self) -> str:
        if self.model is None:
            return "sm"
        if self.bundled:
            return f"{self.model}-{self.restrict}"
        if self.restrict is None:
            return os.path.join(MODELS_DIR, self.model)
        return os.path.join(MODELS_DIR, self.model) + f"-{self.restrict}"


# Every coupling order of `vibegraph_toy_boson_UFO`, unrestricted.
BOSON_ORDERS = "QED<=3 NPA<=3 NPB<=3 NPC<=3 NPD<=3 NPE<=3 NPF<=3"


def bilinear_rows() -> list:
    """The rows of `vibegraph_toy_bilinear_UFO`: one graph per fermion bilinear, on a
    neutral and on a charged vertex, beside a vertex with the plain vector coupling.

    Every vertex is reached with both fermions incoming, both outgoing, and with the
    line running from the initial to the final state as a fermion and as an
    antifermion; the charged ones in both charge states. The two four-fermion rows put
    the same vertices at the ends of an exchanged boson, off shell.
    """
    ut, dt, wp, hp, zt, xt, ht = (9000002, 9000001, 9000024, 9000037, 9000023, 9000022,
                                  9000025)
    vector = "QED<=2 " + " ".join(f"NP{a}<=1" for a in "ABCDEFGMNOQ")
    scalar = "QED<=2 " + " ".join(f"NP{a}<=1" for a in "HJKL")
    pdg = {"ut": ut, "ut~": -ut, "dt": dt, "dt~": -dt, "wt+": wp, "wt-": -wp, "hp+": hp,
           "hp-": -hp, "zt": zt, "xt": xt, "ht": ht}
    rows = []
    for tag, boson, orders in [("x", "xt", vector), ("h", "ht", scalar)]:
        rows += [
            (f"uux_to_{tag}z", f"ut ut~ > {boson} zt", orders),
            (f"zu_to_{tag}u", f"zt ut > {boson} ut", orders),
            (f"zux_to_{tag}ux", f"zt ut~ > {boson} ut~", orders),
            (f"z{tag}_to_uux", f"zt {boson} > ut ut~", orders),
        ]
    for tag, boson, orders in [("w", "wt", vector), ("s", "hp", scalar)]:
        rows += [
            (f"udx_to_{tag}pz", f"ut dt~ > {boson}+ zt", orders),
            (f"dux_to_{tag}mz", f"dt ut~ > {boson}- zt", orders),
            (f"zu_to_{tag}pd", f"zt ut > {boson}+ dt", orders),
            (f"zd_to_{tag}mu", f"zt dt > {boson}- ut", orders),
            (f"zux_to_{tag}mdx", f"zt ut~ > {boson}- dt~", orders),
            (f"zdx_to_{tag}pux", f"zt dt~ > {boson}+ ut~", orders),
            (f"z{tag}p_to_udx", f"zt {boson}+ > ut dt~", orders),
            (f"z{tag}m_to_dux", f"zt {boson}- > dt ut~", orders),
        ]
    four = "QED<=2 " + " ".join(f"NP{a}<=2" for a in "ABCDEFGHJKLMNOQ")
    rows += [
        ("uux_to_ddx", "ut ut~ > dt dt~", four),
        ("ud_to_ud", "ut dt > ut dt", four),
    ]
    out = []
    for k, (name, process, orders) in enumerate(rows):
        initial, final = (tuple(pdg[p] for p in side.split()) for side in process.split(" > "))
        out.append(Row(f"{name}_toy_bilinear", f"{process} {orders}", initial, final, 600.0, 2,
                       5460 + k, model="vibegraph_toy_bilinear_UFO", bank_amps=True,
                       amp_points=1))
    # The axial coupling to a boson's momentum beside plain Yukawas alone. The left-handed
    # current keeps their interference, and with it the sign of `NPH` against `QED`, in the
    # helicity-summed |M|^2; beside the vector current of `zt` the sum drops it.
    zero = " ".join(f"NP{a}=0" for a in "ABCDEFGJKLMNOQ")
    out.append(Row("udx_to_hwp_toy_bilinear", f"ut dt~ > ht wt+ QED<=2 NPH<=1 {zero}",
                   (ut, -dt), (ht, wp), 600.0, 3, 5520, model="vibegraph_toy_bilinear_UFO",
                   bank_amps=True, amp_points=1))
    return out


ROWS = {
    r.key: r
    for r in [
        # Five gluons: 25 diagrams, ten of them a four-gluon contact beside a
        # triple-gluon vertex, the smallest multiplicity where a contact is not
        # the whole diagram. 24 flows, 32 helicities.
        Row("gg_to_ggg", "g g > g g g", (21, 21), (21, 21, 21), 500.0, 3, 4041),
        Row("ud_to_wm0z0uu", "u d > w-{0} z{0} u u QCD=0", (2, 1), (-24, 23, 2, 2), 1000.0, 3,
            7151, zero_widths=True),
        Row("ud_to_wmzuu", "u d > w- z u u QCD=0", (2, 1), (-24, 23, 2, 2), 1000.0, 3, 7151,
            zero_widths=True),
        Row("dux_to_wm0z0ddx", "d u~ > w-{0} z{0} d d~ QCD=0", (1, -2), (-24, 23, 1, -1), 1000.0,
            3, 7152, zero_widths=True),
        # A quark line at leg 0: triple-gluon vertices and a four-gluon
        # contact appear only as sources, beside quark-exchange diagrams.
        Row("uux_to_ggg", "u u~ > g g g", (2, -2), (21, 21, 21), 500.0, 3, 4043),
        # The quark-gluon channel with the quark first: the gluon exchange puts a
        # triple-gluon vertex beside the quark line holding leg 0.
        Row("ug_to_ug", "u g > u g", (2, 21), (2, 21), 500.0, 3, 4054),
        # Colourless contacts (WWZZ, WWAZ) beside a lepton line holding leg 0.
        Row("ee_to_wpwmz", "e+ e- > w+ w- z", (-11, 11), (24, -24, 23), 800.0, 3, 4052,
            zero_widths=True),
        # A colourless contact holding leg 0: the WWWW contact beside the photon,
        # Z and Higgs exchanges, whose gauge cancellation fixes its sign.
        Row("wpwm_to_wpwm", "w+ w- > w+ w-", (24, -24), (24, -24), 800.0, 3, 4053,
            zero_widths=True),
        # O_HG's gluon-pair-scalar vertex producing the s-channel Higgs current
        # beside the top line holding leg 0, interfering with QCD.
        Row("ttx_to_gg_chg", "t t~ > g g NP<=1", (6, -6), (21, 21), 800.0, 3, 4056,
            model=SMEFT, restrict="vg_cHG", model_row="gg_to_h_cpeven", zero_widths=True),
        # All-boson contacts of self-conjugate legs, whose momentum count fixes their
        # sign against MadGraph. O_HG's Higgs-three-gluon contact (odd momenta)
        # beside the gluon exchanges through its Higgs-gluon-pair vertex and the
        # triple-gluon vertex.
        Row("gg_to_hg_chg", "g g > h g NP<=1", (21, 21), (25, 21), 800.0, 3, 5104,
            model=SMEFT, restrict="vg_cHG", model_row="gg_to_h_cpeven"),
        # One gluon more: O_HG's Higgs-four-gluon contact (even momenta) beside the
        # three-gluon one and the exchanges. Widths are zero for the spacelike Higgs
        # between two of SMEFTsim's loop-induced Higgs-gluon vertices.
        Row("gg_to_hgg_chg", "g g > h g g NP<=1", (21, 21), (25, 21, 21), 800.0, 3, 5105,
            model=SMEFT, restrict="vg_cHG", model_row="gg_to_h_cpeven", zero_widths=True),
        # O_HGtil's Higgs-three-gluon contact, `Epsilon` with odd momenta: the
        # CP-odd scalar-gluon contact, the structure of an axion-like particle's.
        Row("gg_to_hg_chgtil", "g g > h g NP<=1", (21, 21), (25, 21), 800.0, 3, 5106,
            model=SMEFT, restrict="vg_cHGtil", model_row="gg_to_h_cpodd"),
        # O_G's five-gluon contact (odd momenta) beside its four-gluon contacts
        # (even) and its triple-gluon vertex (odd). Widths are zero for the spacelike
        # Higgs exchanged between SMEFTsim's loop-induced Higgs-gluon vertices.
        Row("gg_to_ggg_cg", "g g > g g g NP<=1", (21, 21), (21, 21, 21), 500.0, 3, 5107,
            model=SMEFT, restrict="vg_cG", model_row="gg_to_gg_cg", zero_widths=True),
        # A W pair at leg 0 beside a final-state lepton line: the neutrino exchange
        # against the photon and Z s-channel, whose diagrams hold leg 0 at a lepton
        # vertex and at the WWV vertex respectively.
        Row("wpwm_to_epem", "w+ w- > e+ e-", (24, -24), (-11, 11), 500.0, 3, 4049,
            zero_widths=True),
        # The tau Yukawa's s-channel Higgs, whose diagrams carry both Yukawas and
        # the only tree-level Higgs self-coupling of a 2 -> 3 SM process here.
        Row("tata_to_ttxh", "ta+ ta- > t t~ h", (-15, 15), (6, -6, 25), 1000.0, 3, 4061),
        # A second Higgs off the top line: final-state top lines of Yukawa vertices
        # alone across zero, one and two propagators, all in one sum.
        Row("tata_to_ttxhh", "ta+ ta- > t t~ h h", (-15, 15), (6, -6, 25, 25), 1500.0, 3, 4062),
        # The Standard Model's own all-Yukawa line: t/u-channel b exchange (one
        # propagator) beside the triple-Higgs annihilation (none).
        Row("bbx_to_hh", "b b~ > h h", (5, -5), (25, 25), 500.0, 3, 4063),
        # The rest of the W-pair-initiated fermion-pair family: the leg order
        # reversed, and a quark line in place of the lepton line.
        Row("wmwp_to_emep", "w- w+ > e- e+", (-24, 24), (11, -11), 500.0, 3, 5001,
            zero_widths=True),
        Row("wpwm_to_uux", "w+ w- > u u~", (24, -24), (2, -2), 500.0, 3, 5002,
            zero_widths=True),
        # A colourless vector at leg 0 on a mixed lepton line: the W-exchange
        # diagram holds leg 0 at the WWZ vertex, the other two at a lepton vertex.
        Row("wpem_to_zve", "w+ e- > z ve", (24, 11), (23, 12), 500.0, 3, 5020,
            zero_widths=True),
        # The photon at leg 0: s-channel W through the AWW vertex beside the
        # electron exchange.
        Row("aem_to_wmve", "a e- > w- ve", (22, 11), (-24, 12), 500.0, 3, 5022,
            zero_widths=True),
        # One graph set under two leg orders. With the W at leg 0 the top and bottom
        # exchanges hold it at the Wtb vertex; with the Higgs at leg 0, at the Yukawa
        # vertex. The s-channel W diagram holds leg 0 at the WWH vertex in both.
        Row("wph_to_tbx", "w+ h > t b~", (24, 25), (6, -5), 800.0, 3, 5023,
            zero_widths=True),
        Row("hwp_to_tbx", "h w+ > t b~", (25, 24), (6, -5), 800.0, 3, 5025,
            zero_widths=True),
        # A Z pair at leg 0: the s-channel Higgs (the ZZH vertex holding leg 0, top
        # Yukawa as the scalar source) beside the top exchange.
        Row("zz_to_ttx", "z z > t t~", (23, 23), (6, -6), 800.0, 3, 5026,
            zero_widths=True),
        # A scalar at leg 0: the triple-Higgs vertex holding it beside the top
        # exchange, which holds it at the Yukawa vertex.
        Row("hh_to_ttx", "h h > t t~", (25, 25), (6, -6), 800.0, 3, 5024,
            zero_widths=True),
        # A gluon at leg 0: the triple-gluon vertex holding it beside the quark
        # exchange, the coloured analogue of `w+ w- > u u~`.
        Row("gg_to_uux", "g g > u u~", (21, 21), (2, -2), 500.0, 3, 5006),
        # 2 -> 3 with a W pair at leg 0: a final-state lepton line beside a Z
        # emitted from it, from the s-channel boson or from a WWZ/WWZZ vertex.
        Row("wpwm_to_epemz", "w+ w- > e+ e- z", (24, -24), (-11, 11, 23), 800.0, 3, 5028,
            zero_widths=True),
        # 2 -> 3 with a W pair at leg 0 and a gluon off the final-state quark line.
        Row("wpwm_to_uuxg", "w+ w- > u u~ g", (24, -24), (2, -2, 21), 800.0, 3, 5045,
            zero_widths=True),
        # Bhabha scattering through the four-lepton contacts: every contact joins
        # one flavour, so the s- and t-channel pairings of one vertex interfere with
        # each other and with photon and Z exchange in both channels. Widths are
        # zero for the spacelike Z.
        Row("ee_to_ee_4f", "e+ e- > e+ e- NP<=1", (-11, 11), (-11, 11), 500.0, 4, 4064,
            model=SMEFT, restrict="vg_c4l", model_row="ee_to_mumu_4f", zero_widths=True,
            bank_amps=True),
        # The top Yukawa spelled as SMEFTsim spells it, a bare `Identity(2,1)`
        # (`FFS2`), with the Higgs emitted off the final-state top pair: rooted as a
        # fermion current whose wrapped leg sits on that crossed line, beside
        # Higgsstrahlung. The only non-zero Wilson coefficient touches the b, so
        # every diagram is the Standard Model's. `SMHLOOP=0` drops the loop-induced
        # h-gamma-gamma and h-Z-gamma vertices, whose Fortran couplings MadGraph
        # writes from seven-digit literals.
        Row("ee_to_ttxh_identity", "e+ e- > t t~ h NP<=1 SMHLOOP=0", (-11, 11), (6, -6, 25),
            1000.0, 3, 4071, model=SMEFT, restrict="vg_cbH", model_row="bbx_to_h_identity",
            bank_amps=True),
        # The same process under MadGraph's own `sm`, whose top Yukawa is `FFS4`
        # (ProjM + ProjP): the control for the `Identity` spelling above.
        Row("ee_to_ttxh", "e+ e- > t t~ h", (-11, 11), (6, -6, 25), 1000.0, 3, 4072,
            bank_amps=True),
        # The toy model's bare `Identity` and bare `Gamma5` Yukawas emitted off a
        # final-state quark pair, beside the vector exchange and emission off the
        # initial lepton line: scalar and pseudoscalar currents rooted on a crossed
        # line in one sum.
        Row("ll_to_qqxs_toy_yukawa", "lt~ lt > qt qt~ st NP<=3 NPCP<=3",
            (-9000011, 9000011), (9000004, -9000004, 9000025), 600.0, 3, 4073,
            model="vibegraph_toy_UFO", restrict="yukawa", model_row="ll_to_qqx_toy_yukawa",
            bank_amps=True),
        # The toy scalar's cubic self-coupling, plain (`SSS1`) and derivative
        # (`SSSD`, under its own coupling order so each is a diagram of its own),
        # producing the s-channel scalar current beside t- and u-channel lepton
        # exchange.
        Row("ll_to_ss_toy_dscalar", "lt~ lt > st st NP<=2 NPD<=1",
            (-9000011, 9000011), (9000025, 9000025), 500.0, 3, 4074,
            model="vibegraph_toy_UFO", restrict="dscalar", bank_amps=True),
        # The same vertices with a scalar as leg 0: the t-channel scalar exchange
        # holds it at the cubic vertex, beside s- and u-channel lepton exchange.
        # Widths are zero for the spacelike scalar.
        Row("sl_to_sl_toy_dscalar", "st lt > st lt NP<=2 NPD<=1",
            (9000025, 9000011), (9000025, 9000011), 500.0, 3, 4075,
            model="vibegraph_toy_UFO", restrict="dscalar", zero_widths=True, bank_amps=True),
        # SMEFTsim's derivative Higgs self-couplings (`SSS3` from O_Hbox, `SSS2` from
        # O_HDD) beside the Standard Model's `SSS1`, each its own diagram: the
        # s-channel Higgs current off an initial top pair, beside t- and u-channel
        # top exchange. Widths are zero for the spacelike top.
        Row("ttx_to_hh_chbox", "t t~ > h h NP<=1", (6, -6), (25, 25), 800.0, 3, 4076,
            model=SMEFT, restrict="vg_cHbox", zero_widths=True, bank_amps=True),
        # The same vertex with a Higgs on leg 0: the t-channel Higgs exchange holds
        # it at the derivative vertex, beside s- and u-channel top exchange. Widths
        # are zero for the spacelike Higgs.
        Row("ht_to_ht_chbox", "h t > h t NP<=1", (25, 6), (25, 6), 800.0, 3, 4077,
            model=SMEFT, restrict="vg_cHbox", zero_widths=True, bank_amps=True),
        # Four Higgs bosons: the derivative quartic contacts (`SSSS3`, `SSSS2`) beside
        # the plain one, and s-, t- and u-channel Higgs exchange with one derivative
        # cubic vertex at either end. Widths are zero for the spacelike Higgs.
        Row("hh_to_hh_chbox", "h h > h h NP<=1", (25, 25), (25, 25), 800.0, 8, 4078,
            model=SMEFT, restrict="vg_cHbox", zero_widths=True, bank_amps=True),
        # The rows below are O_W (`vg_cW`) probes at zero widths: the loop-induced
        # photon-Z-Higgs and photon-photon-Higgs vertices (`VVS4`, `GC_303`/`GC_299`,
        # coupling order SMHLOOP) in each role, and O_W's five-vector contacts.
        # MadGraph's Fortran writes `GC_303` and `GC_299` at seven significant
        # digits, so every graph carrying them is 1.2e-8 or 2.8e-8 off in modulus.
        # The rows carrying them bank AMP(), so the Rust gate can name those graphs
        # and hold everything else at rounding.
        #
        # Controls: O_W's four-vector contacts (WWWW, WWZZ) holding leg 0, beside
        # the photon, Z and Higgs exchanges with O_W's triple-gauge structures.
        Row("wpwm_to_wpwm_cw", "w+ w- > w+ w- NP<=1", (24, -24), (24, -24), 800.0, 3, 4071,
            model=SMEFT, restrict="vg_cW", model_row="wpwm_to_wpwmz_cw", zero_widths=True),
        Row("wpwm_to_zz_cw", "w+ w- > z z NP<=1", (24, -24), (23, 23), 800.0, 3, 4072,
            model=SMEFT, restrict="vg_cW", model_row="wpwm_to_wpwmz_cw", zero_widths=True),
        # The WWAZ contact, and the photon-Z-Higgs vertex producing the off-shell
        # Higgs from the external photon and Z.
        Row("wpwm_to_az_cw", "w+ w- > a z NP<=1", (24, -24), (22, 23), 800.0, 3, 4073,
            model=SMEFT, restrict="vg_cW", model_row="wpwm_to_wpwmz_cw", zero_widths=True,
            bank_amps=True),
        # The photon-Z-Higgs vertex holding leg 0, the photon, in the Higgs
        # s-channel diagram.
        Row("az_to_wpwm_cw", "a z > w+ w- NP<=1", (22, 23), (24, -24), 800.0, 3, 4075,
            model=SMEFT, restrict="vg_cW", model_row="wpwm_to_wpwmz_cw", zero_widths=True,
            bank_amps=True),
        # The same for the photon-photon-Higgs vertex.
        Row("aa_to_wpwm_cw", "a a > w+ w- NP<=1", (22, 22), (24, -24), 800.0, 3, 4078,
            model=SMEFT, restrict="vg_cW", model_row="wpwm_to_wpwmz_cw", zero_widths=True,
            bank_amps=True),
        # The amplitude row `wpwm_to_wpwmz_cw` itself: O_W's two five-vector
        # contacts each the whole of one diagram, the photon-Z-Higgs vertex
        # producing a Higgs or a photon current, and the four-vector contacts as
        # sources. MadGraph standalone numbers its AMP() as the MadEvent export of
        # the amplitude row does.
        Row("wpwm_to_wpwmz_cw", "w+ w- > w+ w- z NP<=1", (24, -24), (24, -24, 23), 500.0, 4,
            4074, model=SMEFT, restrict="vg_cW", model_row="wpwm_to_wpwmz_cw",
            zero_widths=True,
            bank_amps=True, amp_points=1),
        # Its photon twin: the WWWW-photon five-vector contacts, and the
        # photon-photon-Higgs vertex beside the photon-Z-Higgs one.
        Row("wpwm_to_wpwma_cw", "w+ w- > w+ w- a NP<=1", (24, -24), (24, -24, 22), 500.0, 3,
            4077, model=SMEFT, restrict="vg_cW", model_row="wpwm_to_wpwmz_cw",
            zero_widths=True,
            bank_amps=True, amp_points=1),
        # The five-vector contacts as sources: the s-channel photon or Z off the
        # electron line, which holds leg 0, ends on a WWWW-photon/Z contact.
        Row("ee_to_wpwmwpwm_cw", "e+ e- > w+ w- w+ w- NP<=1", (-11, 11), (24, -24, 24, -24),
            1000.0, 3, 4076, model=SMEFT, restrict="vg_cW", model_row="wpwm_to_wpwmz_cw",
            zero_widths=True,
            bank_amps=True, amp_points=1, amp_helicity_stride=3),
        # The gluon-initiated half of t t~ + jet: a four-gluon contact beside the
        # top line, where the contact's three colour structures meet its three
        # Lorentz structures. The top exchanged between the two beam gluons is
        # spacelike, so widths are zeroed as for the other massive t-channel rows.
        Row("gg_to_ttxg", "g g > t t~ g", (21, 21), (6, -6, 21), 1000.0, 3, 4064,
            zero_widths=True),
        # The quark-gluon half of t t~ + jet, the gluon either radiated off the
        # light-quark line or attached to the top pair through a triple-gluon
        # vertex. MadEvent's own subprocess puts the gluon first (`g u`, and `g u~`
        # beside it); `u g` is the same amplitude with the beams swapped.
        Row("ug_to_ttxu", "u g > t t~ u", (2, 21), (6, -6, 2), 1000.0, 3, 4065,
            zero_widths=True),
        Row("gu_to_ttxu", "g u > t t~ u", (21, 2), (6, -6, 2), 1000.0, 3, 4066,
            zero_widths=True),
        Row("gux_to_ttxux", "g u~ > t t~ u~", (21, -2), (6, -6, -2), 1000.0, 3, 4067,
            zero_widths=True),
        # Quark annihilation into t t~ + gluon: the gluon off either quark line or
        # off the s-channel gluon through a triple-gluon vertex. Every t-channel
        # line here is a light quark or gluon; the top lines are timelike, so
        # zeroing widths only removes the timelike top width from both sides.
        Row("uux_to_ttxg", "u u~ > t t~ g", (2, -2), (6, -6, 21), 1000.0, 3, 4068,
            zero_widths=True),
        # A gluon off the initial quark line of a four-quark contact: the contact
        # produces the off-shell quark current the emission vertex closes, in both
        # colour contractions, beside the s-channel gluon with the gluon off either
        # quark line or off the triple-gluon vertex.
        Row("uux_to_ttxg_4f", "u u~ > t t~ g NP<=1", (2, -2), (6, -6, 21), 1000.0, 3, 5101,
            model=SMEFT, restrict="vg_c4q", model_row="uux_to_ttx_4f", zero_widths=True),
        # A photon off either line of the tensor four-fermion contact (`O_leQt3`):
        # the contact, read through the tensor path, produces the off-shell lepton
        # or top current the emission closes. `SMHLOOP=0` drops the loop-induced
        # Higgs-photon vertices and their seven-digit Fortran couplings.
        Row("tata_to_ttxa_tensor4f", "ta+ ta- > t t~ a NP<=1 SMHLOOP=0", (-15, 15),
            (6, -6, 22), 1000.0, 3, 5102, model=SMEFT, restrict="vg_cleQt3",
            model_row="tata_to_ttx_tensor4f", bank_amps=True),
        # The same operator's charged contact `vt~ ta- b~ t`, beside a W exchange, in both
        # charge states.
        Row("bvt_to_tta_tensor4f", "b vt > t ta- NP<=1 SMHLOOP=0", (5, 16), (6, 15),
            1000.0, 3, 5538, model=SMEFT, restrict="vg_cleQt3",
            model_row="tata_to_ttx_tensor4f", zero_widths=True, bank_amps=True),
        Row("tta_to_bvt_tensor4f", "t ta- > b vt NP<=1 SMHLOOP=0", (6, 15), (5, 16),
            1000.0, 3, 5539, model=SMEFT, restrict="vg_cleQt3",
            model_row="tata_to_ttx_tensor4f", zero_widths=True, bank_amps=True),
        # The scalar operator on the same contact, interfering with the tensor: real
        # coefficients, then complex ones. MadGraph draws the contact once per coupling
        # order, so the rows compare its one colour flow and not the graphs.
        Row("bvt_to_tta_contact_real", "b vt > t ta- NP<=1 SMHLOOP=0", (5, 16), (6, 15),
            1000.0, 3, 5540, model=SMEFT, restrict="vg_cleQt13",
            zero_widths=True),
        Row("bvt_to_tta_contact_complex", "b vt > t ta- NP<=1 SMHLOOP=0", (5, 16), (6, 15),
            1000.0, 3, 5541, model=SMEFT, restrict="vg_cleQt13Im",
            zero_widths=True),
        # A negative Z mass, at the parameters MadEvent's Fortran reads: MadGraph's
        # `write_inc_file` negates WZ beside it, so the s-channel Z keeps a
        # positive M*Gamma. Just below the pole the width carries most of the Z
        # propagator's phase, so a wrong width sign turns the Z diagram against
        # the photon's.
        # The rows below use `vg_nodipole`: the model's own all-on card with every
        # dipole operator zero. A third-generation four-quark contact (`t~ b b~ t`,
        # SMEFTsim's `V_753`) whose structures pair its spinors two ways and couple
        # each colour structure through one pairing only: each fermion-flow group's
        # diagrams carry only the colour chains that group couples, beside QCD,
        # electroweak s-channel and t-channel W exchange. Widths are zero for the
        # spacelike W.
        Row("bbx_to_ttx_4f_nodipole", "b b~ > t t~ NP<=1", (5, -5), (6, -6), 1000.0, 3, 5108,
            model=SMEFT, restrict="vg_nodipole", zero_widths=True),
        # The same-flavour pairing of a four-quark contact (`u~ b b~ u`, SMEFTsim's
        # `V_787`/`V_788`): its vector-vector structures pair slots (2,3)(4,1), so the
        # off-shell quark current toward the gluon emission is rooted at slot 4 and,
        # against an incoming antiquark at slot 1, re-rooted across the b pair.
        # `SMHLOOP=0` drops the loop-induced Higgs-gluon vertices and their
        # seven-digit Fortran couplings.
        Row("uux_to_bbxg_4f_nodipole", "u u~ > b b~ g NP<=1 SMHLOOP=0", (2, -2), (5, -5, 21),
            1000.0, 3, 5112, model=SMEFT, restrict="vg_nodipole"),
        # Six quarks with no charged current between the two produced pairs: the
        # light-light, light-third-generation and charm contacts beside QCD and
        # electroweak exchange. Widths are zero for the spacelike W.
        Row("uux_to_ttxccx_4f_nodipole", "u u~ > t t~ c c~ NP<=1 SMHLOOP=0", (2, -2),
            (6, -6, 4, -4), 1000.0, 3, 5111, model=SMEFT, restrict="vg_nodipole",
            zero_widths=True),
        # The six-quark process both contacts above meet in: four flavours, with the
        # `t~ b b~ t` contact beside the `u~ b b~ u` one. Widths are zero for the
        # spacelike W.
        Row("uux_to_ttxbbx_4f_nodipole", "u u~ > t t~ b b~ NP<=1 SMHLOOP=0", (2, -2),
            (6, -6, 5, -5), 1000.0, 3, 5110, model=SMEFT, restrict="vg_nodipole",
            zero_widths=True),
        Row("ee_to_mumu_negmz", "e+ e- > mu+ mu-", (-11, 11), (-13, 13), 90.0, 3, 5103,
            card_edits=(("mass", 23, -91.188),), madevent_params=True, bank_amps=True),
        # The rows below put SMEFTsim's momentum-slashed dipole chains (two gammas,
        # `[γ^μ, p̸]`) on a quark line read against the vertex's arrow: an
        # initial-state pair, or a line from an initial to a final state. The
        # bilinear then reads the chain from its column end, in reverse order.
        #
        # O_bB alone on the annihilating b pair, the dipole vertex beside the
        # gauge coupling through the same s-channel photon and Z.
        Row("bbx_to_epem_cbb", "b b~ > e+ e- NP<=1", (5, -5), (-11, 11), 500.0, 3, 5113,
            model=SMEFT, restrict="vg_cbB", bank_amps=True),
        # O_tB alone on an annihilating top pair.
        Row("ttx_to_epem_ctb", "t t~ > e+ e- NP<=1", (6, -6), (-11, 11), 800.0, 3, 5114,
            model=SMEFT, restrict="vg_ctB", bank_amps=True),
        # A gluon off the annihilating b pair: the O_bB vertex is the amplitude
        # contraction in some diagrams and produces the off-shell b current toward the
        # gluon emission in others, so the two readings of one chain meet in one sum.
        Row("bbx_to_epemg_cbb", "b b~ > e+ e- g NP<=1", (5, -5), (-11, 11, 21), 500.0, 3,
            5115, model=SMEFT, restrict="vg_cbB", bank_amps=True),
        # Every third-generation quark dipole in both CP parities on `b b~ > t t~`:
        # the b line annihilates, the t line is crossed, and the t-channel W joins
        # the two on lines from an initial to a final state, with the one-chirality
        # chains FFV10 and FFV4 of O_tW and O_bW. Widths are zero for the spacelike W.
        Row("bbx_to_ttx_tbdipole", "b b~ > t t~ NP<=1", (5, -5), (6, -6), 1000.0, 3, 5116,
            model=SMEFT, restrict="vg_tbdipole", zero_widths=True),
        # The same dipoles on an annihilating t b~ pair through the s-channel W. With
        # the b massless the O_tW and O_bW graphs are proportional to the gauge
        # graph at every helicity, so no graph pairing is banked: the flow carries it.
        Row("tbx_to_vlep_tbdipole", "t b~ > ve e+ NP<=1", (6, -5), (12, -11), 800.0, 3, 5117,
            model=SMEFT, restrict="vg_tbdipole"),
        # The W dipoles' CP-odd parts alone, each a real coupling on a one-chirality
        # chain whose Hermitian partner carries it on the other chirality, on a
        # crossed top line.
        Row("vlep_to_tbx_ctwim", "ve e+ > t b~ NP<=1", (12, -11), (6, -5), 800.0, 3, 5118,
            model=SMEFT, restrict="vg_ctWIm", bank_amps=True),
        Row("vlep_to_tbx_cbwim", "ve e+ > t b~ NP<=1", (12, -11), (6, -5), 800.0, 3, 5119,
            model=SMEFT, restrict="vg_cbWIm", bank_amps=True),
        # tW production under the CP-even W dipoles. The b line runs from the
        # initial b to the final t, against the W vertex's arrow, and the dipole
        # vertex produces the off-shell b (s-channel) or top (t-channel) current in
        # some rootings and closes the amplitude in others: both beam orders, so the
        # canonical root falls on different vertices.
        Row("bg_to_twm_ctw", "b g > t w- NP<=1 SMHLOOP=0", (5, 21), (6, -24), 800.0, 3, 5122,
            model=SMEFT, restrict="vg_ctW", zero_widths=True, bank_amps=True),
        Row("gb_to_twm_cbw", "g b > t w- NP<=1 SMHLOOP=0", (21, 5), (6, -24), 800.0, 3, 5123,
            model=SMEFT, restrict="vg_cbW", zero_widths=True, bank_amps=True),
        # The charge-conjugate channel.
        Row("bxg_to_txwp_ctw", "b~ g > t~ w+ NP<=1 SMHLOOP=0", (-5, 21), (-6, 24), 800.0, 3,
            5124, model=SMEFT, restrict="vg_ctW", zero_widths=True, bank_amps=True),
        # O_tW on an annihilating top pair into a W pair: the t-channel b between the
        # two W vertices puts the dipole on a vertex that produces the off-shell b
        # in one diagram and closes the amplitude in its mirror, beside the photon and
        # Z dipoles, the colourless `t~ t W- W+` contact (FFVV3) and the Higgs exchange.
        Row("ttx_to_wpwm_ctw", "t t~ > w+ w- NP<=1 SMHLOOP=0", (6, -6), (24, -24), 800.0, 3,
            5125, model=SMEFT, restrict="vg_ctW", zero_widths=True, bank_amps=True),
        # O_tG in both CP parities on an annihilating top pair: the two-gluon
        # contacts (FFVV3, and FFVV1 with a `Gamma5`) are two-gamma chains with no
        # momentum, closed into the amplitude on a line read against the vertex's
        # arrow, beside the top-gluon dipole chains and QCD. Widths are zero for the
        # spacelike top. `SMHLOOP=0` drops the loop-induced Higgs-gluon vertices and
        # their seven-digit Fortran couplings.
        Row("ttx_to_gg_ctg", "t t~ > g g NP<=1 SMHLOOP=0", (6, -6), (21, 21), 800.0, 3, 5120,
            model=SMEFT, restrict="vg_ctG", zero_widths=True),
        # The crossed mirror: the same contacts on a final-state top pair.
        Row("gg_to_ttx_ctg", "g g > t t~ NP<=1 SMHLOOP=0", (21, 21), (6, -6), 800.0, 3, 5121,
            model=SMEFT, restrict="vg_ctG", zero_widths=True),
        # O_tG on t t~ h: the quark-gluon-pair contact with a Higgs beside it
        # (FFVVS, the `v -> v + h` partner of the `t~ t g g` contact), beside the
        # contact itself, the top-gluon dipole chains and QCD with the Higgs off the
        # top line. Widths are zero for the spacelike top.
        Row("gg_to_ttxh_ctg", "g g > t t~ h NP<=1 SMHLOOP=0", (21, 21), (6, -6, 25), 1000.0, 3,
            5126, model=SMEFT, restrict="vg_ctG", zero_widths=True),
        # Bhabha with its outgoing legs listed particle first: the s-channel holds
        # an initial-state and a final-state line, the t-channel two mixed lines,
        # and their relative sign must not depend on the order the legs are listed
        # in. Widths are zero for the spacelike Z.
        Row("ee_to_emep", "e+ e- > e- e+", (-11, 11), (11, -11), 500.0, 3, 5201,
            zero_widths=True),
        # The same pairings with the antiquark first in the initial state and the
        # quark first in the final state, two flows.
        Row("uxu_to_uux", "u~ u > u u~", (-2, 2), (2, -2), 500.0, 3, 5202),
        # Two final-state lines paired two ways: (t t~)(b b~) through gluons,
        # photons and Z, (t b~)(b t~) through a W joining them.
        Row("uux_to_ttxbbx_qed2", "u u~ > t t~ b b~ QED<=2", (2, -2), (6, -6, 5, -5),
            1000.0, 3, 5203, zero_widths=True),
        # Stop pair production in the MSSM: the squark-squark-gluon-gluon contact,
        # whose two colour structures are each a product of two generators joined by
        # a summed fundamental index, beside the s-channel gluon and the t- and
        # u-channel stop. Widths are zero for the spacelike stop.
        Row("gg_to_t1t1x_mssm", "g g > t1 t1~", (21, 21), (1000006, -1000006), 2000.0, 3,
            5301, model="MSSM_SLHA2", restrict="default", bundled=True, zero_widths=True),
        # The quark-initiated channel, with no contact: at MadGraph's default
        # coupling orders the s-channel gluon is its one graph.
        Row("uux_to_t1t1x_mssm", "u u~ > t1 t1~", (2, -2), (1000006, -1000006), 2000.0, 3,
            5302, model="MSSM_SLHA2", restrict="default", bundled=True, zero_widths=True),
        # Majorana fermions in the toy model, every parameter at its default (no
        # restrict card). Two final-state `nt`: the s-channel vector reaching the
        # `nt nt` pair, beside the t- and u-channel scalar on two lines joining a
        # Dirac lepton to a Majorana end. Widths are zero for the spacelike scalar.
        Row("ll_to_ntnt_toy_majorana", "lt~ lt > nt nt", (-9000011, 9000011),
            (9000022, 9000022), 500.0, 3, 5401, model="vibegraph_toy_majorana_UFO",
            zero_widths=True, bank_amps=True),
        # A Majorana propagator only, on a line whose ends are a lepton and its
        # antiparticle.
        Row("ll_to_scscx_toy_majorana", "lt~ lt > sc sc~", (-9000011, 9000011),
            (9000015, -9000015), 500.0, 3, 5402, model="vibegraph_toy_majorana_UFO",
            zero_widths=True, bank_amps=True),
        # Two Majorana ends joined through a Dirac propagator: a final-state line
        # whose vertices each pair a Majorana with the Dirac lepton.
        Row("scscx_to_ntnt_toy_majorana", "sc sc~ > nt nt", (9000015, -9000015),
            (9000022, 9000022), 500.0, 3, 5403, model="vibegraph_toy_majorana_UFO",
            zero_widths=True, bank_amps=True),
        # An initial-state Majorana on a line to a final-state one, and on a line to
        # a final-state lepton.
        Row("ntl_to_ntl_toy_majorana", "nt lt > nt lt", (9000022, 9000011),
            (9000022, 9000011), 500.0, 3, 5404, model="vibegraph_toy_majorana_UFO",
            zero_widths=True, bank_amps=True),
        # Two initial-state Majoranas annihilating.
        Row("ntnt_to_llx_toy_majorana", "nt nt > lt lt~", (9000022, 9000022),
            (9000011, -9000011), 500.0, 3, 5405, model="vibegraph_toy_majorana_UFO",
            zero_widths=True, bank_amps=True),
        # The vector emitted off the Majorana line of `lt~ lt > nt nt`: Majorana
        # propagators between the vector vertex and the scalar ones.
        Row("ll_to_ntntvt_toy_majorana", "lt~ lt > nt nt vt", (-9000011, 9000011),
            (9000022, 9000022, 9000023), 1000.0, 3, 5406, model="vibegraph_toy_majorana_UFO",
            zero_widths=True, bank_amps=True),
        # A charged scalar on a chiral vertex whose two projectors carry different
        # couplings, between two different Dirac fermions: twice on one line beside
        # an s-channel vector, and with the vector attached to the line on either
        # side of it. Widths are zero for the spacelike lines.
        Row("ffx_to_hchc_toy_chiral", "ft ft~ > hc+ hc-", (9000031, -9000031),
            (9000037, -9000037), 700.0, 3, 5441, model="vibegraph_toy_chiral_UFO",
            zero_widths=True, bank_amps=True),
        Row("vb_to_fhc_toy_chiral", "vt bt > ft hc-", (9000033, 9000032),
            (9000031, -9000037), 700.0, 3, 5442, model="vibegraph_toy_chiral_UFO",
            zero_widths=True, bank_amps=True),
        # An amplitude `==` on an order one vertex carries a negative power of: MadGraph
        # keeps 9 of the 12 diagrams whose total is 1, dropping those whose negative
        # vertex is added after the running sum has passed 1.
        Row("ffx_to_xwxwxw_qed1_toy_negorder", "fw~ fw > xw xw xw QED==1",
            (-9000111, 9000111), (9000135,) * 3, 700.0, 3, 5443,
            model="vibegraph_toy_negorder_UFO", zero_widths=True, bank_amps=True),
        # A charged Higgs beside a W from a bottom pair: the pseudoscalar's `A0 W H` vertex has
        # a real coupling beside the imaginary `h W H` of the other graphs.
        Row("bbx_to_wphm_mssm", "b b~ > w+ h-", (5, -5), (24, -37), 1000.0, 3, 5430,
            model="MSSM_SLHA2", restrict="default", bundled=True, zero_widths=True,
            bank_amps=True),
        Row("bbx_to_wmhp_mssm", "b b~ > w- h+", (5, -5), (-24, 37), 1000.0, 3, 5431,
            model="MSSM_SLHA2", restrict="default", bundled=True, zero_widths=True,
            bank_amps=True),
        # Two different bottom squarks: the `A0` exchange's real coupling to them, in a
        # coloured final state.
        Row("bbx_to_b1b2x_mssm", "b b~ > b1 b2~ QCD=0 QED=2", (5, -5), (1000005, -2000005),
            2000.0, 3, 5432, model="MSSM_SLHA2", restrict="default", bundled=True,
            zero_widths=True),
        # The four-point `a W A0 H` contact beside the three-point vertex.
        Row("udx_to_hph3a_mssm", "u d~ > h+ h3 a", (2, -1), (37, 36, 22), 1000.0, 3, 5433,
            model="MSSM_SLHA2", restrict="default", bundled=True, zero_widths=True,
            bank_amps=True),
        # Neutralinos in the MSSM. Two different Majoranas in the final state: the
        # s-channel Z on its chiral `n2 n1 Z` vertex, beside t- and u-channel selectrons
        # on lines joining the electron or positron to a neutralino through a chiral
        # projector. Widths are zero for the spacelike selectrons.
        Row("ee_to_n1n2_mssm", "e+ e- > n1 n2", (-11, 11), (1000022, 1000023), 1000.0, 3,
            5421, model="MSSM_SLHA2", restrict="default", bundled=True, zero_widths=True,
            bank_amps=True),
        # Two identical neutralinos from a quark pair: the axial `n1 n1 Z` vertex beside
        # the t- and u-channel squarks.
        Row("uux_to_n1n1_mssm", "u u~ > n1 n1", (2, -2), (1000022, 1000022), 1000.0, 3,
            5422, model="MSSM_SLHA2", restrict="default", bundled=True, zero_widths=True,
            bank_amps=True),
        # A chargino and a neutralino on one line: the s-channel W on the chiral
        # `x1 n1 W` vertex beside the t- and u-channel squarks, a Dirac end and a
        # Majorana end.
        Row("udx_to_x1pn1_mssm", "u d~ > x1+ n1", (2, -1), (1000024, 1000022), 1000.0, 3,
            5423, model="MSSM_SLHA2", restrict="default", bundled=True, zero_widths=True,
            bank_amps=True),
        # An initial-state neutralino scattering off an electron: the neutralino line
        # runs from the initial to the final state through the selectron s- and
        # u-channels.
        Row("en1_to_en1_mssm", "e- n1 > e- n1", (11, 1000022), (11, 1000022), 1000.0, 3,
            5424, model="MSSM_SLHA2", restrict="default", bundled=True, zero_widths=True,
            bank_amps=True),
        # A neutralino of negative mass (`Mneu3 < 0` in the default card) on an
        # external leg, beside the lightest one: its spinors read the signed mass.
        Row("ee_to_n1n3_mssm", "e+ e- > n1 n3", (-11, 11), (1000022, 1000025), 1000.0, 3,
            5426, model="MSSM_SLHA2", restrict="default", bundled=True, zero_widths=True,
            bank_amps=True),
        # Every neutralino, the negative-mass one among them, as the t-channel
        # propagator between two chiral chargino-neutralino-W vertices, beside the
        # s-channel photon, Z and Higgs bosons.
        Row("x1px1m_to_wpwm_mssm", "x1+ x1- > w+ w-", (1000024, -1000024), (24, -24), 1000.0,
            3, 5427, model="MSSM_SLHA2", restrict="default", bundled=True, zero_widths=True,
            bank_amps=True),
        # A Dirac control for the chiral scalar vertex: the charged Higgs pair off a top
        # pair, the t-channel bottom between two `t~ b H+` vertices whose left- and
        # right-handed projectors (`FFS1`, `FFS2`) carry different couplings, beside
        # the neutral s-channel bosons. Widths are zero for the spacelike bottom.
        Row("ttx_to_hphm_mssm", "t t~ > H+ H-", (6, -6), (37, -37), 1500.0, 3, 5425,
            model="MSSM_SLHA2", restrict="default", bundled=True, zero_widths=True,
            bank_amps=True),
        # Two different charginos from a bottom pair, in both charge states: the
        # pseudoscalar's chiral `x2- x1+ A0` vertex, whose couplings are real at the
        # default card and so the opposite of their Hermitian partner's, beside the
        # s-channel Z and scalars and the t-channel stops it interferes with.
        Row("bbx_to_x1px2m_mssm", "b b~ > x1+ x2-", (5, -5), (1000024, -1000037), 1500.0, 3,
            5428, model="MSSM_SLHA2", restrict="default", bundled=True, zero_widths=True,
            bank_amps=True),
        Row("bbx_to_x1mx2p_mssm", "b b~ > x1- x2+", (5, -5), (-1000024, 1000037), 1500.0, 3,
            5429, model="MSSM_SLHA2", restrict="default", bundled=True, zero_widths=True,
            bank_amps=True),
        # Charged interactions whose two charge states are written with different
        # numbers of terms: a dipole with one coupling against one per gamma order, and
        # two Yukawa vertices against one. Both charge states and the crossing with the
        # fermion incoming; then with either of the two vertices' coupling zero, so the
        # restriction prunes that vertex and leaves its partner. No `AMP()`: MadGraph
        # has one graph where this crate has one per vertex of the other charge state,
        # or the reverse.
        Row("udx_to_wpz_toy_split", "ut dt~ > wt+ zt QED<=2 NPD<=1",
            (9000002, -9000001), (9000024, 9000023), 600.0, 3, 5470,
            model="vibegraph_toy_split_UFO"),
        Row("dux_to_wmz_toy_split", "dt ut~ > wt- zt QED<=2 NPD<=1",
            (9000001, -9000002), (-9000024, 9000023), 600.0, 3, 5471,
            model="vibegraph_toy_split_UFO"),
        Row("zu_to_wpd_toy_split", "zt ut > wt+ dt QED<=2 NPD<=1",
            (9000023, 9000002), (9000024, 9000001), 600.0, 3, 5472,
            model="vibegraph_toy_split_UFO"),
        Row("zd_to_wmu_toy_split", "zt dt > wt- ut QED<=2 NPD<=1",
            (9000023, 9000001), (-9000024, 9000002), 600.0, 3, 5473,
            model="vibegraph_toy_split_UFO"),
        Row("udx_to_spz_toy_split", "ut dt~ > st+ zt QED<=2 NPS<=1",
            (9000002, -9000001), (9000037, 9000023), 600.0, 3, 5474,
            model="vibegraph_toy_split_UFO"),
        Row("dux_to_smz_toy_split", "dt ut~ > st- zt QED<=2 NPS<=1",
            (9000001, -9000002), (-9000037, 9000023), 600.0, 3, 5475,
            model="vibegraph_toy_split_UFO"),
        Row("zu_to_spd_toy_split", "zt ut > st+ dt QED<=2 NPS<=1",
            (9000023, 9000002), (9000037, 9000001), 600.0, 3, 5476,
            model="vibegraph_toy_split_UFO"),
        Row("zd_to_smu_toy_split", "zt dt > st- ut QED<=2 NPS<=1",
            (9000023, 9000001), (-9000037, 9000002), 600.0, 3, 5477,
            model="vibegraph_toy_split_UFO"),
        Row("udx_to_spz_toy_split_zeroya", "ut dt~ > st+ zt QED<=2 NPS<=1",
            (9000002, -9000001), (9000037, 9000023), 600.0, 3, 5478,
            model="vibegraph_toy_split_UFO", restrict="zeroya"),
        Row("dux_to_smz_toy_split_zeroya", "dt ut~ > st- zt QED<=2 NPS<=1",
            (9000001, -9000002), (-9000037, 9000023), 600.0, 3, 5479,
            model="vibegraph_toy_split_UFO", restrict="zeroya"),
        Row("udx_to_spz_toy_split_zeroyb", "ut dt~ > st+ zt QED<=2 NPS<=1",
            (9000002, -9000001), (9000037, 9000023), 600.0, 3, 5480,
            model="vibegraph_toy_split_UFO", restrict="zeroyb"),
        Row("dux_to_smz_toy_split_zeroyb", "dt ut~ > st- zt QED<=2 NPS<=1",
            (9000001, -9000002), (-9000037, 9000023), 600.0, 3, 5481,
            model="vibegraph_toy_split_UFO", restrict="zeroyb"),
        # One of the two graphs of each Yukawa vertex forbidden.
        Row("udx_to_spz_toy_split_nodt", "ut dt~ > st+ zt QED<=2 NPS<=1 / dt",
            (9000002, -9000001), (9000037, 9000023), 600.0, 3, 5482,
            model="vibegraph_toy_split_UFO"),
        Row("dux_to_smz_toy_split_nodt", "dt ut~ > st- zt QED<=2 NPS<=1 / dt",
            (9000001, -9000002), (-9000037, 9000023), 600.0, 3, 5483,
            model="vibegraph_toy_split_UFO"),
        # Fermion-number violation in the toy diquark model: two particles meeting at
        # the diquark vertex, beside the vector exchange between their lines.
        Row("ab_to_ab_toy_fnv", "at bt > at bt", (9000001, 9000003), (9000001, 9000003),
            500.0, 3, 5411, model="vibegraph_toy_fnv_UFO", zero_widths=True, bank_amps=True),
        # The diquark produced beside a vector emitted off either incoming line, so a
        # Dirac propagator sits between the vector vertex and the diquark vertex.
        Row("ab_to_dqvt_toy_fnv", "at bt > dq vt", (9000001, 9000003), (9000006, 9000023),
            1000.0, 3, 5412, model="vibegraph_toy_fnv_UFO", zero_widths=True, bank_amps=True),
        # Two antiparticles in the final state from the same vertex.
        Row("dqxvt_to_abx_toy_fnv", "dq~ vt > at~ bt~", (-9000006, 9000023), (-9000001, -9000003),
            1000.0, 3, 5413, model="vibegraph_toy_fnv_UFO", zero_widths=True, bank_amps=True),
        # A charged scalar on two particles, or two antiparticles, of one line, with an
        # independent complex coupling per chirality and charge state, and the two fermions
        # named in either order.
        Row("ab_to_ab_toy_fnchiral", "at bt > at bt QED<=2 NPL<=2 NPR<=2", (9000001, 9000003),
            (9000001, 9000003), 1000.0, 3, 5490, model="vibegraph_toy_fnchiral_UFO",
            zero_widths=True, bank_amps=True),
        Row("ab_to_dqvt_toy_fnchiral", "at bt > dq vt QED<=2 NPL<=2 NPR<=2", (9000001, 9000003),
            (9000006, 9000023), 1000.0, 3, 5491, model="vibegraph_toy_fnchiral_UFO",
            zero_widths=True, bank_amps=True),
        Row("ba_to_dqvt_toy_fnchiral", "bt at > dq vt QED<=2 NPL<=2 NPR<=2", (9000003, 9000001),
            (9000006, 9000023), 1000.0, 3, 5492, model="vibegraph_toy_fnchiral_UFO",
            zero_widths=True, bank_amps=True),
        Row("axbx_to_dqxvt_toy_fnchiral", "at~ bt~ > dq~ vt QED<=2 NPL<=2 NPR<=2", (-9000001, -9000003),
            (-9000006, 9000023), 1000.0, 3, 5493, model="vibegraph_toy_fnchiral_UFO",
            zero_widths=True, bank_amps=True),
        Row("bxax_to_dqxvt_toy_fnchiral", "bt~ at~ > dq~ vt QED<=2 NPL<=2 NPR<=2", (-9000003, -9000001),
            (-9000006, 9000023), 1000.0, 3, 5494, model="vibegraph_toy_fnchiral_UFO",
            zero_widths=True, bank_amps=True),
        Row("dqxvt_to_axbx_toy_fnchiral", "dq~ vt > at~ bt~ QED<=2 NPL<=2 NPR<=2", (-9000006, 9000023),
            (-9000001, -9000003), 1000.0, 3, 5495, model="vibegraph_toy_fnchiral_UFO",
            zero_widths=True, bank_amps=True),
        Row("dqvt_to_ba_toy_fnchiral", "dq vt > bt at QED<=2 NPL<=2 NPR<=2", (9000006, 9000023),
            (9000003, 9000001), 1000.0, 3, 5496, model="vibegraph_toy_fnchiral_UFO",
            zero_widths=True, bank_amps=True),
        Row("adqx_to_bxvt_toy_fnchiral", "at dq~ > bt~ vt QED<=2 NPL<=2 NPR<=2", (9000001, -9000006),
            (-9000003, 9000023), 1000.0, 3, 5497, model="vibegraph_toy_fnchiral_UFO",
            zero_widths=True, bank_amps=True),
        Row("axdq_to_bvt_toy_fnchiral", "at~ dq > bt vt QED<=2 NPL<=2 NPR<=2", (-9000001, 9000006),
            (9000003, 9000023), 1000.0, 3, 5498, model="vibegraph_toy_fnchiral_UFO",
            zero_widths=True, bank_amps=True),
        Row("aa_to_dqvt_toy_fnchiral", "at at > dq vt QED<=2 NPL<=2 NPR<=2", (9000001, 9000001),
            (9000006, 9000023), 1000.0, 3, 5499, model="vibegraph_toy_fnchiral_UFO",
            zero_widths=True, bank_amps=True),
        Row("axax_to_dqxvt_toy_fnchiral", "at~ at~ > dq~ vt QED<=2 NPL<=2 NPR<=2", (-9000001, -9000001),
            (-9000006, 9000023), 1000.0, 3, 5500, model="vibegraph_toy_fnchiral_UFO",
            zero_widths=True, bank_amps=True),
        # Charged vertices of bosons alone, an independent complex coupling per structure and
        # charge state.
        *(Row(f"{key}_toy_boson", f"{process} {BOSON_ORDERS}", initial, final, 1000.0, 3, seed,
              model="vibegraph_toy_boson_UFO", zero_widths=True, bank_amps=True)
          for seed, (key, process, initial, final) in enumerate([
              ("udx_to_hps", "ut dt~ > hp+ st", (9000002, -9000001), (9000037, 9000025)),
              ("dux_to_hms", "dt ut~ > hp- st", (9000001, -9000002), (-9000037, 9000025)),
              ("udx_to_hpz", "ut dt~ > hp+ zt", (9000002, -9000001), (9000037, 9000023)),
              ("dux_to_hmz", "dt ut~ > hp- zt", (9000001, -9000002), (-9000037, 9000023)),
              ("su_to_hpd", "st ut > hp+ dt", (9000025, 9000002), (9000037, 9000001)),
              ("zd_to_hmu", "zt dt > hp- ut", (9000023, 9000001), (-9000037, 9000002)),
              ("wphm_to_uux", "wt+ hp- > ut ut~", (9000024, -9000037), (9000002, -9000002)),
              ("wmhp_to_ddx", "wt- hp+ > dt dt~", (-9000024, 9000037), (9000001, -9000001)),
              ("udx_to_hpzs", "ut dt~ > hp+ zt st", (9000002, -9000001), (9000037, 9000023, 9000025)),
              ("dux_to_hmzs", "dt ut~ > hp- zt st", (9000001, -9000002), (-9000037, 9000023, 9000025)),
          ], 5510)),
        # Complex couplings on the two vertex classes where the coupling a diagram
        # binds is not the vertex's own as written: the charged two-fermion
        # contact, whose Hermitian partner carries the conjugate coupling on the
        # other chirality, and the self-conjugate dipole, whose CP-odd term is
        # written with projectors. One row per charge with the contact beside the
        # dipole on the exchanged up-type line; an annihilating pair with the
        # dipole on both vertices; and the crossing with the up-type fermion
        # incoming beside a vector. Every propagator is a stable fermion, so the
        # model has no widths to zero.
        Row("udx_to_wpz_toy_cpodd", "ut dt~ > wt+ zt QED<=2 NP<=1 NPCP<=1 NPC<=1",
            (9000002, -9000001), (9000024, 9000023), 600.0, 3, 5431,
            model="vibegraph_toy_cpodd_UFO", bank_amps=True),
        Row("dux_to_wmz_toy_cpodd", "dt ut~ > wt- zt QED<=2 NP<=1 NPCP<=1 NPC<=1",
            (9000001, -9000002), (-9000024, 9000023), 600.0, 3, 5432,
            model="vibegraph_toy_cpodd_UFO", bank_amps=True),
        Row("uux_to_zz_toy_cpodd", "ut ut~ > zt zt QED<=2 NP<=2 NPCP<=2",
            (9000002, -9000002), (9000023, 9000023), 600.0, 3, 5433,
            model="vibegraph_toy_cpodd_UFO", bank_amps=True),
        Row("zu_to_wpd_toy_cpodd", "zt ut > wt+ dt QED<=2 NP<=1 NPCP<=1 NPC<=1",
            (9000023, 9000002), (9000024, 9000001), 600.0, 3, 5434,
            model="vibegraph_toy_cpodd_UFO", bank_amps=True),
        # The same dipole chains beside a scalar on the self-conjugate contact
        # `ut ut~ zt ht`, beside a scalar Yukawa and a pseudoscalar one with a real
        # coupling: an annihilating pair, and the crossing with the line running
        # from an initial to a final `ut`.
        Row("uux_to_zh_toy_cpodd", "ut ut~ > zt ht QED<=2 NP<=1 NPCP<=1 NPA<=1",
            (9000002, -9000002), (9000023, 9000025), 600.0, 3, 5435,
            model="vibegraph_toy_cpodd_UFO", bank_amps=True),
        Row("hu_to_zu_toy_cpodd", "ht ut > zt ut QED<=2 NP<=1 NPCP<=1 NPA<=1",
            (9000025, 9000002), (9000023, 9000002), 600.0, 3, 5436,
            model="vibegraph_toy_cpodd_UFO", bank_amps=True),
        # A charged contact with a scalar beside the vector, one chirality of the
        # momentum chain with a complex coupling, whose Hermitian partner carries
        # the other; one row per charge, beside the Yukawas on the exchanged `ut`.
        Row("udx_to_wph_toy_cpodd", "ut dt~ > wt+ ht QED<=2 NPC<=1 NPA<=1",
            (9000002, -9000001), (9000024, 9000025), 600.0, 3, 5437,
            model="vibegraph_toy_cpodd_UFO", bank_amps=True),
        Row("dux_to_wmh_toy_cpodd", "dt ut~ > wt- ht QED<=2 NPC<=1 NPA<=1",
            (9000001, -9000002), (-9000024, 9000025), 600.0, 3, 5438,
            model="vibegraph_toy_cpodd_UFO", bank_amps=True),
        # Charged vertices whose structures are not vector currents, each term with a
        # complex coefficient and an order of its own, beside diagrams with real couplings
        # only: a charged scalar's two chiral Yukawas and its derivative current; a charged
        # vector's tensor dipole written with a literal `Sigma`; and its coupling to the
        # difference of the fermion momenta. Per family, one row per charge, the crossing
        # with the line from an initial to a final fermion, and the first row again at real
        # coefficients.
        Row("udx_to_hpz_toy_charged",
            "ut dt~ > hp+ zt QED<=2 NPL<=1 NPR<=1 NPD<=1 NPT=0 NPV=0",
            (9000002, -9000001), (9000037, 9000023), 600.0, 3, 5441,
            model="vibegraph_toy_charged_UFO", bank_amps=True),
        Row("dux_to_hmz_toy_charged",
            "dt ut~ > hp- zt QED<=2 NPL<=1 NPR<=1 NPD<=1 NPT=0 NPV=0",
            (9000001, -9000002), (-9000037, 9000023), 600.0, 3, 5442,
            model="vibegraph_toy_charged_UFO", bank_amps=True),
        Row("zu_to_hpd_toy_charged",
            "zt ut > hp+ dt QED<=2 NPL<=1 NPR<=1 NPD<=1 NPT=0 NPV=0",
            (9000023, 9000002), (9000037, 9000001), 600.0, 3, 5443,
            model="vibegraph_toy_charged_UFO", bank_amps=True),
        Row("udx_to_hpz_toy_charged_real",
            "ut dt~ > hp+ zt QED<=2 NPL<=1 NPR<=1 NPD<=1 NPT=0 NPV=0",
            (9000002, -9000001), (9000037, 9000023), 600.0, 3, 5444,
            model="vibegraph_toy_charged_UFO", bank_amps=True,
            card_edits=(("toycoup", 6, 0.0), ("toycoup", 8, 0.0), ("toycoup", 10, 0.0))),
        Row("udx_to_wpz_toy_chargedtensor",
            "ut dt~ > wt+ zt QED<=2 NPT<=1 NPL=0 NPR=0 NPD=0 NPV=0",
            (9000002, -9000001), (9000024, 9000023), 600.0, 3, 5445,
            model="vibegraph_toy_charged_UFO", bank_amps=True),
        Row("dux_to_wmz_toy_chargedtensor",
            "dt ut~ > wt- zt QED<=2 NPT<=1 NPL=0 NPR=0 NPD=0 NPV=0",
            (9000001, -9000002), (-9000024, 9000023), 600.0, 3, 5446,
            model="vibegraph_toy_charged_UFO", bank_amps=True),
        Row("zu_to_wpd_toy_chargedtensor",
            "zt ut > wt+ dt QED<=2 NPT<=1 NPL=0 NPR=0 NPD=0 NPV=0",
            (9000023, 9000002), (9000024, 9000001), 600.0, 3, 5447,
            model="vibegraph_toy_charged_UFO", bank_amps=True),
        Row("udx_to_wpz_toy_chargedtensor_real",
            "ut dt~ > wt+ zt QED<=2 NPT<=1 NPL=0 NPR=0 NPD=0 NPV=0",
            (9000002, -9000001), (9000024, 9000023), 600.0, 3, 5448,
            model="vibegraph_toy_charged_UFO", bank_amps=True,
            card_edits=(("toycoup", 12, 0.0),)),
        Row("udx_to_wpz_toy_chargedderiv",
            "ut dt~ > wt+ zt QED<=2 NPV<=1 NPL=0 NPR=0 NPD=0 NPT=0",
            (9000002, -9000001), (9000024, 9000023), 600.0, 3, 5449,
            model="vibegraph_toy_charged_UFO", bank_amps=True),
        Row("dux_to_wmz_toy_chargedderiv",
            "dt ut~ > wt- zt QED<=2 NPV<=1 NPL=0 NPR=0 NPD=0 NPT=0",
            (9000001, -9000002), (-9000024, 9000023), 600.0, 3, 5450,
            model="vibegraph_toy_charged_UFO", bank_amps=True),
        Row("zu_to_wpd_toy_chargedderiv",
            "zt ut > wt+ dt QED<=2 NPV<=1 NPL=0 NPR=0 NPD=0 NPT=0",
            (9000023, 9000002), (9000024, 9000001), 600.0, 3, 5451,
            model="vibegraph_toy_charged_UFO", bank_amps=True),
        Row("udx_to_wpz_toy_chargedderiv_real",
            "ut dt~ > wt+ zt QED<=2 NPV<=1 NPL=0 NPR=0 NPD=0 NPT=0",
            (9000002, -9000001), (9000024, 9000023), 600.0, 3, 5452,
            model="vibegraph_toy_charged_UFO", bank_amps=True,
            card_edits=(("toycoup", 14, 0.0),)),
        # SMEFTsim's charged contact `t b W a` with the CP-odd W dipole alone, beside the
        # dipole on the W vertex: one row per charge.
        Row("bg_to_twma_ctwim", "b g > t w- a NP<=1 SMHLOOP=0", (5, 21), (6, -24, 22), 800.0,
            2, 5451, model=SMEFT, restrict="vg_ctWIm", zero_widths=True, bank_amps=True),
        Row("bxg_to_txwpa_ctwim", "b~ g > t~ w+ a NP<=1 SMHLOOP=0", (-5, 21), (-6, 24, 22),
            800.0, 2, 5452, model=SMEFT, restrict="vg_ctWIm", zero_widths=True,
            bank_amps=True),
        # Contacts of four fermions, charged and neutral, an independent complex coupling per
        # structure and charge state, beside the exchange of a vector; a radiated `zt` takes
        # each leg of the contact off shell.
        *(Row(f"{key}_toy_contact",
              process + " QED<=3 " + " ".join(f"NP{a}<=1" for a in "ABCDEFGHJK"), initial, final,
              600.0, 2, seed, model="vibegraph_toy_contact_UFO", bank_amps=True, amp_points=1)
          for seed, (key, process, initial, final) in enumerate([
              ("udx_to_exnz", "ut dt~ > et~ nt zt", (9000002, -9000001),
               (-9000011, 9000012, 9000023)),
              ("dux_to_enxz", "dt ut~ > et nt~ zt", (9000001, -9000002),
               (9000011, -9000012, 9000023)),
              ("ue_to_dnz", "ut et > dt nt zt", (9000002, 9000011),
               (9000001, 9000012, 9000023)),
              ("dn_to_uez", "dt nt > ut et zt", (9000001, 9000012),
               (9000002, 9000011, 9000023)),
              ("unx_to_dexz", "ut nt~ > dt et~ zt", (9000002, -9000012),
               (9000001, -9000011, 9000023)),
              ("uux_to_exez", "ut ut~ > et~ et zt", (9000002, -9000002),
               (-9000011, 9000011, 9000023)),
              ("ue_to_uez", "ut et > ut et zt", (9000002, 9000011),
               (9000002, 9000011, 9000023)),
              ("uex_to_uexz", "ut et~ > ut et~ zt", (9000002, -9000011),
               (9000002, -9000011, 9000023)),
          ], 5530)),
        *bilinear_rows(),
    ]
}


def run_madgraph(row: Row, work: str) -> str:
    """`output standalone` into `work/<key>`; returns the subprocess directory."""
    out = os.path.join(work, row.key)
    if not os.path.isdir(out):
        os.makedirs(work, exist_ok=True)
        script = os.path.join(work, f"{row.key}.mg5")
        with open(script, "w") as f:
            f.write(f"import model {row.import_model()}\n")
            f.write(f"generate {row.process}\n")
            f.write(f"output standalone {out}\n")
        with open(os.path.join(work, f"{row.key}.log"), "w") as log:
            subprocess.run(
                ["bash", os.path.join(HERE, "mg5_pinned.sh"), script],
                check=True,
                stdout=log,
                stderr=subprocess.STDOUT,
            )
    sub = os.path.join(out, "SubProcesses")
    dirs = [d for d in sorted(os.listdir(sub)) if d.startswith("P")]
    assert len(dirs) == 1, f"{row.key}: expected one P* subprocess dir, got {dirs}"
    return os.path.join(sub, dirs[0])


def read_matrix(pdir: str):
    """(NGRAPHS, NCOLOR, NHEL table) from the standalone matrix.f."""
    with open(os.path.join(pdir, "matrix.f")) as f:
        src = f.read()
    ngraphs = int(re.search(r"NGRAPHS=(\d+)", src).group(1))
    ncolor = int(re.search(r"NCOLOR=(\d+)", src).group(1))
    hels = [
        [int(h) for h in m.group(1).split(",")]
        for m in re.finditer(r"DATA \(NHEL\(I, *\d+\),I=1,\d+\) /([^/]*)/", src)
    ]
    return ngraphs, ncolor, hels


DRIVER = """\
      PROGRAM VGDUMP
      IMPLICIT NONE
      INCLUDE 'nexternal.inc'
      INTEGER NGRAPHS, NCOLOR
      PARAMETER (NGRAPHS={ngraphs}, NCOLOR={ncolor})
      COMPLEX*16 AMPD(NGRAPHS), JAMPD(NCOLOR)
      COMMON/VGDBG/AMPD, JAMPD
      REAL*8 P(0:3,NEXTERNAL), MATRIX, M2
      INTEGER NHEL(NEXTERNAL), IC(NEXTERNAL), I, J, NPT, NCOMB, IP, IH
      INTEGER HELS(NEXTERNAL, 4096)
      CHARACTER*512 CARD
      READ(*,'(A)') CARD
      CALL SETPARA(CARD)
      READ(*,*) NPT, NCOMB
      DO IH = 1, NCOMB
        READ(*,*) (HELS(I,IH), I=1,NEXTERNAL)
      ENDDO
      DO I = 1, NEXTERNAL
        IC(I) = 1
      ENDDO
      DO IP = 1, NPT
        DO I = 1, NEXTERNAL
          READ(*,*) (P(J,I), J=0,3)
        ENDDO
        DO IH = 1, NCOMB
          DO I = 1, NEXTERNAL
            NHEL(I) = HELS(I,IH)
          ENDDO
          M2 = MATRIX(P, NHEL, IC)
          WRITE(*,'(A,2I6,ES26.17)') 'M2', IP, IH, M2
          DO I = 1, NCOLOR
            WRITE(*,'(A,I6,2ES26.17)') 'J', I, JAMPD(I)
          ENDDO
          DO I = 1, NGRAPHS
            WRITE(*,'(A,I6,2ES26.17)') 'A', I, AMPD(I)
          ENDDO
        ENDDO
      ENDDO
      END
"""


def read_jamp_coefficients(pdir: str, ngraphs: int) -> list[float]:
    """JAMP(1)'s coefficient on each AMP(), from a single-flow matrix.f.

    The statement is MadEvent's `JAMP(1,1)` with one index, and the parser is
    the amplitude tables'. The coefficients are banked as reals, so a complex
    one is refused.
    """
    with open(os.path.join(pdir, "matrix.f")) as f:
        src = join_continuations(f.read())
    # A split-order output indexes the JAMP by its amplitude-order class as well.
    m = re.search(r"\n      JAMP\(1(?:,1)?\) =(.*)", src)
    assert m, f"{pdir}: no JAMP(1) assignment"
    coefs = parse_jamp_coefficients(m.group(1), ngraphs, f"{pdir}: JAMP(1)")
    assert all(c.imag == 0.0 for c in coefs), f"{pdir}: a complex JAMP(1) coefficient: {coefs}"
    return [c.real for c in coefs]


def build_driver(pdir: str, ngraphs: int, ncolor: int) -> str:
    """Patch MATRIX to publish AMP and JAMP, and link it against the driver."""
    exe = os.path.join(pdir, "vgdump")
    if os.path.exists(exe):
        return exe
    with open(os.path.join(pdir, "matrix.f")) as f:
        src = f.read()
    # An amplitude `==` makes MadGraph split the output by that order. With one class
    # there is nothing to split, and the routine differs only in its interface.
    split = "SUBROUTINE MATRIX(P,NHEL,IC,RES)" in src
    driver = DRIVER.format(ngraphs=ngraphs, ncolor=ncolor)
    if split:
        joined = join_continuations(src)
        for count in ("NAMPSO", "NSQAMPSO"):
            found = {int(n) for n in re.findall(rf"\b{count} *= *(\d+)", joined)}
            assert found == {1}, f"{pdir}: {count} {found}, one order class expected"
        driver = driver.replace("P(0:3,NEXTERNAL), MATRIX, M2", "P(0:3,NEXTERNAL), M2")
        driver = driver.replace("M2 = MATRIX(P, NHEL, IC)", "CALL MATRIX(P, NHEL, IC, M2)")
    head, sep, body = src.partition(
        "SUBROUTINE MATRIX(" if split else "REAL*8 FUNCTION MATRIX(")
    assert sep, "no MATRIX routine"
    decl = re.search(
        r"\n      COMPLEX\*16 JAMP\(NCOLOR,NAMPSO\)[^\n]*\n" if split
        else r"\n      COMPLEX\*16 AMP\(NGRAPHS\), JAMP\(NCOLOR\)[^\n]*\n", body)
    assert decl, "no AMP/JAMP declaration in MATRIX"
    body = (
        body[: decl.end()]
        + "      COMPLEX*16 AMPD(NGRAPHS), JAMPD(NCOLOR)\n"
        + "      COMMON/VGDBG/AMPD, JAMPD\n"
        + body[decl.end() :]
    )
    zeroed = re.search(r"\n      (?:RES\(:\)|RES|MATRIX) = 0\.D0 *\n", body)
    assert zeroed, "no colour contraction in MATRIX"
    jamp = "JAMP(:,1)" if split else "JAMP"
    body = (body[: zeroed.start()] + f"\n      AMPD = AMP\n      JAMPD = {jamp}"
            + body[zeroed.start() :])
    with open(os.path.join(pdir, "matrix_vg.f"), "w") as f:
        f.write(head + sep + body)
    with open(os.path.join(pdir, "vgdump.f"), "w") as f:
        f.write(driver)
    subprocess.run(["make", "-C", os.path.join(pdir, "..", "..", "Source")], check=True,
                   stdout=subprocess.DEVNULL)
    lib = os.path.join(pdir, "..", "..", "lib")
    subprocess.run(
        ["gfortran", "-O", "-ffixed-line-length-132", "-o", exe, "vgdump.f", "matrix_vg.f",
         f"-L{lib}", "-ldhelas", "-lmodel"],
        check=True,
        cwd=pdir,
    )
    return exe


def read_masses(card_path: str) -> dict[int, float]:
    masses = {}
    in_block = False
    with open(card_path) as f:
        for line in f:
            s = line.split("#")[0].strip()
            if not s:
                continue
            if s.lower().startswith("block"):
                in_block = s.split()[1].lower() == "mass"
                continue
            if in_block:
                pid, val = s.split()[:2]
                masses[int(pid)] = float(val)
    return masses


# The largest component of the momentum a point may fail to conserve, over sqrt(s). RAMBO's
# boost loses digits where its massless draw has a small invariant mass. MadGraph and this
# crate build a propagator's momentum from different legs, so the imbalance appears as a
# difference of their amplitudes.
MAX_IMBALANCE = 2e-13


def points(row: Row, masses: dict[int, float]) -> list[list[list[float]]]:
    rng = np.random.default_rng(row.seed)
    m_in = [masses.get(abs(p), 0.0) for p in row.pdgs_in]
    m_out = [masses.get(abs(p), 0.0) for p in row.pdgs_out]
    p1, p2 = beam_momenta(row.sqrt_s, *m_in)
    out = []
    while len(out) < row.npoints:
        fs = rambo(len(m_out), row.sqrt_s, m_out, rng)
        imbalance = np.abs(np.array(p1) + np.array(p2) - fs.sum(axis=0)).max()
        if imbalance <= MAX_IMBALANCE * row.sqrt_s:
            out.append([list(p1), list(p2)] + [list(map(float, k)) for k in fs])
    return out


def evaluate(exe: str, card: str, pts, hels):
    lines = [card, f"{len(pts)} {len(hels)}"]
    lines += [" ".join(map(str, h)) for h in hels]
    for pt in pts:
        lines += [" ".join(repr(x) for x in k) for k in pt]
    # SETPARA writes a param.log into its working directory.
    res = subprocess.run([exe], input="\n".join(lines) + "\n", capture_output=True, text=True,
                         check=True, cwd=os.path.dirname(exe))
    per_point = [[None] * len(hels) for _ in pts]
    cur = None
    for line in res.stdout.splitlines():
        tok = line.split()
        if tok[0] == "M2":
            cur = {"m2": float(tok[3]), "jamps": [], "amps": []}
            per_point[int(tok[1]) - 1][int(tok[2]) - 1] = cur
        elif tok[0] == "J":
            cur["jamps"].append([float(tok[2]), float(tok[3])])
        elif tok[0] == "A":
            cur["amps"].append([float(tok[2]), float(tok[3])])
    return per_point


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("key", choices=sorted(ROWS) + ["all"])
    ap.add_argument("--work", default=DEFAULT_WORK)
    ap.add_argument("--amps", action="store_true", help="also write the per-diagram AMP()")
    ap.add_argument("--out", help="write the table here instead of the committed location")
    args = ap.parse_args()
    if args.key == "all":
        if args.out:
            ap.error("--out names one table; it cannot take `all`")
        for key in sorted(ROWS):
            bank(ROWS[key], args)
    else:
        bank(ROWS[args.key], args)


def edit_card(card: str, edits: tuple) -> str:
    """A copy of `card` beside it with each `(block, code, value)` of `edits` set
    on its existing line, the comment kept; returns the copy's path."""
    with open(card) as f:
        lines = f.read().splitlines()
    block = None
    todo = {(b.lower(), code): value for b, code, value in edits}
    for i, line in enumerate(lines):
        fields = line.split("#")[0].split()
        if not fields:
            continue
        if fields[0].lower() == "block":
            block = fields[1].lower()
            continue
        if fields[0].lower() == "decay":
            block = None
            key = ("decay", int(fields[1]))
            if key in todo:
                lines[i] = re.sub(r"^(DECAY\s+\S+\s+)\S+", rf"\g<1>{todo.pop(key):e}", line)
            continue
        if block is not None and len(fields) == 2 and (block, int(fields[0])) in todo:
            value = todo.pop((block, int(fields[0])))
            lines[i] = re.sub(r"^(\s*\S+\s+)\S+", rf"\g<1>{value:e}", line)
    assert not todo, f"no card line for {sorted(todo)}"
    out = card.replace(".dat", "_edited.dat")
    with open(out, "w") as f:
        f.write("\n".join(lines) + "\n")
    return out


def madevent_parameters(pdir: str, card: str) -> None:
    """Make the standalone model read MadEvent's parameters: MadGraph's own
    `write_inc_file` writes `Source/param_card.inc` from `card`, and
    `param_read.inc` becomes the one line `output madevent` writes there."""
    root = os.path.abspath(os.path.join(pdir, "..", ".."))
    mg5 = os.environ.get("VG_MG5_ROOT", os.path.join(HERE, "..", "..", "research", "refs",
                                                     "mg5amcnlo"))
    sys.path.insert(0, os.path.abspath(mg5))
    from models import check_param_card  # noqa: E402  (the pinned MadGraph's own)

    check_param_card.ParamCard(card).write_inc_file(
        os.path.join(root, "Source", "param_card.inc"),
        os.path.join(root, "Cards", "ident_card.dat"),
        os.path.join(root, "Cards", "param_card_default.dat"),
    )
    with open(os.path.join(root, "Source", "MODEL", "param_read.inc"), "w") as f:
        f.write("      include '../param_card.inc'\n")
    # `output standalone` has already compiled the model, and the makefile does
    # not track the include, so the objects that read it are rebuilt.
    for stale in [os.path.join(root, "Source", "MODEL", "rw_para.o"),
                  os.path.join(root, "lib", "libmodel.a")]:
        if os.path.exists(stale):
            os.remove(stale)


def bank(row: Row, args) -> None:
    """Generate (or reuse) one row's standalone directory and write its table."""
    pdir = run_madgraph(row, os.path.abspath(args.work))
    ngraphs, ncolor, hels = read_matrix(pdir)
    card = os.path.abspath(os.path.join(pdir, "..", "..", "Cards", "param_card.dat"))
    if row.zero_widths:
        # MadEvent zeroes t-channel widths and this crate does too; standalone
        # output does not, so a comparison through a spacelike massive line
        # sets every width to zero on both sides instead.
        with open(card) as f:
            text = re.sub(r"(?m)^(DECAY\s+\S+\s+)\S+", r"\g<1>0.000000e+00", f.read())
        card = card.replace("param_card.dat", "param_card_zero_widths.dat")
        with open(card, "w") as f:
            f.write(text)
    if row.card_edits:
        card = edit_card(card, row.card_edits)
    if row.madevent_params:
        madevent_parameters(pdir, card)
    exe = build_driver(pdir, ngraphs, ncolor)
    pts = points(row, read_masses(card))
    per_point = evaluate(exe, card, pts, hels)

    with open(card) as f:
        card_lines = f.read().splitlines()
    if row.bank_amps:
        assert ncolor == 1, f"{row.key}: bank_amps needs a single-flow process"
    amps = args.amps or row.bank_amps
    table = {
        "key": row.key,
        "process": row.process,
        "model": "sm" if row.model is None else (row.model_row or "ufo"),
        **({"ufo": row.ufo_paths()} if row.model is not None and row.model_row is None
           else {}),
        "n_ext": len(row.pdgs_in) + len(row.pdgs_out),
        "n_graphs": ngraphs,
        "n_flows": ncolor,
        "helicities": hels,
        "param_card": card_lines,
        **({"jamp_coefficients": read_jamp_coefficients(pdir, ngraphs)}
           if row.bank_amps else {}),
        "points": [
            {
                "momenta": pt,
                "helicity": [
                    {
                        "m2": h["m2"],
                        "jamps": h["jamps"],
                        **({"amps": h["amps"]}
                           if amps and (row.amp_points is None or i < row.amp_points)
                           and ih % row.amp_helicity_stride == 0
                           else {}),
                    }
                    for ih, h in enumerate(per_point[i])
                ],
            }
            for i, pt in enumerate(pts)
        ],
    }
    path = args.out or os.path.join(TABLE_DIR, f"{row.key}.json")
    if not args.out:
        os.makedirs(TABLE_DIR, exist_ok=True)
    with open(path, "w") as f:
        json.dump(table, f, indent=None, separators=(",", ":"))
        f.write("\n")
    print(f"wrote {path}: {len(pts)} points x {len(hels)} helicities x {ncolor} flows")


if __name__ == "__main__":
    main()
