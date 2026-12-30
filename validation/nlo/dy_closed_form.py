#!/usr/bin/env python3
"""Neutral-current Drell-Yan, p p > e+ e-, at LO and NLO QCD by quadrature.

A closed-form reference for the integrated cross section over a lepton-pair mass
window at fixed scales muR and muF, with no cut on the individual leptons:

    sigma = sum_q int dM^2 sigma0_q(M^2) int dx1 dx2 dz delta(x1 x2 z - M^2/s)
              { [q(x1) qbar(x2) + (1<->2)]   [delta(1-z) + as/(2 pi) w_qq(z)]
              + [(q+qbar)(x1) g(x2) + (1<->2)]             as/(2 pi) w_qg(z) }

with L = ln(M^2/muF^2) and the MS-bar coefficient functions

    w_qq = CF { (2 pi^2/3 - 8) delta(1-z) + 4 (1+z^2) [ln(1-z)/(1-z)]_+
                - 2 (1+z^2)/(1-z) ln z + 2 L [(1+z^2)/(1-z)]_+ }
    w_qg = TR { (z^2+(1-z)^2) [ln((1-z)^2/z) + L] + 1/2 + 3z - 7z^2/2 }.

Sources. Convolution, normalisation of sigma0 and the closed-form Mellin moments
of both functions, muF logarithms included: Bluemlein & Ravindran,
hep-ph/0501178, eqs. eq14, eq16 and appendix A.1 (Delta_qqbar^(1), Delta_qg^(1),
in units of as/(4 pi)). The z-space forms: Anastasiou, Dixon, Melnikov &
Petriello, hep-ph/0306192, eqs. qqNLO and qgNLO, integrated over their rapidity
variable y. Both trace to Altarelli, Ellis & Martinelli, NPB 157 (1979) 461 and
Hamberg, van Neerven & Matsuura, NPB 359 (1991) 343. `--self-test` rebuilds both
from the d-dimensional matrix elements and compares the moments, so the forms
above do not rest on a transcription.

The Born is massless-quark gamma/Z exchange with a fixed Z width, in the
electroweak scheme of MadGraph's `sm` UFO model (inputs 1/alpha, G_F, M_Z).
Through O(as) the quark line's vector and axial couplings renormalise alike, so
the same coefficient functions multiply both; muR enters through as(muR) only.

PDFs and as come from LHAPDF's Python binding. Run with the `madgraph` pixi
environment from the repository root:

    LHAPDF_DATA_PATH=validation/pdf python validation/nlo/dy_closed_form.py --write
    LHAPDF_DATA_PATH=validation/pdf python validation/nlo/dy_closed_form.py --check
    LHAPDF_DATA_PATH=validation/pdf python validation/nlo/dy_closed_form.py --self-test
"""

import argparse
import json
import math
import sys
from pathlib import Path

import lhapdf
import numpy as np

HERE = Path(__file__).resolve().parent
REFERENCE = HERE / "dy_closed_form_reference.json"

PDF_SET = "NNPDF23_lo_as_0130_qed"
LHAID = 247000
SQRT_S = 13000.0

# (GeV^2 pb), the value vibegraph multiplies by (phasespace::GEV2_TO_PB).
GEV2_TO_PB = 3.893793721e8

CF, TR, NC = 4.0 / 3.0, 0.5, 3.0

# restrict_default.dat of MadGraph's sm model.
AEWM1, GF, MZ, WZ = 132.507, 1.16639e-5, 91.188, 2.441404

# The light quarks of the model's `p` multiparticle: (charge, weak isospin, PDG ids).
UP = (2.0 / 3.0, 0.5, (2, 4))
DOWN = (-1.0 / 3.0, -0.5, (1, 3))
CLASSES = {"up": UP, "down": DOWN}

