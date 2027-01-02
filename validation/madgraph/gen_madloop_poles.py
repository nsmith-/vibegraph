#!/usr/bin/env python3
"""MadLoop's one-loop QCD virtuals at fixed phase-space points.

For each process of a bank this writes the pinned MadGraph's standalone loop
output (`[virt=QCD]`) in the bank's variants (which heavy quarks are forbidden),
runs it through madloop_driver.f at given momenta and muR, and records the Born,
the finite part and the 1/eps and 1/eps^2 coefficients together with the
convention they are stated in:

  poles      validation/nlo/madloop_poles.json: massive b and t loops included,
             summed over helicity.
  reference  validation/oneloop/madloop_reference.json: b and t forbidden (and a
             variant with a massless b), summed and per helicity, with the R2 and
             UV counterterm parts read apart from the loop part.

A file is written only if every check passes. `--check` compares with the
committed file instead of writing it. The reference bank reads the committed
poles bank to compare the poles and record what the heavy loops contribute.
`--only PROCESS` (repeatable) runs that process of the reference bank alone and
keeps the committed entries of the others: a process with two partons beside a
lepton pair takes much longer to build than all the smaller ones together.

Usage (inside the madgraph environment):
  python validation/madgraph/gen_madloop_poles.py [--work DIR] [--check]
      [--only PROCESS]... [poles] [reference]

The process directories under the work area are a cache; delete one to
regenerate it.
"""
import argparse
import contextlib
import json
import math
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
NLO = HERE.parent / "nlo"
PARAM_CARD = NLO / "amcatnlo" / "param_card.dat"
DRIVER = HERE / "madloop_driver.f"
OUT = {
    "poles": NLO / "madloop_poles.json",
    "reference": HERE.parent / "oneloop" / "madloop_reference.json",
}

MZ = 91.188
CF, CA, TR = 4.0 / 3.0, 3.0, 0.5
CASIMIR = {"q": CF, "g": CA}


def beta0(nf):
    return 11.0 / 6.0 * CA - 2.0 / 3.0 * TR * nf


def gamma(kind, nf):
    return 1.5 * CF if kind == "q" else beta0(nf)


# variant: (model, forbidden particles, massless flavours in the loops, whether
# massive quarks run in the loops). loop_sm's default restriction has u, d, s, c
# massless, b and t massive.
VARIANTS = {
    "massive_b_t": ("loop_sm", "", 4, True),
    "nf4": ("loop_sm", " / b t", 4, False),
    "nf5": ("loop_sm-no_b_mass", " / t", 5, False),
    "massive_t": ("loop_sm-no_b_mass", "", 5, True),
}

# process: (parton class of each leg, None if colourless; masses of the final
# legs; power of alpha_s in the squared Born; initial spin x colour average;
# identical-particle factor)
PROCESSES = {
    "e+ e- > u u~": ([None, None, "q", "q"], (0.0, 0.0), 0, 4, 1),
    "u u~ > e+ e-": (["q", "q", None, None], (0.0, 0.0), 0, 36, 1),
    "d u~ > e- ve~": (["q", "q", None, None], (0.0, 0.0), 0, 36, 1),
    "u u~ > z g": (["q", "q", None, "g"], (MZ, 0.0), 1, 36, 1),
    "u u~ > g g": (["q", "q", "g", "g"], (0.0, 0.0), 2, 36, 2),
    "u g > u g": (["q", "g", "q", "g"], (0.0, 0.0), 2, 96, 1),
    "g g > g g": (["g", "g", "g", "g"], (0.0, 0.0), 2, 256, 2),
    "u u~ > d d~": (["q", "q", "q", "q"], (0.0, 0.0), 2, 36, 1),
    "u u~ > u u~": (["q", "q", "q", "q"], (0.0, 0.0), 2, 36, 1),
    "u u~ > e+ e- g": (["q", "q", None, None, "g"], (0.0,) * 3, 1, 36, 1),
    "d d~ > e+ e- g": (["q", "q", None, None, "g"], (0.0,) * 3, 1, 36, 1),
    "u g > e+ e- u": (["q", "g", None, None, "q"], (0.0,) * 3, 1, 96, 1),
    "g u~ > e+ e- u~": (["g", "q", None, None, "q"], (0.0,) * 3, 1, 96, 1),
    "u u~ > z g g": (["q", "q", None, "g", "g"], (MZ, 0.0, 0.0), 2, 36, 2),
    "u u~ > e+ e- g g": (["q", "q", None, None, "g", "g"], (0.0,) * 4, 2, 36, 2),
    "u g > e+ e- u g": (["q", "g", None, None, "q", "g"], (0.0,) * 4, 2, 96, 1),
    "g g > e+ e- u u~": (["g", "g", None, None, "q", "q"], (0.0,) * 4, 2, 256, 1),
    "u u~ > e+ e- d d~": (["q", "q", None, None, "q", "q"], (0.0,) * 4, 2, 36, 1),
    "u u~ > e+ e- u u~": (["q", "q", None, None, "q", "q"], (0.0,) * 4, 2, 36, 1),
    "u d > e+ e- u d": (["q", "q", None, None, "q", "q"], (0.0,) * 4, 2, 36, 1),
    "g u > z u": (["g", "q", None, "q"], (MZ, 0.0), 1, 96, 1),
    "d d~ > z g": (["q", "q", None, "g"], (MZ, 0.0), 1, 36, 1),
    "g u > e+ e- u": (["g", "q", None, None, "q"], (0.0,) * 3, 1, 96, 1),
    "b b~ > e+ e-": (["q", "q", None, None], (0.0, 0.0), 0, 36, 1),
    "b b~ > e+ e- g": (["q", "q", None, None, "g"], (0.0,) * 3, 1, 36, 1),
    "g b > e+ e- b": (["g", "q", None, None, "q"], (0.0,) * 3, 1, 96, 1),
}
# Evaluated by gen_madloop_heavy_loops.py or gen_madloop_top_loops.py alone.
ELSEWHERE = ("g u > z u", "d d~ > z g", "g u > e+ e- u", "b b~ > e+ e-", "b b~ > e+ e- g", "g b > e+ e- b")
SPIN_AVERAGE = 4


