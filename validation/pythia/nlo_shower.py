"""Shower NLO event files (S and H events, signed weights) through one Pythia 8
configuration and compare what comes out of two generators' files.

Side A and side B are each one or more event files of the same process and cards
(typically aMC@NLO's and vibegraph's). Every file is showered once per Pythia
seed, with the same seeds on every file, by `nlo_shower.cc` (built here against
the environment's Pythia), which records per Les Houches event its weight, its
`npNLO`, the partons per class as the FxFx matching assigns them, the veto and
its reason, and the observables of the showered event. With one side only, the
sample is showered and described, and its nulls are taken.

The files' run card says which of the two configurations applies: `ickkw = 0`
(matched, no merging, nothing vetoed) or `ickkw = 3` (FxFx).

The settings are the ones aMC@NLO's own shower script writes for Pythia 8, with
the reference setup's choices on top; `settings_table` lists every line with its
source and every departure from aMC@NLO's default shower card with its reason.

What is compared (pb; each event counts with its signed XWGTUP):

* the cross section, `sum of w over the accepted events / events showered`, in
  total and, with FxFx, per `npNLO`;
* the normalised distributions of the accepted events: the lepton pair's pT and
  rapidity, the leading jet's pT, the jet multiplicity (anti-kT, R = 0.4), and
  the kT jet rates log10 d01, d12, d23.

The tolerance, fixed here and not read off a result. The comparison passes when

* every gated pull (the total, and each `npNLO` with FxFx) is below 3 in
  magnitude; a missing one fails;
* the distributions pass the two legs of the matched leading-order comparison
  (`mlm_match.jet_rate_legs`), each at a false-fail rate of 0.5 % after its
  look-elsewhere factor: smallest chi2 p-value times the number of histograms,
  and largest per-bin |pull| against z* at the total number of bins. They count
  only while side A's own files, first half against second, pass the same legs;
  otherwise the distributions are information.

The process exits nonzero when the comparison fails.

Statistics. The generator's draw is the independent unit. It is one Les Houches
event, unless the generator writes an event above its unweighting bound as
several records: `draw_numbers` finds those, and their contributions are added
before any error is taken. An event's outcome is first averaged over the Pythia
seeds, and a cross section's error is the spread of the
signed per-event contributions over the events, which counts the fluctuation of
the signs as well as the veto's. The integration error the file quotes (XERRUP)
is common to all its events and is added to every cross section's error; it
cancels in the shapes. Histogram bins of one event sample are correlated through
the normalisation and through the seed average, so the chi2 uses the full
covariance with one bin left out. Bins are merged from the left until each holds
`--min-count` effective entries, (sum w)^2 / sum w^2, on both sides.

Two nulls come with every run: `files` (side A's files split in two: the scatter
of the event sample) and `seeds` (the same files under the first half of the
Pythia seeds against the second, event by event: the scatter of the shower
alone).

Usage:
    pixi run -e pythia python validation/pythia/nlo_shower.py --a F.lhe.gz ... \\
        [--b G.lhe ...] --pdf validation/pdf/SET [--qcut 20 --njetmax 1] \\
        [--seeds S ...] [--no-leg-scales] --out result.json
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

import mlm_match as m  # noqa: E402

SOURCE = Path(__file__).resolve().with_name("nlo_shower.cc")
BUILD = m.ROOT / "target" / "nlo-pythia"
DEFAULT_SEEDS = list(range(20270101, 20270105))

#: aMC@NLO's shower script, Template/NLO/MCatNLO/Scripts/, and its card's
#: defaults, madgraph/various/shower_card.py; MadGraph 3.7.1 at b7687064.
SCRIPT = "MCatNLO_MadFKS_PYTHIA8.Script"

# ──────────────────────────────── the settings ───────────────────────────────


@dataclass(frozen=True)
class Setting:
    key: str
    #: What aMC@NLO's script writes at the shower card's defaults; None for a
    #: value of the run, which `settings_table` fills in.
    amcatnlo: str | None
    source: str
    #: The value used here instead, and why.
    ours: str | None = None
    why: str = ""


_QED = "no QED radiation in the comparison (card default qed_shower = T)"

COMMON_SETTINGS = [
    Setting("Check:epTolErr", "0.001", "Script:376"),
    Setting("Beams:frameType", "4", "Script:389"),
    Setting("PDF:pSet", None, "Script:481, card pdfcode = 1: LHAPDF6:<the run's set>"),
    Setting("PartonLevel:MPI", "off", "Script:507, card ue_enabled = F"),
    Setting("HadronLevel:Hadronize", "on", "Script:524, card hadronize = T", "off",
            "the comparison is at parton level"),
    Setting("TimeShower:pTmaxMatch", "1", "Script:546"),
    Setting("TimeShower:pTmaxFudge", "1.", "Script:547"),
    Setting("TimeShower:alphaSvalue", "0.118", "Script:548"),
    Setting("TimeShower:alphaSorder", "1", "Script:549"),
    Setting("TimeShower:alphaEMorder", "0", "Script:550"),
    Setting("TimeShower:dampenBeamRecoil", "off", "Script:551"),
    Setting("TimeShower:globalRecoil", "on", "Script:552"),
    Setting("TimeShower:nMaxGlobalRecoil", "1", "Script:553"),
    Setting("TimeShower:globalRecoilMode", "2", "Script:554"),
    Setting("TimeShower:nMaxGlobalBranch", "1", "Script:555"),
    Setting("TimeShower:nPartonsInBorn", "-1", "Script:556"),
    Setting("TimeShower:limitPTmaxGlobal", "on", "Script:557"),
    Setting("TimeShower:QEDshowerByQ", "on", "Script:558, card qed_shower = T", "off", _QED),
    Setting("TimeShower:QEDshowerByL", "on", "Script:559, card qed_shower = T", "off", _QED),
    Setting("TimeShower:QEDshowerByGamma", "on", "Script:560, card qed_shower = T", "off", _QED),
    Setting("TimeShower:alphaSuseCMW", "false", "Script:561"),
    Setting("TimeShower:weightGluonToQuark", "1", "Script:562"),
    Setting("SpaceShower:pTmaxMatch", "1", "Script:575"),
    Setting("SpaceShower:pTmaxFudge", "1.", "Script:576"),
    Setting("SpaceShower:alphaSvalue", "0.118", "Script:577"),
    Setting("SpaceShower:alphaSorder", "1", "Script:578"),
    Setting("SpaceShower:alphaEMorder", "0", "Script:579"),
    Setting("SpaceShower:QEDshowerByQ", "on", "Script:580, card qed_shower = T", "off", _QED),
    Setting("SpaceShower:QEDshowerByL", "on", "Script:581, card qed_shower = T", "off", _QED),
    Setting("SpaceShower:rapidityorder", "off", "Script:582"),
    Setting("SpaceShower:alphaSuseCMW", "false", "Script:583"),
    Setting("BeamRemnants:primordialKT", "off", "Script:586, card primordialkt = F"),
    Setting("1:m0", "0.33", "Script:590, MCmasses_PYTHIA8.inc"),
    Setting("2:m0", "0.33", "Script:591, MCmasses_PYTHIA8.inc"),
    Setting("3:m0", "0.50", "Script:592, MCmasses_PYTHIA8.inc"),
    Setting("4:m0", "1.50", "Script:593, MCmasses_PYTHIA8.inc"),
    Setting("5:m0", "4.80", "Script:594, MCmasses_PYTHIA8.inc, card b_mass = -1"),
    Setting("6:m0", None, "Script:595, the run's parameter card"),
    Setting("11:m0", "0.510998928e-3", "Script:596, MCmasses_PYTHIA8.inc"),
    Setting("13:m0", "0.1056583715", "Script:597, MCmasses_PYTHIA8.inc"),
    Setting("15:m0", "1.77682", "Script:598, MCmasses_PYTHIA8.inc"),
    Setting("23:m0", None, "Script:599, the run's parameter card"),
    Setting("24:m0", None, "Script:600, the run's parameter card"),
    Setting("25:m0", None, "Script:601, the run's parameter card"),
    Setting("6:mWidth", None, "Script:602, the run's parameter card"),
    Setting("23:mWidth", None, "Script:603, the run's parameter card"),
    Setting("24:mWidth", None, "Script:604, the run's parameter card"),
    Setting("25:mWidth", None, "Script:605, the run's parameter card"),
    Setting("SpaceShower:MEcorrections", "off", "Script:647, card space_shower_me_corrections = F"),
    Setting("TimeShower:MEcorrections", "on", "Script:654, card time_shower_me_corrections = T"),
    Setting("TimeShower:MEextended", "off", "Script:669, card time_shower_me_extended = F"),
    Setting("TimeShower:MEafterFirst", "off", "Script:680, card time_shower_me_after_first = F"),
]

MATCHED_SETTINGS = [
    Setting("JetMatching:doFxFx", "off", "Script:613"),
]

FXFX_SETTINGS = [
    Setting("JetMatching:doFxFx", "on", "Script:622"),
    Setting("JetMatching:merge", "on", "Script:623"),
    Setting("JetMatching:qCut", None, "Script:624, card Qcut; -1 is 2 ptj"),
    Setting("JetMatching:qCutME", None, "Script:625, the run card's ptj"),
    Setting("JetMatching:coneRadius", "1.0", "Script:626"),
    Setting("JetMatching:etaJetMax", "1000.0", "Script:627"),
    Setting("JetMatching:nJetMax", None, "Script:628, card njmax; -1 is one too high"),
    Setting("JetMatching:scheme", "1", "Script:629"),
    Setting("JetMatching:setMad", "off", "Script:630"),
    Setting("Beams:setProductionScalesFromLHEF", "on", "Script:631"),
]

#: What the script can write between its first physics line and the end of the
#: matrix-element corrections and this driver does not, with the reason.
NOT_WRITTEN = {
    "Beams:LHEF": "written per file by mlm_match.run_one",
    "Check:event": "ultraperipheral beams only",
    "BeamRemnants:unresolvedHadron": "ultraperipheral beams only",
    "PartonLevel:Remnants": "ultraperipheral beams only",
    "PartonLevel:ISR": "ultraperipheral beams only",
    "PDF:useLHAPDF": "Pythia 8.1 only",
    "PDF:LHAPDFset": "Pythia 8.1 only",
    "PDF:extrapolateLHAPDF": "Pythia 8.1 only",
    "PDF:extrapolate": "LHAPDF5 only",
}


def settings_table(mode: str, pdf: Path, masses: dict[str, str], ptj: float | None = None,
                   qcut: float | None = None, njetmax: int | None = None,
                   leg_scales: bool = True, qed: bool = False) -> list[dict]:
    """Every line of the command file: key, value, aMC@NLO's value, source and,
    where the two differ, the reason. `qed` turns the QED shower on, as in
    aMC@NLO's default card."""
    grid = pdf.resolve() if pdf.suffix == ".dat" else pdf.resolve() / f"{pdf.name}_0000.dat"
    values = {"PDF:pSet": f"LHAGrid1:{grid}", **masses}
    whys = {"PDF:pSet": "the environment has no LHAPDF library; Pythia reads the same grid itself"}
    amc = {"PDF:pSet": f"LHAPDF6:{pdf.name.removesuffix('_0000.dat')}"}
    rows = list(COMMON_SETTINGS)
    if mode == "fxfx":
        if qcut is None or njetmax is None or ptj is None:
            raise ValueError("FxFx needs qCut, nJetMax and the run's ptj")
        if qcut <= ptj:
            raise ValueError(f"qCut = {qcut} is not above ptj = {ptj}")
        rows += FXFX_SETTINGS
        values.update({"JetMatching:qCut": repr(float(qcut)), "JetMatching:qCutME": repr(float(ptj)),
                       "JetMatching:nJetMax": str(njetmax)})
        if qcut != 2 * ptj:
            amc["JetMatching:qCut"] = repr(2.0 * ptj)
            whys["JetMatching:qCut"] = "--qcut"
        if not leg_scales:
            values["Beams:setProductionScalesFromLHEF"] = "off"
            whys["Beams:setProductionScalesFromLHEF"] = "--no-leg-scales (the negative control)"
    elif mode == "matched":
        rows += MATCHED_SETTINGS
    else:
        raise ValueError(mode)
    out = []
    for s in rows:
        ours = s.ours if s.ours is not None and not (qed and s.why == _QED) else s.amcatnlo
        value = values.get(s.key, ours)
        if value is None:
            raise ValueError(f"{s.key} depends on the run and was not given")
        theirs = amc.get(s.key, s.amcatnlo if s.amcatnlo is not None else value)
        out.append({"key": s.key, "value": value, "amcatnlo": theirs, "source": s.source,
                    "departure": whys.get(s.key, s.why) if value != theirs else None})
    return out


