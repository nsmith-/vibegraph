"""The banked summaries of showered NLO samples (nlo_bank.py) on synthetic
signed samples and on the committed runs; no Pythia run.

    pixi run -e pythia test-nlo-pythia
"""

from __future__ import annotations

import contextlib
import io
import json
import math
import sys
import tempfile
import unittest
from dataclasses import replace
from pathlib import Path
from unittest import mock

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))

import nlo_bank as k  # noqa: E402
import nlo_shower as n  # noqa: E402
import test_nlo_shower as t  # noqa: E402

BANK = n.m.ROOT / "validation/nlo/fxfx/bank"


def toy_record(f: n.NloFile, data: list[np.ndarray], seed: int = 0, **settings) -> dict:
    """A run's summary of a toy sample, through the functions a real one takes."""
    if f.kind is None:
        f.kind = np.where(np.arange(f.n_events) % 3 == 0, 2, 1)
    summary = {"version": ["8.3120e+00"], "jets": ["toy"]}
    runs = [{"seed": i, "summary": summary, "data": d} for i, d in enumerate(data)]
    checks = [{"by_npNLO": n.veto_reasons(d, f.npnlo), "lost_to_errors": 0, "messages": []} for d in data]
    rows = [{"key": key, "value": v, "amcatnlo": v, "departure": None} for key, v in {"a": "1.0", **settings}.items()]
    record = {"format": k.FORMAT, "mode": "fxfx", "generator": {"seed": seed, "run_card": {"ptj": "10.0"}},
              "integration_pb": k.integration(f), "before_shower": k.before_shower(f),
              "showers": {"x": k.shower_summary(f, runs, checks, rows)}}
    return json.loads(json.dumps(record))


def toy_bank(rng, files: int, n_events: int, negative: float = 0.1, norm: float = 0.003, by_class: bool = True,
             **kw) -> tuple[k.Banked, n.Sample]:
    """Runs whose integration knows the sign fraction, with up to four jets.
    `by_class`: the two multiplicities' cross sections are known apart, to twice
    the relative error of the total."""
    made = [t.toy_file(rng, n_events, negative, norm=norm, **kw) for _ in range(files)]
    for f, runs in made:
        f.xsecup, f.xerrup = abs(f.weights[0]) * (1 - 2 * negative), norm * abs(f.weights[0])
        if by_class:
            half = kw.get("c", 5.0) * (1 - 2 * negative) / 2
            f.processes = [(c, half * (1 + 2 * norm * rng.normal()), half * 2 * norm) for c in (1, 0)]
        for d in runs:
            d[:, n.COL["njet"]] = np.digitize(d[:, n.COL["ptj1"]], [20, 40, 60, 80])
    sample = n.Sample([f for f, _ in made], [r for _, r in made])
    return k.Banked([toy_record(f, r, i) for i, (f, r) in enumerate(made)], "x"), sample


