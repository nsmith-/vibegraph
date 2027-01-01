#!/usr/bin/env python3
"""Per-point reference of FxFx merging in aMC@NLO: clustering, scales, Sudakov
factors, cuts and the weights they multiply.

`p p > e+ e- + 0, 1 j` at NLO is generated once as a whole process with four
massless flavours by a copy of the pinned MadGraph that carries
patches/fxfx-point-dump.patch. For each value of the merging cut `ptj` the event
mode (`ickkw = 3`) is compiled for a few subprocesses, and the first iteration of
each integration channel is run directly with the dump on. `u u~ > e+ e- g g`,
generated without its virtuals, supplies the gluon lines of the Sudakov factors,
which no Born with fewer partons has, and five Borns with two partons, also
without virtuals, supply whole calls at that multiplicity. Seven, generated with their
virtuals, supply calls with the virtual summed over helicities.

Every record is checked before it is written (`Checks` below): the Sudakov
exponents against an integration written here, the prefactors, scales and cut
decisions against the rules they follow.

Usage (inside the madgraph environment):
  python validation/madgraph/gen_fxfx_points.py [--work DIR] [--check]
  python validation/madgraph/gen_fxfx_points.py [--work DIR] events

The first form writes validation/nlo/fxfx/points.json, and for the Borns with two
partons points_two_partons.json and points_two_partons_virtual.json in the same
layout and sectors.json; with `--check` it compares a fresh run with them. `events` makes an event sample of the whole process per
`ptj` and writes validation/nlo/fxfx/weak_share.json: the share of the cross
section with a quark the merging does not match.

The work area is the cache: process directories, compiled variants and dumps are
kept, each named by the hash of what made it.
"""
import argparse
import concurrent.futures
import gzip
import hashlib
import json
import math
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

from fks_points import SECTOR_RECORDS, read_sectors

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
OUT = HERE.parent / "nlo" / "fxfx"
PARAM_CARD = HERE.parent / "nlo" / "amcatnlo" / "param_card.dat"
CUTS = HERE.parent / "nlo" / "amcatnlo" / "dy13_m60_120_mu_mz_cuts.f"
PATCH = HERE / "patches" / "fxfx-point-dump.patch"
PINNED = ROOT / "research" / "refs" / "mg5amcnlo"

SCRIPTS = {
    "dy01": """import model loop_sm
define p = g u c d s u~ c~ d~ s~
define j = p
generate p p > e+ e- / b t [QCD] @0
add process p p > e+ e- j / b t [QCD] @1
""",
    "uugg": """import model loop_sm
generate u u~ > e+ e- g g / b t [real=QCD]
""",
    "jj": """import model loop_sm
generate g u > e+ e- u g / b t [real=QCD]
add process u u > e+ e- u u / b t [real=QCD]
add process u u~ > e+ e- g g / b t [real=QCD]
add process g g > e+ e- u u~ / b t [real=QCD]
add process u u~ > e+ e- d d~ / b t [real=QCD]
""",
    "jj_virtual": """import model loop_sm
generate g u > e+ e- u g / b t [QCD]
add process u u > e+ e- u u / b t [QCD]
add process u u~ > e+ e- g g / b t [QCD]
add process g g > e+ e- u u~ / b t [QCD]
add process u u~ > e+ e- d d~ / b t [QCD]
add process u d > e+ e- u d / b t [QCD]
add process u u~ > e+ e- u u~ / b t [QCD]
""",
}
# variant: (process, ptj, subprocess directories dumped)
VARIANTS = {
    "ptj10": ("dy01", 10.0, ["P0_uux_emep_no_bt", "P1_uux_emepg_no_bt", "P1_ug_uemep_no_bt", "P1_gdx_dxemep_no_bt"]),
    "ptj30": ("dy01", 30.0, ["P0_uux_emep_no_bt", "P1_uux_emepg_no_bt", "P1_ug_uemep_no_bt", "P1_gdx_dxemep_no_bt"]),
    "gluon_lines": ("uugg", 10.0, ["P0_uux_emepgg_no_bt"]),
    "two_partons": ("jj", 10.0, ["P0_gu_uemepg_no_bt", "P0_uu_uuemep_no_bt", "P0_uux_emepgg_no_bt",
                                "P0_gg_emuuxep_no_bt", "P0_uux_emddxep_no_bt"]),
    "two_partons_virtual": ("jj_virtual", 10.0, [
        "P0_gu_uemepg_no_bt", "P0_uu_uuemep_no_bt", "P0_uux_emepgg_no_bt", "P0_gg_emuuxep_no_bt",
        "P0_uux_emddxep_no_bt", "P0_ud_udemep_no_bt", "P0_uux_uuxemep_no_bt"]),
}
# Runs whose virtual is compared: fewer calls, each loop summed over helicities, and
# MadLoop asked for this relative accuracy instead of 1e-3.
VIRTUAL = "two_partons_virtual"
VIRTUAL_CALLS = 30
VIRTUAL_ACCURACY = 1e-7
# nn23nlo, not MadGraph's default nn23lo1: aMC@NLO runs the coupling at two loops
# for both, and from 0.130 at M_Z that has no solution below 0.7 GeV, while the
# Sudakov integrand is frozen only below 0.5 GeV. It then integrates NaN and can
# loop for ever.
RUN_CARD = {
    "ickkw": "3", "parton_shower": "PYTHIA8", "pdlabel": "nn23nlo", "mll_sf": "60.0",
    "reweight_scale": "False", "reweight_PDF": "False", "store_rwgt_info": "False",
    "custom_fcts": "Cards/custom_cuts.f", "iseed": "101",
}
SEED = 101
CHANNEL_SECONDS = 300


def sha(*parts):
    h = hashlib.sha256()
    for p in parts:
        h.update(p.read_bytes() if isinstance(p, Path) else str(p).encode())
    return h.hexdigest()[:12]


def run(cmd, log, minutes, **kw):
    """MadGraph waits for ever when one of its parallel jobs fails, so every
    step has a time limit."""
    with open(log, "w") as f:
        try:
            r = subprocess.run(cmd, stdout=f, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL,
                               timeout=60 * minutes, **kw)
        except subprocess.TimeoutExpired:
            sys.exit("!!! %s still running after %d min; see %s" % (cmd[0], minutes, log))
    if r.returncode:
        sys.exit("!!! %s failed (%d); see %s" % (cmd[0], r.returncode, log))


def patched_tree(work):
    """The pinned tree with the dump patch, named by the patch's hash."""
    tree = work / ("mg5amcnlo-fxfx-" + sha(PATCH))
    if not (tree / "vg_done").exists():
        shutil.rmtree(tree, ignore_errors=True)
        shutil.copytree(PINNED, tree, symlinks=True, ignore=shutil.ignore_patterns(".git"))
        with open(PATCH) as f:
            subprocess.run(["patch", "-p1", "-s"], cwd=tree, stdin=f, check=True)
        (tree / "vg_done").touch()
    return tree