def two_body(sqrt_s, cos_theta, phi, generic_frame):
    return {"sqrt_s": sqrt_s, "cos_theta": cos_theta, "phi": phi, "generic_frame": generic_frame}


# Two final legs: the direction of leg 3 in the partonic centre-of-mass frame.
# More: a colourless pair (or a Z of mass pair_mass) recoils against one parton,
# or against two of invariant mass recoil_mass. Each direction is [cos theta, phi]
# in the rest frame of what decays: the pair's in the partonic centre of mass, the
# positron's in the pair's rest frame, the first parton's in the recoil's.
# generic_frame: the momenta are then rotated and boosted off the z axis.
POLES_POINTS = [two_body(200.0, 0.31, 0.7, False), two_body(640.0, -0.62, 2.9, False)]
REFERENCE_POINTS = {
    "two_body": POLES_POINTS + [two_body(430.0, 0.47, 4.1, True), two_body(1000.0, -0.25, 5.2, False)],
    "pair_and_parton": [
        {"sqrt_s": 200.0, "pair_mass": MZ, "pair": [0.31, 0.7], "lepton": [-0.43, 1.9], "generic_frame": False},
        {"sqrt_s": 640.0, "pair_mass": 250.0, "pair": [-0.52, 2.9], "lepton": [0.22, 4.4], "generic_frame": False},
        {"sqrt_s": 430.0, "pair_mass": 60.0, "pair": [0.47, 4.1], "lepton": [0.35, 0.6], "generic_frame": True},
        {"sqrt_s": 1000.0, "pair_mass": MZ, "pair": [-0.25, 5.2], "lepton": [0.58, 2.5], "generic_frame": False},
    ],
    "pair_and_two_partons": [
        {"sqrt_s": 500.0, "pair_mass": MZ, "pair": [0.28, 0.9], "lepton": [-0.37, 2.2],
         "recoil_mass": 260.0, "parton": [0.41, 1.3], "generic_frame": False},
        {"sqrt_s": 800.0, "pair_mass": 220.0, "pair": [-0.45, 3.7], "lepton": [0.31, 5.1],
         "recoil_mass": 350.0, "parton": [-0.24, 0.8], "generic_frame": True},
    ],
}
MU_R = [91.188, 350.0]
IN_POLES = ("e+ e- > u u~", "u u~ > e+ e-", "d u~ > e- ve~", "u u~ > z g", "u u~ > g g",
            "u g > u g", "g g > g g")
RUNS = {
    "poles": [(p, "massive_b_t") for p in IN_POLES],
    "reference": [(p, "nf4") for p in PROCESSES if p not in ("u u~ > e+ e-", "d u~ > e- ve~", *ELSEWHERE)]
    + [(p, "nf5") for p in ("u u~ > g g", "g g > g g", "u u~ > d d~", "u u~ > u u~")],
}


def points_of(bank, process):
    if bank == "poles":
        return POLES_POINTS
    legs, masses = PROCESSES[process][:2]
    if len(masses) == 2:
        return REFERENCE_POINTS["two_body"]
    partons = sum(k is not None for k in legs[2:])
    points = REFERENCE_POINTS["pair_and_parton" if partons == 1 else "pair_and_two_partons"]
    if len(masses) == partons + 2:
        return points
    # One Z in the place of the pair: always on its shell, and no decay.
    return [{k: masses[0] if k == "pair_mass" else v for k, v in p.items() if k != "lepton"} for p in points]


def direction(cos_theta, phi):
    sin_theta = math.sqrt(1 - cos_theta**2)
    return [sin_theta * math.cos(phi), sin_theta * math.sin(phi), cos_theta]


def momenta(kin, masses):
    """The incoming legs along the z axis, then the final legs in order."""
    sqrt_s = kin["sqrt_s"]
    half = sqrt_s / 2
    moms = [[half, 0.0, 0.0, half], [half, 0.0, 0.0, -half]]
    if "pair_mass" not in kin:
        m3, m4 = masses
        e3 = (sqrt_s**2 + m3**2 - m4**2) / (2 * sqrt_s)
        p = math.sqrt(e3**2 - m3**2)
        cos_theta, phi = kin["cos_theta"], kin["phi"]
        sin_theta = math.sqrt(1 - cos_theta**2)
        v = [p * sin_theta * math.cos(phi), p * sin_theta * math.sin(phi), p * cos_theta]
        moms += [[e3] + v, [sqrt_s - e3] + [-x for x in v]]
    else:
        pair, recoil = decay([sqrt_s, 0.0, 0.0, 0.0], sqrt_s, kin["pair_mass"],
                             kin.get("recoil_mass", 0.0), kin["pair"])
        moms += decay(pair, kin["pair_mass"], 0.0, 0.0, kin["lepton"]) if "lepton" in kin else [pair]
        moms += decay(recoil, kin["recoil_mass"], 0.0, 0.0, kin["parton"]) if "parton" in kin else [recoil]
    if not kin["generic_frame"]:
        return moms
    return [rotate_and_boost(p, m) for p, m in zip(moms, (0.0, 0.0, *masses))]


