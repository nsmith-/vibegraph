"""Bank showered NLO event samples as summaries, and compare new event files
with a banked sample.

An event file is too large to commit. What every statistic of `nlo_shower.py`
needs of one is the number of the generator's draws, the mean of the signed
per-draw contributions and their sample covariance, so that is what is kept: the
comparison of a new file with a summary is the comparison with the file itself,
to the digits written.

A bank is a directory with one JSON per run (one event file, its own grids and
seed). A run holds:

* `generator`: program, seed, run card, the cost, and the digest of the file;
  `grids` names the integration when other runs made their events on the same
  one: its error is then common to them and does not show in their scatter;
* `integration_pb`: the cross section as the generator integrated it: the sum of
  the `<init>` block's lines, and `sigma`, by Born multiplicity (`all` without
  merging), when the block has one line per multiplicity with LPRUP = npNLO;
* `before_shower`: events, negative events and SCALUP quantiles per Born
  multiplicity and type (S, H), and the partons the FxFx matching will leave
  unmatched ("weak"). `draws` says how many records the file has, of how many
  draws, and how many the largest draw was written as; a summary without it is
  of a file where each record is a draw;
* `showers`: per named choice of settings, every setting, the vetoes, and the
  moments of `rates` and of each histogram of `nlo_shower.HISTOGRAMS`, in pb. A
  choice named `*_restored` has each event's weight multiplied by what aMC@NLO's
  unweighting lost of it (validation/madgraph/fxfx_overflow.py); `before_shower`
  is always the file's.

`rates` are, per Born multiplicity `c` (`all` without merging) and event type
`t` (S, H, or `-` where the file does not say), `in:c:t`, the signed weight in
the file, and `acc:c:t:k`, that of the accepted events with exactly `k` jets
(anti-kT R = 0.4, |y| < 4.5, pT > 20 GeV on the shower's partons), the last `k`
counting it and more. A histogram is kept per Born multiplicity; its first entry
is that multiplicity's signed weight in the file, the bins follow. A covariance
is written as its lower triangle, row by row; it is the draws' sample
covariance, so the error of a mean is `sqrt(cov / draws)`. Events of different
multiplicities are different events, so what lies between two blocks follows
from their means.

Every rate and shape is normalised per multiplicity `c` to the integration,
`sigma_c (accepted weight of c) / (weight of c in the file)`, when `sigma` is
known, and otherwise read off the events. The first form does not carry the
fluctuation of the signs, and a generator that loses events above its unweighting
bound changes the sum of the weights but not the integral.

The comparison's tolerance is `gate`'s docstring.

Usage (in the pythia environment):
    nlo_bank.py add --events F.lhe.gz [--run DIR] --shower NAME [--qcut Q --njetmax N]
                    [--qed] --pdf SET --out BANK/s101.json
    nlo_bank.py null --bank BANK --shower NAME [--out null.json]
    nlo_bank.py compare --bank BANK --shower NAME --b F.lhe ... --pdf SET [--out r.json]
    nlo_bank.py compare --bank BANK --shower NAME --b-bank OTHER_BANK [--out r.json]
    nlo_bank.py compare --bank BANK --shower NAME --integration GRIDS --pdf SET [--out r.json]
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import re
import sys
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, replace
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))

import nlo_shower as n  # noqa: E402

FORMAT = 2
DIGITS = 9
N_JETS = len(n.HISTOGRAMS["njet"][2]) + 1  # 0, 1, 2, 3, and 4 or more
KINDS = {1: "S", 2: "H", 0: "-"}
#: A new sample must resolve what the bank resolves: each gated error at most
#: this multiple of the bank's.
MAX_ERROR_RATIO = 1.5
#: Fewer independent runs than this show no scatter worth the name.
MIN_RUNS = 5


# ───────────────────────────────── the summary ───────────────────────────────


def number(x: float) -> float:
    return float(f"{float(x):.{DIGITS}g}")


def pack(mo: n.Moments) -> dict:
    """The number of draws is the run's."""
    k = len(mo.mean)
    return {"mean": [number(v) for v in mo.mean],
            "cov": [number(mo.cov[i, j]) for i in range(k) for j in range(i + 1)]}


def n_draws(r: dict) -> int:
    b = r["before_shower"]
    return b["draws"]["draws"] if "draws" in b else b["events"]


def unpack(d: dict, draws: int) -> n.Moments:
    k = len(d["mean"])
    cov = np.zeros((k, k))
    cov[np.tril_indices(k)] = d["cov"]
    return n.Moments(draws, np.array(d["mean"]), cov + np.tril(cov, -1).T)