ROWS = [
    # name, m_min, m_max, mu (= muR = muF), run card
    ("m60_120_mu_mz", 60.0, 120.0, MZ, "dy13_m60_120_mu_mz_run_card.dat"),
    ("m200_400_mu_mz", 200.0, 400.0, MZ, "dy13_m200_400_mu_mz_run_card.dat"),
    ("m60_120_mu_2mz", 60.0, 120.0, 2 * MZ, "dy13_m60_120_mu_2mz_run_card.dat"),
    ("m60_120_mu_halfmz", 60.0, 120.0, MZ / 2, "dy13_m60_120_mu_halfmz_run_card.dat"),
]
# Masses at which the differential dsigma/dM is tabulated, per row's window.
POINTS = {60.0: [60.0, 80.0, 91.188, 100.0, 120.0], 200.0: [200.0, 300.0, 400.0]}

# Quadrature: Gauss-Legendre nodes per panel, and panels per axis (per segment of
# the axis, where a map is split). The reference is taken at twice these panels.
ORDER = 8
PANELS = {"mass": 2, "z": 3, "y": 6}


def ew_parameters():
    """The dependent parameters of the sm UFO model (`parameters.py`)."""
    aew = 1.0 / AEWM1
    mw = math.sqrt(
        MZ**2 / 2 + math.sqrt(MZ**4 / 4 - aew * math.pi * MZ**2 / (GF * math.sqrt(2)))
    )
    return {"aEW": aew, "MW": mw, "sw2": 1 - mw**2 / MZ**2, "ee": math.sqrt(4 * math.pi * aew)}


EW = ew_parameters()


def chiral_strengths(m2, charge, isospin):
    """|P|^2 of the dimensionless gamma + Z amplitudes for a quark and a lepton of
    equal chirality, and of opposite chirality, each summed over its two cases."""
    e2, sw2 = EW["ee"] ** 2, EW["sw2"]
    norm = math.sqrt(e2 / (sw2 * (1 - sw2)))
    prop = 1.0 / (m2 - MZ**2 + 1j * MZ * WZ)

    def strength(tq, tl):
        gq, gl = norm * (tq - charge * sw2), norm * (tl + sw2)
        return np.abs(-e2 * charge + gq * gl * m2 * prop) ** 2

    return (
        strength(isospin, -0.5) + strength(0.0, 0.0),
        strength(isospin, 0.0) + strength(0.0, -0.5),
    )


def sigma0(m2, charge, isospin):
    """Partonic q qbar > e+ e- cross section at shat = m2, in GeV^-2, spin and
    colour averaged."""
    return sum(chiral_strengths(m2, charge, isospin)) / 4 / (12 * math.pi * NC * m2)


# --- quadrature -------------------------------------------------------------


def panels(lo, hi, n):
    """Composite Gauss-Legendre nodes and weights: n equal panels of ORDER nodes."""
    x, w = np.polynomial.legendre.leggauss(ORDER)
    edges = np.linspace(lo, hi, n + 1)
    mid, half = (edges[1:] + edges[:-1]) / 2, np.diff(edges) / 2
    return (mid[:, None] + half[:, None] * x).ravel(), (half[:, None] * w).ravel()


def mass_nodes(m_min, m_max, n):
    """Nodes in M^2 (weights for dM^2). A window holding the Z peak is cut at
    M_Z -+ 3 widths: a Breit-Wigner map inside, logarithmic outside."""
    lo, hi = MZ - 3 * WZ, MZ + 3 * WZ
    if not (m_min < lo and hi < m_max):
        t, w = panels(2 * math.log(m_min), 2 * math.log(m_max), n)
        return np.exp(t), w * np.exp(t)
    t, w = panels(*(math.atan((m**2 - MZ**2) / (MZ * WZ)) for m in (lo, hi)), n)
    segments = [(MZ**2 + MZ * WZ * np.tan(t), w * MZ * WZ / np.cos(t) ** 2)]
    segments += [mass_nodes(a, b, n) for a, b in ((m_min, lo), (hi, m_max))]
    return tuple(np.concatenate(part) for part in zip(*segments))