def decay(parent, mass, m1, m2, angles):
    """Two bodies from one, the first along angles in the rest frame. The energies
    are those of the mass shells."""
    e1 = (mass**2 + m1**2 - m2**2) / (2 * mass)
    p = math.sqrt(e1**2 - m1**2)
    v = [p * x for x in direction(*angles)]
    beta = [x / parent[0] for x in parent[1:]]
    first = boost(v, e1, m1, beta)
    second = [a - b for a, b in zip(parent[1:], first[1:])]
    return [first, [math.sqrt(sum(q * q for q in second) + m2 * m2)] + second]


def boost(v, energy, mass, beta):
    g = 1 / math.sqrt(1 - sum(b * b for b in beta))
    bp = sum(b * q for b, q in zip(beta, v))
    v = [q + (g * g / (g + 1) * bp + g * energy) * b for b, q in zip(beta, v)]
    return [math.sqrt(sum(q * q for q in v) + mass * mass)] + v


def rotate_and_boost(p, mass):
    """A fixed rotation (about y, then z) and a boost. The energy is recomputed
    from the mass shell."""
    _, x, y, z = p
    c, s = math.cos(0.9), math.sin(0.9)
    x, z = c * x + s * z, -s * x + c * z
    c, s = math.cos(2.3), math.sin(2.3)
    x, y = c * x - s * y, s * x + c * y
    beta = (0.28, -0.21, 0.35)
    return boost((x, y, z), p[0], mass, beta)


def dot(a, b):
    return a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3]


def generate(process, variant, work):
    model, forbidden, _, _ = VARIANTS[variant]
    name = process.translate(str.maketrans({"+": "p", "-": "m", "~": "x", ">": "_", " ": ""}))
    name = f"madloop_{name}_{variant}"
    procdir = work / name
    log = work / f"{name}.log"
    if not (procdir / "SubProcesses").is_dir():
        script = work / f"{name}.mg5"
        script.write_text(
            "set ninja None --no_save\nset collier None --no_save\n"
            f"import model {model}\n"
            f"generate {process}{forbidden} [virt=QCD]\n"
            f"output standalone {procdir} -nojpeg\n"
        )
        with open(log, "w") as f:
            subprocess.run(["bash", str(HERE / "mg5_pinned.sh"), str(script)],
                           stdout=f, stderr=subprocess.STDOUT, check=True)
    shutil.copy(PARAM_CARD, procdir / "Cards" / "param_card.dat")
    (pdir,) = [d for d in (procdir / "SubProcesses").glob("P*") if d.is_dir()]
    # A threshold this tight sends any point double precision cannot settle to
    # quadruple precision. Without the helicity filter there is no
    # initialisation phase, and no helicity is identified with another.
    params = procdir / "Cards" / "MadLoopParams.dat"
    text = params.read_text()
    text, n1 = re.subn(r"(#MLStabThres\n)!?[^\n]*", r"\g<1>1.0d-10", text)
    text, n2 = re.subn(r"(#HelicityFilterLevel\n)!?[^\n]*", r"\g<1>0", text)
    assert (n1, n2) == (1, 1)
    params.write_text(text)
    assert (pdir / "MadLoop5_resources" / "MadLoopParams.dat").resolve() == params.resolve()
    counts = re.search(r"diagrams generated: (\d+) Born, (\d+)(?:\(\+(\d+)\))? loops, (\d+) R2, (\d+) UV",
                       log.read_text())
    counts = dict(zip(("born", "loop", "loop_identified_with_another", "r2", "uv"),
                      (int(x or 0) for x in counts.groups())))
    return pdir, counts


