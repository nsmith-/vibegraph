"""The parts of the NLO shower comparison (nlo_shower.py) that need no Pythia:
the settings table against aMC@NLO's script, the event-file reader, the checks of
a run's record against its file, and the statistics on synthetic signed samples.

    pixi run -e pythia test-nlo-pythia
"""

from __future__ import annotations

import gzip
import math
import re
import sys
import tempfile
import unittest
from dataclasses import replace
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))

import nlo_masses as nm  # noqa: E402
import nlo_shower as n  # noqa: E402

MG = n.m.ROOT / "research/refs/mg5amcnlo"
SCRIPT = MG / "Template/NLO/MCatNLO/Scripts" / n.SCRIPT
MASSES = {"6:m0": "173.0", "23:m0": "91.188", "24:m0": "80.419", "25:m0": "125.0",
          "6:mWidth": "1.5", "23:mWidth": "2.44", "24:mWidth": "2.05", "25:mWidth": "0.0064"}


def table(mode="fxfx", **kw) -> dict[str, dict]:
    if mode == "fxfx":
        kw = {"ptj": 10.0, "qcut": 20.0, "njetmax": 1, **kw}
    return {r["key"]: r for r in n.settings_table(mode, Path("/x/SET"), MASSES, **kw)}


class Settings(unittest.TestCase):
    def test_the_departures_are_the_reference_setups_and_no_others(self):
        for mode in ("matched", "fxfx"):
            departures = {k for k, r in table(mode).items() if r["departure"]}
            self.assertEqual(departures, {
                "PDF:pSet", "HadronLevel:Hadronize", "TimeShower:QEDshowerByQ", "TimeShower:QEDshowerByL",
                "TimeShower:QEDshowerByGamma", "SpaceShower:QEDshowerByQ", "SpaceShower:QEDshowerByL"})
            for r in table(mode).values():
                self.assertEqual(r["value"] != r["amcatnlo"], bool(r["departure"]), r)

    def test_only_fxfx_attaches_the_matching(self):
        self.assertEqual(table("matched")["JetMatching:doFxFx"]["value"], "off")
        self.assertNotIn("JetMatching:merge", table("matched"))
        self.assertNotIn("Beams:setProductionScalesFromLHEF", table("matched"))
        t = table(qcut=25.0, njetmax=2)
        self.assertEqual([t["JetMatching:" + k]["value"] for k in ("doFxFx", "qCut", "qCutME", "nJetMax")],
                         ["on", "25.0", "10.0", "2"])
        self.assertEqual(t["JetMatching:qCut"]["amcatnlo"], "20.0")

    def test_the_negative_control_changes_one_line(self):
        a, b = table(), table(leg_scales=False)
        self.assertEqual({k for k in a if a[k]["value"] != b[k]["value"]}, {"Beams:setProductionScalesFromLHEF"})

    def test_the_qed_switch_restores_aMCatNLOs_five_lines(self):
        a, b = table(), table(qed=True)
        self.assertEqual({k for k in a if a[k]["value"] != b[k]["value"]}, {
            "TimeShower:QEDshowerByQ", "TimeShower:QEDshowerByL", "TimeShower:QEDshowerByGamma",
            "SpaceShower:QEDshowerByQ", "SpaceShower:QEDshowerByL"})
        self.assertEqual({k for k, r in b.items() if r["departure"]}, {"PDF:pSet", "HadronLevel:Hadronize"})

    def test_run_dependent_values_are_required(self):
        for kw in ({"njetmax": None}, {"qcut": None}, {"ptj": None}, {"qcut": 10.0}):
            with self.assertRaises(ValueError, msg=kw):
                table(**kw)
        with self.assertRaises(ValueError):
            n.settings_table("matched", Path("/x/SET"), {})

    @unittest.skipUnless(SCRIPT.is_file(), "needs the MadGraph submodule")
    def test_every_line_is_the_scripts_and_none_is_left_out(self):
        lines = SCRIPT.read_text().splitlines()
        setting = re.compile(r"^([\w,]+:[\w:]+)\s*=\s*(.*?)\s*(?:!.*)?$")
        rows = n.COMMON_SETTINGS + n.MATCHED_SETTINGS + n.FXFX_SETTINGS
        for s in rows:
            number = int(re.match(r"Script:(\d+)", s.source).group(1))
            match = setting.match(lines[number - 1])
            self.assertIsNotNone(match, s)
            self.assertEqual(match.group(1), s.key)
            if not match.group(2).startswith(("$", "LHAPDF")):
                self.assertEqual(match.group(2), s.amcatnlo, s)
            elif "QEDSHOWER" in match.group(2):
                self.assertEqual(s.amcatnlo, "on")
        # The other direction, from the first physics line to the end of the
        # matrix-element corrections: what the script can write is accounted for.
        written = {setting.match(line).group(1) for line in lines[375:682] if setting.match(line)}
        self.assertEqual(written - {s.key for s in rows}, set(n.NOT_WRITTEN))

    @unittest.skipUnless(SCRIPT.is_file(), "needs the MadGraph submodule")
    def test_the_card_defaults_behind_the_sources(self):
        card = (MG / "madgraph/various/shower_card.py").read_text()
        cited = {}
        for s in n.COMMON_SETTINGS:
            for name, value in re.findall(r"card (\w+) = ([TF]|-?\d+)", s.source):
                cited[name] = value
        self.assertGreaterEqual(len(cited), 9)
        for name, value in cited.items():
            default = re.search(rf"add_param\(['\"]{name}['\"],\s*([^,]+),", card).group(1).strip()
            self.assertEqual({"True": "T", "False": "F"}.get(default, str(default).rstrip(".")), value, name)