class Summary(unittest.TestCase):
    def test_a_summary_compares_as_its_event_files_do(self):
        # Both sides from the files against both from the written digits: the same
        # cross sections, errors, bins and chi2. A covariance stored wrongly
        # (order, triangle, normalisation) moves every chi2.
        rng = np.random.default_rng(20270111)
        (ba, sa), (bb, sb) = (toy_bank(rng, 2, 3000, norm=0.001, by_class=False) for _ in range(2))
        direct, banked = n.compare(sa, sb, 50), n.compare(ba, bb, 50)
        for key, row in direct["cross_sections_pb"].items():
            np.testing.assert_allclose(banked["cross_sections_pb"][key]["a"] + banked["cross_sections_pb"][key]["b"],
                                       row["a"] + row["b"], rtol=1e-6)
        for name, h in direct["histograms"].items():
            self.assertEqual(banked["histograms"][name]["bins"], h["bins"])
            self.assertGreater(h["dof"], 0)
            self.assertAlmostEqual(banked["histograms"][name]["chi2"], h["chi2"], delta=1e-4 * (1 + h["chi2"]))

    def test_the_rates_split_the_cross_section_by_type_and_jets(self):
        rng = np.random.default_rng(20270112)
        f, runs = t.toy_file(rng, 2000, 0.2, norm=1e-9)
        for d in runs:
            d[:, n.COL["njet"]] = np.digitize(d[:, n.COL["ptj1"]], [20, 40, 60, 80])
        bank = k.Banked([toy_record(f, runs)], "x")
        x = n.accepted_weight(f.weights, runs)
        jets = n.binned_weight(f.weights, runs, "njet")
        value = {name: v[0] for name, (v, _) in k.scalars(bank).items()}
        error = {name: e[0] for name, (_, e) in k.scalars(bank).items()}
        self.assertAlmostEqual(value["merged"], x.mean(), places=6)
        self.assertAlmostEqual(value["merged_1"], (x * (f.npnlo == 1)).mean(), places=6)
        self.assertAlmostEqual(value["H"], (f.weights * (f.kind == 2)).mean(), places=6)
        self.assertAlmostEqual(value["S"] + value["H"], f.sigma, places=6)
        self.assertGreater(jets[:, 4].mean(), 0)
        for name, group in {"0": [0], "1": [1], "2": [2], "3_or_more": [3, 4]}.items():
            x = jets[:, group].sum(1)
            self.assertAlmostEqual(value[f"jets_{name}"], x.mean(), places=6)
            self.assertAlmostEqual(error[f"jets_{name}"], x.std(ddof=1) / math.sqrt(2000), places=6)
        self.assertAlmostEqual(value["negative_fraction"], (f.weights < 0).mean())

    def test_a_banked_file_with_copies_is_that_of_the_events_written_once(self):
        # Of each multiplicity known apart or not: the two normalisations.
        for by_class in (True, False):
            rng = np.random.default_rng(20270118)
            f, runs = t.toy_file(rng, 2000, 0.2, norm=0.003)
            f.kind = np.where(np.arange(2000) % 3 == 0, 2, 1)
            if by_class:
                f.processes = [(c, 2.0, 0.01) for c in (0, 1)]
            copies = np.ones(2000, int)
            copies[[5, 700, 701]] = 90, 7, 12
            g, repeated = t.written_as(f, runs, copies)
            once = replace(f, weights=f.weights * copies * 2000 / copies.sum())
            a, b = (k.Banked([toy_record(*x)], "x") for x in ((once, runs), (g, repeated)))
            # The bank rounds to nine digits. The negative fraction counts records.
            for name, (v, e) in k.scalars(a).items():
                if name != "negative_fraction":
                    np.testing.assert_allclose(k.scalars(b)[name], (v, e), rtol=1e-6, err_msg=name)
            for name in n.HISTOGRAMS:
                x, y = a.histogram(name)[0], b.histogram(name)[0]
                np.testing.assert_allclose(y.cov / y.n, x.cov / x.n, rtol=1e-5, atol=1e-10)
            d = b.records[0]["before_shower"]
            self.assertEqual((d["events"], d["draws"]["draws"], d["draws"]["largest"]), (2106, 2000, 90))

    def test_copies_count_once_through_both_ways_to_compare_banked_runs(self):
        # Runs with copies, and the same events written once, as a second bank and
        # as a second integration of one bank: the same report from the command.
        rng = np.random.default_rng(20270121)
        reference, _ = toy_bank(rng, 5, 3000)
        sides: dict[str, list[dict]] = {"copies": [], "once": []}
        for i in range(5):
            f, runs = t.toy_file(rng, 3000, 0.1, norm=0.003)
            f.kind = np.where(np.arange(3000) % 3 == 0, 2, 1)
            f.processes = [(c, 2.0, 0.01) for c in (0, 1)]
            copies = np.ones(3000, int)
            copies[i] = 80 + i
            once = replace(f, weights=f.weights * copies * 3000 / copies.sum())
            sides["copies"].append(toy_record(*t.written_as(f, runs, copies), 10 + i))
            sides["once"].append(toy_record(once, runs, 10 + i))

        def write(path: Path, records: list[dict], grids: str):
            for r in records:
                r["generator"].update(pdf_member_0_sha256="0", program="toy", grids=grids)
                k.dump(r, path / f"s{grids}{r['generator']['seed']}.json")

        def report(*arguments) -> tuple[dict, str]:
            printed, out = io.StringIO(), d / "out.json"
            with mock.patch.object(sys, "argv", ["nlo_bank.py", "compare", "--shower", "x", "--out", str(out),
                                                 *map(str, arguments)]), contextlib.redirect_stdout(printed):
                k.main()
            return json.loads(out.read_text()), printed.getvalue()

        made: dict[str, list[dict]] = {}
        with tempfile.TemporaryDirectory() as tmp:
            d = Path(tmp)
            write(d / "a", reference.records, "one")
            for name, records in sides.items():
                write(d / name, records, "two")
                write(d / f"both-{name}", reference.records, "one")
                write(d / f"both-{name}", records, "two")
                made[name] = []
                for arguments in (("--bank", d / "a", "--b-bank", d / name),
                                  ("--bank", d / f"both-{name}", "--integration", "two")):
                    out, printed = report(*arguments)
                    made[name].append(out)
                    self.assertIn("s14 3083 / 3000 / 84" if name == "copies" else "s14 3000 / 3000 / 1", printed)
        for x, y in zip(made["copies"], made["once"]):
            self.assertEqual(x["gate"]["status"], y["gate"]["status"])
            for name, row in x["comparison"]["cross_sections_pb"].items():
                np.testing.assert_allclose(row["b"], y["comparison"]["cross_sections_pb"][name]["b"], rtol=1e-6)
            for name, h in x["comparison"]["histograms"].items():
                self.assertEqual(h["bins"], y["comparison"]["histograms"][name]["bins"])
                np.testing.assert_allclose(h["shape_b"], y["comparison"]["histograms"][name]["shape_b"], rtol=1e-5)
                self.assertAlmostEqual(h["chi2"], y["comparison"]["histograms"][name]["chi2"], delta=1e-3)

    def test_a_summary_that_does_not_count_draws_has_one_per_event(self):
        bank, _ = toy_bank(np.random.default_rng(20270120), 2, 2000)
        old = json.loads(json.dumps(bank.records))
        for r in old:
            del r["before_shower"]["draws"]
        old = k.Banked(old, "x")
        for name, v in k.scalars(bank).items():
            np.testing.assert_allclose(k.scalars(old)[name], v, rtol=1e-8)
        self.assertEqual(k.null_report(old, 50)["halves"]["histograms"], k.null_report(bank, 50)["halves"]["histograms"])

    def test_runs_that_differ_in_setup_are_refused(self):
        rng = np.random.default_rng(20270113)
        f, runs = t.toy_file(rng, 300, 0.1, norm=0.003)
        good = toy_record(f, runs)
        for change in (lambda r: r["showers"]["x"]["settings"].update(a="2.0"),
                       lambda r: r["showers"]["x"]["settings"].pop("a"),
                       lambda r: r["showers"]["x"].update(seeds=[7]),
                       lambda r: r["generator"]["run_card"].update(ptj="8.0"),
                       lambda r: r["showers"]["x"]["histograms"]["njet"].update(edges=[1, 2, 3, 4]),
                       lambda r: r["integration_pb"]["xsecup"].__setitem__(1, 0.0),
                       lambda r: r.update(format=0)):
            bad = json.loads(json.dumps(good))
            change(bad)
            with self.assertRaises(ValueError):
                k.Banked([good, bad], "x")
        same = json.loads(json.dumps(good))
        same["showers"]["x"]["settings"]["a"] = "1.00000001"
        k.Banked([good, same], "x")

    def test_a_bank_holds_one_generator_setup_and_each_seed_once(self):
        rng = np.random.default_rng(20270114)
        f, runs = t.toy_file(rng, 300, 0.1, norm=0.003)

        def bank(*changes: dict) -> k.Banked:
            with tempfile.TemporaryDirectory() as d:
                for i, change in enumerate(changes):
                    r = toy_record(f, runs, change.get("seed", i))
                    r["generator"].update(pdf_member_0_sha256="0", program="toy")
                    r["generator"]["run_card"]["folding"] = change.get("folding", "4,4,1")
                    r["generator"]["run_card"]["nevents"] = change.get("nevents", "300")
                    (Path(d) / f"s{i}.json").write_text(json.dumps(r))
                return k.load_bank(Path(d), "x")

        self.assertEqual(len(bank({}, {}).records), 2)
        # The size of a run's sample is not a setting.
        self.assertEqual(len(bank({}, {"nevents": "600"}).records), 2)
        with self.assertRaisesRegex(ValueError, "run_card"):
            bank({}, {"folding": "2,2,1"})
        with self.assertRaisesRegex(ValueError, "twice"):
            bank({}, {"seed": 0})

    def test_a_multiplicity_is_normalised_to_its_integral(self):
        # A generator that loses half of the negative one-jet events: the sum of
        # the weights moves, the normalised cross sections do not, and the ratio of
        # events to integral says so.
        rng = np.random.default_rng(20270116)
        f, runs = t.toy_file(rng, 40000, 0.2, norm=0.003)
        one = np.flatnonzero(f.npnlo == 1)
        lost = one[(f.weights[one] < 0) & (rng.random(len(one)) < 0.5)]
        # Each is replaced by another event of its multiplicity, as the generator
        # goes on until it has the number it was asked for.
        pick = np.arange(f.n_events)
        pick[lost] = rng.choice(np.setdiff1d(one, lost), len(lost))
        f.weights, f.npnlo, runs = f.weights[pick], f.npnlo[pick], [d[pick] for d in runs]
        f.processes = [(1, 1.5, 0.003), (0, 1.5, 0.003)]
        bank = k.Banked([toy_record(f, runs)], "x")
        value = {name: (v[0], e[0]) for name, (v, e) in k.scalars(bank).items()}
        for name, truth in {"merged": 0.7 * 3.0, "merged_1": 0.7 * 1.5, "H": 1.0, "S": 2.0}.items():
            self.assertLess(abs(value[name][0] - truth), 4 * value[name][1], name)
        self.assertGreater((value["events_over_integrated_1"][0] - 1) / value["events_over_integrated_1"][1], 3)
        self.assertLess(abs(value["events_over_integrated_0"][0] - 1) / value["events_over_integrated_0"][1], 4)

    def test_a_restored_weight_removes_the_shift_within_a_multiplicity(self):
        # Half of the one-jet events with a hard jet stand for three events each. The
        # file's own rates know nothing of it, whatever they are normalised to; with
        # the factors they are those of the sample that holds such events thrice.
        rng = np.random.default_rng(20270119)
        f, runs = t.toy_file(rng, 40000, 0.1, norm=0.003)
        for d in runs:
            d[:, n.COL["njet"]] = np.digitize(d[:, n.COL["ptj1"]], [20, 40, 60, 80])
        hard = (f.npnlo == 1) & (runs[0][:, n.COL["njet"]] >= 2)
        factor = np.where(hard & (rng.random(f.n_events) < 0.5), 3.0, 1.0)
        f.processes = [(1, 1.5, 0.003), (0, 1.5, 0.003)]
        pick = np.repeat(np.arange(f.n_events), factor.astype(int))
        g, _ = t.toy_file(rng, len(pick), 0.1, norm=0.003)
        g.weights, g.npnlo, g.processes = f.weights[pick], f.npnlo[pick], f.processes
        value = []
        for sample, data in ((f, runs), (k.reweighted(f, factor), runs), (g, [d[pick] for d in runs])):
            v = k.scalars(k.Banked([toy_record(sample, data)], "x"))
            value.append([v[name][0][0] for name in ("merged_1", "jets_0", "jets_2")])
        np.testing.assert_allclose(value[1], value[2], rtol=1e-6)
        self.assertGreater(abs(value[0][2] / value[2][2] - 1), 0.05)
        with self.assertRaises(ValueError):
            k.reweighted(f, factor[1:])

    def test_the_integration_by_multiplicity_needs_a_line_for_each(self):
        f, _ = t.toy_file(np.random.default_rng(20270117), 50, 0.1)
        for processes, sigma in (([(1, 2.0, 0.1), (0, 3.0, 0.2)], {"0": [3.0, 0.2], "1": [2.0, 0.1]}),
                                 ([(1, 5.0, 0.1)], None), ([(1, 2.0, 0.1), (1, 1.0, 0.1), (0, 2.0, 0.1)], None),
                                 ([(1, 2.0, 0.1), (2, 3.0, 0.2)], None)):
            f.processes = processes
            self.assertEqual(k.integration(f).get("sigma"), sigma)
        f.npnlo = np.full(50, -1)
        self.assertEqual(k.integration(f)["sigma"], {"all": [f.xsecup, f.xerrup]})