def generate(name, work):
    tree = patched_tree(work)
    pdir = work / ("%s-%s" % (name, sha(PATCH, SCRIPTS[name])))
    if not (pdir / "vg_done").exists():
        shutil.rmtree(pdir, ignore_errors=True)
        script = work / (name + ".mg5")
        # Ninja and COLLIER off: left on, MadGraph downloads and builds both.
        script.write_text("set ninja None --no_save\nset collier None --no_save\n"
                          + SCRIPTS[name] + "output %s -nojpeg\n" % pdir)
        print(">>> generating", name, flush=True)
        run(["bash", str(HERE / "mg5_pinned.sh"), str(script)], work / (name + ".generate.log"), 60,
            env=dict(os.environ, VG_MG5_ROOT=str(tree)))
        if not (pdir / "bin" / "aMCatNLO").exists():
            sys.exit("!!! no process directory; see %s" % (work / (name + ".generate.log")))
        (pdir / "vg_done").touch()
    return pdir


def install_cards(vdir, ptj, extra=None):
    card = vdir / "Cards" / "run_card.dat"
    text = (vdir / "Cards" / "run_card_default.dat").read_text()
    for key, value in dict(RUN_CARD, ptj=ptj, **(extra or {})).items():
        text, n = re.subn(r"(?m)^\s*[^#\n]*?=\s*%s\b.*$" % key, " %s = %s" % (value, key), text)
        if not n:
            text += "\n %s = %s\n" % (value, key)
    card.write_text(text)
    shutil.copy(PARAM_CARD, vdir / "Cards" / "param_card.dat")
    shutil.copy(CUTS, vdir / "Cards" / "custom_cuts.f")


def variant_dir(name, work, pdir, ptj, keep, tag):
    """A copy of the process directory with the variant's cards, silenced."""
    vdir = work / ("%s-%s" % (name, tag))
    if not vdir.exists():
        shutil.copytree(pdir, vdir, symlinks=True)
        shutil.copy(vdir / "Cards" / "run_card.dat", vdir / "Cards" / "run_card_default.dat")
        cfg = vdir / "Cards" / "amcatnlo_configuration.txt"
        lines = [l for l in cfg.read_text().splitlines()
                 if not re.match(r"\s*#?\s*(automatic_html_opening|notification_center|run_mode|nb_core)\s*=", l)]
        cores = os.environ.get("VG_NLO_CORES", str(os.cpu_count()))
        cfg.write_text("\n".join(lines + ["automatic_html_opening = False", "notification_center = False",
                                          "run_mode = 2", "nb_core = " + cores, ""]))
    if keep:
        (vdir / "SubProcesses" / "subproc.mg").write_text("\n".join(keep) + "\n")
    install_cards(vdir, ptj)
    return vdir


def build_env():
    lib = "-lc++" if sys.platform == "darwin" else "-lstdc++"
    return dict(os.environ, LDFLAGS=(os.environ.get("LDFLAGS", "") + " " + lib).strip())


INPUT = """{points} 1      ! points, iterations
0.2       ! desired fractional accuracy
1 -0.1     ! alpha, beta for Gsoft
-1 -0.1    ! alpha, beta for Gazi
1          ! Suppress amplitude (0 no, 1 yes)?
{helicity}          ! Exact helicity sum (0 yes, n = number/event)?
{channel}          ! Enter Configuration Number:
0          ! MINT imode: 0 to set-up grids, 1 to perform integral, 2 generate events
1 1 1      ! if imode is 1: Folding parameters for xi_i, y_ij and phi_i
all        ! all, born, real, virt
"""
LINKS = ["FKS_params.dat", "configs_and_props_info.dat", "leshouche_info.dat", "OLE_order.olc", "param_card.dat",
         "initial_states_map.dat", "symfact.dat"]


def run_channel(sub, channel, points, dump, helicity=1):
    """The first iteration of one channel from fresh grids; its run directory."""
    d = sub / ("VG_%s_%d_%d" % (channel, points, dump))
    shutil.rmtree(d, ignore_errors=True)
    d.mkdir()
    for f in LINKS:
        if (sub / f).exists():
            (d / f).symlink_to(".." / Path(f))
    (d / "randinit").write_text("r=%d" % SEED)
    (d / "input_app.txt").write_text(INPUT.format(points=points, channel=channel, helicity=helicity))
    env = build_env()
    env.pop("VG_FXFX_DUMP", None)
    if dump:
        env["VG_FXFX_DUMP"] = str(dump)
    with open(d / "input_app.txt") as i, open(d / "log.txt", "w") as o:
        try:
            r = subprocess.run(["../madevent_mintMC"], cwd=d, stdin=i, stdout=o, stderr=subprocess.STDOUT, env=env,
                               timeout=CHANNEL_SECONDS)
        except subprocess.TimeoutExpired:
            sys.exit("!!! %s still running after %d s" % (d, CHANNEL_SECONDS))
    if r.returncode:
        sys.exit("!!! %s failed; see %s" % (d, d / "log.txt"))
    return d


# --- reading a dump -------------------------------------------------------------

F_BORN = ["f_b", "f_nb"]
F_N1 = ["f_r", "f_s", "f_c", "f_dc", "f_sc", "f_dsc1", "f_dsc2", "f_dsc3", "f_dsc4",
        "f_MC_S", "f_s_MC_S", "f_c_MC_S", "f_sc_MC_S", "f_MC_H", "f_s_MC_H", "f_c_MC_H", "f_sc_MC_H"]
# Which Sudakov factor set_FxFx_scale multiplies each prefactor by.
SUDAKOV_OF = {f: "S" for f in F_BORN + F_N1}
SUDAKOV_OF.update(f_r="H", f_MC_H="H")
CHOICE = {1: "only", 2: "channel", 3: "counter"}


