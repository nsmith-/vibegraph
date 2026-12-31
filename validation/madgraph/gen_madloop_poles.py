#!/usr/bin/env python3
"""MadLoop's one-loop QCD virtuals at fixed phase-space points.

For each process in PROCESSES this writes the pinned MadGraph's standalone loop
output (`[virt=QCD]`), sets its driver to read a given momentum configuration and
a given muR, runs it, and records the Born, the finite part and the 1/eps and
1/eps^2 coefficients in validation/nlo/madloop_poles.json together with the
convention they are stated in. The file is written only if every check in
`check_entry` passes.

Usage (inside the madgraph environment):
  python validation/madgraph/gen_madloop_poles.py [--work DIR]

The process directories under the work area are a cache; delete one to
regenerate it.
"""
import argparse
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
OUT = NLO / "madloop_poles.json"

MZ = 91.188
CF, CA, TR = 4.0 / 3.0, 3.0, 0.5
# loop_sm's default restriction: u, d, s, c massless; b and t massive.
NF = 4
GAMMA = {"q": 1.5 * CF, "g": 11.0 / 6.0 * CA - 2.0 / 3.0 * TR * NF}
CASIMIR = {"q": CF, "g": CA}
BETA0 = 11.0 / 6.0 * CA - 2.0 / 3.0 * TR * NF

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
}
# (sqrt(s), cos theta, phi) of leg 3 in the partonic centre-of-mass frame.
POINTS = [(200.0, 0.31, 0.7), (640.0, -0.62, 2.9)]
MU_R = [91.188, 350.0]


def momenta(sqrt_s, cos_theta, phi, masses):
    m3, m4 = masses
    e3 = (sqrt_s**2 + m3**2 - m4**2) / (2 * sqrt_s)
    p = math.sqrt(e3**2 - m3**2)
    sin_theta = math.sqrt(1 - cos_theta**2)
    v = [p * sin_theta * math.cos(phi), p * sin_theta * math.sin(phi), p * cos_theta]
    half = sqrt_s / 2
    return [
        [half, 0.0, 0.0, half],
        [half, 0.0, 0.0, -half],
        [e3] + v,
        [sqrt_s - e3] + [-x for x in v],
    ]


def dot(a, b):
    return a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3]


def generate(process, work):
    name = process.translate(str.maketrans({"+": "p", "-": "m", "~": "x", ">": "_", " ": ""}))
    procdir = work / f"madloop_{name}"
    if not (procdir / "SubProcesses").is_dir():
        script = work / f"madloop_{name}.mg5"
        script.write_text(
            "set ninja None --no_save\nset collier None --no_save\n"
            "import model loop_sm\n"
            f"generate {process} [virt=QCD]\n"
            f"output standalone {procdir} -nojpeg\n"
        )
        log = work / f"madloop_{name}.log"
        with open(log, "w") as f:
            subprocess.run(["bash", str(HERE / "mg5_pinned.sh"), str(script)],
                           stdout=f, stderr=subprocess.STDOUT, check=True)
    shutil.copy(PARAM_CARD, procdir / "Cards" / "param_card.dat")
    (pdir,) = [d for d in (procdir / "SubProcesses").glob("P*") if d.is_dir()]
    # A threshold this tight sends any point double precision cannot settle to
    # quadruple precision.
    params = procdir / "Cards" / "MadLoopParams.dat"
    text = params.read_text()
    text, n = re.subn(r"(#MLStabThres\n)!?[^\n]*", r"\g<1>1.0d-10", text)
    assert n == 1
    params.write_text(text)
    resources = pdir / "MadLoop5_resources" / "MadLoopParams.dat"
    if resources.exists() and not resources.is_symlink():
        resources.write_text(text)
    return pdir


def evaluate(pdir, moms, mu_r):
    """Run check_sa at one point. It overwrites muR with sqrt(s) and draws its own
    momenta unless told otherwise; both are set here in its source."""
    driver = pdir / "check_sa.f"
    original = pdir / "check_sa.f.orig"
    if not original.exists():
        shutil.copy(driver, original)
    text = original.read_text()
    text, n1 = re.subn(r"PARAMETER\s*\(READPS\s*=\s*\.FALSE\.\)", "PARAMETER (READPS = .TRUE.)", text)
    text, n2 = re.subn(r"(?m)^(\s+)MU_R\s*=\s*SQRTS\s*$", rf"\g<1>MU_R={mu_r!r}D0", text)
    # The first few calls set up the helicity and loop filters and return no
    # accuracy estimate; the driver reports its last call.
    text, n3 = re.subn(r"PARAMETER\s*\(NPSPOINTS\s*=\s*4\)", "PARAMETER (NPSPOINTS = 12)", text)
    assert (n1, n2, n3) == (1, 1, 1), (n1, n2, n3)
    driver.write_text(text)
    (pdir / "PS.input").write_text(
        "".join(" ".join(f"{x:.17e}" for x in p) + "\n" for p in moms))
    (pdir / "result.dat").unlink(missing_ok=True)
    (pdir / "check").unlink(missing_ok=True)
    build = subprocess.run(["make", "check"], cwd=pdir, capture_output=True, text=True)
    if build.returncode:
        sys.exit(f"!!! {pdir}: build failed\n{build.stdout[-2000:]}\n{build.stderr[-4000:]}")
    run = subprocess.run(["./check"], cwd=pdir, capture_output=True, text=True)
    if not (pdir / "result.dat").exists():
        sys.exit(f"!!! {pdir}: no result.dat\n{run.stdout[-4000:]}\n{run.stderr[-2000:]}")
    out = {"PS": []}
    for line in (pdir / "result.dat").read_text().splitlines():
        key, *rest = line.split()
        if key == "PS":
            out["PS"].append([float(x) for x in rest[:4]])
        elif key in ("BORN", "FIN", "1EPS", "2EPS", "ASO2PI", "ACC"):
            out[key] = float(rest[0])
        elif key == "RETCODE":
            out[key] = int(rest[0])
    return out


