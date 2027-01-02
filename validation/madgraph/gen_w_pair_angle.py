#!/usr/bin/env python3
"""Tabulate the W+ polar angle of `e+ e- > w+ w-` from MadGraph's matrix element.

A 2 -> 2 process at fixed beams has one non-trivial phase-space variable, so its
angular distribution is a one-dimensional integral of |M|^2 and needs no event
generator: this script evaluates MadGraph's compiled, helicity-summed |M|^2 on a
grid in cos(theta), integrates it by the trapezoid rule and writes the
distribution as equal-probability quantiles, with the cross section the same
integral gives. The t-channel neutrino's pole sits at cos(theta) = 1.0015, just
outside the physical range, so the grid is uniform in the logarithm of the
distance to it. The samples gate (`vibegraph-lib/tests/validate_samples.rs`)
compares this crate's events with it.

An exact distribution rather than a MadEvent sample, because a MadEvent sample is
one draw with a fluctuation of its own: every seed compared with it shares that
fluctuation, and at MadEvent's default survey the draws of this process scatter
by more than their event count allows.

Usage (needs the two rows' full process directories and their f2py modules):
  pixi run -e madgraph bash validation/madgraph/build_amplitude.sh ee_to_wpwm ee_to_wpwm_cw
  pixi run -e madgraph python validation/madgraph/gen_w_pair_angle.py
"""

import json
import math
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import gen_amplitude  # noqa: E402
from gen_couplings import mg5_version  # noqa: E402

ROWS = ["ee_to_wpwm", "ee_to_wpwm_cw"]
OUT = os.path.join(HERE, "w_pair_angle_reference.json")

W_PDG = 24
SQRT_S = 500.0
# The run cards' beams are unpolarized and both colourless leptons, so the
# average over initial states is over the four helicity combinations. The f2py
# wrapper returns the summed |M|^2 before that average.
SPIN_AVERAGE = 4.0
GEV2_TO_PB = 0.3893793721e9
INTERVALS = 20_000
QUANTILES = 1_000
# The same integral at half the grid, which the full one must reproduce.
HALVING_REL = 1e-6


def summed_m2(name: str, cos_theta: np.ndarray, mass: float) -> np.ndarray:
    """MadGraph's helicity-summed |M|^2 at each cos(theta) of the W+."""
    proc = next(p for p in gen_amplitude.PROCESSES if p.name == name)
    assert proc.pdgs_out == (W_PDG, -W_PDG), f"{name}: leg order {proc.pdgs_out}"
    module = gen_amplitude.summed_m2_module(name, 4)
    card = gen_amplitude.param_card_path(proc)
    e = SQRT_S / 2.0
    k = math.sqrt(e * e - mass * mass)
    m2 = np.empty_like(cos_theta)
    for i, c in enumerate(cos_theta):
        s = math.sqrt(max(0.0, 1.0 - c * c))
        p = np.zeros((4, 4), order="F")
        p[:, 0] = [e, 0.0, 0.0, e]
        p[:, 1] = [e, 0.0, 0.0, -e]
        p[:, 2] = [e, k * s, 0.0, k * c]
        p[:, 3] = [e, -k * s, 0.0, -k * c]
        m2[i] = module.mg_eval_m2(p, card)
    return m2


def grid(mass: float, intervals: int) -> tuple[np.ndarray, np.ndarray, float]:
    """cos(theta), -dcos/dv and the step in v = ln(pole - cos), from -1 to 1."""
    e = SQRT_S / 2.0
    k = math.sqrt(e * e - mass * mass)
    # t = m^2 - 2 (sqrt_s / 2) (e - k cos) vanishes here.
    pole = (SQRT_S * e - mass * mass) / (SQRT_S * k)
    v = np.linspace(math.log(pole + 1.0), math.log(pole - 1.0), intervals + 1)
    distance = np.exp(v)
    return np.clip(pole - distance, -1.0, 1.0), distance, abs(v[1] - v[0])


def cumulative(density: np.ndarray, step: float) -> np.ndarray:
    return np.concatenate([[0.0], np.cumsum(0.5 * step * (density[1:] + density[:-1]))])


def row(name: str) -> dict:
    proc = next(p for p in gen_amplitude.PROCESSES if p.name == name)
    mass = gen_amplitude.read_masses(gen_amplitude.param_card_path(proc))[W_PDG]
    cos_theta, jacobian, step = grid(mass, INTERVALS)
    density = summed_m2(name, cos_theta, mass) * jacobian
    integral = cumulative(density, step)
    halved = cumulative(density[::2], 2.0 * step)
    rel = float(np.max(np.abs(halved - integral[::2])) / integral[-1])
    assert rel < HALVING_REL, f"{name}: halving the grid moves the integral by {rel:.1e}"

    k = math.sqrt(SQRT_S**2 / 4.0 - mass * mass)
    # dsigma/dcos = |M|^2 / (2 s) * |k| / (8 pi sqrt(s)): a two-body phase space
    # of |k| / (4 pi sqrt(s)) in all, spread evenly over cos(theta).
    flux = 1.0 / (2.0 * SQRT_S**2)
    phase_space = k / (8.0 * math.pi * SQRT_S)
    sigma = integral[-1] / SPIN_AVERAGE * flux * phase_space * GEV2_TO_PB

    levels = np.arange(QUANTILES + 1) / QUANTILES
    quantiles = np.interp(levels, integral / integral[-1], cos_theta)
    print(f"{name}: sigma {sigma:.6f} pb, grid-halving {rel:.1e}")
    return {
        "sqrt_s": SQRT_S,
        "w_mass": mass,
        "sigma_pb": sigma,
        "cos_quantiles": [round(float(q), 9) for q in quantiles],
    }


def main():
    doc = {
        "_comment": (
            "cos(theta) of the W+ from the incoming e+ (leg 1, along +z) in "
            "e+ e- > w+ w-: cos_quantiles[i] holds a probability i/"
            f"{QUANTILES} below it, by quadrature of MadGraph's |M|^2. "
            "Generated by validation/madgraph/gen_w_pair_angle.py."
        ),
        "mg_version": mg5_version(),
        "rows": {name: row(name) for name in ROWS},
    }
    with open(OUT, "w") as f:
        json.dump(doc, f, indent=1)
        f.write("\n")
    print(f"wrote {OUT}")


if __name__ == "__main__":
    main()