def read_dump(path):
    """The dump as {run settings, coupling table, calls}. A call is the Born
    kinematics evaluated for the n-body terms (`born`) and, for every FKS
    configuration, the Born kinematics again (`S`) and the real ones (`H`)."""
    settings, table, calls = None, [], []
    call = sector = kin = conf = cut = None
    pending, alts, before = [], [], {}
    for line in open(path):
        w = line.split()
        k = w[0]
        if k == "RUN":
            v = [float(x) for x in w[3:]]
            settings = {"maxjetflavor": int(w[1]), "nloop": int(w[2]), "ptj": v[0], "bwcutoff": v[1],
                        "alpha_s_mz": v[2], "quark_masses": v[3:]}
        elif k == "ALS":
            table.append([float(w[1]), float(w[2])])
        elif k == "CALL":
            call = {"call": int(w[1]), "born": None, "sectors": [], "weights": []}
            calls.append(call)
            sector, cut, pending, alts, conf = None, None, [], [], None
        elif k == "PRE":
            before = dict(zip(F_BORN if w[1] == "1" else F_N1, map(float, w[2:])))
        elif k == "CONF":
            conf = [int(x) for x in w[1:]]
        elif k == "ALT":
            v = [float(x) for x in w[3:]]
            alts.append({"topology": int(w[1]), "mu_f": v[0], "sudakov": v[1], "expansion": v[2], "mu": v[3:]})
        elif k == "ALN":
            alts[-1]["need_matching"] = [int(x) for x in w[2:]]
        elif k == "ALM":
            alts[-1]["mothers"] = [int(x) for x in w[2:]]
        elif k == "VIR":
            v = [float(x) for x in w[3:]]
            call["virtual"] = {"return_code": int(w[1]), "sampled_helicity": int(w[2]), "accuracy": v[0],
                               "accuracy_asked": v[1], "Q": v[2], "alpha_s": v[3], "born": v[4],
                               "finite": v[5], "poles": v[6:8], "poles_of_the_subtraction": v[8:10]}
        elif k == "SUD":
            pending.append({"line": int(w[1]), "type": int(w[2]), "mass": float(w[3]), "q0": float(w[4]),
                            "q1": float(w[5]), "q2": float(w[6]), "exponent": float(w[7]), "expansion": float(w[8])})
        elif k == "PT":
            i = [int(x) for x in w[1:]]
            assert conf[3] == i[2], line
            kin = {"real": i[0] > 0, "channel_topology": i[1], "topology": i[2], "choice": CHOICE[conf[4]],
                   "valid_topologies": conf[2], "pdg": [], "need_matching": [], "momenta": [], "merges": [], "mu": [],
                   "sudakov_terms": pending}
            if alts:
                kin["alternatives"] = alts
            pending, alts = [], []
        elif k == "P":
            kin["pdg"].append(int(w[2]))
            kin["need_matching"].append(int(w[3]))
            kin["momenta"].append([float(x) for x in w[4:]])
        elif k == "CL":
            kin["merges"].append({"legs": int(w[2]), "scale": float(w[4]), "pdg": [int(x) for x in w[5:]]})
        elif k == "CL0":
            kin["terminal_scale"] = float(w[1])
        elif k == "MUR":
            kin["mu"].append(float(w[2]))
        elif k == "W":
            kin.update(mu_f=float(w[1]), sudakov=float(w[2]), expansion=float(w[3]))
        elif k in ("SHS", "SHH"):
            v = [float(x) for x in w[2:]]
            kin.update(sudakov_applied=v[0], shower_scale=v[2])
            if k == "SHS":
                kin["expansion_applied"] = v[1]
            else:
                kin["reference_scale"] = v[3]
            fks = int(w[1])
        elif k == "PST":
            after = dict(zip(F_BORN if w[1] == "1" else F_N1, map(float, w[2:])))
            kin["prefactors"] = {f: [before[f], after[f]] for f in after if before[f] or after[f]}
            if w[1] == "1":
                call["born"] = kin
            elif w[1] == "2":
                sector = {"fks": fks, "S": kin}
                call["sectors"].append(sector)
            else:
                sector["H"] = kin
        elif k == "CUT":
            cut = {"partons": int(w[1]), "jets": int(w[2]), "ptj": float(w[3]), "min_scale": float(w[4])}
        elif k == "FXC":
            cut["pass"] = w[1] == "T"
        elif k in ("PSB", "PSS", "PSH"):
            where = call["born"] if k == "PSB" else sector.get("S" if k == "PSS" else "H")
            if where is not None:
                where["passes_all_cuts"] = w[1] == "T"
                if cut:
                    where["cut"] = cut
            cut = None
        elif k == "WGT":
            call["weights"].append([int(w[1]), int(w[2]), int(w[3]), "H" if w[4] == "T" else "S"]
                                   + [float(x) for x in w[5:]])
        else:
            sys.exit("!!! unknown record %r in %s" % (line, path))
    return settings, table, calls


def kinematics(calls):
    for c in calls:
        if c["born"]:
            yield c, c["born"]
        for s in c["sectors"]:
            yield c, s["S"]
            if "H" in s:
                yield c, s["H"]


# --- checks ---------------------------------------------------------------------

CF, CA = 4.0 / 3.0, 3.0


class Coupling:
    """alpha_s as aMC@NLO runs it for an internal PDF set: two loops at most,
    three to five flavours with thresholds at 1.42 and 4.7 GeV, tabulated at 256
    points per region and interpolated linearly in ln q."""

    MC, MB, MZ, TOP = 1.42, 4.7, 91.188, 1e5

    def __init__(self, alpha_mz, nloop):
        self.nloop = nloop
        self.at_mz = alpha_mz
        self.at_mb = self.evolve(alpha_mz, self.MZ, self.MB, 5)
        self.at_mc = self.evolve(self.at_mb, self.MB, self.MC, 4)
        lo, hi = math.log(self.MB), math.log(self.TOP)
        self.nodes = [lo + (hi - lo) * i / 255 for i in range(256)]
        self.values = [self.exact(math.exp(x)) for x in self.nodes]

    def evolve(self, a, q0, q, nf):
        """The renormalisation group equation's own implicit solution."""
        b0 = (33 - 2 * nf) / (12 * math.pi)
        b1 = (153 - 19 * nf) / (2 * math.pi * (33 - 2 * nf)) if self.nloop > 1 else 0.0
        t = b0 * math.log(q * q / (q0 * q0))

        def g(x):
            return 1 / x + (b1 * math.log(x / (1 + b1 * x)) if b1 else 0.0)
        target, x = g(a) + t, a / (1 + a * t)
        for _ in range(60):
            step = (g(x) - target) * x * x * (1 + b1 * x)
            x += step
            if abs(step) < 1e-16:
                break
        return x

    def exact(self, q):
        if q >= self.MB:
            return self.evolve(self.at_mz, self.MZ, q, 5)
        if q >= self.MC:
            return self.evolve(self.at_mb, self.MB, q, 4)
        return self.evolve(self.at_mc, self.MC, q, 3)

    def table(self, x):
        """At ln q >= ln mb."""
        h = self.nodes[1] - self.nodes[0]
        i = min(int((x - self.nodes[0]) / h), 254)
        return self.values[i] + (x - self.nodes[i]) / h * (self.values[i + 1] - self.values[i])


GAUSS = [(0.1834346424956498, 0.3626837833783620), (0.5255324099163290, 0.3137066458778873),
         (0.7966664774136267, 0.2223810344533745), (0.9602898564975363, 0.1012285362903763)]


def sudakov_exponent(kind, q0, q, settings, alpha=None, nf_heavy=6):
    """The exponent of one massless line between q0 and q, integrated here in
    ln q; with `alpha` None, its first-order term with the coupling stripped."""
    if q <= q0:
        return 0.0
    nf = settings["maxjetflavor"]
    kappa = CA * (67.0 / 18 - math.pi**2 / 6) - 5.0 / 9 * nf

    def rate(x):
        log, a = math.log(q) - x, alpha(x) if alpha else 1.0
        two_loop = a * kappa / (2 * math.pi) if alpha else 0.0
        if kind == "quark":
            return -2 * CF * a / math.pi * (log - 0.75 + log * two_loop)
        r = CA * a / math.pi * (log - 11.0 / 12 + log * two_loop) + nf * a / (6 * math.pi)
        for m in settings["quark_masses"][nf:nf_heavy]:
            u = 1 / (1 + m * m * math.exp(-2 * x))
            r += a / (4 * math.pi) * u * (1 - u / 3)
        return -2 * r
    # Break at the nodes of the coupling table, where its slope jumps.
    lo, hi = math.log(q0), math.log(q)
    h = math.log(Coupling.TOP / Coupling.MB) / 255
    first = math.log(Coupling.MB)
    ks = range(math.floor((lo - first) / h) + 1, math.ceil((hi - first) / h))
    edges = [lo] + [first + k * h for k in ks if lo < first + k * h < hi] + [hi]
    total = 0.0
    for a, b in zip(edges, edges[1:]):
        c, d = (a + b) / 2, (b - a) / 2
        total += d * sum(w * (rate(c + d * x) + rate(c - d * x)) for x, w in GAUSS)
    return total