def z_nodes(tau, n):
    """Nodes on (tau, 1): logarithmic below a split point, and 1-z = c t^3 above it,
    which makes the integrable ln(1-z) endpoint smooth in t. Returns (z, 1-z, w)."""
    split = max(0.3, math.sqrt(tau))
    t, w = panels(math.log(tau), math.log(split), n)
    zlow, wlow = np.exp(t), w * np.exp(t)
    c = 1 - split
    t, w = panels(0.0, 1.0, n)
    omz = c * t**3
    return (
        np.concatenate([zlow, 1 - omz]),
        np.concatenate([1 - zlow, omz]),
        np.concatenate([wlow, w * 3 * c * t**2]),
    )


# --- luminosities -----------------------------------------------------------


class Lhapdf:
    """x f(x, muF) rows of the set's central member, by PDG id."""

    IDS = (-4, -3, -2, -1, 1, 2, 3, 4, 21)

    def __init__(self, member):
        self.member = member

    def rows(self, x, muf):
        out = {i: np.empty(len(x)) for i in self.IDS}
        for k, xk in enumerate(x):
            row = self.member.xfxQ(float(xk), float(muf))
            for i in self.IDS:
                out[i][k] = row[i]
        return out


def luminosity(pdf, tau, muf, n):
    """int dx1 dx2 delta(x1 x2 - tau) f f, both beam orderings, at each tau: an
    array with columns (qq up, qq down, qg up, qg down)."""
    tau = np.atleast_1d(tau)
    ymax = -0.5 * np.log(tau)
    u, w = panels(0.0, 1.0, n)
    y = ymax[:, None] * u
    root = np.sqrt(tau)[:, None]
    a = pdf.rows(np.minimum(root * np.exp(y), 1.0).ravel(), muf)
    b = pdf.rows((root * np.exp(-y)).ravel(), muf)
    # Both orderings together are even in y, hence the factor 2 on y > 0.
    weight = 2 * w * (ymax / tau)[:, None]
    cols = []
    for _, _, ids in CLASSES.values():
        cols.append(sum(a[i] * b[-i] + a[-i] * b[i] for i in ids))
    for _, _, ids in CLASSES.values():
        qa, qb = (sum(r[i] + r[-i] for i in ids) for r in (a, b))
        cols.append(qa * b[21] + a[21] * qb)
    return np.stack([(c.reshape(y.shape) * weight).sum(axis=1) for c in cols], axis=1)


# --- coefficient functions, in units of as/(2 pi) ---------------------------


def wqq_parts(z, omz, log):
    """w_qq away from z = 1 split as (coefficient of [ln(1-z)/(1-z)]_+,
    coefficient of [1/(1-z)]_+, regular remainder)."""
    lnz = np.where(omz < 1e-3, np.log1p(-np.minimum(omz, 0.5)), np.log(z))
    reg = -2 * CF * (1 + z**2) * lnz / omz
    return 4 * CF * (1 + z**2), 2 * CF * log * (1 + z**2), reg


def wqq_delta(log):
    """Coefficient of delta(1-z) when the logarithmic term is written on
    [1/(1-z)]_+ rather than on [(1+z^2)/(1-z)]_+, whence the 3/2."""
    return CF * (2 * math.pi**2 / 3 - 8 + 3 * log)


def pqg(z):
    return TR * (z**2 + (1 - z) ** 2)


def wqg(z, omz, log):
    return pqg(z) * (2 * np.log(omz) - np.log(z) + log) + TR * (0.5 + 3 * z - 3.5 * z**2)