def build_driver(pdir):
    """Put madloop_driver.f in the place of MadLoop's own driver, with the
    dimensions, the counterterm calls and the kind of each counterterm amplitude
    read from this subprocess's source."""
    source = (pdir / "loop_matrix.f").read_text()
    calls = sorted(set(re.findall(r"CALL (ML5_0_HELAS_CALLS_(?:AMPB|UVCT)_\d+)\(P,NHEL,H,IC\)", source)),
                   key=lambda c: ("UVCT" in c, int(c.rsplit("_", 1)[1])))
    helas = "".join((pdir / (c[len("ML5_0_"):].lower() + ".f")).read_text() for c in calls)
    helas = re.sub(r"\n     \S *", "", helas)
    dims = {k: int(re.search(rf"\b{k}=(\d+)", source).group(1))
            for k in ("NEXTERNAL", "NCOMB", "NBORNAMPS", "NCTAMPS", "NLOOPAMPS")}
    kinds = [0] * dims["NCTAMPS"]
    for args in re.findall(r"CALL \w+\((.*AMPL\(\d+,\d+\))\)", helas):
        i = int(re.search(r"AMPL\(\d+,(\d+)\)", args).group(1)) - 1
        r2 = re.search(r"\b\w*R2\w*", args) is not None
        # A wavefunction constant multiplies a Born amplitude, on the next line.
        uv = re.search(r"\b(GC_)?UV_\w+", args) is not None or \
            re.search(rf"AMPL\(\d+,{i + 1}\)=AMPL\(\d+,{i + 1}\)\*\(.*UVWFCT", helas) is not None
        assert r2 != uv and kinds[i] == 0, args
        kinds[i] = 1 if r2 else 2
    assert all(kinds), kinds
    (pdir / "driver_dims.inc").write_text("".join(
        f"      INTEGER {k}\n      PARAMETER ({k}={v})\n" for k, v in dims.items()))
    (pdir / "driver_ctkind.inc").write_text("".join(
        f"      DATA CTKIND({i + 1})/{k}/\n" for i, k in enumerate(kinds)))
    (pdir / "driver_ctcalls.inc").write_text("".join(f"      CALL {c}(P,NHEL,H,IC)\n" for c in calls))
    shutil.copy(DRIVER, pdir / "check_sa.f")
    for stale in ("check", "check_sa.o"):
        (pdir / stale).unlink(missing_ok=True)
    with open(pdir / "build.log", "w") as f:
        subprocess.run(["make", "check"], cwd=pdir, stdout=f, stderr=subprocess.STDOUT, check=True)


def evaluate(pdir, points, sum_only=False, run_dir=None):
    """Run the driver at every (momenta, muR); its output, line by line, as
    madloop_driver.f describes it. `sum_only`: no helicities and no counterterms.
    `run_dir`: where to run, for several runs at once; the subprocess itself if not given."""
    cwd = run_dir or pdir
    if run_dir:
        shutil.rmtree(run_dir, ignore_errors=True)
        shutil.copytree(pdir / "MadLoop5_resources", run_dir / "MadLoop5_resources")
        shutil.copy(pdir.parent.parent / "Cards" / "param_card.dat", run_dir)
    (cwd / "points.dat").write_text(f"{-len(points) if sum_only else len(points)}\n" + "".join(
        f"{mu_r!r}\n" + "".join(" ".join(f"{x:.17e}" for x in p) + "\n" for p in moms)
        for moms, mu_r in points))
    (cwd / "points.out").unlink(missing_ok=True)
    with open(cwd / "run.log", "w") as f:
        subprocess.run([str(pdir / "check")], cwd=cwd, stdout=f, stderr=subprocess.STDOUT, check=True)
    lines = (cwd / "points.out").read_text().splitlines()
    assert lines[-1] == "END"
    out = []
    for line in lines[:-1]:
        key, *rest = line.split()
        if key == "POINT":
            out.append({"ao2pi": float(rest[1]), "HEL": [], "CTH": []})
        elif key in ("SUM", "HEL"):
            row = {"accuracy": float(rest[0]), "code": int(rest[1]),
                   "ans": [float(x) for x in rest[2:6]], "h": [int(x) for x in rest[6:]]}
            if key == "SUM":
                out[-1]["SUM"] = row
            else:
                out[-1]["HEL"].append(row)
        elif key in ("CTH", "CTS"):
            v = [float(x) for x in rest]
            if key == "CTS":
                out[-1]["CTS"] = v
            else:
                out[-1]["CTH"].append(v)
    assert len(out) == len(points)
    return out


class Checks:
    """Collects the worst deviation of every named check; any one beyond its
    bound ends the run."""

    def __init__(self):
        self.worst = {}
        self.slack = 1.0

    @contextlib.contextmanager
    def of_share(self, share):
        """For ratios to a Born that is this share of the sum over helicities. Its diagrams
        cancel, for a longitudinal Z the more the higher the energy, and the rounding of
        the counterterm amplitudes, in double precision, grows with that: the bounds are
        up to 100 times wider."""
        self.slack = min(100.0, max(1.0, 1e-2 / share))
        yield
        self.slack = 1.0

    def close(self, name, what, got, want, tol=1e-9, scale=None):
        err = abs(got - want) / (max(1.0, abs(want)) * self.slack if scale is None else scale)
        # Written so that a NaN fails.
        if not err <= tol:
            sys.exit(f"!!! {name}: {what}: {got!r} against {want!r} (off by {err:.1e}, bound {tol:.0e})")
        self.worst[name] = max(self.worst.get(name, 0.0), err)


def check_closed_forms(checks, what, process, nf, moms, mu_r, r):
    """The parts of the answer that are known without a loop calculation.

    Double pole: -sum of Casimirs. Single pole: with one or no Born colour
    structure freedom (two or three partons) T_i.T_k is fixed by the Casimirs, so
    the general one-loop pole is a closed form. Two partons joined by one
    electroweak current: the finite part too. All three hold helicity by
    helicity.
    """
    legs = PROCESSES[process][0]
    partons = [i for i, k in enumerate(legs) if k]
    checks.close("double_pole", what, r["double_pole"], -sum(CASIMIR[legs[i]] for i in partons))
    if len(partons) > 3:
        return
    single = -sum(gamma(legs[i], nf) for i in partons)
    for a, i in enumerate(partons):
        for k in partons[a + 1:]:
            if len(partons) == 2:
                tt = -CASIMIR[legs[i]]
            else:
                (j,) = [x for x in partons if x not in (i, k)]
                tt = 0.5 * (CASIMIR[legs[j]] - CASIMIR[legs[i]] - CASIMIR[legs[k]])
            single += 2 * tt * math.log(mu_r**2 / abs(2 * dot(moms[i], moms[k])))
    checks.close("single_pole", what, r["single_pole"], single)
    if len(partons) == 2:
        i, k = partons
        log = math.log(mu_r**2 / (2 * dot(moms[i], moms[k])))
        checks.close("finite", what, r["finite"], CF * (-8 + math.pi**2 - 3 * log - log**2))