# ──────────────────────────────── the reader ─────────────────────────────────

SCALE_ATTRIBUTE = re.compile(r'(\w*?)(\d+)\s*=\s*"([^"]*)"')
ATTRIBUTE = re.compile(r"""(\w+)\s*=\s*(['"])(.*?)\2""")
#: The heaviest quark the matching takes as light: Pythia's default nQmatch,
#: which aMC@NLO does not write.
NQMATCH = 5


#: A run-card line whose value is a list of numbers, as `folding` has.
RUN_CARD_LIST = re.compile(r"^\s*([\d.]+(?:\s*,\s*[\d.]+)+)\s*=\s*(\w+)\s*(?:[!#].*)?$")


@dataclass
class NloFile:
    path: Path
    sha256: str
    run_card: dict[str, str]
    masses: dict[str, str]
    xsecup: float
    xerrup: float
    idwtup: int
    weights: np.ndarray
    npnlo: np.ndarray
    #: Light partons on the production scale SCALUP, and off it ("weak").
    n_match: np.ndarray
    n_weak: np.ndarray
    #: 1 for an S event, 2 for an H event, 0 where no `#aMCatNLO` line says.
    kind: np.ndarray | None = None
    #: The `<init>` block's lines: process number (LPRUP), XSECUP, XERRUP.
    processes: list[tuple[int, float, float]] | None = None
    #: The generator's draw each record comes from (`draw_numbers`), numbered from
    #: 0 in the order of the file; without it every record is its own.
    draw: np.ndarray | None = None

    def per_draw(self, x: np.ndarray) -> np.ndarray:
        """Records x quantities summed over each draw's records, times draws /
        records: the mean over the draws is the mean over the records."""
        if self.draw is None:
            return x
        sizes = np.bincount(self.draw)
        out = np.zeros((len(sizes), *x.shape[1:]))
        np.add.at(out, self.draw, x)
        return out * (len(sizes) / len(x))

    def draws(self) -> dict:
        """How the records spread over the draws. `split` counts the draws whose
        records do not follow each other; `negative_fraction_error` is that of the
        records' negative fraction."""
        if self.draw is None:
            return replace(self, draw=np.arange(self.n_events)).draws()
        sizes, negative = np.bincount(self.draw), self.weights < 0
        runs = 1 + int((np.diff(self.draw) != 0).sum())
        off = np.bincount(self.draw, weights=negative - negative.mean())
        return {"records": self.n_events, "draws": len(sizes), "largest": int(sizes.max()),
                "repeated_records": self.n_events - len(sizes), "split": runs - len(sizes),
                "negative_fraction_error": float(math.sqrt((off ** 2).sum()) / self.n_events)}

    @property
    def n_events(self) -> int:
        return len(self.weights)

    @property
    def sigma(self) -> float:
        return float(self.weights.mean())