class Checks:
    """Largest deviation and number of comparisons per named check."""

    # Tolerances: 1e-9 where the same expression is recomputed from printed
    # numbers; 5e-6 (1 + |exponent|) for the exponents, whose integrand has a kink at
    # every node of the coupling table that aMC@NLO's adaptive rule steps over;
    # 1e-6 for its Newton step in the coupling (5e-4, squared); 2e-6 for a nodal
    # scale that can carry its tie-breaking factor of 1 + 1e-6; for the virtual's
    # poles ten times the accuracy MadLoop is asked for.
    TOL = {"quark_exponent": 5e-6, "gluon_exponent": 5e-6, "alpha_s": 1e-6, "one_jet_scale_is_pt": 2e-6,
           "one_jet_hard_scale": 1e-9, "virtual_poles": 1e-6}

    def __init__(self):
        self.seen = {}

    def close(self, name, got, want, scale=None):
        d = abs(got - want) / (scale or max(abs(got), abs(want), 1e-300)) if got != want else 0.0
        n, worst = self.seen.get(name, (0, 0.0))
        self.seen[name] = (n + 1, max(worst, d))

    def true(self, name, ok):
        self.close(name, 0.0 if ok else 1.0, 0.0, scale=1.0)

    def report(self):
        bad = False
        for name, (n, worst) in sorted(self.seen.items()):
            ok = worst <= self.TOL.get(name, 1e-9)
            bad |= not ok
            print("    %-28s %7d comparisons, worst %.1e%s" % (name, n, worst, "" if ok else "   <-- FAILS"))
        if bad:
            sys.exit("!!! a check failed; nothing written")


def mdot(a, b):
    return a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3]


def check_calls(checks, settings, table, calls):
    coupling = Coupling(settings["alpha_s_mz"], settings["nloop"])
    for q, a in table:
        if q >= Coupling.MB:
            checks.close("alpha_s", a, coupling.table(math.log(q)))
    memo = {}

    def exponent(kind, q0, q, alpha):
        key = (kind, q0, q, alpha is None)
        if key not in memo:
            memo[key] = sudakov_exponent(kind, q0, q, settings, alpha)
        return memo[key]

    for call, k in kinematics(calls):
        terms = k["sudakov_terms"]
        for t in terms:
            kind = {1: "quark", 3: "gluon"}[t["type"]]
            if t["q0"] < Coupling.MB:
                continue
            for what, field, alpha in (("exponent", "exponent", coupling.table), ("expansion", "expansion", None)):
                hi, lo = (exponent(kind, t["q0"], t[q], alpha) for q in ("q2", "q1"))
                # aMC@NLO's rule aims at an error of eps (1 + |integral|): the
                # exponent passes through zero, and the event weight sees its
                # exponential.
                checks.close("%s_%s" % (kind, what), t[field], hi - lo, scale=1.0 + max(abs(hi), abs(lo)))
        checks.close("sudakov_is_exp_of_sum", k["sudakov"], math.exp(sum(t["exponent"] for t in terms)))
        total = sum(t["expansion"] for t in terms)
        checks.close("expansion_is_sum", k["expansion"], total,
                     scale=max([abs(t["expansion"]) for t in terms] + [1e-300]))
        checks.close("sudakov_capped_at_one", k["sudakov_applied"], min(k["sudakov"], 1.0))
        if not k["real"]:
            checks.close("expansion_capped_at_zero", k["expansion_applied"], min(k["expansion"], 0.0))
        checks.close("shower_scale_is_min_mu", k["shower_scale"], min(k["mu"]))
        checks.close("mu_f_is_mu_1", k["mu_f"], k["mu"][1] if len(k["mu"]) > 1 else k["mu"][0])
        for a in k.get("alternatives", []):
            if a["topology"] == k["topology"]:
                checks.true("alternative_taken_agrees", agrees(a, k) and a["mothers"] == [m["pdg"][0] for m in k["merges"]])
        if "cut" in k:
            c = k["cut"]
            checks.close("cut_scale_is_min_mu", c["min_scale"], min(k["mu"]))
            checks.true("cut_decision", c["pass"] == (c["partons"] - c["jets"] in (0, 1) and c["min_scale"] >= c["ptj"]))
        if len(k["pdg"]) == 4:
            pair = [a + b for a, b in zip(*k["momenta"][2:])]
            checks.close("zero_jet_scale_is_pair_mass", k["mu"][0], math.sqrt(mdot(pair, pair)))
        if len(k["pdg"]) == 5 and not k["real"] and len(k["mu"]) == 2:
            (jet,) = [p for p, f in zip(k["momenta"][2:], k["pdg"][2:]) if abs(f) < 7 or f == 21]
            checks.close("one_jet_scale_is_pt", k["mu"][1] / math.hypot(jet[1], jet[2]), 1.0, scale=1.0)
            pair = [a - b for a, b in zip([a + b for a, b in zip(*k["momenta"][:2])], jet)]
            if terms:
                q = [math.sqrt(abs(mdot(pair, pair) + 2 * mdot(beam, jet))) for beam in k["momenta"][:2]]
                checks.close("one_jet_hard_scale", min(abs(terms[0]["q2"] / x - 1) for x in q), 0.0, scale=1.0)
    for call in calls:
        for s in ([{"S": call["born"]}] if call["born"] else []) + call["sectors"]:
            for k in s.values():
                if not isinstance(k, dict):
                    continue
                for f, (x, y) in k["prefactors"].items():
                    kin = s["H"] if SUDAKOV_OF[f] == "H" else s["S"]
                    # The S call multiplies the counterterms and the S part of
                    # the Monte Carlo term, the H call the rest.
                    mine = f == "f_r" or f.endswith("MC_H")
                    factor = kin["sudakov_applied"] if mine == k["real"] else 1.0
                    checks.close("prefactor_rule", y, x * factor)


# --- statistics and selection ---------------------------------------------------

def is_quark(f):
    return 1 <= abs(f) <= 4


def weak_quarks(k):
    """Massless quarks the merging does not match, each with the scale of the
    merge that attached it."""
    out = []
    for i, (f, nm) in enumerate(zip(k["pdg"], k["need_matching"])):
        if is_quark(f) and nm == -1:
            scale = next((m["scale"] for m in k["merges"] if m["legs"] >> i & 1), k["terminal_scale"])
            out.append({"leg": i, "scale": scale})
    return out


def same(a, b, tol=1e-12):
    return len(a) == len(b) and all(abs(x - y) <= tol * max(abs(x), abs(y)) for x, y in zip(a, b))