def check_mu_dependence(checks, what, process, nf, a, b, log):
    """The finite part at two muR for one point. The loop scales as (muR^2)^eps
    and its MS-bar coupling counterterm does not, so the shift is fixed by the
    poles and n*beta_0 with the number of massless flavours. The terms cancel, so
    the difference is read against their size, not against the sum."""
    n = PROCESSES[process][2]
    single = a["single_pole"] + n * beta0(nf)
    terms = [a["finite"], single * log, 0.5 * a["double_pole"] * log**2]
    checks.close("mu_r_shift", what, b["finite"], sum(terms), scale=max(1.0, sum(map(abs, terms))))


def coefficients(ans, ao2pi):
    born, fin, one, two = ans
    return {"double_pole": two / born / ao2pi, "single_pole": one / born / ao2pi,
            "finite": fin / born / ao2pi}


def split(checks, what, c, ct, born, ao2pi, uv_pole):
    """The counterterm parts as ratios to the Born, and the loop part as what is
    left. With no massive quark in the loops the renormalisation is a pure pole,
    and R2 has none."""
    ct = [x / born / ao2pi for x in ct]
    checks.close("uv_single_pole", what, ct[4], uv_pole)
    for name, x in (("r2_poles", ct[1]), ("r2_poles", ct[2]), ("uv_finite", ct[3]), ("uv_double_pole", ct[5])):
        checks.close(name, what, x, 0.0)
    c.update({
        "loop_single_pole": c["single_pole"] - ct[4],
        "loop_finite": c["finite"] - ct[0],
        "r2_finite": ct[0],
        "uv_single_pole": ct[4],
    })


def stable(what, row):
    if row["code"] // 100 not in (2, 3):
        sys.exit(f"!!! {what}: MadLoop return code {row['code']}")


def helicity_rows(checks, what, r, factor, c_sum, born_sum, uv_pole):
    """One row per helicity configuration with a Born; the others are listed."""
    rows, zeros = [], []
    totals = {k: [] for k in ("born", "double_pole", "single_pole", "finite", "loop_finite", "r2_finite")}
    for hel, ct in zip(r["HEL"], r["CTH"]):
        label = f"{what} {hel['h']}"
        born = hel["ans"][0] * factor / SPIN_AVERAGE
        if born < 1e-20 * born_sum:
            for x in hel["ans"][1:]:
                checks.close("zero_helicities", label,
                             x * factor / SPIN_AVERAGE / born_sum / r["ao2pi"], 0.0, 1e-9)
            zeros.append(hel["h"])
            continue
        stable(label, hel)
        c = coefficients(hel["ans"], r["ao2pi"])
        with checks.of_share(born / born_sum):
            split(checks, label, c, ct, born, r["ao2pi"], uv_pole)
        for k in totals:
            totals[k].append(born * (1.0 if k == "born" else c[k]))
        rows.append({"h": hel["h"], "born": born, **c,
                     "madloop_accuracy": hel["accuracy"], "madloop_return_code": hel["code"]})
    for k, terms in totals.items():
        want = born_sum * (1.0 if k == "born" else c_sum[k])
        checks.close(f"helicity_sum_{k}", what, sum(terms), want, scale=max(born_sum, sum(map(abs, terms))))
    return rows, zeros


def run(bank, process, variant, work, checks):
    """All points of one process in one variant, checked."""
    legs, masses, n, average, identical = PROCESSES[process]
    _, _, nf, massive = VARIANTS[variant]
    pdir, counts = generate(process, variant, work)
    build_driver(pdir)
    # A decoupled quark leaves no trace in most of the numbers, so its absence
    # is read from the generated code.
    diagrams = "".join(f.read_text() for pattern in ("helas_calls_*.f", "coef_construction_*.f", "loop_CT_calls_*.f")
                       for f in sorted(pdir.glob(pattern)))
    if not massive and re.search(r"\bMDL_M[BT]\b", diagrams):
        sys.exit(f"!!! {process} ({variant}): a massive quark runs in the loops")
    inputs = [(p, momenta(p, masses), mu_r) for p in points_of(bank, process) for mu_r in MU_R]
    results = evaluate(pdir, [(moms, mu_r) for _, moms, mu_r in inputs])
    points = []
    for (kin, moms, mu_r), r in zip(inputs, results):
        what = f"{process} ({variant}) sqrt(s)={kin['sqrt_s']} muR={mu_r}"
        s = r["SUM"]
        stable(what, s)
        c = coefficients(s["ans"], r["ao2pi"])
        point = {"kin": kin, "mu_r": mu_r, "momenta": moms, "ao2pi": r["ao2pi"],
                 "born_averaged": s["ans"][0], "born_summed": s["ans"][0] * average * identical,
                 "c": c, "accuracy": s["accuracy"], "code": s["code"]}
        check_closed_forms(checks, what, process, nf, moms, mu_r, c)
        if not massive:
            uv = -n * beta0(nf)
            split(checks, what, c, r["CTS"], point["born_summed"], r["ao2pi"], uv)
            point["helicities"], point["zeros"] = helicity_rows(
                checks, what, r, average * identical, c, point["born_summed"], uv)
            for h in point["helicities"]:
                check_closed_forms(checks, f"{what} {h['h']}", process, nf, moms, mu_r, h)
        points.append(point)
        print(process, variant, kin["sqrt_s"], mu_r, s["ans"][0], c["double_pole"], c["single_pole"],
              c["finite"], s["accuracy"], s["code"], flush=True)
    log = 2 * math.log(MU_R[1] / MU_R[0])
    for a, b in zip(points[::2], points[1::2]):
        what = f"{process} ({variant}) sqrt(s)={a['kin']['sqrt_s']}"
        check_mu_dependence(checks, what, process, nf, a["c"], b["c"], log)
        for x, y in zip(a.get("helicities", []), b.get("helicities", [])):
            assert x["h"] == y["h"]
            check_mu_dependence(checks, f"{what} {x['h']}", process, nf, x, y, log)
    return counts, points