def convolve_qq(lum, lum1, z, omz, w, tau, log):
    """int_tau^1 dz/z w_qq(z) lum(tau/z), with lum sampled at the nodes and
    lum1 = lum(tau); the piece of each plus distribution below tau is analytic."""
    d1, d0, reg = wqq_parts(z, omz, log)
    end1, end0, _ = wqq_parts(np.array(1.0), np.array(1.0), log)
    g = lum / z[:, None]
    body = (
        (np.log(omz) / omz)[:, None] * (d1[:, None] * g - end1 * lum1)
        + (1 / omz)[:, None] * (np.reshape(d0, (-1, 1)) * g - end0 * lum1)
        + reg[:, None] * g
    )
    edge = math.log(1 - tau)
    return w @ body + lum1 * (end1 * edge**2 / 2 + end0 * edge + wqq_delta(log))


def convolve_qg(lum, z, omz, w, log):
    return (w * wqg(z, omz, log) / z) @ lum


# --- cross sections ---------------------------------------------------------


PIECES = ("lo", "qq", "qg", "qq_log", "qg_log")


def dsigma_dm2(pdf, m2, mur_alphas, muf, npan):
    """dsigma/dM^2 (pb/GeV^2) at one mass, as {piece: {class: value}}. The `_log`
    pieces are the coefficients of ln(M^2/muF^2) in qq and qg."""
    s, tau = SQRT_S**2, m2 / SQRT_S**2
    log, unit = math.log(m2 / muf**2), mur_alphas / (2 * math.pi)
    z, omz, w = z_nodes(tau, npan["z"])
    lum1 = luminosity(pdf, tau, muf, npan["y"])[0]
    lum = luminosity(pdf, tau / z, muf, npan["y"])
    qq = convolve_qq(lum[:, :2], lum1[:2], z, omz, w, tau, log)
    qq_log = convolve_qq(lum[:, :2], lum1[:2], z, omz, w, tau, log + 1) - qq
    qg = convolve_qg(lum[:, 2:], z, omz, w, log)
    qg_log = convolve_qg(lum[:, 2:], z, omz, w, log + 1) - qg
    out = {k: {} for k in PIECES}
    for i, (name, (charge, isospin, _)) in enumerate(CLASSES.items()):
        born = sigma0(m2, charge, isospin) / s * GEV2_TO_PB
        out["lo"][name] = born * lum1[i]
        out["qq"][name] = born * unit * qq[i]
        out["qg"][name] = born * unit * qg[i]
        out["qq_log"][name] = born * unit * qq_log[i]
        out["qg_log"][name] = born * unit * qg_log[i]
    return out


def integrate(pdf, m_min, m_max, alphas, muf, npan):
    """The mass-window integral as an array (piece, class)."""
    nodes, weights = mass_nodes(m_min, m_max, npan["mass"])
    total = np.zeros((len(PIECES), len(CLASSES)))
    for m2, w in zip(nodes, weights):
        d = dsigma_dm2(pdf, m2, alphas, muf, npan)
        total += w * np.array([[d[p][c] for c in CLASSES] for p in PIECES])
    return total


def with_error(evaluate, axes):
    """Evaluate at doubled panels on `axes`; the error is the sum over axes of the
    change made by halving that axis alone."""
    fine = {k: PANELS[k] * (2 if k in axes else 1) for k in PANELS}
    best = evaluate(fine)
    err = sum(np.abs(evaluate({**fine, k: PANELS[k]}) - best) for k in axes)
    return best, err, fine


def summary(values):
    """sigma_LO, sigma_NLO and the two O(as) pieces from a (piece, class) array."""
    s = dict(zip(PIECES, values.sum(axis=1)))
    return {
        "sigma_lo": s["lo"],
        "sigma_nlo": s["lo"] + s["qq"] + s["qg"],
        "delta_qqbar": s["qq"],
        "delta_qg": s["qg"],
    }