# ──────────────────────────────── the reader ─────────────────────────────────


def leg(pid: int, status: int) -> str:
    return f"  {pid} {status} 1 2 501 0 0.1E+01 0.2E+01 0.3E+01 0.4E+01 0.0E+00 0. 9."


def event(weight: str, scalup: str, legs, born=None, scales: dict[int, str] | None = None) -> str:
    tag = "<event>" if born is None else f"<event npLO=' -1 ' npNLO=' {born} '>"
    body = [tag, f" {len(legs)} 0 {weight} {scalup} 0.75E-02 0.13E+00", *(leg(*x) for x in legs),
            "#aMCatNLO 1  5  1  1  2 0.1D+01 0.0D+00   0  0  0"]
    if scales:
        body.append("<scales " + " ".join(f'pt_clust_{i}="{v}"' for i, v in scales.items()) + "></scales>")
    return "\n".join([*body, "  </event>"])


def lhe(events: list[str], ickkw=3, idwtup=-4, xsec="0.1E+02", err="0.1E+00") -> str:
    return "\n".join([
        '<LesHouchesEvents version="3.0">', "<header>", "<MGRunCard>", "<![CDATA[",
        f"  {ickkw} = ickkw", " 10.0 = ptj ! Min jet transverse momentum", " 4, 2, 1 = folding ! S events", " born = s_event_start",
        "]]>", "</MGRunCard>",
        "<slha>", "Block mass", " 6 1.73e+02", " 23 9.1188e+01", " 24 8.0419e+01", " 25 1.25e+02",
        "Block sminputs", " 6 1.0 # not a mass", "DECAY 6 1.5", "DECAY 23 2.44", "DECAY 24 2.05",
        "DECAY 25 6.4e-3", "</slha>", "</header>", "<init>",
        f" 2212 2212 0.65E+04 0.65E+04 -1 -1 260400 260400 {idwtup} 1", f" {xsec} {err} 0.2E+02 0", "</init>",
        *events, "</LesHouchesEvents>", ""])


BEAMS = [(2, -1), (21, -1)]
LEPTONS = [(23, 2), (11, 1), (-11, 1)]
#: The pattern of an H event of the one-jet sample: s~ weak, g matched.
H_WEAK = event("0.2E+02", "0.10246857E+03", [*BEAMS, *LEPTONS, (-3, 1), (21, 1)], 1,
               {4: "102.46857", 5: "102.46857", 6: "102.46757", 7: "102.46857"})
S_ZERO = event("-.2E+02", "0.50E+02", [*BEAMS, *LEPTONS], 0, {4: "50.00000", 5: "50.00000"})
S_ONE = event("0.3E+02", "0.25E+02", [*BEAMS, *LEPTONS, (2, 1)], 1, {4: "25.00000", 5: "25.00000", 6: "25.00000"})