def class_name(born: int) -> str:
    return "all" if born < 0 else str(born)


def rates(f: n.NloFile, runs: list[np.ndarray]) -> tuple[list[str], np.ndarray]:
    """Labels and the events x labels matrix of `rates`."""
    jets = n.binned_weight(f.weights, runs, "njet")
    labels, columns = [], []
    for born in sorted(set(f.npnlo.tolist())):
        for kind in sorted(set(f.kind.tolist())):
            here = (f.npnlo == born) & (f.kind == kind)
            name = f"{class_name(born)}:{KINDS[kind]}"
            labels += [f"in:{name}", *(f"acc:{name}:{k}" for k in range(N_JETS))]
            columns += [f.weights * here, *(jets[:, k] * here for k in range(N_JETS))]
    return labels, np.stack(columns, axis=1)


def quantiles(v: np.ndarray) -> list[float]:
    return [number(x) for x in np.quantile(v, [0, 0.1, 0.5, 0.9, 1])]


def before_shower(f: n.NloFile, scalup: np.ndarray | None = None) -> dict:
    out: dict = {"events": f.n_events, "weight_modulus_pb": sorted({number(x) for x in np.unique(abs(f.weights))}),
                 "draws": {k: number(v) if isinstance(v, float) else v for k, v in f.draws().items()}, "classes": {}}
    if len(out["weight_modulus_pb"]) > 4:
        raise ValueError(f"{f.path}: {len(out['weight_modulus_pb'])} different |XWGTUP|; the sample is not unweighted")
    for born in sorted(set(f.npnlo.tolist())):
        row = out["classes"][class_name(born)] = {}
        for kind in sorted(set(f.kind.tolist())):
            here = (f.npnlo == born) & (f.kind == kind)
            row[KINDS[kind]] = {"events": int(here.sum()), "negative": int((f.weights[here] < 0).sum())}
            if scalup is not None and here.any():
                row[KINDS[kind]]["scalup_quantiles_0_10_50_90_100"] = quantiles(scalup[here])
        if born >= 0:
            here = f.npnlo == born
            row["partons"] = {"matched": int(f.n_match[here].sum()), "weak": int(f.n_weak[here].sum()),
                              "events_with_a_weak_one": int((f.n_weak[here] > 0).sum())}
    return out


def read_scalup(path: Path) -> np.ndarray:
    out, head = [], False
    with n.m.open_text(path) as lines:
        for line in lines:
            if head:
                out.append(float(line.split()[3]))
            head = line.lstrip().startswith("<event>") or line.lstrip().startswith("<event ")
    return np.array(out)


def integration(f: n.NloFile) -> dict:
    out: dict = {"xsecup": [f.xsecup, f.xerrup]}
    by_number = {class_name(c): [v, e] for c, v, e in f.processes or []}
    if f.npnlo.max() < 0:
        out["sigma"] = {"all": out["xsecup"]}
    elif len(by_number) == len(f.processes or []) and set(by_number) == {str(c) for c in set(f.npnlo.tolist())}:
        out["sigma"] = dict(sorted(by_number.items()))
    return out


def cost(run: Path) -> dict:
    """The times (s) the bank script leaves beside the event file."""
    return {k: int(p.read_text()) for k in ("wall_s", "cpu_s") if (p := run / f"vg_{k}.txt").is_file()}


def histogram_blocks(f: n.NloFile, data: list[np.ndarray], name: str) -> dict:
    x = np.concatenate([f.weights[:, None], n.binned_weight(f.weights, data, name)], axis=1)
    return {class_name(c): pack(n.moments(f.per_draw(x * (f.npnlo == c)[:, None]))) for c in sorted(set(f.npnlo.tolist()))}


def shower_summary(f: n.NloFile, runs: list[dict], checks: list[dict], settings: list[dict]) -> dict:
    data = [r["data"] for r in runs]
    labels, x = rates(f, data)
    first = runs[0]["summary"]
    vetoes = {}
    for born in checks[0]["by_npNLO"]:
        keys = sorted({k for c in checks for k in c["by_npNLO"][born]})
        vetoes[class_name(int(born))] = {k: sum(c["by_npNLO"][born].get(k, 0) for c in checks) for k in keys}
    return {
        "pythia": n.m.pythia_version(first["version"][0]), "pythia_build": n.m.pythia_build(),
        "jets": first["jets"][0], "seeds": [r["seed"] for r in runs],
        "settings": {s["key"]: portable(s["value"]) for s in settings},
        "departures_from_amcatnlo": {s["key"]: s["amcatnlo"] for s in settings if s["departure"]},
        "events_summed_over_seeds": vetoes,
        "lost_to_errors": sum(c["lost_to_errors"] for c in checks),
        "messages": sorted({msg for c in checks for msg in c["messages"]}),
        "rates": {"labels": labels, **pack(n.moments(f.per_draw(x)))},
        "histograms": {name: {"edges": edges, "classes": histogram_blocks(f, data, name)}
                       for name, (_, _, edges) in n.HISTOGRAMS.items()},
    }


