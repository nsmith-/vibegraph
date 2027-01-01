#!/usr/bin/env python3
"""What moves in the 0+1+2 jet bank when every channel counts with its event-step
integral (`QCUT_restored_channels`) instead of the one MadGraph quotes
(`QCUT_restored`): the same showered events, so the comparison is paired.

Usage: fxfx_channel_shift.py --bank DIR --pdf SET --shower QCUT_restored
           --set NAME PROCESS_DIR SEED... [--set ...] [--out JSON]

The means are those of the bank. Per integration and multiplicity a quantity is
    y = sigma (sum_c X_c) / (sum_c B_c),
with X_c a channel's accepted signed weight in a bin and B_c its signed weight. The
number of events of a channel is fixed by MadGraph, so the error of the shift is
built channel by channel, to first order, from
* the events: in `restored` a channel is Q <f h> / <f> and in `restored_channels`
  (U/T) sum(f h), with f the overflow factor, h the event's histogram, Q the quoted
  integral, U the envelope's volume and T the points tried;
* T, which has a relative error of one over the root of the channel's events;
* Q, with the error MadGraph gives it. Without this part ("fixed") the chi2 asks
  whether the two choices differ at all; with it ("full"), whether they differ by
  more than the integrals' statistics.
"bank" is the shift under the covariance of the bank's `restored` mean: how much
of the bank's own error it is.
"""
import argparse
import json
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

import nlo_bank as nb
import nlo_shower as n

sys.path.insert(0, str(n.m.ROOT / "validation/madgraph"))
import fxfx_overflow  # noqa: E402
import fxfx_readings  # noqa: E402

KINDS = ("fixed", "full")


def showered(run, seed, shower, pdf):
    """The event file and its cached showers, as `nlo_bank.py add` made them."""
    f = n.read_nlo(run / "events.lhe.gz")
    qcut = float(shower.removeprefix("qcut").split("_")[0])
    settings = n.settings_table("fxfx", pdf, f.masses, float(f.run_card["ptj"]), qcut, 2, qed=False)
    exe = n.m.build_driver(n.SOURCE, n.BUILD)
    with ThreadPoolExecutor(max_workers=4) as pool:
        runs = [x.result() for x in n.shower([f], f"{shower}_channels", settings, n.DEFAULT_SEEDS, exe,
                                             n.BUILD / f"work_{seed}", pool)[0]]
    return f, [r["data"] for r in runs]


