#!/usr/bin/env python3
"""p p > h j with the effective g g h vertex, from the analytic squared amplitudes
(Ellis, Hinchliffe, Soldate, van der Bij, Nucl. Phys. B297 (1988) 221), integrated with
Gauss-Legendre quadrature in the setup of the `hj_eft` row of
loop_induced_sigma_reference.json: cumulative above each Higgs transverse momentum.

The vertex is (alpha_s / (12 pi v)) h G G, alpha_s at the scale of the event.

Usage (madgraph environment): LHAPDF_DATA_PATH=validation/pdf python3 hj_eft_closed_form.py
"""
import json
from pathlib import Path

import lhapdf
import numpy as np

SQRT_S, MH, GF = 13000.0, 125.0, 1.16639e-5
V = (np.sqrt(2) * GF) ** -0.5
QUARKS = [q for q in range(-5, 6) if q]


def slice_sigma(pdf, low, high, n):
    """gg, gq and qq cross sections (pb) for low < pT(H) < high"""
    x, w = np.polynomial.legendre.leggauss(n)
    out = np.zeros(3)
    zmin, zmax = np.log(low), np.log(high)
    for z, wz in zip(zmin + (zmax - zmin) * (x + 1) / 2, w * (zmax - zmin) / 2):
        pt = np.exp(z)
        mt = np.hypot(pt, MH)
        alphas = pdf.alphasQ(mt)
        ymax = np.arccosh(SQRT_S / (2 * pt))
        for y3, w3 in zip(ymax * x, ymax * w):
            # The jet's rapidity, where both momentum fractions are below one.
            top = (SQRT_S - mt * np.exp(y3)) / pt
            bottom = (SQRT_S - mt * np.exp(-y3)) / pt
            if top <= 0 or bottom <= 0 or np.log(top) <= -np.log(bottom):
                continue
            a, b = -np.log(bottom), np.log(top)
            for y4, w4 in zip(a + (b - a) * (x + 1) / 2, w * (b - a) / 2):
                x1 = (mt * np.exp(y3) + pt * np.exp(y4)) / SQRT_S
                x2 = (mt * np.exp(-y3) + pt * np.exp(-y4)) / SQRT_S
                s = x1 * x2 * SQRT_S**2
                t = MH**2 - x1 * SQRT_S * mt * np.exp(-y3)
                u = MH**2 - s - t
                f1, f2 = pdf.xfxQ(x1, mt), pdf.xfxQ(x2, mt)
                common = (alphas / (3 * np.pi * V)) ** 2 * 4 * np.pi * alphas
                q1, q2 = sum(f1[q] for q in QUARKS), sum(f2[q] for q in QUARKS)
                # t = (p1 - p_H)^2 = (p2 - p_jet)^2; the quark line carries p2 - p_jet for g q.
                lum = np.array([
                    f1[21] * f2[21] * 24 / 256 * (s**4 + t**4 + u**4 + MH**8) / (s * t * u),
                    (f1[21] * q2 * (s * s + u * u) / -t + q1 * f2[21] * (s * s + t * t) / -u) * 4 / 96,
                    sum(f1[q] * f2[-q] for q in QUARKS) * 4 / 36 * (t * t + u * u) / s,
                ])
                out += common * lum / (16 * np.pi * s * s) * 2 * pt * pt * wz * w3 * w4
    return out * 0.3893793721e9


if __name__ == "__main__":
    lhapdf.setVerbosity(0)
    pdf = lhapdf.mkPDF("PDF4LHC15_nnlo_mc", 0)
    edges = list(range(400, 1251, 50)) + [6490]
    for n in (20, 40):
        first = slice_sigma(pdf, 400, 450, n)
        print(f"400-450 GeV, {n} points a side: gg, gq, qq = {first} pb, sum {first.sum():.7f}")
    slices = [slice_sigma(pdf, a, b, 40) for a, b in zip(edges, edges[1:])]
    rows = json.loads(Path(__file__).with_name("loop_induced_sigma_reference.json").read_text())["rows"]
    row = next((r for r in rows if r["name"] == "hj_eft"), None)
    for i, low in enumerate(edges[:-1]):
        value = sum(slices[i:])
        line = f"pT(H) > {low:5d}: {value.sum() * 1e3:.5f} fb (gg {value[0] * 1e3:.5f}, gq {value[1] * 1e3:.5f}, qq {value[2] * 1e3:.5f})"
        if row:
            x = next(x for x in row["above_pt_higgs"] if x["pt_min_gev"] == low)
            error = max(x["error_pb"], x["seed_spread_error_pb"])
            line += f"  MadEvent {x['sigma_pb'] * 1e3:.5f} +- {error * 1e3:.5f}, pull {(x['sigma_pb'] - value.sum()) / error:+.2f}"
        print(line)