def agrees(a, k):
    """Whether topology `a` gives the scales, factors and flags of the one taken."""
    return (same(a["mu"] + [a["mu_f"], a["sudakov"], a["expansion"]],
                 k["mu"] + [k["mu_f"], k["sudakov"], k["expansion"]])
            and a["need_matching"] == k["need_matching"][2:])


def alternatives_agree(k):
    return all(agrees(a, k) for a in k.get("alternatives", []))


def label_differences(k):
    """The sets of particle codes that the open topologies give one merge."""
    rows = [a["mothers"] for a in k.get("alternatives", [])]
    return {tuple(sorted(set(map(abs, c)))) for c in zip(*rows) if len(set(map(abs, c))) > 1}


def statistics(calls):
    out = {}
    for _, k in kinematics(calls):
        n = len(k["pdg"]) - 4 - k["real"]
        row = out.setdefault("%dj_%s" % (n, "H" if k["real"] else "S"), dict.fromkeys(
            ["points", "topology_only", "topology_channel", "topology_counter", "alternatives_differ",
             "counter_and_alternatives_differ", "with_unmatched_quark", "raw_sudakov_above_one"], 0))
        row["points"] += 1
        row["topology_" + k["choice"]] += 1
        differ = not alternatives_agree(k)
        row["alternatives_differ"] += differ
        row["counter_and_alternatives_differ"] += differ and k["choice"] == "counter"
        for labels in label_differences(k):
            name = "merge_labels_" + "_or_".join(map(str, labels))
            row[name] = row.get(name, 0) + 1
        row["with_unmatched_quark"] += bool(weak_quarks(k))
        row["raw_sudakov_above_one"] += k["sudakov"] > 1
    return out


def features(c):
    """The cases a comparison should meet, found in one call; each once at any
    point and once at one that passes all cuts."""
    every = set()
    for _, k in kinematics([c]):
        side = "H" if k["real"] else "S"
        found = set()
        if weak_quarks(k):
            found.add("unmatched_quark_" + side)
        if k["choice"] == "counter":
            found.add("counter_" + side)
        if not alternatives_agree(k):
            found.add("alternatives_differ_" + side)
        if k["sudakov_terms"]:
            found.add(("capped_" if k["sudakov"] > 1 else "suppressed_") + side)
        if "cut" in k and not k["cut"]["pass"]:
            c_ = k["cut"]
            found.add(("cut_by_scale_" if c_["min_scale"] < c_["ptj"] else "cut_by_jets_") + side)
        if k.get("passes_all_cuts"):
            found |= {"passes_" + f for f in found} | {"passes_" + side}
        every |= found
    return every


def select(calls):
    """The first call that shows each feature not shown by an earlier one, and
    of those only calls with a weight, unless nothing else shows it."""
    chosen, seen = [], set()
    for with_weight in (True, False):
        for c in calls:
            new = features(c) - seen
            if new and (c["weights"] or not with_weight):
                chosen.append(c)
                seen |= new
    return sorted(chosen, key=lambda c: (c["channel"], c["call"]))


def compact(c, sectors=3, every=False):
    """One call as banked: the Born kinematics once, and at most `sectors` FKS
    configurations, the features' own ones first, or all of `c`."""
    def strip(k):
        k = dict(k)
        k["unmatched_quarks"] = weak_quarks(k)
        if "alternatives" in k:
            k["alternatives_agree"] = alternatives_agree(k)
            if k["alternatives_agree"]:
                del k["alternatives"]
        return k
    keep, seen = [], set()
    for s in c["sectors"]:
        f = features({"born": None, "sectors": [s]}) - seen
        if f or not keep:
            keep.append(s)
            seen |= f
    keep = c["sectors"] if every else keep[:sectors]
    out = {"channel": c["channel"], "call": c["call"], "S": strip(c["born"]) if c["born"] else None, "sectors": []}
    fields = ["momenta", "mu", "mu_f", "sudakov_applied", "expansion_applied", "need_matching"]
    for s in keep:
        row = {"fks": s["fks"]}
        k = s["S"]
        # The counter can label a lepton pair a photon here and a Z there.
        if c["born"] and all(k[f] == c["born"][f] for f in fields) and [
                (m["legs"], m["scale"]) for m in k["merges"]] == [(m["legs"], m["scale"]) for m in c["born"]["merges"]]:
            row["S"] = {"as": "S", "prefactors": k["prefactors"]}
            if "passes_all_cuts" in k:
                row["S"]["passes_all_cuts"] = k["passes_all_cuts"]
        else:
            row["S"] = strip(k)
        if "H" in s:
            row["H"] = strip(s["H"])
        out["sectors"].append(row)
    ids = {s["fks"] for s in keep}
    out["weights"] = [w for w in c["weights"] if w[1] in ids or w[0] in (2, 3, 14, 15)]
    return out


# --- the reference --------------------------------------------------------------

COMMENT = [
    "One integrand call of aMC@NLO's event mode with ickkw = 3 per entry of `calls`. Energies in GeV, momenta "
    "[E, px, py, pz], incoming legs first; weights in pb. Frame: the centre of mass of the Born that belongs to the "
    "record. The S kinematics are at rest in it. So are H kinematics whose emission is off an outgoing leg; with an "
    "emission off a beam they are not: the incoming legs have different energies, and boosting such a record to its "
    "own centre of mass can change the clustering.",
    "S: the Born kinematics. sectors[].H: the real kinematics of FKS configuration `fks` (MadGraph's nFKSprocess, "
    "from 1). sectors[].S repeats the Born kinematics for the counterterms; {\"as\": \"S\"} means every number equals S "
    "(the topology may not).",
    "merges: in order; `legs` is the bit mask of external legs (leg i, from 0, is 1 << i), `scale` the nodal scale "
    "after MadGraph's correction of vertices with two coloured lines, `pdg` [mother, daughter, daughter]. "
    "terminal_scale: of the last 2 -> 1 step.",
    "mu[0] is the scale of the central process, mu[1:] the scale of each coupling the merging assigns; mu_f the "
    "factorisation scale. need_matching: 1 a jet, 0 colourless, -1 coloured but not matched; legs 0 and 1 mean nothing.",
    "sudakov_terms: per step and coloured line (type 1 quark, 3 gluon), exponent and expansion of "
    "S(q0, q2) - S(q0, q1); expansion has alpha_s stripped. sudakov = exp(sum of exponents), expansion = sum. "
    "*_applied: after min(., 1) and min(., 0).",
    "choice: how the topology was picked. `only`: the momenta leave one. `channel`: several, among them the "
    "integration channel's. `counter`: several, taken by a counter MadGraph saves between points, so a comparison "
    "must not test `topology` or the pdg codes of `merges` there. alternatives_agree: whether all of them give the "
    "same mu, mu_f, Sudakov factor, expansion and need_matching; where they do not, `alternatives` lists each.",
    "cut: passcuts_fxfx, with the partons it counts, the kT jets above ptj and the smallest mu; for the S kinematics "
    "`partons` includes the FKS parton at zero momentum. Absent when a lepton cut rejected the point first. "
    "passes_all_cuts: with the lepton cuts and the pair-mass window.",
    "prefactors: [before, after] set_FxFx_scale, zeros left out. weights: rows of `weight_columns`; `coef` have g_s "
    "divided out to the power `g_power`, the row's weight is densities times g^g_power (coef0 + coefR ln(muR^2/Q^2) "
    "+ coefF ln(muF^2/Q^2)). Types: 1 real, 2 Born, 3 integrated, 4 soft, 5 collinear, 6 soft-collinear, 8-10 the "
    "same with real kinematics, 11 and 12 Monte Carlo and real in S, 13 Monte Carlo in H, 14 virtual, 15 its "
    "approximant.",
]
VIRTUAL_FILE = "points_two_partons_virtual.json"
VIRTUAL_COMMENT = [
    "The calls here carry the virtual, generated with [QCD] and summed over helicities at every call: the driver's "
    "input `Exact helicity sum` is 0. aMC@NLO's own runs put 1 there, which sums the first virtual of a run and then "
    "draws one helicity per call.",
    "Type 14 is the whole finite part: coef0 is `virtual.finite` times f_nb after the Sudakov factor and the integration "
    "channel's weight, divided by g_s^g_power. That weight is not in `prefactors`, and the type 2 row has the same one. "
    "aMC@NLO would subtract an approximant a x Born, divide by the fraction of calls with a virtual, and add a x Born "
    "back as type 15; in the first iteration, which these calls are, a = 0 and the fraction is 1, so that there is no "
    "row of type 15. Type 3 has the other n-body terms, the first-order term of the Sudakov factor included.",
    "virtual: MadLoop's answer. return_code: hundreds 2 stable, 3 unstable and rescued in quadruple precision; tens 1 "
    "double, 2 quadruple precision; units 1 and 9 CutTools in double and quadruple precision, 3 IREGI. accuracy: its "
    "own relative estimate, where it stopped once below accuracy_asked. born, finite and poles (single, double) are squared "
    "matrix elements with the coupling alpha_s, the last two for the scale Q. over_born: weight of the type 14 row over that of the type 2 row.",
]
COLUMNS = ["type", "fks", "g_power", "event", "coef0", "coefR", "coefF", "g_s", "Q", "mu_r", "mu_f", "weight"]