def run_masses(slha: list[str]) -> dict[str, str]:
    """The parameter card's masses and widths of t, Z, W, H as Pythia settings."""
    out, block = {}, ""
    for line in slha:
        v = line.split("#")[0].split()
        if not v:
            continue
        if v[0].lower() == "block":
            block = v[1].lower()
        elif v[0].lower() == "decay" and v[1] in ("6", "23", "24", "25"):
            out[f"{v[1]}:mWidth"] = repr(float(v[2]))
        elif block == "mass" and v[0] in ("6", "23", "24", "25"):
            out[f"{v[0]}:m0"] = repr(float(v[1]))
    return out


def leg_classes(particles: list[tuple[int, int]], scalup: float, scales: str) -> tuple[int, int]:
    """(matched, weak) light final partons of one event, by Pythia's rule: a leg
    is matched when trunc(1000 scale) equals trunc(1000 SCALUP), where a
    `<scales>` line sets each leg's scale by the number its attribute ends in
    (the smallest of several) and SCALUP to the largest of them."""
    leg: dict[int, float] = {}
    for _, i, value in SCALE_ATTRIBUTE.findall(scales):
        leg[int(i)] = min(float(value), leg.get(int(i), math.inf))
    top = max(leg.values(), default=scalup)
    matched = weak = 0
    for i, (pid, status) in enumerate(particles, 1):
        if status != 1 or not (pid == 21 or 1 <= abs(pid) <= NQMATCH):
            continue
        if math.trunc(1000.0 * leg.get(i, top)) == math.trunc(1000.0 * top):
            matched += 1
        else:
            weak += 1
    return matched, weak


def draw_numbers(momenta: list[tuple[str, ...]], weights: np.ndarray, path: Path) -> np.ndarray:
    """Number the records by the generator's draw they come from.

    A generator that meets a weight above its unweighting bound may write the
    event as that many records of unit weight. They are one draw: where it lands
    they all land. Records are of one draw when every leg's momentum and mass are
    written alike. Independent points do not agree in all those digits, and the
    test holds where copies are shuffled, written by parallel jobs, or given
    flavours and colours of their own, which one of adjacent identical records
    would not."""
    first: dict[tuple[str, ...], int] = {}
    draw = np.array([first.setdefault(p, len(first)) for p in momenta])
    positive = np.bincount(draw, weights=weights > 0)
    if ((positive > 0) & (positive < np.bincount(draw))).any():
        raise ValueError(f"{path}: records with the same momenta have weights of both signs")
    return draw