def common_alpha_s(checks, runs):
    # The driver sets muR but not the coupling, which stays the parameter card's.
    values = [p["ao2pi"] * 2 * math.pi for _, _, _, points in runs for p in points]
    for v in values:
        checks.close("alpha_s", "one value", v, values[0], 1e-14)
    return values[0]


def poles_document(runs, checks):
    entries = [{
        "process": process,
        "sqrt_s": p["kin"]["sqrt_s"],
        "mu_r": p["mu_r"],
        "momenta": p["momenta"],
        "born_averaged": p["born_averaged"],
        "average_and_symmetry_factor": PROCESSES[process][3] * PROCESSES[process][4],
        "born_summed": p["born_summed"],
        **p["c"],
        "madloop_accuracy": p["accuracy"],
        "madloop_return_code": p["code"],
    } for process, _, _, points in runs for p in points]
    alpha_s = common_alpha_s(checks, runs)
    worst = max(checks.worst[k] for k in ("double_pole", "single_pole", "finite"))
    worst_mu = checks.worst["mu_r_shift"]
    return {
        "_comment": "MadLoop (pinned MadGraph5_aMC@NLO 3.7.1) standalone virtuals at fixed "
                    "points, written by validation/madgraph/gen_madloop_poles.py.",
        "convention": {
            "definition": "2 Re<M0|M1> = (alpha_s/2pi) * (4pi)^eps/Gamma(1-eps) * B * "
                          "(double_pole/eps^2 + single_pole/eps + finite), d = 4 - 2 eps",
            "coefficients": "double_pole, single_pole and finite are ratios to the Born: MadLoop's "
                            "'2eps', '1eps' and 'finite' over (born*ao2pi). The average and the "
                            "symmetry factor cancel in them.",
            "mu_r": "muR is inside the coefficients (no (muR^2/Q^2)^eps is factored out).",
            "scheme": "Conventional dimensional regularisation with a four-dimensional Born "
                      "(the 't Hooft-Veltman value is the same number); not dimensional reduction.",
            "renormalisation": "UV-renormalised: MS-bar alpha_s with 4 massless flavours, the "
                               "massive b (4.7 GeV) and t (173 GeV) loops subtracted at zero "
                               "momentum. No collinear counterterm.",
            "born_summed": "|M0|^2 summed over all colours and helicities, no symmetry factor "
                           "(= born_averaged * average_and_symmetry_factor). born_averaged is "
                           "MadLoop's own.",
            "momenta": "[E, px, py, pz] in GeV, in the order of the process string, incoming first.",
        },
        "model": "loop_sm (default restriction)",
        "param_card": "validation/nlo/amcatnlo/param_card.dat",
        "alpha_s": alpha_s,
        "n_f_massless": 4,
        "checks": {
            "closed_form_worst": worst,
            "mu_r_shift_worst": worst_mu,
            "closed_form_scope": "double pole on every process; single pole on processes with two "
                                 "or three partons; finite part on e+ e- > u u~, u u~ > e+ e- and "
                                 "d u~ > e- ve~",
        },
        "points": entries,
    }