class Reader(unittest.TestCase):
    def read(self, text: str, name="f.lhe") -> n.NloFile:
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / name
            path.write_bytes(gzip.compress(text.encode()) if name.endswith(".gz") else text.encode())
            return n.read_nlo(path)

    def test_weights_multiplicities_and_classes(self):
        for name in ("f.lhe", "f.lhe.gz"):
            f = self.read(lhe([H_WEAK, S_ZERO, S_ONE]), name)
            self.assertEqual(f.weights.tolist(), [20.0, -20.0, 30.0])
            self.assertEqual(f.npnlo.tolist(), [1, 0, 1])
            self.assertEqual(f.n_match.tolist(), [1, 0, 1])
            self.assertEqual(f.n_weak.tolist(), [1, 0, 0])
            self.assertEqual(f.kind.tolist(), [1, 1, 1])
            self.assertEqual((f.xsecup, f.xerrup, f.idwtup, f.sigma), (10.0, 0.1, -4, 10.0))
            self.assertEqual((f.run_card["ickkw"], f.run_card["ptj"]), ("3", "10.0"))
            self.assertEqual(f.run_card["folding"], "4,2,1")
            self.assertEqual(f.run_card["s_event_start"], "born")

    def test_records_with_the_same_momenta_are_one_draw(self):
        other = S_ONE.replace("0.1E+01", "0.10000001E+01")
        recoloured = S_ONE.replace(" 501 0 ", " 502 0 ")
        self.assertNotEqual(recoloured, S_ONE)
        f = self.read(lhe([S_ONE, S_ONE, other, H_WEAK, recoloured, other, other]))
        self.assertEqual(f.draw.tolist(), [0, 0, 1, 2, 0, 1, 1])
        d = f.draws()
        self.assertEqual([d[k] for k in ("records", "draws", "largest", "repeated_records", "split")], [7, 3, 3, 4, 2])
        x = np.array([[1.0, 10], [2, 20], [3, 30], [4, 40], [5, 50], [6, 60], [7, 70]])
        np.testing.assert_allclose(f.per_draw(x), np.array([[8.0, 80], [16, 160], [4, 40]]) * 3 / 7)
        with self.assertRaisesRegex(ValueError, "both signs"):
            self.read(lhe([S_ONE, S_ONE.replace("0.3E+02", "-.3E+02")]))

    def test_a_file_without_repeats_is_untouched(self):
        f = self.read(lhe([H_WEAK, S_ZERO, S_ONE]))
        x = np.random.default_rng(3).normal(size=(3, 4))
        self.assertTrue(np.array_equal(f.per_draw(x), x))
        self.assertEqual((f.draws()["draws"], f.draws()["split"]), (3, 0))

    def test_masses_come_from_the_mass_block_and_the_widths_from_decay(self):
        self.assertEqual(self.read(lhe([S_ZERO])).masses, {
            "6:m0": "173.0", "23:m0": "91.188", "24:m0": "80.419", "25:m0": "125.0",
            "6:mWidth": "1.5", "23:mWidth": "2.44", "24:mWidth": "2.05", "25:mWidth": "0.0064"})

    def test_a_leg_scale_is_compared_with_the_largest_of_the_scales(self):
        # Every quark weak: only the leptons' entries keep the maximum up.
        legs = [*BEAMS, *LEPTONS, (2, 1)]
        particles = [tuple(x) for x in legs]
        self.assertEqual(n.leg_classes(particles, 30.0, '<scales a_4="30.000" a_5="30.000" a_6="29.999">'), (0, 1))
        self.assertEqual(n.leg_classes(particles, 30.0, '<scales a_6="29.999">'), (1, 0))
        self.assertEqual(n.leg_classes(particles, 30.0, ""), (1, 0))
        # The smallest of several entries for one leg.
        self.assertEqual(n.leg_classes(particles, 30.0, '<scales a_4="30.0" a_6="30.0" b_6="12.0">'), (0, 1))
        # A top is neither.
        self.assertEqual(n.leg_classes([*BEAMS, (6, 1)], 30.0, ""), (0, 0))

    def refuse(self, pattern: str, *texts: str):
        with self.assertRaisesRegex(ValueError, pattern):
            n.check_inputs([self.read(t) for t in texts])

    def test_inputs_that_cannot_be_showered_alike_are_refused(self):
        good = lhe([H_WEAK, S_ZERO, S_ONE])
        plain = event("0.1E+02", "0.5E+02", [*BEAMS, *LEPTONS])
        self.assertEqual(n.check_inputs([self.read(good)]), "fxfx")
        self.assertEqual(n.check_inputs([self.read(lhe([plain], ickkw=0))]), "matched")
        self.assertEqual(n.check_inputs([self.read(good), self.read(good.replace("9.1188e+01", "91.18800001"))]),
                         "fxfx")
        self.refuse("ickkw", good, lhe([plain], ickkw=0))
        self.refuse("npNLO", lhe([plain]))
        self.refuse("unmerged", lhe([H_WEAK, S_ZERO, S_ONE], ickkw=0))
        self.refuse("IDWTUP", lhe([H_WEAK, S_ZERO, S_ONE], idwtup=3))
        self.refuse("average", lhe([H_WEAK, S_ZERO, S_ONE], xsec="0.3E+02"))
        self.refuse("ptj", good, good.replace("10.0 = ptj", "8.0 = ptj"))
        self.refuse("slha", good, good.replace("2.44", "2.4401"))


class RunRecord(unittest.TestCase):
    """What check_run refuses in a Pythia run's record."""

    def setUp(self):
        self.file = n.NloFile(Path("f"), "", {}, {}, 1.0, 0.0, -4, np.array([2.0, -2.0, 2.0]),
                              np.array([1, 0, 1]), np.array([1, 0, 1]), np.array([1, 0, 0]))
        d = np.full((3, len(n.COLUMNS)), -1.0)
        for name, values in {"weight": [2, -2, 2], "npNLO": [1, 0, 1], "n_match": [1, 0, 1], "n_weak": [1, 0, 0],
                             "n_heavy": 0, "proc_veto": 0, "veto_stage": [1, 0, 0], "veto_code": [2, 0, 0],
                             "accepted": [0, 1, 1]}.items():
            d[:, n.COL[name]] = values
        self.data = d

    def check(self, d, leg_scales=True):
        return n.check_run(self.file, {"tag": "t", "seed": 1, "data": d, "messages": [], "summary": {
            "records": ["3 failed_next 1"], "settings": ["x"]}}, leg_scales, "fxfx")

    def changed(self, column, row, value):
        d = self.data.copy()
        d[row, n.COL[column]] = value
        return d

    def test_a_faithful_record_and_its_reasons(self):
        out = self.check(self.data)
        self.assertEqual((out["vetoed"], out["lost_to_errors"]), (1, 0))
        self.assertEqual(out["by_npNLO"], {"0": {"events": 1, "accepted": 1},
                                           "1": {"events": 2, "accepted": 1, "matched: more jets": 1}})
        self.assertEqual(out["classes"]["events_that_differ"], 0)

    def test_misaligned_or_lost_events_are_refused(self):
        for d in (self.changed("weight", 1, 2.0), self.changed("npNLO", 0, 0), self.changed("accepted", 1, 0),
                  self.data[:2]):
            with self.assertRaises(RuntimeError):
                self.check(d)

    def test_class_counts_are_enforced_only_with_leg_scales(self):
        d = self.changed("n_weak", 0, 0)
        d[0, n.COL["n_match"]] = 2
        with self.assertRaises(RuntimeError):
            self.check(d)
        self.assertEqual(self.check(d, leg_scales=False)["classes"]["events_that_differ"], 1)