def read_nlo(path: Path) -> NloFile:
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    run_card: dict[str, str] = {}
    slha: list[str] = []
    init: list[list[str]] = []
    weights, npnlo, n_match, n_weak, kinds, momenta = [], [], [], [], [], []
    section = ""
    numbers: list[list[str]] = []
    scales = ""
    born, kind = -1, 0
    with m.open_text(path) as f:
        for line in f:
            s = line.strip()
            tag = re.match(r"<(/?)(\w+)", s)
            name = tag.group(2) if tag else ""
            if name in ("MGRunCard", "slha", "init", "event"):
                if not tag.group(1):
                    section, numbers, scales, kind = name, [], "", 0
                    if name == "event":
                        attributes = {k: v for k, _, v in ATTRIBUTE.findall(s)}
                        born = int(attributes.get("npNLO", -1))
                    continue
                if name == "event":
                    head, legs = numbers[0], numbers[1:1 + int(numbers[0][0])]
                    a, b = leg_classes([(int(v[0]), int(v[1])) for v in legs], float(head[3]), scales)
                    weights.append(float(head[2]))
                    npnlo.append(born)
                    n_match.append(a)
                    n_weak.append(b)
                    kinds.append(kind)
                    momenta.append(tuple(x for v in legs for x in v[6:11]))
                section = ""
            elif section == "MGRunCard":
                card = m.RUN_CARD_LINE.match(line)
                if card:
                    run_card[card.group(2).lower()] = card.group(1)
                elif values := RUN_CARD_LIST.match(line):
                    run_card[values.group(2).lower()] = re.sub(r"\s", "", values.group(1))
            elif section == "slha":
                slha.append(line)
            elif section == "init" and s and s[0] not in "<#":
                init.append(s.split())
            elif section == "event":
                if s.startswith("<scales"):
                    scales = s
                elif s.startswith("#aMCatNLO"):
                    kind = int(s.split()[1])
                elif s and s[0] not in "<#" and (not numbers or len(numbers) <= int(numbers[0][0])):
                    numbers.append(s.split())
    if not weights or len(init) < 2:
        raise ValueError(f"{path}: no events, or no <init> process line")
    process = init[1:1 + int(init[0][9])]
    return NloFile(
        path, digest, run_card, run_masses(slha),
        sum(float(v[0]) for v in process), math.sqrt(sum(float(v[1]) ** 2 for v in process)),
        int(init[0][8]), np.array(weights), np.array(npnlo), np.array(n_match), np.array(n_weak),
        np.array(kinds), [(int(v[3]), float(v[0]), float(v[1])) for v in process],
        draw_numbers(momenta, np.array(weights), path))


def same_masses(a: dict[str, str], b: dict[str, str]) -> bool:
    """Equal to the six digits a parameter card is commonly printed with."""
    return a.keys() == b.keys() and all(math.isclose(float(a[k]), float(b[k]), rel_tol=2e-6) for k in a)


def check_inputs(files: list[NloFile]) -> str:
    """The files' common mode; raises where they cannot be showered alike."""
    modes = {f.run_card.get("ickkw") for f in files}
    if modes not in ({"0"}, {"3"}):
        raise ValueError(f"ickkw must be 0 or 3 and the same in every file, found {modes}")
    mode = "fxfx" if modes == {"3"} else "matched"
    for f in files:
        if abs(f.idwtup) != 4:
            raise ValueError(f"{f.path}: IDWTUP = {f.idwtup}; Pythia keeps XWGTUP and its sign only at +-4")
        if not 0.8 < f.sigma / f.xsecup < 1.25:
            raise ValueError(f"{f.path}: the mean XWGTUP is {f.sigma:.6g} against XSECUP {f.xsecup:.6g}: "
                             "the weights must average to the cross section")
        if mode == "fxfx" and f.npnlo.min() < 0:
            raise ValueError(f"{f.path}: {(f.npnlo < 0).sum()} events have no npNLO attribute")
        if mode == "matched" and f.npnlo.max() >= 0:
            raise ValueError(f"{f.path}: npNLO on the events of an unmerged sample; aMC@NLO writes none, and "
                             "Pythia's global recoil in H events depends on it")
    for key in ("ptj",) if mode == "fxfx" else ():
        if len({float(f.run_card[key]) for f in files}) != 1:
            raise ValueError(f"run card '{key}' differs across the inputs")
    given = [f.masses for f in files if f.masses]
    if not given or not all(same_masses(g, given[0]) for g in given):
        raise ValueError("the <slha> masses and widths of t, Z, W, H are missing or differ across the inputs")
    return mode


# ───────────────────────────── the driver's record ───────────────────────────

COLUMNS = ["index", "weight", "npNLO", "n_match", "n_heavy", "n_weak", "proc_veto", "veto_stage",
           "veto_code", "accepted", "dj0", "dj1", "dj2", "mll", "ptll", "yll", "ptj1", "njet",
           "d01", "d12", "d23"]
COL = {name: i for i, name in enumerate(COLUMNS)}
VETO_STAGES = {1: "matched", 2: "heavy", 3: "weak"}
VETO_CODES = {1: "fewer jets", 2: "more jets", 3: "harder jet", 4: "jet without a parton"}


def veto_reasons(data: np.ndarray, npnlo: np.ndarray) -> dict[str, dict[str, int]]:
    out: dict[str, dict[str, int]] = {}
    for n in sorted(set(npnlo.tolist())):
        d = data[npnlo == n]
        row = {"events": len(d), "accepted": int(d[:, COL["accepted"]].sum())}
        if (d[:, COL["proc_veto"]] == 1).any():
            row["process level"] = int((d[:, COL["proc_veto"]] == 1).sum())
        for stage, where in VETO_STAGES.items():
            for code, why in VETO_CODES.items():
                k = int(((d[:, COL["veto_stage"]] == stage) & (d[:, COL["veto_code"]] == code)).sum())
                if k:
                    row[f"{where}: {why}"] = k
        out[str(n)] = row
    return out