def portable(value: str) -> str:
    """A setting without the directory of this checkout."""
    return re.sub(r"^(LHAGrid1:).*/", r"\1", value)


def reweighted(f: n.NloFile, factor: np.ndarray | None) -> n.NloFile:
    """The file with each weight multiplied. The shower does not read a weight, so
    the showered events serve both."""
    if factor is None:
        return f
    if factor.shape != f.weights.shape or not (factor > 0).all():
        raise ValueError(f"{factor.shape} factors for {f.n_events} events, or one that is not positive")
    return replace(f, weights=f.weights * factor)


def summarise(path: Path, name: str, pdf: Path, seeds: list[int], work: Path, jobs: int, run: Path | None = None,
              qcut: float | None = None, njetmax: int | None = None, qed: bool = False,
              generator_seed: int | None = None, program: str | None = None, grids: str | None = None,
              reweight: np.ndarray | None = None) -> dict:
    """Shower one event file and reduce it to a run's summary."""
    f = n.read_nlo(path)
    mode = n.check_inputs([f])
    if mode == "fxfx" and int(f.npnlo.max()) != njetmax:
        raise ValueError(f"{path}: nJetMax = {njetmax} but the largest npNLO is {f.npnlo.max()}")
    settings = n.settings_table(mode, pdf, f.masses, float(f.run_card["ptj"]) if mode == "fxfx" else None,
                                qcut, njetmax, qed=qed)
    work.mkdir(parents=True, exist_ok=True)
    exe = n.m.build_driver(n.SOURCE, n.BUILD)
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        runs = [x.result() for x in n.shower([f], name, settings, seeds, exe, work, pool)[0]]
    checks = [n.check_run(f, r, True, mode) for r in runs]
    return {
        "format": FORMAT, "mode": mode,
        "generator": {"program": program, "seed": generator_seed, **({"grids": grids} if grids else {}), "cost": cost(run) if run else {}, "events_sha256": f.sha256,
                      "pdf_member_0_sha256": hashlib.sha256((pdf / f"{pdf.name}_0000.dat").read_bytes()).hexdigest(),
                      "run_card": {k: v for k, v in sorted(f.run_card.items()) if k != "iseed"}},
        "integration_pb": integration(f),
        "before_shower": before_shower(f, read_scalup(path)),
        "showers": {name: shower_summary(reweighted(f, reweight), runs, checks, settings)},
    }


def dump(record: dict, path: Path) -> None:
    """JSON with one line per list, so a diff shows which quantity moved."""
    text = json.dumps(record, indent=1)
    text = re.sub(r"\[\s+([^\[\]{}]*?)\s+\]", lambda g: "[" + re.sub(r"\s*\n\s*", " ", g.group(1)) + "]", text)
    path.parent.mkdir(parents=True, exist_ok=True)
    partial = path.with_name(path.name + ".part")
    partial.write_text(text + "\n")
    partial.replace(path)


# ──────────────────────────────── a banked sample ────────────────────────────