def reference_document(runs, checks, committed=None):
    """The bank. With `committed`, its processes that are not in `runs` are kept."""
    heavy = {(e["process"], e["sqrt_s"], e["mu_r"]): e
             for e in json.loads(OUT["poles"].read_text())["points"]}
    single_nf4 = {(process, p["kin"]["sqrt_s"], p["mu_r"]): p
                  for process, variant, _, points in runs if variant == "nf4" for p in points}
    processes = []
    for process, variant, counts, points in runs:
        legs, _, n, average, identical = PROCESSES[process]
        model, forbidden, nf, _ = VARIANTS[variant]
        out = []
        for p in points:
            key = (process, p["kin"]["sqrt_s"], p["mu_r"])
            what = f"{process} ({variant}) sqrt(s)={key[1]} muR={key[2]}"
            entry = {
                **p["kin"], "mu_r": p["mu_r"], "momenta": p["momenta"],
                "born_summed": p["born_summed"], **p["c"],
                "madloop_accuracy": p["accuracy"], "madloop_return_code": p["code"],
            }
            if variant == "nf4" and key in heavy:
                h = heavy[key]
                assert h["momenta"] == p["momenta"]
                checks.close("born_as_with_heavy_loops", what, p["born_summed"] / h["born_summed"], 1.0)
                for k in ("double_pole", "single_pole"):
                    checks.close("poles_as_with_heavy_loops", what, p["c"][k], h[k])
                entry["finite_from_b_and_t_loops"] = h["finite"] - p["c"]["finite"]
            if variant == "nf5":
                # Every external gluon's gamma_g loses 2/3 T_R per flavour; no
                # other part of the renormalised single pole knows n_f.
                base = single_nf4[key]
                step = legs.count("g") * 2.0 / 3.0 * TR
                pairs = [(p["c"], base["c"]), *zip(p["helicities"], base["helicities"])]
                # The fifth flavour's finite part, where it is known: a
                # renormalised vacuum polarisation on the one s-channel gluon of
                # u u~ > d d~; nothing in u u~ > g g, where a virtual gluon
                # coupled to the gluon pair has no overlap with the helicities
                # that have a Born.
                finite = {
                    "u u~ > d d~": -4.0 / 3.0 * TR * (math.log(key[2] ** 2 / key[1] ** 2) + 5.0 / 3.0),
                    "u u~ > g g": 0.0,
                }.get(process)
                for x, y in pairs:
                    checks.close("single_pole_per_flavour", what, x["single_pole"] - y["single_pole"], step)
                    if finite is not None:
                        checks.close("finite_per_flavour", what, x["finite"] - y["finite"], finite)
            entry["zero_born_helicities"] = p["zeros"]
            entry["helicities"] = p["helicities"]
            out.append(entry)
        processes.append({
            "process": process, "variant": variant, "n_f": nf,
            "generated_as": f"import model {model}; generate {process}{forbidden} [virt=QCD]",
            "alpha_s_power_of_born": n,
            "average_and_symmetry_factor": average * identical,
            "diagrams": counts,
            "points": out,
        })
    alpha_s = common_alpha_s(checks, runs)
    if committed is not None:
        checks.close("alpha_s", "the committed value", alpha_s, committed["alpha_s"], 1e-14)
        kept = {(p["process"], p["variant"]): p for p in committed["processes"]}
        kept.update({(p["process"], p["variant"]): p for p in processes})
        processes = [kept[key] for key in RUNS["reference"] if key in kept]
        for name, err in committed["checks"].items():
            checks.worst[name] = max(checks.worst.get(name, 0.0), err)
    return {
        "_comment": "MadLoop (pinned MadGraph5_aMC@NLO 3.7.1) standalone virtuals with gluon, ghost "
                    "and massless-quark loops only, written by "
                    "validation/madgraph/gen_madloop_poles.py.",
        "convention": {
            "definition": "2 Re<M0|M1> = (alpha_s/2pi) * (4pi)^eps/Gamma(1-eps) * B * "
                          "(double_pole/eps^2 + single_pole/eps + finite), d = 4 - 2 eps, as in "
                          "validation/nlo/madloop_poles.json. muR is inside the coefficients.",
            "coefficients": "Every coefficient is a ratio to the Born beside it: born_summed for a "
                            "point, born for a helicity row.",
            "born_summed": "|M0|^2 summed over all colours and helicities; no average, no symmetry "
                           "factor.",
            "helicities": "One row per configuration with a non-zero Born. born is |M0|^2 of that "
                          "configuration summed over colour, with no average, so the rows' born add "
                          "up to born_summed and born * finite to born_summed * finite. "
                          "zero_born_helicities lists the others, whose interference is zero.",
            "h": "One label per leg in the order of the process string: twice the physical helicity "
                 "for a fermion or an antifermion, the physical helicity for a vector; incoming "
                 "legs carry the incoming particle's own helicity (HELAS NHEL). Massive-vector "
                 "helicities refer to the frame of momenta.",
            "scheme": "'t Hooft-Veltman (lhv = 1): the same numbers as conventional dimensional "
                      "regularisation with a four-dimensional Born.",
            "renormalisation": "MS-bar alpha_s with n_f massless flavours and nothing else: the "
                               "counterterms of the forbidden quarks are dropped with their loops. "
                               "External massless legs carry no wavefunction constant. No collinear "
                               "counterterm.",
            "split": "double_pole is all from the loops; single_pole = loop_single_pole + "
                     "uv_single_pole; finite = loop_finite + r2_finite. loop: MadLoop's loop "
                     "diagrams, four-dimensional numerator over D-dimensional denominators, in "
                     "Feynman gauge. r2: its R2 vertices, no pole. uv: its coupling counterterms, a "
                     "pure pole. The r2 and uv amplitudes are MadLoop's own, summed over its colour "
                     "matrix by madloop_driver.f; loop is the difference from the total. Only the "
                     "sum is gauge invariant: loop_finite and r2_finite each depend on the gluon "
                     "polarisation vectors, here HELAS VXXXXX at these momenta.",
            "accuracy": "madloop_accuracy is MadLoop's relative estimate from reducing with two "
                        "loop directions; 0 means beyond double precision after the quadruple-"
                        "precision rescue (return code 3xx), and the double-precision input and "
                        "Born then limit the ratio.",
            "finite_from_b_and_t_loops": "Finite part of validation/nlo/madloop_poles.json (massive "
                                         "b and t loops, decoupled at zero momentum) minus this one, "
                                         "at the same point. Zero for two quarks and two gluons: a "
                                         "quark loop enters only through a virtual gluon coupled to "
                                         "the gluon pair, which the helicities with a Born "
                                         "exclude.",
            "variants": "nf4: u, d, s, c. nf5: u, d, s, c, b, all massless.",
            "momenta": "[E, px, py, pz] in GeV, in the order of the process string, incoming first. "
                       "generic_frame: rotated and boosted from the partonic centre of mass. "
                       "pair_mass: the invariant mass of the lepton pair, or the Z's; "
                       "recoil_mass: that of the two final partons.",
            "couplings": "QCD Born only for the all-parton processes (no electroweak exchange); "
                         "photon and Z for e+ e-, with the Z width in the propagator, and the "
                         "highest power of alpha_s.",
            "diagrams": "MadGraph's own counts; loop_identified_with_another are not in loop.",
        },
        "param_card": "validation/nlo/amcatnlo/param_card.dat",
        "alpha_s": alpha_s,
        "checks": dict(sorted(checks.worst.items())),
        "processes": processes,
    }