class Verdict(unittest.TestCase):
    def test_the_spread_of_runs_is_calibrated(self):
        # Runs of one distribution: chi2/dof of a scalar and of a shape average to
        # one over 60 banks of five, within four standard errors.
        rng = np.random.default_rng(20270114)
        scalar, shape, dof = [], [], 0
        for _ in range(60):
            bank, _ = toy_bank(rng, 5, 1500, norm=0.02)
            scalar += [k.combine(*k.scalars(bank)[name])["chi2"] / 4 for name in ("merged_0", "merged_1")]
            s = k.shape_spread(bank, "ptll", 50)
            self.assertEqual(s["dof"], 4 * (len(s["bins"]) - 1))
            shape.append(s["chi2"] / s["dof"])
            dof += s["dof"]
        self.assertAlmostEqual(np.mean(scalar), 1.0, delta=4 * math.sqrt(2 / 480))
        self.assertAlmostEqual(np.mean(shape), 1.0, delta=4 * math.sqrt(2 / dof))

    def test_runs_on_one_integration_share_its_error(self):
        # Five runs normalised to one integral 5 % off. Their scatter is the
        # events' alone and calibrated; the error of their mean is the events' over
        # sqrt(5) and the whole of the integral's, where independent runs have that
        # over sqrt(5) too.
        rng = np.random.default_rng(20270118)
        chi2, dof = 0.0, 0
        for _ in range(30):
            bank, _ = toy_bank(rng, 5, 1500, norm=0.025)
            sigma = bank.records[0]["integration_pb"]
            apart = {name: k.combine(*v)["error"] for name, v in k.scalars(bank).items()}
            for r in bank.records:
                r["integration_pb"] = sigma
                r["generator"]["grids"] = "one"
            shared, scatter = k.null_report(bank, 50), k.Banked(bank.records, "x", scatter=True)
            for c in ("0", "1"):
                row = shared["scalars"][f"merged_{c}"]
                value, error = sigma["sigma"][c]
                events = k.combine(*k.scalars(scatter)[f"merged_{c}"])["error"]
                self.assertAlmostEqual(row["error"], math.hypot(events, row["mean"] * error / value), delta=0.01 * row["error"])
                self.assertGreater(row["error"], 1.5 * apart[f"merged_{c}"])
                self.assertAlmostEqual(shared["scalars"][f"integrated_{c}"]["error"], error)
                self.assertNotIn("chi2", shared["scalars"][f"integrated_{c}"])
                chi2, dof = chi2 + row["chi2"], dof + row["dof"]
        self.assertAlmostEqual(chi2 / dof, 1.0, delta=4 * math.sqrt(2 / dof))

    def test_two_integrations_are_independent_and_tested_against_each_other(self):
        # Two integrations of five event runs each, 2.5 % errors. The mean's error is
        # the two integrals' over sqrt(2) with the events'; the runs' chi2 does not
        # see that the integrals differ; the comparison of the two does, calibrated.
        rng = np.random.default_rng(20270120)
        chi2, dof, pulls = 0.0, 0, []
        for _ in range(40):
            records = []
            for name in "ab":
                bank, _ = toy_bank(rng, 5, 1500, norm=0.025)
                for i, r in enumerate(bank.records):
                    r["integration_pb"] = bank.records[0]["integration_pb"]
                    r["generator"].update(grids=name, seed=name + str(i))
                records += bank.records
            bank = k.Banked(records, "x")
            report = k.null_report(bank, 50)
            for c in ("0", "1"):
                row = report["scalars"][f"merged_{c}"]
                each = [g.records[0]["integration_pb"]["sigma"][c] for g in bank.integrations()]
                events = k.combine(*k.scalars(k.Banked(records, "x", scatter=True))[f"merged_{c}"])["error"]
                quoted = row["mean"] * math.hypot(*(e / v for v, e in each)) / 2
                self.assertAlmostEqual(row["error"], math.hypot(events, quoted), delta=0.05 * row["error"])
                self.assertEqual(row["dof"], 8)
                chi2, dof = chi2 + row["chi2"], dof + row["dof"]
                pulls.append(report["halves"]["cross_sections_pb"][f"merged_{c}"]["pull"])
        self.assertAlmostEqual(chi2 / dof, 1.0, delta=4 * math.sqrt(2 / dof))
        self.assertAlmostEqual(np.mean(np.square(pulls)), 1.0, delta=4 * math.sqrt(2 / len(pulls)))

    def test_the_scatter_of_runs_replaces_a_smaller_quoted_error(self):
        c = k.combine([1.0, 3.0], [0.1, 0.1])
        self.assertAlmostEqual(c["error"], 0.1 / math.sqrt(2))
        self.assertAlmostEqual(k.larger_error(c), 1.0)
        self.assertAlmostEqual(k.larger_error(k.combine([1.0, 1.1], [1.0, 1.0])), 1 / math.sqrt(2))

    def test_a_tilt_of_the_quoted_size_is_three_standard_deviations(self):
        h = np.array([0.3, 0.4, 0.2, 0.1])
        # The covariance of a difference of two multinomial shapes.
        cov = 2 * (np.diag(h) - np.outer(h, h)) / 1e4
        e = k.tilt(h, cov)
        tilted = h * (1 + e * np.linspace(-1, 1, 4))
        d = (tilted / tilted.sum() - h)[:-1]
        self.assertAlmostEqual(math.sqrt(d @ np.linalg.solve(cov[:-1, :-1], d)), 3.0, delta=0.1)

    def test_the_gate_passes_the_same_and_fails_a_shape_a_rate_and_a_coarse_sample(self):
        rng = np.random.default_rng(20270115)
        bank, _ = toy_bank(rng, 5, 5000)
        same, _ = toy_bank(rng, 5, 5000)
        self.assertEqual(k.gate(bank, same, 50)["gate"]["status"], "pass")
        shifted, _ = toy_bank(rng, 5, 5000, shift=0.2)
        out = k.gate(bank, shifted, 50)
        self.assertEqual((out["gate"]["status"], out["gate"]["distributions"]["verdict"]), ("fail", "fail"))
        fewer, _ = toy_bank(rng, 5, 5000, accept=0.6)
        self.assertIn("merged", k.gate(bank, fewer, 50)["gate"]["pulls_failed"])
        few = k.Banked(same.records[:4], "x")
        self.assertEqual(k.gate(bank, few, 50)["gate"]["status"], "fail")
        small, _ = toy_bank(rng, 5, 1500)
        out = k.gate(bank, small, 50)["gate"]
        self.assertEqual((out["status"], out["pulls_failed"]), ("fail", []))
        self.assertIn("merged", out["too_coarse"])

    def test_s_and_h_count_in_the_matched_mode_and_are_only_reported_in_fxfx(self):
        # Weight moved from S to H within each multiplicity, H by five standard
        # deviations: nothing else changes.
        bank, _ = toy_bank(np.random.default_rng(20270117), 5, 5000)
        x = k.combine(*k.scalars(bank)["H"])
        move = 5 * math.sqrt(2) * k.larger_error(x) / x["mean"]
        records = json.loads(json.dumps(bank.records))
        for r in records:
            d = r["showers"]["x"]["rates"]
            at = {label: i for i, label in enumerate(d["labels"])}
            for c in "01":
                moved = move * d["mean"][at[f"in:{c}:H"]]
                d["mean"][at[f"in:{c}:H"]] += moved
                d["mean"][at[f"in:{c}:S"]] -= moved
        for mode, status, where in (("fxfx", "pass", "reported"), ("matched", "fail", "cross_sections_pb")):
            a, b = (k.Banked([{**r, "mode": mode} for r in rs], "x") for rs in (bank.records, records))
            out = k.gate(a, b, 50)
            self.assertEqual(out["gate"]["status"], status)
            self.assertAlmostEqual(out["comparison"][where]["H"]["pull"], 5, delta=0.3)
            self.assertLessEqual(set(out["gate"]["pulls_failed"]), {"S", "H"})
            self.assertEqual("H" in out["gate"]["pulls_failed"], mode == "matched")
            others = [v["pull"] for name, v in out["comparison"]["cross_sections_pb"].items() if name not in "SH"]
            self.assertLess(max(map(abs, others)), 1e-6)
            printed = io.StringIO()
            with contextlib.redirect_stdout(printed):
                n.print_comparison("toy", out["comparison"])
            self.assertEqual("not gated, H:" in printed.getvalue(), mode == "fxfx")