def shift_influences(pieces, quoted, event, sigma):
    """For one integration and multiplicity: the influences on (y_restored,
    y_channels) as a list of (k, 2, bins) blocks per kind, to be summed in quadrature.
    `pieces`: channel -> (f, sign, events x bins signed seed-averaged acceptance)."""
    size = next(iter(pieces.values()))[2].shape[1]
    X, B = np.zeros((2, size)), np.zeros(2)
    scale = {}
    for c, (f, s, h) in pieces.items():
        scale[c] = np.array([quoted[c][0], event[c][0]]) / f.sum()
        X += scale[c][:, None] * (f @ h)
        B += scale[c] * (f @ s)
    ratio = X / B[:, None]
    fixed, extra = [], []
    for c, (f, s, h) in pieces.items():
        g = [h - s[:, None] * ratio[k] for k in range(2)]
        total = [scale[c][k] * (f @ g[k]) for k in range(2)]
        a = scale[c][0] * f[:, None] * (g[0] - (f @ g[0]) / f.sum())
        b = scale[c][1] * (f[:, None] * g[1] - (f @ g[1]) / len(f))
        fixed.append(np.stack([a * sigma / B[0], b * sigma / B[1]], 1))
        zero = np.zeros(size)
        fixed.append(np.array([[zero, total[1] / B[1] * sigma / len(f) ** 0.5]]))
        extra.append(np.array([[total[0] / B[0] * sigma * quoted[c][1] / quoted[c][0], zero]]))
    return {"fixed": np.concatenate(fixed), "full": np.concatenate(fixed + extra)}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--bank", type=Path, required=True)
    ap.add_argument("--pdf", type=Path, required=True)
    ap.add_argument("--shower", required=True)
    ap.add_argument("--set", nargs="+", action="append", required=True)
    ap.add_argument("--out", type=Path)
    args = ap.parse_args()
    banks = [nb.load_bank(args.bank, args.shower + x) for x in ("", "_channels")]
    names = list(n.HISTOGRAMS)
    influences = {name: {k: [] for k in KINDS} for name in names}
    for label, process, *seeds in args.set:
        process = Path(process)
        runs = [process / "Events" / f"s{s}" for s in seeds]
        found = fxfx_readings.channels(process, [r.name for r in runs])
        quoted = {c: x["quoted"]["abs"] for c, x in found.items()}
        event = {c: x["events"]["abs"] for c, x in found.items()}
        sigma = next(r for r in banks[0].records if r["generator"]["grids"] == label)["integration_pb"]["sigma"]
        rows = {}
        for run, seed in zip(runs, seeds):
            f, data = showered(run, seed, args.shower, args.pdf)
            d = np.load(run / "overflow.npz")
            sign = np.sign(f.weights)
            h = np.concatenate([n.binned_weight(sign, data, name) for name in names], 1).astype(np.float32)
            order = np.argsort(d["channel"], kind="stable")
            found_here, first = np.unique(d["channel"][order], return_index=True)
            for c, i in zip(found_here, np.split(order, first[1:])):
                rows.setdefault(str(c), []).append((d["factor"][i], sign[i], h[i]))
        pieces = {c: tuple(np.concatenate(x) for x in zip(*v)) for c, v in rows.items()}
        for born in sigma:
            mine = {c: p for c, p in pieces.items() if found[c]["np"] == born}
            # The bank is the plain mean of its integrations.
            for kind, x in shift_influences(mine, quoted, event, sigma[born][0]).items():
                at = 0
                for name in names:
                    size = len(n.HISTOGRAMS[name][2]) + 1
                    influences[name][kind].append((label, x[:, :, at:at + size]))
                    at += size
    report = {}
    print(f"{args.shower}_channels against {args.shower}, the same events; chi2 (p)")
    print(f"{'':10}{'dof':>4}{'fixed':>18}{'full':>18}{'bank':>8}  largest shift of a bin (full error; bank's error)")
    labels = [s[0] for s in args.set]
    for name in names:
        h = [b.histogram(name) for b in banks]
        (sa, ja), (sb, jb) = n.shape(h[0]), n.shape(h[1])
        diff, out = sb - sa, {"edges": n.HISTOGRAMS[name][2], "shape": sa.tolist(), "shift": (sb - sa).tolist()}
        dof = len(diff) - 1
        per_set = {k: {s: sum(y.T @ y for y in ((x[:, 1] @ jb.T - x[:, 0] @ ja.T) for s2, x in influences[name][k] if s2 == s))
                       for s in labels} for k in KINDS}
        cov = {k: sum(v.values()) / len(labels) ** 2 for k, v in per_set.items()}
        cov["bank"] = n.mean_and_cov([x.project(ja) for x in h[0]])[1]
        for k, v in cov.items():
            chi2 = float(diff[:-1] @ np.linalg.solve(v[:-1, :-1], diff[:-1]))
            out[k] = {"chi2": chi2, "dof": dof, "p_value": n.m.chi2_sf(chi2, dof), "error": np.sqrt(np.diag(v)).tolist()}
        if len(labels) == 2:
            each = []
            for s in labels:
                part = [nb.Banked([r for r in b.records if r["generator"]["grids"] == s], b.shower) for b in banks]
                each.append(n.shape(part[1].histogram(name))[0] - n.shape(part[0].histogram(name))[0])
            d = (each[1] - each[0])[:-1]
            chi2 = float(d @ np.linalg.solve(sum(per_set["full"].values())[:-1, :-1], d))
            out["between_integrations"] = {"chi2": chi2, "dof": dof, "p_value": n.m.chi2_sf(chi2, dof)}
        i = int(np.argmax(abs(diff) / np.array(out["bank"]["error"])))
        t = lambda k: f"{out[k]['chi2']:10.1f} ({out[k]['p_value']:.2g})"
        print(f"{name:10}{dof:4d}{t('fixed'):>18}{t('full'):>18}{out['bank']['chi2']:8.2f}  bin {i}: {100 * diff[i] / sa[i]:+.2f} % "
              f"(+-{100 * out['full']['error'][i] / sa[i]:.2f}; {100 * out['bank']['error'][i] / sa[i]:.2f})"
              + (f"  s2-s1 {out['between_integrations']['chi2']:.1f} ({out['between_integrations']['p_value']:.2g})" if len(labels) == 2 else ""))
        report[name] = out
    if args.out:
        nb.dump(report, args.out)


if __name__ == "__main__":
    main()