def compute_row(pdf, name, m_min, m_max, mu, card):
    alphas = pdf.member.alphasQ(mu)
    best, err, fine = with_error(
        lambda n: integrate(pdf, m_min, m_max, alphas, mu, n), ("mass", "z", "y")
    )
    res = summary(best)
    # The class- and piece-wise errors add linearly: an upper bound on the total's.
    lo_err, nlo_err = err[0].sum(), err[:3].sum()
    points = []
    for m in POINTS[m_min]:
        d = dsigma_dm2(pdf, m * m, alphas, mu, fine)
        arr = 2 * m * np.array([[d[p][c] for c in CLASSES] for p in PIECES])
        points.append({"m": m, **{k: float(v) for k, v in summary(arr).items()}})
    by_class = {
        c: {p: float(best[i, j]) for i, p in enumerate(PIECES)} for j, c in enumerate(CLASSES)
    }
    return {
        "name": name,
        "run_card": card,
        "sqrt_s": SQRT_S,
        "m_ll_min": m_min,
        "m_ll_max": m_max,
        "mu_r": mu,
        "mu_f": mu,
        "alpha_s_mu_r": alphas,
        **{k: float(v) for k, v in res.items()},
        "k_factor": float(res["sigma_nlo"] / res["sigma_lo"]),
        "quadrature_error": {
            "sigma_lo": float(lo_err),
            "sigma_nlo": float(nlo_err),
            "delta_qqbar": float(err[1].sum()),
            "delta_qg": float(err[2].sum()),
        },
        "by_quark_class": by_class,
        "dsigma_dm": points,
    }


def load_pdf():
    lhapdf.setVerbosity(0)
    pdf = Lhapdf(lhapdf.mkPDF(PDF_SET, 0))
    if pdf.member.lhapdfID != LHAID:
        sys.exit(f"{PDF_SET} is lhaid {pdf.member.lhapdfID}, expected {LHAID}")
    return pdf


def reference(pdf):
    return {
        "process": "p p > e+ e-",
        "units": "pb",
        "generator": "validation/nlo/dy_closed_form.py",
        "pdf": {"set": PDF_SET, "lhaid": LHAID, "member": 0},
        "flavours": ["u", "d", "s", "c"],
        "parameters": {
            "aEWM1": AEWM1, "Gf": GF, "MZ": MZ, "WZ": WZ, **EW, "gev2_to_pb": GEV2_TO_PB,
        },
        "quadrature": {
            "rule": "composite Gauss-Legendre",
            "nodes_per_panel": ORDER,
            "panels": {k: 2 * v for k, v in PANELS.items()},
            "error": "sum over the three axes of the change from halving that axis's panels",
        },
        "pieces": {
            "delta_qqbar": "O(as) term of the q qbar initial state (virtual, real, muF log)",
            "delta_qg": "O(as) term of the q g and qbar g initial states",
            "sigma_nlo": "sigma_lo + delta_qqbar + delta_qg",
            "by_quark_class": "lo, qq, qg as above split into up (u, c) and down (d, s) quarks; "
            "qq_log and qg_log are the coefficients of ln(M^2/muF^2) in qq and qg, so minus their sum "
            "is the explicit part of dsigma_NLO/dln(muF^2)",
            "dsigma_dm": "the same totals differential in the pair mass, pb/GeV",
        },
        "rows": [compute_row(pdf, *row) for row in ROWS],
    }


# --- self tests -------------------------------------------------------------


def test_born():
    """The Born against MadGraph's standalone |M|^2 at pinned points: couplings,
    electroweak scheme and Z width, but not the angular integral over them."""
    path = HERE.parent / "madgraph" / "dy_integrand_oracle.json"
    worst = 0.0
    for pt in json.loads(path.read_text())["points"]:
        # `cos_theta` there is the positron's; equal chiralities go as the electron's.
        c, m2 = -pt["cos_theta"], pt["sqrt_shat"] ** 2
        for name, (charge, isospin, _) in CLASSES.items():
            same, opposite = chiral_strengths(m2, charge, isospin)
            got = NC * (same * (1 + c) ** 2 + opposite * (1 - c) ** 2)
            worst = max(worst, abs(got / pt[f"m2_{name}"] - 1))
    return worst, 1e-12