def check_run(f: NloFile, run: dict, leg_scales: bool, mode: str) -> dict:
    """One Pythia run's record against the file it read."""
    d = run["data"]
    if d.shape != (f.n_events, len(COLUMNS)):
        raise RuntimeError(f"{run['tag']}: {d.shape[0]} records for {f.n_events} events")
    if not np.allclose(d[:, COL["weight"]], f.weights, rtol=1e-6, atol=0):
        raise RuntimeError(f"{run['tag']}: Pythia's weights are not the file's XWGTUP")
    failed = int(run["summary"]["records"][0].split()[2])
    vetoed = (d[:, COL["veto_stage"]] > 0) | (d[:, COL["proc_veto"]] == 1)
    unexplained = int(((d[:, COL["accepted"]] == 0) & ~vetoed).sum())
    out = {"seed": run["seed"], "records": len(d), "failed_next": failed,
           "vetoed": int(vetoed.sum()), "lost_to_errors": unexplained, "messages": run["messages"],
           "settings_read_back": run["summary"]["settings"][0],
           "by_npNLO": veto_reasons(d, f.npnlo)}
    if unexplained > 1e-3 * len(d):
        raise RuntimeError(f"{run['tag']}: {unexplained} events failed in Pythia: {run['messages']}")
    if mode == "fxfx":
        if not np.array_equal(d[:, COL["npNLO"]], f.npnlo):
            raise RuntimeError(f"{run['tag']}: Pythia's npNLO is not the file's")
        changed = (d[:, COL["n_match"]] != f.n_match) | (d[:, COL["n_weak"]] != f.n_weak)
        out["classes"] = {
            "file": {"matched": int(f.n_match.sum()), "weak": int(f.n_weak.sum())},
            "pythia": {"matched": int(d[:, COL["n_match"]].sum()), "weak": int(d[:, COL["n_weak"]].sum()),
                       "heavy": int(d[:, COL["n_heavy"]].sum())},
            "events_that_differ": int(changed.sum())}
        if leg_scales and changed.any():
            raise RuntimeError(f"{run['tag']}: Pythia classes the partons of {changed.sum()} events "
                               "differently from the file's <scales>")
    return out


# ───────────────────────────────── statistics ────────────────────────────────

#: Histograms of the accepted events: column, transformation, bin edges. Under-
#: and overflow are bins of their own.
HISTOGRAMS = {
    "ptll": ("ptll", None, [2, 4, 6, 8, 10, 12, 15, 20, 25, 30, 40, 50, 70, 100, 150, 250]),
    "yll": ("yll", None, [round(-4 + 0.5 * i, 1) for i in range(17)]),
    "ptj1": ("ptj1", None, [2, 5, 10, 15, 20, 25, 30, 40, 50, 70, 100, 150, 250]),
    "njet": ("njet", None, [0.5, 1.5, 2.5, 3.5]),
    "log10_d01": ("d01", "log10", [round(0.2 * i, 1) for i in range(14)]),
    "log10_d12": ("d12", "log10", [round(0.2 * i, 1) for i in range(12)]),
    "log10_d23": ("d23", "log10", [round(0.2 * i, 1) for i in range(11)]),
}


def accepted_weight(weights: np.ndarray, runs: list[np.ndarray]) -> np.ndarray:
    """Each event's signed weight times the fraction of seeds that accepted it."""
    return weights * np.mean([d[:, COL["accepted"]] for d in runs], axis=0)


def binned_weight(weights: np.ndarray, runs: list[np.ndarray], name: str) -> np.ndarray:
    """events x bins: each event's signed, seed-averaged weight per bin. The bins
    sum to `accepted_weight`."""
    column, kind, edges = HISTOGRAMS[name]
    out = np.zeros((len(weights), len(edges) + 1))
    rows = np.arange(len(weights))
    for d in runs:
        v = d[:, COL[column]]
        if kind == "log10":
            v = m.djr_log(v)
        out[rows, np.digitize(v, edges)] += d[:, COL["accepted"]]
    return out * weights[:, None] / len(runs)


@dataclass
class Moments:
    """What every statistic below needs of one file's events x quantities matrix:
    the number of draws, the mean, and the draws' sample covariance. A summary
    that stores these can be compared without its event file."""
    n: int
    mean: np.ndarray
    cov: np.ndarray

    def project(self, t: np.ndarray) -> Moments:
        """The moments of the linear combinations `t @ x`."""
        return Moments(self.n, t @ self.mean, t @ self.cov @ t.T)


def moments(x: np.ndarray | Moments) -> Moments:
    if isinstance(x, Moments):
        return x
    x = x.reshape(len(x), -1)
    mean = x.mean(0)
    c = x - mean
    return Moments(len(x), mean, c.T @ c / (len(x) - 1))


def mean_and_cov(per_file: list[np.ndarray | Moments], norm_errors: list[float] | None = None):
    """The mean of the files' per-event averages and its covariance: per file the
    events' sample covariance over their number, plus the relative normalisation
    error common to a file's events."""
    ms = [moments(x) for x in per_file]
    cov = sum(x.cov / x.n for x in ms)
    if norm_errors:
        cov = cov + sum(e ** 2 * np.outer(x.mean, x.mean) for e, x in zip(norm_errors, ms))
    return np.mean([x.mean for x in ms], axis=0), cov / len(ms) ** 2


def shape(per_file: list[np.ndarray | Moments]) -> tuple[np.ndarray, np.ndarray]:
    """The normalised histogram of events x bins matrices, and the matrix that
    takes an event's bins to its first-order influence on it."""
    h = np.mean([moments(x).mean for x in per_file], axis=0)
    total = h.sum()
    s = h / total
    return s, (np.eye(len(h)) - s[:, None]) / total


def effective_entries(per_file: list[np.ndarray | Moments]) -> float:
    ms = [moments(x) for x in per_file]
    total = sum(x.n * float(x.mean[0]) for x in ms)
    square = sum((x.n - 1) * float(x.cov[0, 0]) + x.n * float(x.mean[0]) ** 2 for x in ms)
    return total ** 2 / square if square > 0 else 0.0