@dataclass
class Banked:
    """Runs of one bank at one shower choice, with the interface of
    `nlo_shower.Sample` that its comparison uses."""
    records: list[dict]
    shower: str
    #: Runs that only made events on the same grids (`generator.grids`) share one
    #: integration. Its error then does not shrink in their mean, and does not
    #: show in their scatter: `scatter` leaves it out.
    scatter: bool = False

    def __post_init__(self):
        if not self.records:
            raise ValueError("no runs")
        for r in self.records:
            if r["format"] != FORMAT:
                raise ValueError(f"summary format {r['format']}, this reader is for {FORMAT}")
            if self.shower not in r["showers"]:
                raise ValueError(f"a run has no shower '{self.shower}'")
            if not r["integration_pb"]["xsecup"][1] > 0:
                raise ValueError("XERRUP is not positive: the integration's error is unknown")
            for name, h in self.of(r)["histograms"].items():
                if h["edges"] != n.HISTOGRAMS[name][2]:
                    raise ValueError(f"{name}: banked with other bin edges")
        compatible(self.records, self.shower)

    def of(self, r: dict) -> dict:
        return r["showers"][self.shower]

    def select(self, files: slice) -> Banked:
        return Banked(self.records[files], self.shower, self.scatter)

    def integrations(self) -> list[Banked]:
        """The runs in groups that share an integration, in the order of the names;
        one group of all of them when none is shared."""
        names = sorted({str(x["generator"].get("grids", x["generator"].get("seed"))) for x in self.records})
        if all(x["generator"].get("grids") is None for x in self.records):
            return [self]
        return [Banked([x for x in self.records if str(x["generator"].get("grids", x["generator"].get("seed"))) == name],
                       self.shower, self.scatter) for name in names]

    def integration_scale(self, r: dict) -> float:
        """What a run's integration error is multiplied by, so that the mean of
        the runs, whose errors are added as if independent, has the right one."""
        grids = r["generator"].get("grids")
        if grids is None:
            return 1.0
        return 0.0 if self.scatter else math.sqrt(sum(x["generator"].get("grids") == grids for x in self.records))

    def norm_errors(self) -> None:
        """The integration's error is in the moments already."""

    def classes(self) -> list[int]:
        return sorted({int(c) for r in self.records for c in r["before_shower"]["classes"] if c != "all"})

    def normalised(self, r: dict, blocks: dict[str, n.Moments]) -> n.Moments:
        """One run's quantities summed over the multiplicities. Each block holds a
        multiplicity's weight in the file and then the quantities. The module's
        docstring says how they are normalised."""
        sigma, scale = r["integration_pb"].get("sigma"), self.integration_scale(r)
        size = len(next(iter(blocks.values())).mean) - 1
        draws, mean, cov = n_draws(r), np.zeros(size), np.zeros((size, size))
        for c, x in blocks.items():
            if sigma:
                ratio = x.mean[1:] / x.mean[0]
                y = x.project(np.column_stack([-ratio, np.eye(size)]) * sigma[c][0] / x.mean[0])
                mean += sigma[c][0] * ratio
                cov += y.cov + draws * (scale * sigma[c][1]) ** 2 * np.outer(ratio, ratio)
            else:
                y = x.project(np.column_stack([np.zeros(size), np.eye(size)]))
                # E[x_c x_c'] = 0 between multiplicities.
                between = np.outer(mean, y.mean) * draws / (draws - 1)
                mean, cov = mean + y.mean, cov + y.cov - between - between.T
        if not sigma:
            xsec, err = r["integration_pb"]["xsecup"]
            cov = cov + draws * (scale * err / xsec) ** 2 * np.outer(mean, mean)
        return n.Moments(draws, mean, cov)

    def rates(self, *patterns: str) -> list[n.Moments]:
        """Per run, the sums of the rates whose labels match each pattern."""
        out = []
        for r in self.records:
            d = self.of(r)["rates"]
            x = unpack(d, n_draws(r))
            blocks = {}
            for c in r["before_shower"]["classes"]:
                rows = [[float(label.split(":")[1] == c and re.fullmatch(p, label) is not None)
                         for label in d["labels"]] for p in ("in:.*", *patterns)]
                blocks[c] = x.project(np.array(rows))
            out.append(self.normalised(r, blocks))
        return out

    def contributions(self, classes: list[int]) -> list[n.Moments]:
        return self.rates("acc:.*", *(f"acc:{c}:.*" for c in classes))

    def histogram(self, name: str) -> list[n.Moments]:
        return [self.normalised(r, {c: unpack(b, n_draws(r))
                                    for c, b in self.of(r)["histograms"][name]["classes"].items()})
                for r in self.records]


def compatible(records: list[dict], shower: str) -> None:
    """Raise unless the runs were showered alike and generated with one setup."""
    first = records[0]
    a = first["showers"][shower]["settings"]
    for r in records[1:]:
        b = r["showers"][shower]["settings"]
        differ = {k for k in a.keys() | b.keys() if not same_value(a.get(k), b.get(k))}
        if differ:
            raise ValueError(f"settings differ: {sorted(differ)}")
        if r["mode"] != first["mode"]:
            raise ValueError("mode differs")
        for key in ("jets", "seeds", "pythia"):
            if r["showers"][shower][key] != first["showers"][shower][key]:
                raise ValueError(f"{key} differs")
        if r["mode"] == "fxfx" and float(r["generator"]["run_card"]["ptj"]) != float(first["generator"]["run_card"]["ptj"]):
            raise ValueError("ptj differs")


def same_value(a: str | None, b: str | None) -> bool:
    if a is None or b is None:
        return False
    try:
        return math.isclose(float(a), float(b), rel_tol=2e-6)
    except ValueError:
        return a == b


