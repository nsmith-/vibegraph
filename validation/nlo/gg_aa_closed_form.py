#!/usr/bin/env python3
"""g g > a a through boxes of five massless quarks, from the analytic helicity
amplitudes (Bern, De Freitas, Dixon, hep-ph/0109078), integrated with Gauss-Legendre
quadrature in the setup of the `aa` row of loop_induced_sigma_reference.json.

With all momenta outgoing, the amplitude is 4 alpha alpha_s (sum Q^2) delta^ab M, where
M = 1 for ++++ and -+++ and F below for the three --++ orderings.

Usage (madgraph environment): LHAPDF_DATA_PATH=validation/pdf python3 gg_aa_closed_form.py
"""
import json
from pathlib import Path

import lhapdf
import numpy as np

SQRT_S, PT_MIN, ETA_MAX, MU, ALPHA = 13000.0, 40.0, 2.5, 91.188, 1 / 132.507
CHARGES = 2 * (2 / 3) ** 2 + 3 * (1 / 3) ** 2


def f(a, b, c, log):
    return -0.5 * (a * a + b * b) / c**2 * (log**2 + np.pi**2) - (a - b) / c * log - 1


def squared(t, u):
    """sum over the helicities of |M|^2 at s = 1"""
    m = (f(t, u, 1.0, np.log(t / u) + 0j),
         f(t, 1.0, u, np.log(-t) + 1j * np.pi),
         f(u, 1.0, t, np.log(-u) + 1j * np.pi))
    return 2 + 8 + 2 * sum(abs(x) ** 2 for x in m)


def sigma(n):
    lhapdf.setVerbosity(0)
    pdf = lhapdf.mkPDF("NNPDF30_nlo_as_0118_nf_4", 0)
    alphas = pdf.alphasQ(MU)
    x, w = np.polynomial.legendre.leggauss(n)
    total = 0.0
    # Variables: the photons' rapidities y3, y4 and z = ln pT^2, both photons at one pT.
    zmax = np.log((SQRT_S / 2) ** 2)
    zmin = np.log(PT_MIN**2)
    y, wy = ETA_MAX * x, ETA_MAX * w
    gluon = {}
    for z, wz in zip(zmin + (zmax - zmin) * (x + 1) / 2, w * (zmax - zmin) / 2):
        pt = np.exp(z / 2)
        for y3, w3 in zip(y, wy):
            for y4, w4 in zip(y, wy):
                x1 = pt / SQRT_S * (np.exp(y3) + np.exp(y4))
                x2 = pt / SQRT_S * (np.exp(-y3) + np.exp(-y4))
                if x1 >= 1 or x2 >= 1:
                    continue
                shat = x1 * x2 * SQRT_S**2
                t = -1 / (1 + np.exp(y3 - y4))
                m2 = (4 * ALPHA * alphas * CHARGES) ** 2 * 8 / (4 * 64) * squared(t, -1 - t)
                # dsigma = x1 f x2 f dsigma/dt dy3 dy4 dpT^2, halved for the two photons.
                lum = pdf.xfxQ(21, x1, MU) * pdf.xfxQ(21, x2, MU)
                total += 0.5 * lum * m2 / (16 * np.pi * shat**2) * pt**2 * wz * w3 * w4
    return total * 0.3893793721e9, alphas


if __name__ == "__main__":
    for n in (20, 40, 60):
        value, alphas = sigma(n)
        print(f"{n} points a side: {value:.5f} pb (alpha_s {alphas:.6f})")
    rows = json.loads(Path(__file__).with_name("loop_induced_sigma_reference.json").read_text())["rows"]
    row = next(r for r in rows if r["name"] == "aa")
    error = max(row["error_pb"], row["seed_spread_error_pb"])
    print(f"MadEvent: {row['sigma_pb']:.5f} +- {error:.5f} pb, pull {(row['sigma_pb'] - value) / error:+.2f}")