def grouping(groups: list[list[int]], n_bins: int) -> np.ndarray:
    """The matrix that adds up the bins of each group."""
    return np.array([[float(i in g) for i in range(n_bins)] for g in groups])


def merge_signed_bins(a: list[np.ndarray | Moments], b: list[np.ndarray | Moments],
                      min_count: float) -> list[list[int]]:
    """Neighbouring bins grouped from the left until each group holds `min_count`
    effective entries and a positive content on both sides; what is left over at
    the right joins the last group."""
    a, b = [moments(x) for x in a], [moments(x) for x in b]
    n_bins = len(a[0].mean)

    def enough(side, group):
        cols = [x.project(grouping([group], n_bins)) for x in side]
        return sum(c.n * c.mean[0] for c in cols) > 0 and effective_entries(cols) >= min_count

    groups, current = [], []
    for i in range(n_bins):
        current.append(i)
        if enough(a, current) and enough(b, current):
            groups.append(current)
            current = []
    if current:
        if groups:
            groups[-1] = groups[-1] + current
        else:
            groups.append(current)
    return groups


def compare_histogram(a: list[np.ndarray | Moments], b: list[np.ndarray | Moments], edges: list[float],
                      min_count: float, paired: bool = False) -> dict:
    """Two normalised histograms, with the chi2 of their difference under its full
    covariance. `paired` is for the same events under different Pythia seeds: the
    covariance is then that of the per-event differences, so it needs the events."""
    ma, mb = [moments(x) for x in a], [moments(x) for x in b]
    groups = merge_signed_bins(ma, mb, min_count)
    g = grouping(groups, len(ma[0].mean))
    ga, gb = [x.project(g) for x in ma], [x.project(g) for x in mb]
    sa, ja = shape(ga)
    sb, jb = shape(gb)
    cov_a = mean_and_cov([x.project(ja) for x in ga])[1]
    cov_b = mean_and_cov([x.project(jb) for x in gb])[1]
    if paired:
        cov = mean_and_cov([v @ (jb @ g).T - u @ (ja @ g).T for u, v in zip(a, b)])[1]
    else:
        cov = cov_a + cov_b
    dof = len(groups) - 1
    diff = (sb - sa)[:-1]
    chi2 = float(diff @ np.linalg.solve(cov[:-1, :-1], diff)) if dof > 0 else 0.0
    ea, eb = np.sqrt(np.diag(cov_a)), np.sqrt(np.diag(cov_b))
    if paired:
        ea = eb = np.sqrt(np.diag(cov) / 2)
    ha, da = mean_and_cov(ga)
    hb, db = mean_and_cov(gb)
    return {"bins": m.group_edges(np.array(edges, dtype=float), groups),
            "sigma_a_pb": np.stack([ha, np.sqrt(np.diag(da))], 1).tolist(),
            "sigma_b_pb": np.stack([hb, np.sqrt(np.diag(db))], 1).tolist(),
            "shape_a": np.stack([sa, ea], 1).tolist(), "shape_b": np.stack([sb, eb], 1).tolist(),
            "chi2": chi2, "dof": dof, "p_value": m.chi2_sf(chi2, dof)}


@dataclass
class Sample:
    """One side: its files and, per file, the records of its Pythia runs."""
    files: list[NloFile]
    runs: list[list[np.ndarray]]

    def norm_errors(self) -> list[float]:
        return [f.xerrup / abs(f.xsecup) for f in self.files]

    def select(self, files: slice | None = None, seeds: slice | None = None) -> Sample:
        return Sample(self.files[files or slice(None)],
                      [r[seeds or slice(None)] for r in self.runs[files or slice(None)]])

    def classes(self) -> list[int]:
        return sorted({int(n) for f in self.files for n in f.npnlo if n >= 0})

    def contributions(self, classes: list[int]) -> list[np.ndarray]:
        """Per file, draws x quantities: the accepted signed weight in total and per npNLO."""
        out = []
        for f, runs in zip(self.files, self.runs):
            x = accepted_weight(f.weights, runs)
            out.append(f.per_draw(np.stack([x, *(x * (f.npnlo == n) for n in classes)], axis=1)))
        return out

    def histogram(self, name: str) -> list[np.ndarray]:
        return [f.per_draw(binned_weight(f.weights, runs, name)) for f, runs in zip(self.files, self.runs)]


def describe(s: Sample) -> dict:
    """One side's numbers: before and after the veto, in pb."""
    classes = s.classes()
    keys = ["total", *map(str, classes)]
    norm = s.norm_errors()
    before = [f.per_draw(np.stack([f.weights, *(f.weights * (f.npnlo == n) for n in classes)], axis=1))
              for f in s.files]
    # Sums over the draws, which a ratio over several files adds up.
    scale = [f.n_events / len(x) for f, x in zip(s.files, before)]
    after = s.contributions(classes)
    out: dict = {"n_events": sum(f.n_events for f in s.files), "cross_sections_pb": {}}
    mu0, cov0 = mean_and_cov(before, norm)
    mu1, cov1 = mean_and_cov(after, norm)
    for i, k in enumerate(keys):
        fraction, dfraction = m.ratio(np.concatenate([k * x[:, i] for k, x in zip(scale, after)]),
                                      np.concatenate([k * x[:, i] for k, x in zip(scale, before)]))
        out["cross_sections_pb"][k] = {
            "in_file": [float(mu0[i]), float(math.sqrt(cov0[i, i]))],
            "accepted": [float(mu1[i]), float(math.sqrt(cov1[i, i]))],
            "accepted_over_in_file": [fraction, dfraction]}
    w = np.concatenate([f.weights for f in s.files])
    negative = float((w < 0).mean())
    draws = [f.draws() for f in s.files]
    dnegative = math.sqrt(sum((d["negative_fraction_error"] * d["records"]) ** 2 for d in draws)) / len(w)
    out["negative_weights"] = {"fraction": negative, "error": dnegative,
                               "sum_abs_over_sum": float(abs(w).sum() / w.sum()),
                               "distinct_abs": int(len(np.unique(abs(w))))}
    out["files"] = []
    for i, f in enumerate(s.files):
        x = after[i][:, 0]
        out["files"].append({"path": str(f.path), "sha256": f.sha256, "n_events": f.n_events,
                             "draws": draws[i],
                             "xsecup_pb": [f.xsecup, f.xerrup], "mean_xwgtup_pb": f.sigma,
                             "accepted_pb": [float(x.mean()), float(x.std(ddof=1) / math.sqrt(len(x)))]})
    jets = np.concatenate([k * x for k, x in zip(scale, s.histogram("njet"))])
    at_least = np.cumsum(jets[:, ::-1], axis=1)[:, ::-1]
    x = np.concatenate([k * a[:, 0] for k, a in zip(scale, after)])
    out["jet_fractions"] = {f">={n}": list(m.ratio(at_least[:, n], x)) for n in range(1, jets.shape[1])}
    return out