def setup_of(record: dict, key: str):
    """What two runs of one bank must share under `key`. A run card's `nevents` is the
    size of that run's sample, not a setting: runs of different sizes are one bank."""
    value = record["generator"][key]
    if key == "run_card":
        return {k: v for k, v in value.items() if k != "nevents"}
    return value


def load_bank(path: Path, shower: str) -> Banked:
    """Every run of the bank that has this shower choice, in file order."""
    records = [json.loads(p.read_text()) for p in sorted(path.glob("s*.json"))]
    chosen = Banked([r for r in records if shower in r["showers"]], shower)
    for r in chosen.records:
        for key in ("run_card", "pdf_member_0_sha256", "program"):
            if setup_of(r, key) != setup_of(chosen.records[0], key):
                raise ValueError(f"{path}: the runs differ in {key}")
    seeds = [r["generator"]["seed"] for r in chosen.records]
    if len(set(seeds)) != len(seeds):
        raise ValueError(f"{path}: a seed is banked twice: {seeds}")
    return chosen


# ───────────────────────────────── the gate ──────────────────────────────────


def scalars(s: Banked) -> dict[str, tuple[list[float], list[float]]]:
    """Per run, the value and error (pb) of every number that is compared on its
    own; a fraction where the name says so."""
    out: dict = {"integrated": ([r["integration_pb"]["xsecup"][0] for r in s.records],
                                [s.integration_scale(r) * r["integration_pb"]["xsecup"][1] for r in s.records])}

    def add(name: str, ms: list[n.Moments]):
        out[name] = [float(x.mean[0]) for x in ms], [math.sqrt(x.cov[0, 0] / x.n) for x in ms]

    kinds = sorted({x.split(":")[2] for r in s.records for x in s.of(r)["rates"]["labels"]} - {"-"})
    for c in map(str, s.classes()):
        each = [r["integration_pb"].get("sigma", {}).get(c) for r in s.records]
        if all(each):
            out[f"integrated_{c}"] = ([v for v, _ in each],
                                      [s.integration_scale(r) * e for r, (_, e) in zip(s.records, each)])
    for k in kinds:
        add(k, s.rates(f"in:.*:{k}"))
    if s.classes():
        add("merged", s.rates("acc:.*"))
        for c in s.classes():
            add(f"merged_{c}", s.rates(f"acc:{c}:.*"))
    for k in range(3):
        add(f"jets_{k}", s.rates(f"acc:.*:{k}"))
    add("jets_3_or_more", s.rates(f"acc:.*:[3-{N_JETS - 1}]"))
    for c in integrated_classes(s):
        out[f"events_over_integrated_{c}"] = events_over_integrated(s, c)
    negative = []
    for r in s.records:
        rows = [v for c in r["before_shower"]["classes"].values() for t, v in c.items() if t in KINDS.values()]
        events = sum(v["events"] for v in rows)
        p = sum(v["negative"] for v in rows) / events
        known = r["before_shower"].get("draws")
        negative.append((p, known["negative_fraction_error"] if known else math.sqrt(p * (1 - p) / events)))
    out["negative_fraction"] = ([v for v, _ in negative], [e for _, e in negative])
    return out


#: Reported beside the gate, not part of it: how the weights are generated, not
#: what they predict.
NOT_GATED = {"negative_fraction"}


def is_gated(name: str, mode: str) -> bool:
    """Whether a scalar counts in the verdict. S and H do not in FxFx: aMC@NLO
    loses the weight above its unweighting bound, which moves weight from one
    type to the other within a multiplicity, and the normalisation to the
    multiplicity's integral cannot see that."""
    return not (name in NOT_GATED or name.startswith("events_over") or (mode == "fxfx" and name in KINDS.values()))


def integrated_classes(s: Banked) -> list[str]:
    """The multiplicities whose integrated cross section every run gives."""
    each = [set(r["integration_pb"].get("sigma", {})) for r in s.records]
    return sorted(set.intersection(*each))


def events_over_integrated(s: Banked, c: str) -> tuple[list[float], list[float]]:
    """Per run, the signed weight of the events of one multiplicity over its
    integrated cross section. It is 1 when the events are a fair sample of the
    integrand; the error is the events' alone."""
    values, errors = [], []
    for r in s.records:
        d = s.of(r)["rates"]
        x = unpack(d, n_draws(r)).project(
            np.array([[float(re.fullmatch(f"in:{c}:.*", label) is not None) for label in d["labels"]]]))
        sigma = r["integration_pb"]["sigma"][c][0]
        values.append(float(x.mean[0]) / sigma)
        errors.append(math.sqrt(x.cov[0, 0] / x.n) / sigma)
    return values, errors