def harmonic(n):
    return sum(1.0 / k for k in range(1, n + 1))


def literature_moments(n, log):
    """hep-ph/0501178 appendix A.1, in units of as/(2 pi)."""
    s1 = harmonic
    zeta2 = math.pi**2 / 6
    qq = CF * (
        (-4 / (n + 1) - 4 / n - 8 * s1(n - 1) + 6) * log
        - 4 / n**2 + 8 * s1(n) / n - 4 / (n + 1) ** 2 + 16 * zeta2 - 16
        + 8 * s1(n + 1) / (n + 1) + 8 * s1(n - 1) ** 2
    )
    qg = TR * (
        (-4 / (n + 1) + 2 / n + 4 / (n + 2)) * log
        + 2 / n**2 + 6 / (n + 1) + 1 / n - 4 / (n + 1) ** 2 - 7 / (n + 2)
        + 8 * s1(n + 1) / (n + 1) + 4 / (n + 2) ** 2 - 4 * s1(n) / n - 8 * s1(n + 2) / (n + 2)
    )
    return qq / 2, qg / 2


def test_moments():
    """Mellin moments of the two z-space functions against the literature's."""
    worst = 0.0
    z, omz, w = z_nodes(1e-14, 60)
    for n in (2, 3, 4, 8):
        for log in (0.0, 1.3):
            one = np.ones(1)
            # lum(tau/z)/z = z^(n-1) turns the convolution into the moment.
            qq = convolve_qq((z**n)[:, None], one, z, omz, w, 0.0, log)[0]
            qg = (w * wqg(z, omz, log)) @ z ** (n - 1)
            for got, want in zip((qq, qg), literature_moments(n, log)):
                worst = max(worst, abs(got - want))
            print(f"  N={n} L={log}: w_qq {qq:+.9f}  w_qg {qg:+.9f}")
    return worst, 1e-8


def ddim_real(z, eps):
    """O(as)/(as/2pi) distributions at z < 1 from the d = 4 - 2 eps matrix elements
    of q qbar > V g and q g > V q, collinear poles removed in MS-bar, with
    (4 pi mu^2/M^2)^eps/Gamma(1-eps) factored out and muF = M."""
    beta = lambda a, b: math.gamma(a) * math.gamma(b) / math.gamma(a + b)
    omz = 1 - z
    space = z**eps * omz ** (1 - 2 * eps)
    qq = (
        2 * (1 - eps) * beta(-eps, 2 - eps)
        + 2 * z / omz**2 * beta(-eps, -eps)
        - 2 * eps * beta(1 - eps, 1 - eps)
    )
    qg = (
        (1 - eps) * (beta(-eps, 1 - eps) / omz + omz * beta(2 - eps, 1 - eps))
        - 2 * z * beta(-eps, 2 - eps)
        + 2 * eps * beta(1 - eps, 1 - eps)
    ) / (1 - eps)
    return (
        CF * (space * qq + 2 / eps * (1 + z * z) / omz),
        space * TR * qg + pqg(z) / eps,
    )


def ddim_delta(eps):
    """Coefficient of delta(1-z), muF = M: the soft endpoint of the real emission,
    the MS-bar one-loop quark form factor and the collinear counterterm."""
    soft = -math.gamma(-eps) ** 2 / math.gamma(-2 * eps) / eps
    virtual = -2 / eps**2 - 3 / eps - 8 + math.pi**2
    return CF * (soft + virtual + 3 / eps)


def to_zero(f):
    """Four-point extrapolation to eps = 0 of a function regular there."""
    h = 2e-3
    a, b = ((np.array(f(k * h)) + np.array(f(-k * h))) / 2 for k in (1, 2))
    return (4 * a - b) / 3