def print_draws(files: list[tuple[str, dict]]) -> None:
    print("records / draws / largest draw: " + "; ".join(
        f"{name} {d['records']} / {d['draws']} / {d['largest']}"
        + (f" ({d['split']} not in one piece)" if d["split"] else "") for name, d in files))


def pull_of(va: float, ea: float, vb: float, eb: float) -> dict:
    e = math.hypot(ea, eb)
    return {"a": [va, ea], "b": [vb, eb], "pull": (vb - va) / e if e > 0 else None}


def compare(a: Sample, b: Sample, min_count: float, paired: bool = False) -> dict:
    classes = sorted(set(a.classes()) | set(b.classes()))
    keys = ["total", *map(str, classes)]
    xa, xb = a.contributions(classes), b.contributions(classes)
    ma, ca = mean_and_cov(xa, None if paired else a.norm_errors())
    mb, cb = mean_and_cov(xb, None if paired else b.norm_errors())
    sigma = {}
    for i, k in enumerate(keys):
        ea, eb = math.sqrt(ca[i, i]), math.sqrt(cb[i, i])
        if paired:
            _, cd = mean_and_cov([v[:, [i]] - u[:, [i]] for u, v in zip(xa, xb)])
            ea = eb = math.sqrt(cd[0, 0] / 2)
        sigma[k] = pull_of(float(ma[i]), ea, float(mb[i]), eb)
    hist = {name: compare_histogram(a.histogram(name), b.histogram(name), edges, min_count, paired)
            for name, (_, _, edges) in HISTOGRAMS.items()}
    out = {"cross_sections_pb": sigma, "histograms": hist}
    tested = {k: h for k, h in hist.items() if h["dof"] > 0}
    out["legs"] = m.jet_rate_legs(tested) if tested else None
    return out


def nulls(s: Sample, min_count: float) -> dict[str, dict | None]:
    n_files, n_seeds = len(s.files), len(s.runs[0])
    out: dict[str, dict | None] = {"files": None, "seeds": None}
    if n_files > 1:
        h = (n_files + 1) // 2
        out["files"] = compare(s.select(files=slice(0, h)), s.select(files=slice(h, None)), min_count)
    if n_seeds > 1:
        h = n_seeds // 2
        out["seeds"] = compare(s.select(seeds=slice(0, h)), s.select(seeds=slice(h, None)), min_count,
                               paired=True)
    return out


def decide(comparison: dict, null: dict | None) -> dict:
    """The verdict under the tolerance of the module's docstring. A pull that a
    veto left at zero error on both sides (nothing accepted) is missing, and a
    comparison without one testable histogram fails: neither compared anything."""
    pulls = {k: v["pull"] for k, v in comparison["cross_sections_pb"].items()}
    failed = [k for k, z in pulls.items() if z is None or not abs(z) < m.PULL_LIMIT]
    legs = comparison["legs"]
    if legs is None:
        shapes = {"mode": "gate", "verdict": "fail", "reason": "no histogram has two bins"}
    elif null is None:
        shapes = {"mode": "info", "verdict": "no null", "reason": "side A has fewer than two files"}
    elif null["legs"] is None or null["legs"]["verdict"] == "fail":
        shapes = {"mode": "info", "verdict": "null failed", "reason": "side A's own files fail the rule"}
    else:
        shapes = {"mode": "gate", "verdict": legs["verdict"]}
    ok = not failed and shapes["verdict"] != "fail"
    return {"status": "pass" if ok else "fail", "pulls": pulls, "pulls_failed": failed,
            "distributions": shapes}


# ─────────────────────────────────── main ────────────────────────────────────


def shower(files: list[NloFile], label: str, settings: list[dict], seeds: list[int], exe: Path, work: Path,
           pool: ThreadPoolExecutor) -> list[list]:
    """Submit every file at every seed; the futures, files x seeds."""
    driver = hashlib.sha256(exe.read_bytes()).hexdigest()
    rows = [(s["key"], s["value"], s["source"]) for s in settings]
    config = hashlib.sha256(json.dumps(rows).encode()).hexdigest()[:8]
    return [[pool.submit(m.run_one, exe, f.path.resolve(), rows, seed, work,
                         f"{label}-{f.sha256[:12]}-{config}-{seed}",
                         f"input {f.sha256} driver {driver}", "NLO ")
             for seed in seeds] for f in files]