# ───────────────────────────────── statistics ────────────────────────────────


def toy_file(rng, n_events: int, negative: float, shift: float = 0.0, seeds: int = 2, accept: float = 0.7,
             c: float = 5.0, slope: float = 20.0, norm: float = 0.0):
    """A signed unit-weight sample. Each event has a hard scale the seeds share
    and a smearing they do not, as showers of one event do; negative events sit
    at larger scales. Returns the file and its runs' records."""
    sign = np.where(rng.random(n_events) < negative, -1.0, 1.0)
    scale = 1.0 + (norm * rng.normal() if norm else 0.0)
    w = c * scale * sign
    hard = rng.exponential(slope * (1 + shift), n_events) * np.where(sign < 0, 1.5, 1.0)
    npnlo = rng.integers(0, 2, n_events)
    runs = []
    for _ in range(seeds):
        d = np.full((n_events, len(n.COLUMNS)), -1.0)
        d[:, n.COL["accepted"]] = rng.random(n_events) < accept
        pt = hard * np.exp(rng.normal(0, 0.2, n_events))
        d[:, n.COL["ptll"]] = d[:, n.COL["d01"]] = d[:, n.COL["ptj1"]] = pt
        d[:, n.COL["yll"]] = rng.normal(0, 2, n_events)
        d[:, n.COL["njet"]] = (pt > 20) + (pt > 60)
        d[:, n.COL["d12"]] = pt / 2
        d[:, n.COL["d23"]] = pt / 4
        runs.append(d)
    f = n.NloFile(Path("toy"), "", {}, {}, float(w.mean()), abs(norm * float(w.mean())), -4, w, npnlo,
                  np.zeros(n_events, int), np.zeros(n_events, int))
    return f, runs


def written_as(f: n.NloFile, runs: list[np.ndarray], copies: np.ndarray) -> tuple[n.NloFile, list[np.ndarray]]:
    """The file with event `i` written `copies[i]` times, all showered alike."""
    at = np.repeat(np.arange(f.n_events), copies)
    return replace(f, draw=at, **{k: getattr(f, k)[at] for k in ("weights", "npnlo", "n_match", "n_weak", "kind")
                                  if getattr(f, k) is not None}), [d[at] for d in runs]


def toy_sample(rng, files: int, n_events: int, negative: float, **kw) -> n.Sample:
    made = [toy_file(rng, n_events, negative, **kw) for _ in range(files)]
    return n.Sample([f for f, _ in made], [r for _, r in made])