def channels(sub):
    return (sub / "channels.txt").read_text().split()


def dump_directory(sub, calls, helicity=1):
    with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
        dirs = list(pool.map(lambda c: (c, run_channel(sub, c, calls, calls, helicity)), channels(sub)))
    settings, table, out = None, None, []
    for c, d in dirs:
        settings, table, part = read_dump(d / "fxfx_dump.dat")
        for x in part:
            x["channel"] = int(float(c))
        out += part
    return settings, table, out


def dump_is_inert(sub, calls=400, helicity=1):
    """One channel's grids and integral with and without the dump."""
    a, b = (run_channel(sub, channels(sub)[0], calls, d, helicity) for d in (0, calls))
    same_ = all((a / f).read_bytes() == (b / f).read_bytes() for f in ("mint_grids", "res_0"))
    print("    dump on and off, %s: %s" % (sub.name, "identical grids and integral" if same_ else "DIFFERENT"))
    if not same_:
        sys.exit("!!! the dump changes the integral of %s" % sub)
    return float((a / "res_0").read_text().split()[3])


def build(name, work):
    process, ptj, subs = VARIANTS[name]
    vdir = variant_dir(name, work, generate(process, work), ptj, subs,
                       sha(PATCH, SCRIPTS[process], PARAM_CARD, CUTS, json.dumps(RUN_CARD), ptj, *subs))
    if not (vdir / "vg_compiled").exists():
        print(">>> compiling", name, flush=True)
        run(["./bin/aMCatNLO", "compile", "MC", "-f"], work / (name + ".compile.log"), 30, cwd=vdir, env=build_env())
        for s in subs:
            if not (vdir / "SubProcesses" / s / "madevent_mintMC").exists():
                sys.exit("!!! %s not built; see %s" % (s, work / (name + ".compile.log")))
        (vdir / "vg_compiled").touch()
    if name == VIRTUAL:
        card = vdir / "Cards" / "FKS_params.dat"
        text, n = re.subn(r"(#PrecisionVirtualAtRunTime\n).*", r"\g<1>%.1e" % VIRTUAL_ACCURACY, card.read_text())
        assert n == 1, card
        card.write_text(text.replace("%.1e" % VIRTUAL_ACCURACY, ("%.1e" % VIRTUAL_ACCURACY).replace("e", "d")))
    return vdir


def check_frame(checks, sectors, calls):
    for _, k in kinematics(calls):
        if not k["real"]:
            checks.close("born_at_rest", k["momenta"][0][0], k["momenta"][1][0])
    for c in calls:
        for s in c["sectors"]:
            if "H" in s and sectors[s["fks"] - 1]["ij"][1] > 2:
                a, b = s["H"]["momenta"][:2]
                checks.close("outgoing_emission_at_rest", a[0], b[0])


def sector_tags(call, s, table):
    """What one FKS configuration of a call shows, both kinematics together."""
    ij = table[s["fks"] - 1]["ij"]
    tags = {"sector_%d" % s["fks"], "outgoing" if ij[1] > 2 else "incoming"}
    for side in "SH":
        k = s[side]
        weak = bool(weak_quarks(k))
        tags.add("%s_%s" % (side, "unmatched" if weak else "all_matched"))
        tags.add("%s_%s" % (side, "capped" if k["sudakov"] > 1 else "suppressed"))
        tags.add("%s_%s" % (side, "gluon_line" if any(t["type"] == 3 for t in k["sudakov_terms"]) else "quark_lines"))
        if ij[1] > 2 and weak:
            tags.add(side + "_unmatched_outgoing")
    where = "outgoing" if ij[1] > 2 else "incoming"
    for row in call["weights"]:
        if row[1] == s["fks"] and row[0] not in (2, 3):
            tags |= {"type_%d" % row[0], "type_%d_%s" % (row[0], where)}
    return tags