def dump(value, indent=0):
    """JSON with every list or object that holds no nested object on one line."""
    def flat(v):
        return not isinstance(v, (dict, list)) or (
            all(not isinstance(x, dict) for x in v) if isinstance(v, list)
            else indent > 0 and all(not isinstance(x, dict) and (not isinstance(x, list) or not x or
                                    not isinstance(x[0], (dict, list))) for x in v.values())
            and not any(isinstance(x, str) for x in v.values()))
    if flat(value):
        return json.dumps(value)
    pad = " " * (indent + 1)
    if isinstance(value, dict):
        body = [f"{pad}{json.dumps(k)}: {dump(v, indent + 1)}" for k, v in value.items()]
        return "{\n" + ",\n".join(body) + "\n" + " " * indent + "}"
    return "[\n" + ",\n".join(pad + dump(v, indent + 1) for v in value) + "\n" + " " * indent + "]"


def compare(committed, fresh):
    """The numbers of two banks, each to ten times the accuracy MadLoop states
    beside it (at least 1e-11), relative to the larger of the value and one."""
    worst = [0.0, 0.0]

    def walk(a, b, path, tol):
        if type(a) is not type(b):
            sys.exit(f"!!! {path}: {a!r} against {b!r}")
        if isinstance(a, dict):
            if a.keys() != b.keys():
                sys.exit(f"!!! {path}: different keys")
            if "madloop_accuracy" in a:
                tol = max(1e-11, 10 * max(a["madloop_accuracy"], b["madloop_accuracy"]))
            for k in a:
                if k not in ("madloop_accuracy", "madloop_return_code", "checks"):
                    walk(a[k], b[k], f"{path}/{k}", tol)
        elif isinstance(a, list):
            if len(a) != len(b):
                sys.exit(f"!!! {path}: different lengths")
            for i, (x, y) in enumerate(zip(a, b)):
                walk(x, y, f"{path}/{i}", tol)
        elif isinstance(a, float):
            err = abs(a - b) / max(1.0, abs(a))
            worst[0], worst[1] = max(worst[0], err), max(worst[1], err / tol)
            if not err <= tol:
                sys.exit(f"!!! {path}: {a!r} against {b!r} (bound {tol:.1e})")
        elif a != b:
            sys.exit(f"!!! {path}: {a!r} against {b!r}")

    walk(committed, fresh, "", 1e-11)
    return worst


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("banks", nargs="*", help="poles, reference; both by default")
    parser.add_argument("--work", type=Path, default=HERE / "work" / "nlo")
    parser.add_argument("--only", action="append", metavar="PROCESS",
                        help="run this process of the reference bank and keep the others as committed")
    parser.add_argument("--check", action="store_true",
                        help="compare with the committed file instead of writing it")
    args = parser.parse_args()
    if not set(args.banks) <= set(OUT):
        parser.error(f"unknown bank in {args.banks}")
    if args.only and (args.banks != ["reference"] or not set(args.only) <= {p for p, _ in RUNS["reference"]}):
        parser.error("--only takes processes of the reference bank, and that bank alone")
    args.work.mkdir(parents=True, exist_ok=True)

    for bank in args.banks or OUT:
        checks = Checks()
        runs = [(process, variant, *run(bank, process, variant, args.work.resolve(), checks))
                for process, variant in RUNS[bank] if not args.only or process in args.only]
        if bank == "poles":
            doc = poles_document(runs, checks)
        else:
            doc = reference_document(runs, checks, json.loads(OUT[bank].read_text()) if args.only else None)
        print("worst deviation of each check:")
        for name, err in sorted(checks.worst.items()):
            print(f"  {name:28s} {err:.1e}")
        path = OUT[bank]
        if args.check:
            err, ratio = compare(json.loads(path.read_text()), doc)
            print(f"{os.path.relpath(path)}: reproduced, worst difference {err:.1e}, "
                  f"{ratio:.2f} of its bound")
        else:
            path.write_text(json.dumps(doc, indent=2) + "\n" if bank == "poles" else dump(doc) + "\n")
            print("wrote", os.path.relpath(path))


if __name__ == "__main__":
    main()