def combine(values: list[float], errors: list[float]) -> dict:
    """Unweighted mean of independent runs. `error` is the runs' own, propagated;
    `spread_error` is the runs' scatter over sqrt(runs)."""
    k = len(values)
    mean = sum(values) / k
    out = {"mean": mean, "error": math.sqrt(sum(e * e for e in errors)) / k, "runs": k}
    if k > 1 and min(errors) > 0:
        out["spread_error"] = float(np.std(values, ddof=1)) / math.sqrt(k)
        out["chi2"] = sum(((v - mean) / e) ** 2 for v, e in zip(values, errors))
        out["dof"] = k - 1
        out["p_value"] = n.m.chi2_sf(out["chi2"], k - 1)
        out["max_abs_pull"] = max(abs(v - mean) / e for v, e in zip(values, errors)) / math.sqrt(1 - 1 / k)
    return out


def scatter_within(row: dict, groups: list[dict]) -> None:
    """Replace the test of a mean's runs against each other by the sum over the
    groups that share an integration, each group against its own mean."""
    for key in ("chi2", "dof", "p_value", "max_abs_pull"):
        row.pop(key, None)
    tested = [g for g in groups if "chi2" in g]
    if tested:
        row["chi2"], row["dof"] = sum(g["chi2"] for g in tested), sum(g["dof"] for g in tested)
        row["p_value"] = n.m.chi2_sf(row["chi2"], row["dof"])
        row["max_abs_pull"] = max(g["max_abs_pull"] for g in tested)


def larger_error(c: dict) -> float:
    """The larger of the runs' own error and their scatter: a generator's quoted
    integration error can understate the scatter of independent runs."""
    return max(c["error"], c.get("spread_error", 0.0))


def shape_spread(s: Banked, name: str, min_count: float) -> dict:
    """The runs' shapes against the unweighted mean of their integration: chi2 of `(runs - 1) x
    (bins - 1)` degrees of freedom under the mean of their covariances, which are
    without an integration the runs share, and what the combined shape resolves."""
    ms = s.histogram(name)
    each = [n.merge_signed_bins([x], [x], min_count) for x in ms]
    groups = min(each, key=len)
    g = n.grouping(groups, len(ms[0].mean))
    ms = [x.project(g) for x in ms]
    chi2, free = 0.0, 0
    for integration in s.integrations():
        shapes, covs = [], []
        for x in [x.project(g) for x in Banked(integration.records, s.shower, scatter=True).histogram(name)]:
            h, j = n.shape([x])
            shapes.append(h)
            covs.append(x.project(j).cov / x.n)
        centre = np.mean(shapes, axis=0)
        inverse = np.linalg.inv(np.mean(covs, axis=0)[:-1, :-1])
        chi2 += float(sum((h - centre)[:-1] @ inverse @ (h - centre)[:-1] for h in shapes))
        free += (len(groups) - 1) * (len(shapes) - 1)
    out = {"bins": n.m.group_edges(np.array(n.HISTOGRAMS[name][2], dtype=float), groups),
           "chi2": chi2, "dof": free}
    out["p_value"] = n.m.chi2_sf(chi2, out["dof"])
    combined, j = n.shape(ms)
    cov = n.mean_and_cov([x.project(j) for x in ms])[1]
    out["shape"] = [[number(v), number(math.sqrt(e))] for v, e in zip(combined, np.diag(cov))]
    out["relative_error"] = [number(math.sqrt(e) / v) for v, e in zip(combined, np.diag(cov))]
    out["tilt_seen_at_3_sigma"] = number(tilt(combined, 2 * cov))
    return out


def tilt(h: np.ndarray, cov: np.ndarray, sigmas: float = 3.0) -> float:
    """The smallest `e` for which a ratio of two shapes running linearly over the
    bins from `1 - e` to `1 + e` (renormalised) is `sigmas` standard deviations
    away along that direction, `cov` being the covariance of their difference."""
    x = np.linspace(-1.0, 1.0, len(h))
    d = (h * (x - h @ x))[:-1]
    return sigmas / math.sqrt(float(d @ np.linalg.solve(cov[:-1, :-1], d)))