class SignedStatistics(unittest.TestCase):
    def test_the_error_of_a_signed_sum_is_the_binomial_one(self):
        # 1000 events of +-5 pb, 200 negative, all accepted: 3 pb with
        # 5 * 2 sqrt(f (1 - f) / (N - 1)). Counting |w| would give zero error.
        w = np.array([5.0] * 800 + [-5.0] * 200)
        mu, cov = n.mean_and_cov([w[:, None]])
        self.assertAlmostEqual(mu[0], 3.0)
        self.assertAlmostEqual(math.sqrt(cov[0, 0]), 10 * math.sqrt(0.16 / 999), places=12)

    def test_the_quoted_integration_error_is_common_to_a_file(self):
        w = np.full((100, 1), 5.0)
        self.assertAlmostEqual(n.mean_and_cov([w], [0.01])[1][0, 0], 0.05 ** 2)
        self.assertAlmostEqual(n.mean_and_cov([w, w], [0.01, 0.01])[1][0, 0], 0.05 ** 2 / 2)

    def test_the_accepted_cross_section_is_over_showered_events(self):
        d = np.zeros((4, len(n.COLUMNS)))
        d[:, n.COL["accepted"]] = [1, 0, 1, 1]
        e = d.copy()
        e[1, n.COL["accepted"]] = 1
        x = n.accepted_weight(np.array([2.0, 2.0, -2.0, 2.0]), [d, e])
        self.assertEqual(x.tolist(), [2.0, 1.0, -2.0, 2.0])
        self.assertAlmostEqual(x.mean(), 0.75)

    def test_the_bins_sum_to_the_accepted_weight(self):
        f, runs = toy_file(np.random.default_rng(1), 500, 0.2)
        for name in n.HISTOGRAMS:
            np.testing.assert_allclose(n.binned_weight(f.weights, runs, name).sum(1),
                                       n.accepted_weight(f.weights, runs))

    def test_bins_are_merged_on_effective_entries_with_signs(self):
        # 100 entries of which 40 negative are (60 - 40)^2 / 100 = 4 effective ones.
        x = np.zeros((300, 3))
        x[:100, 0] = [1.0] * 60 + [-1.0] * 40
        x[100:200, 1] = 1.0
        x[200:300, 2] = 1.0
        self.assertAlmostEqual(n.effective_entries([x[:, 0]]), 4.0)
        self.assertEqual(n.merge_signed_bins([x], [x], 50), [[0, 1], [2]])
        self.assertEqual(n.merge_signed_bins([x], [x], 4), [[0], [1], [2]])
        # A bin of negative content is never one of its own.
        self.assertEqual(n.merge_signed_bins([-x[:, :1]], [-x[:, :1]], 1), [[0]])

    def test_pulls_and_chi2_are_calibrated_on_signed_samples(self):
        # 400 pairs of samples from one distribution. The mean of chi2 / dof and
        # the width of the pull are 1 within four standard errors.
        rng = np.random.default_rng(20270102)
        pulls, chi2, dof, p = [], [], [], []
        for _ in range(400):
            a, b = (toy_sample(rng, 2, 1000, 0.2, norm=0.02) for _ in range(2))
            xa, xb = a.contributions([]), b.contributions([])
            (ma, ca), (mb, cb) = (n.mean_and_cov(x, s.norm_errors()) for x, s in ((xa, a), (xb, b)))
            pulls.append(n.pull_of(ma[0], math.sqrt(ca[0, 0]), mb[0], math.sqrt(cb[0, 0]))["pull"])
            h = n.compare_histogram(a.histogram("ptll"), b.histogram("ptll"), n.HISTOGRAMS["ptll"][2], 50)
            chi2.append(h["chi2"])
            dof.append(h["dof"])
            p.append(h["p_value"])
        self.assertGreater(min(dof), 5)
        self.assertAlmostEqual(np.std(pulls), 1.0, delta=4 / math.sqrt(800))
        self.assertAlmostEqual(np.mean(pulls), 0.0, delta=4 / math.sqrt(400))
        self.assertAlmostEqual(np.mean(chi2) / np.mean(dof), 1.0, delta=4 * math.sqrt(2 / np.mean(dof) / 400))
        self.assertAlmostEqual(np.mean(np.array(p) < 0.1), 0.1, delta=4 * math.sqrt(0.09 / 400))

    def test_copies_are_the_event_written_once_with_their_number_as_weight(self):
        rng = np.random.default_rng(20270118)
        f, runs = toy_file(rng, 2000, 0.2, norm=0.01)
        copies = np.ones(2000, int)
        copies[[5, 700, 701]] = 90, 7, 12
        g, repeated = written_as(f, runs, copies)
        once = replace(f, weights=f.weights * copies * 2000 / copies.sum())
        a, b = n.Sample([once], [runs]), n.Sample([g], [repeated])
        for xa, xb in ((a.contributions([0, 1]), b.contributions([0, 1])),
                       *((a.histogram(k), b.histogram(k)) for k in n.HISTOGRAMS)):
            (ma, ca), (mb, cb) = n.mean_and_cov(xa), n.mean_and_cov(xb)
            np.testing.assert_allclose(mb, ma, rtol=1e-12, atol=1e-12)
            np.testing.assert_allclose(cb, ca, rtol=1e-12, atol=1e-12)
            np.testing.assert_allclose(mb[0], xb[0].sum(0)[0] / len(copies))
        np.testing.assert_allclose(b.contributions([])[0].mean(), n.accepted_weight(g.weights, repeated).mean())
        da, db = n.describe(a), n.describe(b)
        for k, row in da["cross_sections_pb"].items():
            for name, v in row.items():
                np.testing.assert_allclose(db["cross_sections_pb"][k][name], v, rtol=1e-12)
        self.assertEqual(db["files"][0]["draws"]["largest"], 90)

    def test_copies_with_different_showers_are_one_draw_at_every_seed(self):
        # Three records of one draw and one of another, two seeds. The veto and the
        # jets differ between the records and the seeds.
        f = n.NloFile(Path("f"), "", {}, {}, 1.0, 0.0, -4, np.full(4, 2.0), np.zeros(4, int), np.zeros(4, int),
                      np.zeros(4, int), draw=np.array([0, 0, 0, 1]))
        runs = []
        for accepted, njet in (([1, 0, 1, 1], [0, 0, 1, 0]), ([1, 1, 0, 0], [1, 0, 0, 2])):
            d = np.zeros((4, len(n.COLUMNS)))
            d[:, n.COL["accepted"]], d[:, n.COL["njet"]] = accepted, njet
            runs.append(d)
        s = n.Sample([f], [runs])
        # Accepted weight by record: 2, 1, 1, 1; times draws / records = 1/2.
        np.testing.assert_allclose(s.contributions([])[0][:, 0], [2.0, 0.5])
        np.testing.assert_allclose(s.histogram("njet")[0][:, :2], [[1.0, 1.0], [0.5, 0.0]])
        one, two = (s.select(seeds=slice(i, i + 1)) for i in (0, 1))
        paired = n.compare(one, two, 0, paired=True)["cross_sections_pb"]["total"]
        # Seed by seed the draws hold 2, 1 and 2, 0: differences 0 and -1.
        self.assertAlmostEqual(paired["pull"], -0.5 / math.sqrt(0.5 / 2))

    def test_shapes_with_repeated_events_are_calibrated_over_the_draws(self):
        # One draw in fifty is written thirty times. Taken one by one, the records
        # understate the spread of chi2; over the draws it is 1 within four
        # standard errors.
        rng = np.random.default_rng(20270119)
        edges, chi2, dof, naive, naive_dof = [10, 25], [], [], [], []
        for _ in range(300):
            a, b = (written_as(*toy_file(rng, 4000, 0.1), np.where(rng.random(4000) < 0.02, 30, 1)) for _ in range(2))
            x, y = ([f.per_draw(n.binned_weight(f.weights, r, "njet")[:, :3])] for f, r in (a, b))
            h = n.compare_histogram(x, y, edges, 20)
            chi2.append(h["chi2"])
            dof.append(h["dof"])
            x, y = ([n.binned_weight(f.weights, r, "njet")[:, :3]] for f, r in (a, b))
            h = n.compare_histogram(x, y, edges, 20)
            naive.append(h["chi2"])
            naive_dof.append(h["dof"])
        self.assertAlmostEqual(np.sum(chi2) / np.sum(dof), 1.0, delta=4 * math.sqrt(2 / np.sum(dof)) + 0.05)
        self.assertGreater(np.sum(naive) / np.sum(naive_dof), 3)

    def test_the_chi2_does_not_depend_on_the_bin_left_out(self):
        # Reversing the bins leaves out the other end. Only the full covariance,
        # which knows that the bins sum to one, gives the same number.
        rng = np.random.default_rng(20270105)
        a, b = ([rng.choice([1.0, -1.0], 3000, p=[0.9, 0.1])[:, None]
                 * np.eye(3)[rng.choice(3, 3000, p=p)]] for p in ([0.6, 0.3, 0.1], [0.56, 0.32, 0.12]))
        forward = n.compare_histogram(a, b, [1, 2], 50)
        back = n.compare_histogram([x[:, ::-1] for x in a], [x[:, ::-1] for x in b], [1, 2], 50)
        self.assertEqual(forward["dof"], 2)
        self.assertGreater(forward["chi2"], 1.0)
        self.assertAlmostEqual(forward["chi2"] / back["chi2"], 1.0, places=9)

    def test_the_paired_null_is_calibrated_and_sees_only_the_shower(self):
        rng = np.random.default_rng(20270103)
        chi2, dof, pulls, unpaired = [], [], [], []
        for _ in range(200):
            s = toy_sample(rng, 1, 2000, 0.2)
            x, y = s.select(seeds=slice(0, 1)), s.select(seeds=slice(1, None))
            edges = n.HISTOGRAMS["ptll"][2]
            h = n.compare_histogram(x.histogram("ptll"), y.histogram("ptll"), edges, 50, paired=True)
            chi2.append(h["chi2"])
            dof.append(h["dof"])
            unpaired.append(n.compare_histogram(x.histogram("ptll"), y.histogram("ptll"), edges, 50)["chi2"])
            pulls.append(n.compare(x, y, 50, paired=True)["cross_sections_pb"]["total"]["pull"])
        self.assertAlmostEqual(np.mean(chi2) / np.mean(dof), 1.0, delta=4 * math.sqrt(2 / np.mean(dof) / 200))
        self.assertAlmostEqual(np.std(pulls), 1.0, delta=4 / math.sqrt(400))
        self.assertLess(np.mean(unpaired) / np.mean(dof), 0.9)