def test_matrix_elements():
    """The coefficient functions against their d-dimensional derivation."""
    worst = 0.0
    for z in (0.02, 0.1, 0.35, 0.6, 0.9, 0.98):
        za, oa = np.array(z), np.array(1 - z)
        d1, d0, reg = wqq_parts(za, oa, 0.0)
        want = (float(d1 * np.log(oa) / oa + reg), float(wqg(za, oa, 0.0)))
        got = to_zero(lambda e: ddim_real(z, e))
        worst = max(worst, *(abs(g / w - 1) for g, w in zip(got, want)))
        print(f"  z={z}: w_qq {want[0]:+.8f} ({got[0]:+.8f})  w_qg {want[1]:+.8f} ({got[1]:+.8f})")
    got, want = float(to_zero(ddim_delta)), wqq_delta(0.0)
    print(f"  delta(1-z): {want:+.8f} ({got:+.8f})")
    return max(worst, abs(got / want - 1)), 1e-6


class ToyPdf:
    """x f = x^a (1-x) for every quark and antiquark, x^b for the gluon."""

    A, B = 1.5, 1.2

    def rows(self, x, muf):
        quark, gluon = x**self.A * (1 - x), x**self.B
        return {i: gluon if i == 21 else quark for i in Lhapdf.IDS}


def test_convolution():
    """Hadronic moments int dtau tau^(N-1) W(tau) with toy densities factorise into
    the parton moments: pins the luminosity, the 1/z and the plus-distribution edge."""
    pdf, worst = ToyPdf(), 0.0
    t, wt = panels(0.0, 1.0, 12)
    taus, wt = t**2, 2 * wt * t
    a, b = ToyPdf.A, ToyPdf.B
    for log in (0.0, 0.8):
        w = np.zeros((3, len(taus)))
        for k, tau in enumerate(taus):
            z, omz, wz = z_nodes(tau, 16)
            lum1 = luminosity(pdf, tau, 1.0, 12)[0]
            lum = luminosity(pdf, tau / z, 1.0, 12)
            w[0, k] = lum1[0]
            w[1, k] = convolve_qq(lum[:, :2], lum1[:2], z, omz, wz, tau, log)[0]
            w[2, k] = convolve_qg(lum[:, 2:], z, omz, wz, log)[0]
        for n in (2, 3):
            got = (w * taus ** (n - 1)) @ wt
            quark = 1 / (n - 1 + a) - 1 / (n + a)
            gluon = 1 / (n - 1 + b)
            cqq, cqg = literature_moments(n, log)
            # Two up-type flavours, two orderings; the q g sum has q and qbar.
            want = np.array([4 * quark**2, 4 * quark**2 * cqq, 8 * quark * gluon * cqg])
            worst = max(worst, np.max(np.abs(got / want - 1)))
            print(f"  L={log} N={n}: ratios {np.array2string(got / want, precision=8)}")
    return worst, 1e-5


def test_evolution(pdf):
    """d sigma/d ln muF^2: the explicit logarithms must cancel the densities' own
    evolution, which is leading-order DGLAP in this set. This reads the q qbar and
    q g logarithms, and the luminosities they multiply, against LHAPDF alone."""
    worst, h = 0.0, 0.05
    for m, muf in ((91.188, MZ), (91.188, 2 * MZ), (300.0, MZ)):
        # The set's own coupling at muF is the one its evolution used there.
        alphas = pdf.member.alphasQ(muf)
        lo, _, _, qq, qg = totals(pdf, m, alphas, muf)
        up, down = (totals(pdf, m, alphas, muf * math.exp(k * h))[0] for k in (1, -1))
        densities = (up - down) / (4 * h) / lo
        residual = densities - (qq + qg) / lo
        print(
            f"  M={m} muF={muf:.3f}: densities {densities:+.6f}, logarithms"
            f" qq {-qq / lo:+.6f} qg {-qg / lo:+.6f}, sum {residual:+.6f}"
        )
        worst = max(worst, abs(residual))
    return worst, 1e-3