def print_comparison(title: str, c: dict) -> None:
    print(f"{title}:")
    for k, v in c["cross_sections_pb"].items():
        pull = "missing" if v["pull"] is None else f"{v['pull']:+.2f}"
        print(f"  sigma {k}: {v['a'][0]:.4g} +- {v['a'][1]:.2g} against {v['b'][0]:.4g} +- {v['b'][1]:.2g} pb, "
              f"pull {pull}")
    for k, v in c.get("reported", {}).items():
        pull = "missing" if v["pull"] is None else f"{v['pull']:+.2f}"
        print(f"  not gated, {k}: {v['a'][0]:.4g} +- {v['a'][1]:.2g} against {v['b'][0]:.4g} +- {v['b'][1]:.2g}, "
              f"pull {pull}")
    for k, h in c["histograms"].items():
        p = "-" if h["p_value"] is None else f"{h['p_value']:.3g}"
        print(f"  {k}: chi2 {h['chi2']:.1f} / {h['dof']}, p = {p}")
    if c["legs"]:
        g = c["legs"]
        print(f"  legs: min p x {g['chi2']['trials']} = {g['chi2']['p_min_x_trials']:.3g} [{g['chi2']['verdict']}], "
              f"max |pull| {abs(g['per_bin']['max_abs_pull']['pull']):.2f} against {g['per_bin']['z_star']:.2f} "
              f"at {g['per_bin']['n_bins']} bins [{g['per_bin']['verdict']}]")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--a", nargs="+", type=Path, required=True)
    ap.add_argument("--b", nargs="+", type=Path, default=[])
    ap.add_argument("--label-a", default="amcatnlo")
    ap.add_argument("--label-b", default="vibegraph")
    ap.add_argument("--pdf", type=Path, required=True, help="directory of the LHAPDF set the files were made with, or a grid file SET_0000.dat such as "
                         "those Pythia ships in share/Pythia8/pdfdata")
    ap.add_argument("--qcut", type=float, default=None, help="the FxFx merging scale (GeV)")
    ap.add_argument("--njetmax", type=int, default=None,
                    help="the largest Born multiplicity of the sample; no default, MadGraph's own guess is one too high")
    ap.add_argument("--no-leg-scales", action="store_true",
                    help="negative control: Pythia ignores <scales>, so no parton is unmatched")
    ap.add_argument("--qed", action="store_true", help="shower QED radiation too, as aMC@NLO's default card does")
    ap.add_argument("--seeds", nargs="+", type=int, default=DEFAULT_SEEDS)
    ap.add_argument("--min-count", type=float, default=50.0, help="effective entries per bin on each side")
    ap.add_argument("--jobs", type=int, default=os.cpu_count() or 1)
    ap.add_argument("--work", type=Path, default=BUILD / "work")
    ap.add_argument("--out", type=Path, default=BUILD / "result.json")
    args = ap.parse_args()

    files = {"a": [read_nlo(p) for p in args.a], "b": [read_nlo(p) for p in args.b]}
    everything = files["a"] + files["b"]
    try:
        mode = check_inputs(everything)
        settings = settings_table(
            mode, args.pdf, next(f.masses for f in everything if f.masses),
            float(everything[0].run_card["ptj"]) if mode == "fxfx" else None,
            args.qcut, args.njetmax, not args.no_leg_scales, args.qed)
    except ValueError as e:
        sys.exit(str(e))
    if mode == "fxfx":
        largest = max(int(f.npnlo.max()) for f in everything)
        if largest != args.njetmax:
            print(f"WARNING: nJetMax = {args.njetmax} but the largest npNLO is {largest}: the highest "
                  "multiplicity is not treated as the highest")

    args.work.mkdir(parents=True, exist_ok=True)
    exe = m.build_driver(SOURCE, BUILD)
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        futures = {s: shower(files[s], s, settings, args.seeds, exe, args.work, pool) for s in ("a", "b")}
        results = {s: [[f.result() for f in per_seed] for per_seed in futures[s]] for s in ("a", "b")}

    sides, samples = {}, {}
    for s, label in (("a", args.label_a), ("b", args.label_b)):
        if not files[s]:
            continue
        checks = [[check_run(f, r, not args.no_leg_scales, mode) for r in rr]
                  for f, rr in zip(files[s], results[s])]
        samples[s] = Sample(files[s], [[r["data"] for r in rr] for rr in results[s]])
        sides[s] = {"label": label, **describe(samples[s]), "nulls": nulls(samples[s], args.min_count)}
        for row, c in zip(sides[s]["files"], checks):
            row["runs"] = c

    first = results["a"][0][0]
    out = {"mode": mode, "pythia_version": m.pythia_version(first["summary"]["version"][0]),
           "pythia_build": m.pythia_build(), "jets": first["summary"]["jets"][0], "seeds": args.seeds,
           "min_count": args.min_count, "settings": settings, "settings_not_written": NOT_WRITTEN, "sides": sides}

    print(f"{mode}: Pythia {out['pythia_version']}, {len(args.seeds)} seeds, jets {out['jets']}")
    for side in sides.values():
        print(f"{side['label']}: {side['n_events']} events, negative "
              f"{side['negative_weights']['fraction']:.4f} +- {side['negative_weights']['error']:.4f}")
        for k, v in side["cross_sections_pb"].items():
            print("  sigma {}: in file {:.5g} +- {:.2g} pb, accepted {:.5g} +- {:.2g} pb, ratio {:.4f} +- {:.4f}".format(
                k, *v["in_file"], *v["accepted"], *v["accepted_over_in_file"]))
        for row in side["files"]:
            print(f"  {Path(row['path']).name}, seed {row['runs'][0]['seed']}: {row['runs'][0]['by_npNLO']}")
            if "classes" in row["runs"][0]:
                print(f"    classes {row['runs'][0]['classes']}")
        print_draws([(Path(row["path"]).name, row["draws"]) for row in side["files"]])
        for name, null in side["nulls"].items():
            if null:
                print_comparison(f"{side['label']} null ({name})", null)
    status = 0
    if "b" in samples:
        out["comparison"] = compare(samples["a"], samples["b"], args.min_count)
        out["gate"] = decide(out["comparison"], sides["a"]["nulls"]["files"])
        print_comparison(f"{args.label_b} against {args.label_a}", out["comparison"])
        print(f"verdict: {out['gate']['status'].upper()} {out['gate']['distributions']} "
              f"failed pulls {out['gate']['pulls_failed']}")
        status = 0 if out["gate"]["status"] == "pass" else 1
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(out, indent=1) + "\n")
    print(f"wrote {args.out}")
    return status


if __name__ == "__main__":
    sys.exit(main())