def halves(s: Banked, min_count: float) -> dict | None:
    k = len(s.records)
    if k < 2:
        return None
    groups = s.integrations()
    if len(groups) > 1:
        # Integrations against each other, each side with its integrals' errors.
        first, second = (Banked([r for g in part for r in g.records], s.shower)
                         for part in (groups[:(len(groups) + 1) // 2], groups[(len(groups) + 1) // 2:]))
        return compare_samples(first, second, min_count)
    alone = Banked(s.records, s.shower, scatter=True)
    return compare_samples(alone.select(slice(0, (k + 1) // 2)), alone.select(slice((k + 1) // 2, k)), min_count)


def compare_samples(a: Banked, b: Banked, min_count: float) -> dict:
    """The shapes, and each scalar's difference in standard deviations; those the
    gate does not count are under `reported`. An event type one side does not mark
    is left out."""
    out = n.compare(a, b, min_count)
    sa, sb = scalars(a), scalars(b)
    out["cross_sections_pb"], out["reported"] = {}, {}
    for name in sa:
        if name in sb:
            ca, cb = combine(*sa[name]), combine(*sb[name])
            ea, eb = larger_error(ca), larger_error(cb)
            row = n.pull_of(ca["mean"], ea, cb["mean"], eb)
            row["own_errors"] = [ca["error"], cb["error"]]
            row["seen_at_3_sigma"] = 3 * math.hypot(ea, eb) / abs(ca["mean"]) if ca["mean"] else None
            out["cross_sections_pb" if is_gated(name, a.records[0]["mode"]) else "reported"][name] = row
    return out


def gate(a: Banked, b: Banked, min_count: float) -> dict:
    """The verdict on sample `b` against the bank `a`. It passes when

    * every scalar's |pull| is below 3 (`scalars` that are `is_gated`), each side
      being the unweighted mean of its runs with `larger_error`;
    * the shapes pass the two legs of `mlm_match.jet_rate_legs`, which count while
      the bank's own first half against its second passes them;
    * `b` resolves enough to fail: at least `MIN_RUNS` independent runs, and each
      scalar's own error (not the scatter, which few runs know badly) at most
      `MAX_ERROR_RATIO` times the bank's."""
    comparison = compare_samples(a, b, min_count)
    null = halves(a, min_count)
    verdict = n.decide(comparison, null)
    coarse = [k for k, v in comparison["cross_sections_pb"].items()
              if v["own_errors"][1] > MAX_ERROR_RATIO * v["own_errors"][0]]
    verdict["too_coarse"] = coarse
    verdict["runs"] = len(b.records)
    if coarse or len(b.records) < MIN_RUNS:
        verdict["status"] = "fail"
    return {"gate": verdict, "comparison": comparison, "null": null}


def null_report(s: Banked, min_count: float) -> dict:
    """The bank against itself: every run against the mean, and half against half."""
    table = {k: combine(v, e) for k, (v, e) in scalars(s).items()}
    groups = [scalars(Banked(g.records, s.shower, scatter=True)) for g in s.integrations()]
    for k, row in table.items():
        scatter_within(row, [combine(*g[k]) for g in groups])
    for k, row in table.items():
        # Against a sample with the bank's own errors.
        row["relative_seen_at_3_sigma"] = 3 * math.sqrt(2) * larger_error(row) / abs(row["mean"])
    return {"runs": [r["generator"]["seed"] for r in s.records], "scalars": table,
            "shapes": {k: shape_spread(s, k, min_count) for k in n.HISTOGRAMS}, "halves": halves(s, min_count)}


# ─────────────────────────────────── main ────────────────────────────────────


def print_null(r: dict) -> None:
    print(f"{len(r['runs'])} runs: {r['runs']}")
    print(f"{'quantity':>20} {'mean':>10} {'error':>9} {'spread':>9} {'chi2/dof':>10} {'p':>6} {'max|z|':>6} {'3 sigma':>8}")
    for k, v in r["scalars"].items():
        rest = (f"{v['spread_error']:9.3g} {v['chi2']:6.1f}/{v['dof']:<3d} {v['p_value']:6.3f} {v['max_abs_pull']:6.2f}"
                if "chi2" in v else " " * 34)
        print(f"{k:>20} {v['mean']:10.5g} {v['error']:9.3g} {rest} {100 * v['relative_seen_at_3_sigma']:7.2f}%")
    for k, v in r["shapes"].items():
        rel = [100 * x for x in v["relative_error"]]
        print(f"{k:>20} chi2 {v['chi2']:6.1f}/{v['dof']:<4d} p {v['p_value'] if v['p_value'] is not None else 1:.3f}, "
              f"bins {len(rel)}, errors {min(rel):.2f} to {max(rel):.2f}%, tilt {100 * v['tilt_seen_at_3_sigma']:.2f}%")
    if r["halves"]:
        n.print_comparison("first half against second", r["halves"])


def print_gate(title: str, report: dict, new: Banked, names: list[str] | None = None) -> int:
    n.print_comparison(title, report["comparison"])
    if all("draws" in r["before_shower"] for r in new.records):
        names = names or [f"s{r['generator']['seed']}" for r in new.records]
        n.print_draws([(name, r["before_shower"]["draws"]) for name, r in zip(names, new.records)])
    verdict = report["gate"]
    print(f"verdict: {verdict['status'].upper()} {verdict['distributions']}, failed pulls "
          f"{verdict['pulls_failed']}, too coarse {verdict['too_coarse']}, {verdict['runs']} runs")
    return 0 if verdict["status"] == "pass" else 1


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = ap.add_subparsers(dest="command", required=True)
    add, null, cmp_ = (sub.add_parser(x) for x in ("add", "null", "compare"))
    for p in (add, cmp_):
        p.add_argument("--pdf", type=Path, help="directory of the LHAPDF set the files were made with")
        p.add_argument("--jobs", type=int, default=os.cpu_count() or 1)
        p.add_argument("--work", type=Path, default=n.BUILD / "work")
    for p in (add, null, cmp_):
        p.add_argument("--shower", required=True, help="name of the shower choice")
    for p in (null, cmp_):
        p.add_argument("--bank", type=Path, required=True)
        p.add_argument("--min-count", type=float, default=50.0)
        p.add_argument("--out", type=Path)
    add.add_argument("--events", type=Path, help="the event file (default: events.lhe.gz of --run)")
    add.add_argument("--run", type=Path, help="aMC@NLO's Events/<tag> directory")
    add.add_argument("--seed", type=int, help="the generator's seed")
    add.add_argument("--program", help="the generator's name and version")
    add.add_argument("--grids", help="name of the integration, when several runs made events on one")
    add.add_argument("--reweight", type=Path, help="a factor for each event's weight (.npy), for this shower choice only")
    add.add_argument("--qcut", type=float)
    add.add_argument("--njetmax", type=int)
    add.add_argument("--qed", action="store_true")
    add.add_argument("--seeds", nargs="+", type=int, default=n.DEFAULT_SEEDS)
    add.add_argument("--out", type=Path, required=True)
    side = cmp_.add_mutually_exclusive_group(required=True)
    side.add_argument("--b", nargs="+", type=Path, help="event files, one per independent run")
    side.add_argument("--b-bank", type=Path, help="a second bank in place of event files")
    side.add_argument("--integration", help="no new files: the bank's runs on this integration against its others")
    args = ap.parse_args()

    if (args.command == "add" or getattr(args, "b", None)) and not args.pdf:
        ap.error("--pdf")
    if args.command == "add":
        if not args.events and not args.run:
            ap.error("--events or --run")
        record = summarise(args.events or args.run / "events.lhe.gz", args.shower, args.pdf, args.seeds, args.work,
                           args.jobs, args.run, args.qcut, args.njetmax, args.qed, args.seed,
                           args.program, args.grids, np.load(args.reweight) if args.reweight else None)
        if args.out.is_file():
            old = json.loads(args.out.read_text())
            if old["generator"]["events_sha256"] == record["generator"]["events_sha256"]:
                record["showers"] = {**old["showers"], **record["showers"]}
        dump(record, args.out)
        print(f"wrote {args.out} ({args.shower})")
        return 0

    bank = load_bank(args.bank, args.shower)
    if args.command == "null":
        report = null_report(bank, args.min_count)
        print_null(report)
        status = 0
    elif args.integration:
        sides = [Banked([r for r in bank.records if (r["generator"].get("grids") == args.integration) == new],
                        args.shower) for new in (False, True)]
        report = gate(*sides, args.min_count)
        status = print_gate(f"{args.integration} against the rest of the bank", report, sides[1])
    else:
        shower = bank.of(bank.records[0])
        settings = shower["settings"]
        qcut, njetmax = settings.get("JetMatching:qCut"), settings.get("JetMatching:nJetMax")
        if args.b_bank:
            new = load_bank(args.b_bank, args.shower)
        else:
            new = Banked([summarise(p, args.shower, args.pdf, shower["seeds"], args.work, args.jobs,
                                    qcut=float(qcut) if qcut else None, njetmax=int(njetmax) if njetmax else None,
                                    qed=settings["TimeShower:QEDshowerByL"] == "on") for p in args.b], args.shower)
        compatible([bank.records[0], *new.records], args.shower)
        report = gate(bank, new, args.min_count)
        status = print_gate("new files against the bank", report, new, [p.name for p in args.b or []])
    if args.out:
        dump(report, args.out)
    return status


if __name__ == "__main__":
    sys.exit(main())