def totals(pdf, m, alphas, muf):
    """The pieces of dsigma/dM^2 summed over quark classes."""
    d = dsigma_dm2(pdf, m * m, alphas, muf, PANELS)
    return np.array([sum(d[p].values()) for p in PIECES])


def test_scale_variation(pdf):
    """Halving and doubling muF at fixed muR = M_Z on the Z window: the NLO cross
    section must move less than the LO one."""
    alphas, sig = pdf.member.alphasQ(MZ), {}
    for k in (0.5, 1.0, 2.0):
        r = summary(integrate(pdf, 60.0, 120.0, alphas, k * MZ, PANELS))
        sig[k] = np.array([r["sigma_lo"], r["sigma_nlo"]])
        print(f"  muF={k} M_Z: LO {sig[k][0]:.4f}  NLO {sig[k][1]:.4f} pb")
    lo, nlo = max((abs(sig[k] / sig[1.0] - 1) for k in (0.5, 2.0)), key=lambda v: v[1])
    print(f"  largest NLO move {nlo:+.5f}, LO move at the same muF {lo:+.5f}")
    return nlo, lo


def self_test(pdf):
    tests = [
        ("Born |M|^2 vs MadGraph standalone (relative)", test_born),
        ("Mellin moments vs hep-ph/0501178 (absolute)", test_moments),
        ("d-dimensional matrix elements (relative)", test_matrix_elements),
        ("toy-density hadronic moments (relative)", test_convolution),
        ("muF logarithms vs the set's evolution (fraction of LO)", lambda: test_evolution(pdf)),
        ("muF variation, NLO move vs LO move", lambda: test_scale_variation(pdf)),
    ]
    failed = False
    for name, test in tests:
        print(name)
        worst, bound = test()
        failed |= not worst < bound
        print(f"  worst {worst:.3e}, bound {bound:.3e}: {'ok' if worst < bound else 'FAILED'}")
    return failed


# --- command line -----------------------------------------------------------


def differences(got, want, path=""):
    """Paths at which two JSON trees differ by more than 1e-9 relative."""
    if isinstance(want, dict) and isinstance(got, dict) and got.keys() == want.keys():
        return [d for k in want for d in differences(got[k], want[k], f"{path}.{k}")]
    if isinstance(want, list) and isinstance(got, list) and len(got) == len(want):
        return [d for i, w in enumerate(want) for d in differences(got[i], w, f"{path}[{i}]")]
    if isinstance(want, float) and isinstance(got, float):
        # An error estimate is a difference of near-equal numbers: rounding moves it.
        scale = 1e-12 + (abs(want) if "quadrature_error" not in path else 1.0)
        return [] if abs(got - want) <= 1e-9 * scale else [f"{path}: {got!r} != {want!r}"]
    return [] if got == want else [f"{path}: {got!r} != {want!r}"]


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--write", action="store_true", help="write the reference JSON")
    mode.add_argument("--check", action="store_true", help="recompute and compare with it")
    mode.add_argument("--self-test", action="store_true", help="test the ingredients")
    args = parser.parse_args()

    pdf = load_pdf()
    if args.self_test:
        sys.exit(self_test(pdf))
    result = reference(pdf)
    for r in result["rows"]:
        e = r["quadrature_error"]
        print(
            f"{r['name']}: LO {r['sigma_lo']:.5f} ({e['sigma_lo']:.1e})"
            f"  NLO {r['sigma_nlo']:.5f} ({e['sigma_nlo']:.1e})"
            f"  qqbar {r['delta_qqbar']:+.5f}  qg {r['delta_qg']:+.5f} pb"
        )
    if args.write:
        REFERENCE.write_text(json.dumps(result, indent=1) + "\n")
        print(f"wrote {REFERENCE}")
        return
    diffs = differences(result, json.loads(REFERENCE.read_text()))
    print("\n".join(diffs) or "matches the committed reference")
    sys.exit(bool(diffs))


if __name__ == "__main__":
    main()