def close(what, got, want, tol, scale=1.0):
    err = abs(got - want) / max(scale, abs(want))
    if err > tol:
        sys.exit(f"!!! {what}: {got!r} against {want!r} (off by {err:.1e}, bound {tol:.0e})")
    return err


def check_entry(process, moms, mu_r, r, tol=1e-9):
    """The parts of the answer that are known without a loop calculation.

    Double pole: -sum of Casimirs. Single pole: with one or no Born colour
    structure freedom (two or three partons) T_i.T_k is fixed by the Casimirs, so
    the general one-loop pole is a closed form. Two partons joined by one
    electroweak current: the finite part too.
    """
    legs = PROCESSES[process][0]
    partons = [i for i, k in enumerate(legs) if k]
    worst = close(f"{process} 1/eps^2", r["2EPS"], -sum(CASIMIR[legs[i]] for i in partons), tol)
    if len(partons) > 3:
        return worst
    single = -sum(GAMMA[legs[i]] for i in partons)
    for a, i in enumerate(partons):
        for k in partons[a + 1:]:
            if len(partons) == 2:
                tt = -CASIMIR[legs[i]]
            else:
                (j,) = [x for x in partons if x not in (i, k)]
                tt = 0.5 * (CASIMIR[legs[j]] - CASIMIR[legs[i]] - CASIMIR[legs[k]])
            single += 2 * tt * math.log(mu_r**2 / abs(2 * dot(moms[i], moms[k])))
    worst = max(worst, close(f"{process} 1/eps", r["1EPS"], single, tol))
    if len(partons) == 2:
        i, k = partons
        log = math.log(mu_r**2 / (2 * dot(moms[i], moms[k])))
        finite = CF * (-8 + math.pi**2 - 3 * log - log**2)
        worst = max(worst, close(f"{process} finite", r["FIN"], finite, tol))
    return worst


def check_mu_dependence(process, a, b, tol=1e-9):
    """The finite part at two muR for one point. The loop scales as (muR^2)^eps
    and its MS-bar coupling counterterm does not, so the shift is fixed by the
    poles and n*beta_0 with the number of massless flavours. The terms cancel, so
    the difference is read against their size, not against the sum."""
    n = PROCESSES[process][2]
    log = 2 * math.log(b["mu_r"] / a["mu_r"])
    single = a["single_pole"] + n * BETA0
    terms = [a["finite"], single * log, 0.5 * a["double_pole"] * log**2]
    return close(f"{process} muR shift", b["finite"], sum(terms), tol, sum(map(abs, terms)))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--work", type=Path, default=HERE / "work" / "nlo")
    args = parser.parse_args()
    args.work.mkdir(parents=True, exist_ok=True)

    entries, worst, worst_mu = [], 0.0, 0.0
    alpha_s = None
    for process, (legs, masses, n, average, identical) in PROCESSES.items():
        pdir = generate(process, args.work.resolve())
        for sqrt_s, cos_theta, phi in POINTS:
            moms = momenta(sqrt_s, cos_theta, phi, masses)
            pair = []
            for mu_r in MU_R:
                r = evaluate(pdir, moms, mu_r)
                if r["RETCODE"] // 100 not in (2, 3):
                    sys.exit(f"!!! {process}: MadLoop return code {r['RETCODE']}")
                # The driver rewrites muR but not the coupling, which stays the
                # parameter card's.
                a_s = r["ASO2PI"] * 2 * math.pi
                alpha_s = a_s if alpha_s is None else alpha_s
                close("alpha_s", a_s, alpha_s, 1e-14)
                worst = max(worst, check_entry(process, moms, mu_r, r))
                pair.append({
                    "process": process,
                    "sqrt_s": sqrt_s,
                    "mu_r": mu_r,
                    "momenta": moms,
                    "born_averaged": r["BORN"],
                    "average_and_symmetry_factor": average * identical,
                    "born_summed": r["BORN"] * average * identical,
                    "double_pole": r["2EPS"],
                    "single_pole": r["1EPS"],
                    "finite": r["FIN"],
                    "madloop_accuracy": r["ACC"],
                    "madloop_return_code": r["RETCODE"],
                })
                print(process, sqrt_s, mu_r, r["BORN"], r["2EPS"], r["1EPS"], r["FIN"], r["ACC"], r["RETCODE"], flush=True)
            worst_mu = max(worst_mu, check_mu_dependence(process, *pair))
            entries += pair
    print(f"closed forms: worst {worst:.1e}; muR shift: worst {worst_mu:.1e}")

    doc = {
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
        "n_f_massless": NF,
        "checks": {
            "closed_form_worst": worst,
            "mu_r_shift_worst": worst_mu,
            "closed_form_scope": "double pole on every process; single pole on processes with two "
                                 "or three partons; finite part on e+ e- > u u~, u u~ > e+ e- and "
                                 "d u~ > e- ve~",
        },
        "points": entries,
    }
    OUT.write_text(json.dumps(doc, indent=2) + "\n")
    print("wrote", os.path.relpath(OUT))


if __name__ == "__main__":
    main()