class Committed(unittest.TestCase):
    def test_the_committed_runs_are_whole_and_consistent(self):
        # Each run against itself: the jet multiplicity is stored twice, as a
        # histogram and within the rates, and the events' mean weight must agree
        # with the integrated cross section.
        paths = sorted(BANK.glob("*/s*.json"))
        self.assertTrue(paths)
        for path in paths:
            r = json.loads(path.read_text())
            self.assertEqual(path.stem, f"s{r['generator']['seed']}")
            for name in r["showers"]:
                bank = k.Banked([r], name)
                np.testing.assert_allclose([x.mean[0] for j in range(k.N_JETS) for x in bank.rates(f"acc:.*:{j}")],
                                           bank.histogram("njet")[0].mean, atol=1e-5)
                sigma = r["integration_pb"]["sigma"]
                self.assertAlmostEqual(sum(v for v, _ in sigma.values()), r["integration_pb"]["xsecup"][0], delta=1e-3)
                for c in sigma:
                    # The unweighting loses weight of both signs, a tenth of all of it
                    # with two jets, so a file's own sum may be off by a few per cent.
                    (ratio,), (error,) = k.events_over_integrated(bank, c)
                    self.assertLess(abs(ratio - 1), 0.05 + 3 * error, (path.name, name, c))
        for directory in {p.parent for p in paths}:
            for name in json.loads(min(directory.glob("s*.json")).read_text())["showers"]:
                bank = k.load_bank(directory, name)
                if not name.endswith("_restored"):
                    continue
                # With the lost weight put back the events add up to the integral.
                for c, (value, integral) in bank.records[0]["integration_pb"]["sigma"].items():
                    ratio = k.combine(*k.events_over_integrated(bank, c))
                    self.assertLess(abs(ratio["mean"] - 1), 3.5 * math.hypot(ratio["error"], integral / value), (name, c))


if __name__ == "__main__":
    unittest.main()