class Comparison(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        rng = np.random.default_rng(20270104)
        cls.a = toy_sample(rng, 4, 4000, 0.15)
        cls.same = toy_sample(rng, 4, 4000, 0.15)
        cls.harder = toy_sample(rng, 4, 4000, 0.15, shift=0.25)
        cls.less = toy_sample(rng, 4, 4000, 0.15, accept=0.6)
        cls.unsigned = toy_sample(rng, 4, 4000, 0.0)

    def gate(self, b, null=True):
        null = n.nulls(self.a, 50)["files"] if null else None
        return n.decide(n.compare(self.a, b, 50), null)

    def test_the_same_distribution_passes(self):
        g = self.gate(self.same)
        self.assertEqual((g["status"], g["distributions"]), ("pass", {"mode": "gate", "verdict": "pass"}))
        self.assertEqual(set(g["pulls"]), {"total", "0", "1"})

    def test_a_shape_fails_the_distributions_and_an_acceptance_the_pulls(self):
        shape = self.gate(self.harder)
        self.assertEqual((shape["status"], shape["distributions"]["verdict"], shape["pulls_failed"]),
                         ("fail", "fail", []))
        rate = self.gate(self.less)
        self.assertEqual(rate["status"], "fail")
        self.assertIn("total", rate["pulls_failed"])
        self.assertEqual(rate["distributions"]["verdict"], "pass")

    def test_lost_signs_fail(self):
        self.assertIn("total", self.gate(self.unsigned)["pulls_failed"])

    def test_without_a_passing_null_the_distributions_are_information(self):
        g = self.gate(self.harder, null=False)
        self.assertEqual((g["status"], g["distributions"]["mode"]), ("pass", "info"))
        broken = n.Sample(self.a.files[:2] + self.harder.files[:2], self.a.runs[:2] + self.harder.runs[:2])
        g = n.decide(n.compare(broken, self.same, 50), n.nulls(broken, 50)["files"])
        self.assertEqual(g["distributions"]["verdict"], "null failed")

    def test_nothing_accepted_or_nothing_binned_does_not_pass(self):
        c = n.compare(self.a, self.same, 50)
        missing = {**c, "cross_sections_pb": {"total": n.pull_of(0.0, 0.0, 0.0, 0.0)}}
        self.assertEqual(n.decide(missing, c)["pulls_failed"], ["total"])
        self.assertEqual(n.decide({**c, "legs": None}, c)["status"], "fail")

    def test_the_description_reads_before_and_after_the_veto(self):
        d = n.describe(self.a)
        s = d["cross_sections_pb"]["total"]
        self.assertAlmostEqual(s["accepted"][0] / s["in_file"][0], s["accepted_over_in_file"][0])
        self.assertAlmostEqual(s["accepted_over_in_file"][0], 0.7, delta=0.03)
        self.assertAlmostEqual(d["negative_weights"]["fraction"], 0.15, delta=0.012)
        parts = d["cross_sections_pb"]
        self.assertAlmostEqual(parts["0"]["accepted"][0] + parts["1"]["accepted"][0], s["accepted"][0])
        self.assertGreater(d["jet_fractions"][">=1"][0], d["jet_fractions"][">=2"][0])


DATA = Path(__file__).resolve().parent / "data"


class VibegraphFiles(unittest.TestCase):
    """The reader on files vibegraph's event writer made: the committed samples of
    `vibegraph-lib/tests/matched_events.rs`, which also checks that they are what
    it writes now. Their cross sections mean nothing; their form is what a
    comparison needs of a real sample."""

    def test_an_unmerged_sample_is_taken_as_matched(self):
        f = n.read_nlo(DATA / "standin-matched.lhe")
        self.assertEqual(n.check_inputs([f]), "matched")
        self.assertEqual(f.idwtup, -4)
        self.assertGreaterEqual(f.n_events, 60)
        self.assertTrue((f.npnlo == -1).all())
        self.assertGreater((f.weights < 0).sum(), 0)
        self.assertEqual(len(np.unique(abs(f.weights))), 1)
        self.assertGreater(f.xerrup, 0)

    def test_a_merged_sample_is_taken_as_fxfx_with_every_parton_classified(self):
        f = n.read_nlo(DATA / "standin-fxfx.lhe")
        self.assertEqual(n.check_inputs([f]), "fxfx")
        self.assertEqual(float(f.run_card["ptj"]), 10.0)
        self.assertEqual(set(f.npnlo), {0, 1})
        lines = re.search(r"<init>\n(.*?)<", (DATA / "standin-fxfx.lhe").read_text(), re.S)[1].splitlines()
        self.assertEqual([line.split()[3] for line in lines[1:]], ["0", "1"])
        self.assertAlmostEqual(sum(float(line.split()[0]) for line in lines[1:]), f.xsecup, places=6)
        partons = f.n_match + f.n_weak
        # An S event has its Born multiplicity in partons, an H event one more.
        self.assertEqual(set(partons - f.npnlo), {0, 1})
        self.assertGreater(f.n_weak.sum(), 0)
        n.settings_table("fxfx", Path("/x/SET"), f.masses, 10.0, 20.0, 1)

    def test_the_command_writes_a_matched_sample_with_a_jet(self):
        """Sixty events of `integrate --matched pythia8 --virtual loops` and `generate` for
        `p p > e+ e- j`, with made-up densities. Nothing checks that they are what the
        command writes now."""
        f = n.read_nlo(DATA / "matched-one-jet.lhe")
        self.assertEqual(n.check_inputs([f]), "matched")
        self.assertEqual(f.idwtup, -4)
        self.assertGreaterEqual(f.n_events, 60)
        self.assertGreater((f.weights < 0).sum(), 0)
        self.assertEqual(len(np.unique(abs(f.weights))), 1)

    def test_the_command_writes_a_merged_sample(self):
        """Eighty events of the same two commands for `p p > e+ e-` with no jet and one,
        merged (`ickkw = 3`, `ptj = 20`), with made-up densities. Nothing checks that they
        are what the commands write now."""
        f = n.read_nlo(DATA / "fxfx-zero-one-jet.lhe")
        self.assertEqual(n.check_inputs([f]), "fxfx")
        self.assertEqual(float(f.run_card["ptj"]), 20.0)
        self.assertEqual([process[0] for process in f.processes], [0, 1])
        self.assertEqual(set(f.npnlo), {0, 1})
        partons = f.n_match + f.n_weak
        self.assertEqual(set(partons - f.npnlo), {0, 1})
        self.assertGreater((f.weights < 0).sum(), 0)
        n.settings_table("fxfx", Path("/x/SET"), f.masses, 20.0, 40.0, 1)

    def test_the_masses_and_widths_are_those_of_an_amcatnlo_file(self):
        """The parameter card of the Standard Model as both generators have it."""
        ours = n.read_nlo(DATA / "standin-matched.lhe").masses
        theirs = {"6:m0": "1.730000e+02", "23:m0": "9.118800e+01", "24:m0": "8.041900e+01",
                  "25:m0": "1.250000e+02", "6:mWidth": "1.491500e+00", "23:mWidth": "2.441404e+00",
                  "24:mWidth": "2.047600e+00", "25:mWidth": "6.382339e-03"}
        self.assertTrue(n.same_masses(ours, theirs), ours)


class MassVariants(unittest.TestCase):
    """`nlo_masses` changes the shells and nothing else that it says it keeps."""

    SHELLS = {1: 0.33, 4: 1.5, 11: 0.000511, 21: 0.0}

    def event(self, jet: int | None) -> list[dict]:
        """`u ubar` or `g c` to a pair of electrons on a resonance, with a charm."""
        def leg(pid, status, mothers, p, mass):
            return {"pid": pid, "status": status, "mothers": mothers, "head": [], "tail": [],
                    "p": np.array(p, dtype=float), "mass": mass}

        def shell(x, y, z, mass):
            return [math.sqrt(x * x + y * y + z * z + mass * mass), x, y, z]

        a, b = shell(20.0, 35.0, 60.0, 0.000511), shell(-25.0, -30.0, 10.0, 0.000511)
        if jet is None:
            b = shell(-20.0, -35.0, 10.0, 0.000511)
        z = np.array(a) + np.array(b)
        out = [leg(21 if jet else 2, -1, (0, 0), [0, 0, 0, 1], 0), leg(jet or -2, -1, (0, 0), [0, 0, 0, -1], 0),
               leg(23, 2, (1, 2), z, math.sqrt(z[0] ** 2 - z[1:] @ z[1:])),
               leg(11, 1, (3, 3), a, 0.000511), leg(-11, 1, (3, 3), b, 0.000511)]
        if jet:
            out.append(leg(jet, 1, (1, 2), shell(*(-z[1:3]), -40.0, 1.5), 1.5))
        nm.set_beams(out, (self.SHELLS.get(abs(out[0]["pid"]), 0.33), self.SHELLS.get(abs(out[1]["pid"]), 0.33)))
        return out

    def check(self, legs):
        square = {id(leg): leg["p"][0] ** 2 - leg["p"][1:] @ leg["p"][1:] for leg in legs}
        for leg in legs:
            self.assertAlmostEqual(square[id(leg)], leg["mass"] ** 2, delta=1e-9 * leg["p"][0] ** 2)
        total = sum(leg["p"] for leg in legs if leg["status"] == -1)
        final = sum(leg["p"] for leg in legs if leg["status"] == 1)
        np.testing.assert_allclose(total, final, atol=1e-9)
        pair = legs[3]["p"] + legs[4]["p"]
        np.testing.assert_allclose(pair, legs[2]["p"], atol=1e-9)

    def test_massless_keeps_the_outgoing_three_momenta(self):
        for jet in (None, 4):
            legs = self.event(jet)
            made = nm.massless(legs)
            self.check(made)
            for before, after in zip(legs, made):
                if after["status"] == 1:
                    np.testing.assert_array_equal(before["p"][1:], after["p"][1:])
                if after["status"] != 2:
                    self.assertEqual(after["mass"], 0.0)

    def test_reshuffled_is_on_the_shells_at_the_same_energy_and_pair_mass(self):
        for jet in (None, 4):
            start = nm.massless(self.event(jet))
            made = nm.reshuffled(start, self.SHELLS)
            self.check(made)
            for leg in made:
                if leg["status"] == 1:
                    self.assertEqual(leg["mass"], self.SHELLS[abs(leg["pid"])])
            self.assertAlmostEqual(made[2]["mass"], start[2]["mass"], places=9)
            for legs in (start, made):
                self.assertAlmostEqual(sum(leg["p"][0] for leg in legs if leg["status"] == 1),
                                       sum(leg["p"][0] for leg in start if leg["status"] == 1), places=8)

    def test_a_grid_file_names_itself(self):
        rows = {r["key"]: r for r in n.settings_table("matched", Path("/x/SET_0000.dat"), MASSES)}
        self.assertEqual(rows["PDF:pSet"]["value"], "LHAGrid1:/x/SET_0000.dat")
        self.assertEqual(rows["PDF:pSet"]["amcatnlo"], "LHAPDF6:SET")


if __name__ == "__main__":
    unittest.main()