def two_parton_calls(calls, table, passing=6, failing=3, sectors=3):
    """Calls whose kept configurations all pass the cuts in S and in H, and calls
    in which only S, only H, and neither does. Each time the call that adds the
    most not yet shown; the first of equals."""
    def outcome(call, s):
        return call["born"]["passes_all_cuts"], s["H"]["passes_all_cuts"]
    groups = [((True, True), passing)] + [(o, failing // 3) for o in ((False, True), (True, False), (False, False))]
    chosen = []
    for want, count in groups:
        shown = {}
        pool = []
        for c in calls:
            if c["born"] and (c["weights"] or not any(want)):
                usable = [s for s in c["sectors"] if "H" in s and outcome(c, s) == want]
                if usable:
                    pool.append((c, [(s, sector_tags(c, s, table)) for s in usable]))
        for _ in range(count):
            best = None
            for c, usable in pool:
                seen, keep, gain = dict(shown), [], 0.0
                for _ in range(min(sectors, len(usable))):
                    def worth(tags):
                        return sum(4.0 ** -seen.get(t, 0) for t in tags)
                    s, tags = max((u for u in usable if u[0] not in keep), key=lambda u: worth(u[1]))
                    gain += worth(tags)
                    keep.append(s)
                    for t in tags:
                        seen[t] = seen.get(t, 0) + 1
                if best is None or gain > best[0]:
                    best = (gain, c, keep, seen)
            if best is None:
                sys.exit("!!! no call with S, H passing = %s, %s" % want)
            _, c, keep, shown = best
            pool = [p for p in pool if p[0] is not c]
            chosen.append(dict(c, sectors=sorted(keep, key=lambda s: s["fks"])))
    return [compact(c, every=True) for c in sorted(chosen, key=lambda c: (c["channel"], c["call"]))]


def row_of(call, kind):
    rows = [w for w in call["weights"] if w[0] == kind]
    return rows[0] if len(rows) == 1 else None


def check_virtuals(checks, calls):
    """That the record of the loop provider is the virtual row of its call, and that it
    is a helicity sum: its poles are those of the subtraction, which are summed."""
    for c in calls:
        row = row_of(c, 14)
        checks.true("no_approximant", row_of(c, 15) is None)
        if "virtual" not in c:
            checks.true("no_virtual_no_row", row is None)
            continue
        v = c["virtual"]
        checks.true("virtual_summed_over_helicities", v["sampled_helicity"] == 0)
        if v["finite"] == 0.0 and row is None:
            continue
        for ours, theirs in zip(v["poles"], v["poles_of_the_subtraction"]):
            checks.close("virtual_poles", ours, theirs)
        checks.close("virtual_coupling", v["alpha_s"], row[7]**2 / (4 * math.pi))
        checks.close("virtual_Q", v["Q"], row[8])
        born = row_of(c, 2)
        # Against the Born row: both carry the integration channel's weight, which is
        # multiplied in after the prefactors are dumped.
        checks.close("virtual_over_born", row[4] * row[7]**(row[2] - born[2]) / born[4], v["finite"] / v["born"])


def virtual_calls(calls, n=8):
    """Calls with a stable virtual, evenly spaced in its ratio to the Born, both ends
    included, and the one with the largest weight."""
    pool = []
    for c in calls:
        born, virtual = row_of(c, 2), row_of(c, 14)
        if born and virtual and c["virtual"]["return_code"] // 100 in (2, 3):
            pool.append((virtual[-1] / born[-1], c))
    pool.sort(key=lambda p: p[0])
    if len(pool) < n:
        sys.exit("!!! only %d calls with a stable virtual" % len(pool))
    top = max(range(len(pool)), key=lambda i: abs(row_of(pool[i][1], 14)[-1]))
    chosen = sorted({round(i * (len(pool) - 1) / (n - 2)) for i in range(n - 1)} | {top})
    return [dict(compact(pool[i][1], sectors=2), virtual=dict(pool[i][1]["virtual"], over_born=pool[i][0]))
            for i in chosen]


def gluon_calls(calls, n=6):
    """Born points whose factors hold a gluon line, one per hard scale."""
    out = []
    for c in calls:
        k = c["born"]
        if k and any(t["type"] == 3 for t in k["sudakov_terms"]) and k["passes_all_cuts"]:
            out.append(compact(dict(c, sectors=[], weights=[])))
        if len(out) == n:
            break
    return out


def reference(work, calls):
    doc = {"_comment": COMMENT, "generated_by": "validation/madgraph/gen_fxfx_points.py",
           "mg_version": re.search(r"version\s*=\s*(\S+)", (PINNED / "VERSION").read_text()).group(1),
           "pdf": "nn23nlo, MadGraph's internal copy of NNPDF23_nlo_as_0119_qed", "seed": SEED,
           "run_card": RUN_CARD, "pair_mass_window": [60.0, 120.0], "weight_columns": COLUMNS, "variants": {}}
    lists, virtual_lists = {}, {}
    for name, (process, ptj, subs) in VARIANTS.items():
        vdir = build(name, work)
        variant = {"process": SCRIPTS[process].strip().splitlines()[1:], "ptj": ptj, "subprocesses": {}}
        checks, everything = Checks(), []
        print(">>> dumping", name, flush=True)
        helicity = 0 if name == VIRTUAL else 1
        for s in subs:
            settings, table, got = dump_directory(vdir / "SubProcesses" / s, VIRTUAL_CALLS if name == VIRTUAL else calls,
                                                  helicity)
            if settings["ptj"] != ptj:
                sys.exit("!!! %s ran with ptj = %s" % (s, settings["ptj"]))
            check_calls(checks, settings, table, got)
            sectors = read_sectors(vdir / "SubProcesses" / s)
            check_frame(checks, sectors, got)
            everything += got
            if name == "gluon_lines":
                picked = gluon_calls(got)
            elif name == "two_partons":
                picked = two_parton_calls(got, sectors)
                lists[s] = sectors
            elif name == VIRTUAL:
                check_virtuals(checks, got)
                picked = virtual_calls(got)
                virtual_lists[s] = sectors
            else:
                picked = [compact(c) for c in select(got)]
            variant["subprocesses"][s] = {"calls": picked}
        variant["settings"] = settings
        variant["alpha_s"] = [r for r in table if 1.0 <= r[0] <= 2000][::4]
        variant["statistics"] = statistics(everything)
        # The first channel's integral of |weight| in pb after one iteration.
        variant["integral_with_and_without_dump"] = {
            s: dump_is_inert(vdir / "SubProcesses" / s, VIRTUAL_CALLS if name == VIRTUAL else 400, helicity)
            for s in subs}
        checks.report()
        print("    " + json.dumps(variant["statistics"]))
        doc["variants"][name] = variant
    two = {"two_partons": doc["variants"].pop("two_partons")}
    virtual = {VIRTUAL: doc["variants"].pop(VIRTUAL)}
    return {"points.json": doc, "points_two_partons.json": dict(doc, variants=two), VIRTUAL_FILE: dict(
        doc, _comment=COMMENT + VIRTUAL_COMMENT, variants=virtual), "sectors.json": {
        "description": "The FKS sectors of the generated code for points_two_partons.json and"
                       " points_two_partons_virtual.json, whose `fks` counts them from 1. Each subprocess was generated by itself, so no sector sums flavour copies.",
        "source": "aMC@NLO (MadGraph 3.7.1, the pinned mg5amcnlo tree); model loop_sm, four massless flavours",
        "records": SECTOR_RECORDS, "processes": {"two_partons": lists, VIRTUAL: virtual_lists}}}


# --- the event sample -----------------------------------------------------------

EVENT_CARD = {"nevents": "10000", "req_acc": "0.03"}


def read_events(path):
    """(Born multiplicity, kinematics, pair mass, weight, unmatched quarks) per
    event. An unmatched quark's <scales> entry is 0.001 GeV below SCALUP."""
    text = gzip.open(path, "rt").read()
    for block in text.split("<event ")[1:]:
        lines = block.split("\n")
        n_born = int(re.search(r"npNLO='\s*(-?\d+)", lines[0]).group(1))
        head = lines[1].split()
        weight, scalup = float(head[2]), float(head[3])
        legs = [l.split() for l in lines[2:2 + int(head[0])]]
        scales = {int(i): float(v) for i, v in re.findall(r'pt_clust_(\d+)="([^"]+)"', block)}
        final = [(i + 1, int(l[0]), [float(x) for x in l[6:10]]) for i, l in enumerate(legs) if l[1] == "1"]
        jets = [i for i, f, _ in final if is_quark(f) or f == 21]
        pair = [sum(x) for x in zip(*(p for _, f, p in final if abs(f) == 11))]
        mass = math.sqrt(pair[3] ** 2 - pair[0] ** 2 - pair[1] ** 2 - pair[2] ** 2)
        weak = sum(scalup - scales[i] > 5e-4 for i in jets)
        yield n_born, "H" if len(jets) > n_born else "S", mass, weight, weak


def shares(events):
    rows = {}
    for n, side, mass, w, weak in events:
        for key in ("%dj" % n, "%dj_%s" % (n, side), "all"):
            for window in ("60-120", "81-101") if 81 < mass < 101 else ("60-120",):
                r = rows.setdefault(key, {}).setdefault(window, [0, 0, 0.0, 0.0, 0.0])
                r[0] += 1
                r[1] += weak > 0
                r[2] += w
                r[3] += w * (weak > 0)
                r[4] += abs(w)
    out = {}
    for key, windows in sorted(rows.items()):
        out[key] = {}
        for window, (n, nw, s, sw, sabs) in windows.items():
            if not s:
                continue
            unit = sabs / n
            share = sw / s
            # The weights are +-unit; error of a ratio of two correlated sums.
            var = nw * unit**2 * (1 - share) ** 2 + (n - nw) * unit**2 * share**2
            out[key][window] = {"events": n, "with_unmatched_quark": nw, "signed_share": share,
                                "signed_share_error": math.sqrt(var) / abs(s), "absolute_share": nw / n}
    return out


def event_shares(work):
    doc = {"_comment": "Share of the cross section before the shower's veto in events with a quark the merging "
                       "does not match (<scales> entry below SCALUP), per Born multiplicity (npNLO) and S/H "
                       "kinematics, for pair masses of 60-120 and 81-101 GeV. p p > e+ e- + 0, 1 j, ickkw = 3.",
           "generated_by": "validation/madgraph/gen_fxfx_points.py events", "seed": SEED,
           "run_card": dict(RUN_CARD, **EVENT_CARD), "ptj": {}}
    for ptj in (10.0, 30.0):
        tag = "ev" + sha(PATCH, SCRIPTS["dy01"], PARAM_CARD, CUTS, json.dumps(RUN_CARD), json.dumps(EVENT_CARD), ptj)
        name = "events_ptj%d" % ptj
        vdir = variant_dir(name, work, generate("dy01", work), ptj, None, tag)
        lhe = vdir / "Events" / "vg" / "events.lhe.gz"
        if not lhe.exists():
            install_cards(vdir, ptj, EVENT_CARD)
            print(">>> events", name, flush=True)
            run(["./bin/generate_events", "aMC@NLO", "-p", "-f", "-n", "vg"], work / (name + ".log"), 240, cwd=vdir,
                env=build_env())
            if not lhe.exists():
                sys.exit("!!! no events; see %s" % (work / (name + ".log")))
        summary = (vdir / "Events" / "vg" / "summary.txt").read_text()
        doc["ptj"]["%g" % ptj] = {"cross_section": re.search(r"Total cross section:\s*(.*)", summary).group(1).strip(),
                                  "shares": shares(read_events(lhe))}
        print(json.dumps(doc["ptj"]["%g" % ptj]["shares"]["1j"]))
    return doc


def dump_json(value, indent=0):
    """Rows of numbers on one line, everything else indented by one space."""
    if isinstance(value, float):
        return repr(float("%.14g" % value))
    if isinstance(value, list) and all(isinstance(v, (int, float, str)) for v in value):
        return "[" + ", ".join(dump_json(v) for v in value) + "]"
    if isinstance(value, dict) and all(not isinstance(v, (dict, list)) for v in value.values()):
        return "{" + ", ".join("%s: %s" % (json.dumps(k), dump_json(v)) for k, v in value.items()) + "}"
    flat = json.dumps(value, separators=(", ", ": "))
    if not isinstance(value, (dict, list)):
        return flat
    pad = " " * (indent + 1)
    if isinstance(value, dict):
        rows = ["%s%s: %s" % (pad, json.dumps(k), dump_json(v, indent + 1)) for k, v in value.items()]
        return "{\n" + ",\n".join(rows) + "\n" + " " * indent + "}"
    return "[\n" + ",\n".join(pad + dump_json(v, indent + 1) for v in value) + "\n" + " " * indent + "]"


def compare(old, new, where="", rel=1e-7):
    """Differences between two documents. Numbers agree to `rel` or, for a
    momentum or a coefficient that cancels, to 1e-9 of 1 GeV."""
    if type(old) is not type(new) and not (isinstance(old, (int, float)) and isinstance(new, (int, float))):
        return ["%s: %r is now %r" % (where, old, new)]
    if isinstance(old, dict):
        out = ["%s: keys differ: %s" % (where, sorted(set(old) ^ set(new)))] if set(old) != set(new) else []
        return out + [d for k in old if k in new for d in compare(old[k], new[k], where + "/" + k, rel)]
    if isinstance(old, list):
        if len(old) != len(new):
            return ["%s: %d entries, now %d" % (where, len(old), len(new))]
        return [d for i, (a, b) in enumerate(zip(old, new)) for d in compare(a, b, "%s/%d" % (where, i), rel)]
    if isinstance(old, float) and isinstance(new, (int, float)):
        return [] if abs(old - new) <= max(rel * max(abs(old), abs(new)), 1e-9) else ["%s: %r is now %r" % (where, old, new)]
    return [] if old == new else ["%s: %r is now %r" % (where, old, new)]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("what", nargs="?", default="points", choices=["points", "events"])
    parser.add_argument("--work", type=Path, default=HERE / "work" / "fxfx")
    parser.add_argument("--calls", type=int, default=300, help="integrand calls dumped per channel")
    parser.add_argument("--check", action="store_true", help="compare with the committed file, write nothing")
    args = parser.parse_args()
    work = args.work.resolve()
    work.mkdir(parents=True, exist_ok=True)
    if args.what == "events":
        OUT.mkdir(parents=True, exist_ok=True)
        (OUT / "weak_share.json").write_text(dump_json(event_shares(work)) + "\n")
        return
    docs = {name: json.loads(dump_json(doc)) for name, doc in reference(work, args.calls).items()}
    if args.check:
        diff = [name + d for name, doc in docs.items() for d in compare(json.loads((OUT / name).read_text()), doc)]
        for d in diff[:20]:
            print("   ", d)
        sys.exit("!!! %d differences from %s" % (len(diff), OUT) if diff else 0)
    OUT.mkdir(parents=True, exist_ok=True)
    for name, doc in docs.items():
        (OUT / name).write_text(dump_json(doc) + "\n")
        print("wrote", OUT / name)


if __name__ == "__main__":
    main()
