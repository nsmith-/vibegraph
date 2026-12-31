#!/usr/bin/env python3
"""Turn the per-point dumps of gen_fks_points.sh into validation/nlo/fks/.

  points.json   a few phase-space points of every sector, with every ingredient
                of the subtracted cross section aMC@NLO evaluates there.
  sectors.json  the sector lists of the generated code, for every subprocess
                directory of the processes.

The dump's line format is that of patches/fks-point-dump.patch; what the two
files hold is described in their own `records` and `notes` entries. A file is
written only if every consistency check here passes. `--check` compares with the
committed files instead of writing them.

Called by gen_fks_points.sh, which has the runs.
"""
import argparse
import json
import math
import re
import sys
from pathlib import Path

BEAM = 6500.0
PROCESSES = {
    "ll": "p p > e+ e- [QCD]",
    "llj": "p p > e+ e- j [QCD]",
    "llj_nobt": "p p > e+ e- j / b t [QCD]",
}
# Points kept per sector: how many, and of those how many places for points at
# which only the event, or only the Born, passes the cuts.
PLACES = {
    "ll": (8, 0, 0),
    "llj": (8, 2, 2),
    "llj_scales": (3, 1, 0),
    "llj_ptj100": (4, 2, 1),
    "llj_nobt": (3, 1, 0),
    "llj_nobt_scales": (3, 1, 0),
}
# A sector, or a whole directory, that repeats another with other light flavours.
COPY = (2, 0, 0)
COPY_DIRECTORIES = {"P0_dxd_emep", "P0_dxd_emepg", "P0_gdx_dxemep"}
KIN = {-1: "event", 0: "soft", 1: "collinear", 2: "soft_collinear"}

# Relative differences `--check` allows. The numbers come from the same random
# sequence, so what is left is rounding. With `-O3 -march=native -ffast-math`
# instead of `-O` the event's |M|^2 moves by up to 8e-10 (close to a limit it is
# a large cancellation), the virtual by 2e-9 and everything else by 7e-12.
TOLERANCE = 1e-9
TOLERANCE_REAL = 1e-7
TOLERANCE_LOOP = 1e-6
REAL_TYPE = 1
LOOP_TYPES = (14, 15)

POINT_RECORDS = {
    "n": "position among the points of the run that passed a cut",
    "sector": "sector, 1-based, as in sectors.json; its (i, j) are there",
    "nbody_sector": "the sector the n-body terms of this point were evaluated in; "
    "they are independent of `sector`'s radiation variables",
    "cuts": "[Born passes, event passes]",
    "probability": "p(sector), with which the integrator picked the sector. Its inverse is in "
    "every Jacobian of `kin`, and so in `f` and `f_deg`; f_n has no such factor",
    "vegas": "the integrator's weight for the point",
    "xi, y, phi": "FKS variables of the event",
    "xi_max, delta": "xi_max and xi_max - xi_min of the event; xi_min > 0 where they differ",
    "symmetry": "[sector symmetry factor, the same for the Born, for the degenerate terms, "
    "and the ratio of identical-particle factors Born/real that is inside the "
    "counterterms' sigma_hat]",
    "enhance": "multichannel factor |A_c|^2/sum|A_i|^2, times the channel's symmetry factor",
    "f_n": "prefactor of the n-body terms, with `enhance` in it if the Born passes the cuts",
    "f": "[f_R, f_S, f_C, f_SC] without `enhance`",
    "f_deg": "[f_dc, f_1, f_2, f_3, f_4] of the degenerate remnants, without `enhance`",
    "kin": "per configuration (event, soft, collinear, soft_collinear). `v` is [xi, xi_max, "
    "delta, Jacobian, s_hat, x1, x2, Y]; "
    "`p` the momenta [E, px, py, pz] in the frame where the Born's incoming partons have "
    "equal energies, which for an initial-state j is not the event's centre of mass; Y is "
    "minus its rapidity in the laboratory, x1 E_beam = E_1 exp(-Y). Legs as in sectors.json, for "
    "the event and the collinear configuration; `S` the sector function S_ij (with the "
    "h function for two final-state gluons); `sigma` xi^2 (1-y) |M|^2 or its limit, "
    "with couplings, averages and the real's identical-particle factor; the flux 1/(2 s_hat) is "
    "in the Jacobian",
    "born": "`p` the Born momenta (the real's legs without i), `me2` the Born with averages "
    "and couplings but no flux, `poles` the double and single pole of the FKS side at the "
    "scale Q_ES, as getpoles returns them, `g` the strong coupling of this and of every "
    "`sigma` and `links`",
    "links": "[k, l, g^2 B_kl], k < l, Born legs from 1",
    "weights": "[type, sector, power of g, c_1, c_R, c_F, weight in pb]. The coefficient is "
    "c_1 + c_R ln(muR^2/Q_ES^2) + c_F ln(muF^2/Q_ES^2), without densities and with "
    "g^power divided out; it holds the f, the sector function, `enhance` and the sign. "
    "The weight in pb is the coefficient times g^power times the parton luminosity, "
    "summed over the flavour copies of the directory",
}
POINT_NOTES = [
    "Types: 1 real, 2 Born, 3 integrated (n-body) remainder, 4 soft, 5 collinear and its "
    "degenerate remnant, 6 soft-collinear and its remnants, 14 the virtual, 15 the virtual's "
    "approximant.",
    "The integrator multiplies f_S, f_C, f_SC and f_deg by `enhance` only if the Born passes "
    "the cuts, and f_R only if the event does. Where a cut fails, the weight is absent.",
    "The soft and soft-collinear momenta are the Born's, with a zero momentum for i; this is "
    "checked when the file is written, and they are not stored.",
    "A configuration is absent from `kin` if the phase-space map does not reach it: with "
    "xi_min > 0 there is no soft and no soft-collinear one, and `poles` is 0.",
    "`links` is empty in a sector whose i is a quark: the code does not evaluate them there.",
    "`sigma` of a collinear configuration with a gluon mother holds the spin-correlated Born "
    "at the azimuth `phi`.",
    "`p` and `S` are recorded where the cuts fail too.",
    "The scales are fixed, so they are stated once per variant.",
    "`census` counts, per sector, all points of the run by which of Born and event pass the "
    "cuts, and those with xi_min > 0; `points` keeps a few of each.",
    "The points are the first iteration of a fresh grid (one integration channel, RESTART = 0), "
    "where the virtual is evaluated rather than approximated.",
    "The virtual summed over helicities, averaged as `born.me2` and with its couplings, is "
    "c_1 g^power / f_n of the weight of type 14 (c_1 and the power of g are that weight's). It is "
    "renormalised at Q_ES with four flavours: between two values of Q_ES it moves by the poles "
    "and by beta0. No helicity is drawn at random in these processes.",
    "The virtual contains loops of massive b and t in the variants with "
    "`heavy_loops_in_virtual`: ll, llj, llj_scales and llj_ptj100, whose processes do not "
    "exclude those quarks. llj_nobt and llj_nobt_scales have massless loops only; "
    "they are the ones to compare a four-flavour virtual with.",
]
SECTOR_RECORDS = {
    "ij": "legs i and j, 1-based (1 and 2 incoming)",
    "real": "PDG ids of the real emission's legs, incoming ones as incoming",
    "pairs": "the [i, l] pairs in the denominator of S_ij",
    "symmetry": "the sector's symmetry factor",
    "color_links": "whether the code needs colour-linked Borns, i.e. whether i is a gluon",
    "flavours": "the flavour copies summed in this sector's luminosity, as `real`; absent if "
    "`real` is the only one",
}


class Failure(Exception):
    pass


def require(ok, *what):
    if not ok:
        raise Failure(" ".join(map(str, what)))


def fmt(x, *where):
    require(math.isfinite(x), "/".join(where), "is not finite:", x)
    return float(f"{x:.14g}")


def strict(name):
    """For json.loads, which otherwise accepts Infinity and NaN."""
    def refuse(constant):
        raise Failure(f"{name} holds {constant}, which is not JSON")
    return refuse


# ── the generated sector lists ───────────────────────────────────────────────

def joined(path):
    return re.sub(r"\n     \S", "", path.read_text())


def read_sectors(pdir):
    text = joined(pdir / "fks_info.inc")

    def ints(name):
        return [int(v) for v in re.search(rf"DATA {name} */([^/]*)/", text).group(1).split(",")]

    i_fks, j_fks = ints("FKS_I_D"), ints("FKS_J_D")
    links = re.search(r"DATA NEED_COLOR_LINKS_D */([^/]*)/", text).group(1).split(",")
    pdg = {int(k): [int(v) for v in vals.split(",")] for k, vals in re.findall(
        r"DATA \(PDG_TYPE_D\((\d+), *IPOS\), *IPOS=1, *NEXTERNAL\) */([^/]*)/", text)}
    pairs = {}
    for k, leg, vals in re.findall(
            r"DATA \(FKS_J_FROM_I_D\((\d+), *(\d+), *JPOS\), *JPOS *= *0, *\d+\) */([^/]*)/", text):
        count, *partners = [int(v) for v in vals.split(",")]
        require(count == len(partners), pdir, "pair list", k, leg)
        pairs.setdefault(int(k), []).extend([int(leg), p] for p in partners)
    flavours = {}
    for line in (pdir / "leshouche_info.dat").read_text().splitlines():
        if line.startswith("I "):
            k, _, *ids = [int(v) for v in line[1:].split()]
            flavours.setdefault(k, []).append(ids)
    out = []
    for k, (i, j) in enumerate(zip(i_fks, j_fks), 1):
        ids = pdg[k]
        final = ids[2:]
        # The rule of fks_singular.f: how often i's and j's flavours occur in the
        # final state, j's only if it is there itself.
        factor = final.count(ids[i - 1])
        if j > 2:
            factor *= final.count(ids[j - 1]) - (ids[i - 1] == ids[j - 1])
        entry = {"ij": [i, j], "real": ids, "pairs": pairs[k], "symmetry": factor,
                 "color_links": "TRUE" in links[k - 1]}
        require(flavours[k][0] == ids, pdir, "sector", k, "flavours")
        if len(flavours[k]) > 1:
            entry["flavours"] = flavours[k]
        out.append(entry)
    return out


# ── the dump ─────────────────────────────────────────────────────────────────

def read_dump(path):
    points = []
    for line in path.read_text().splitlines():
        key, *rest = line.split()
        ints = [int(v) for v in rest[:4]]
        reals = [float(v) for v in rest[4:]]
        if key == "POINT":
            points.append({})
        points[-1].setdefault(key, []).append((ints, reals))
    return points


def close(a, b, scale, tol=1e-11):
    return all(abs(x - y) <= tol * scale for x, y in zip(a, b))


def convert(raw, sectors):
    """One dumped point as it is stored, and the scales of its weights."""
    ((n, sector, nbody, born_ok), (probability, vegas, _)) = raw["POINT"][0]
    ((i, j, event_ok, count), (xi, y, phi, xi_max, delta)) = raw["SECTOR"][0]
    table = sectors[sector - 1]
    require([i, j] == table["ij"], "sector", sector, "is not that of the table")
    require([r[0][1] for r in raw["LEG"]] == table["real"], "legs of sector", sector)
    require([r[0][:2] for r in raw["PAIR"]] == table["pairs"], "pairs of sector", sector)
    symmetry = raw["SYMM"][0][1]
    # The first iteration picks the sectors with equal probability.
    require(abs(probability * len(sectors) - 1) < 1e-12, "probability of sector", sector)
    require(symmetry[0] == symmetry[2] == table["symmetry"], "symmetry of", sector, symmetry)
    p_born = [r[1] for r in raw["PBORN"]]
    root_s = p_born[0][0] + p_born[1][0]
    kin = {}
    for (k, *_), v in raw["KIN"]:
        p = [r[1] for r in raw["P"] if r[0][0] == k]
        total = [sum(q[c] * (1 if leg < 2 else -1) for leg, q in enumerate(p)) for c in range(4)]
        require(close(total, [0] * 4, math.sqrt(v[4]), 1e-10), "momentum sum", total)
        for leg, sign in ((0, 1), (1, -1)):
            lab = v[5 + leg] * BEAM
            require(abs(p[leg][0] * math.exp(-sign * v[7]) - lab) <= 1e-9 * lab, "frame of", KIN[k])
        entry = {"v": v}
        if k in (0, 2):
            require(p[i - 1] == [0.0] * 4, "momentum of i in the soft configuration")
            for a, b in zip(p[:i - 1] + p[i:], p_born):
                require(close(a, b, root_s), "soft configuration is not the Born")
        else:
            entry["p"] = p
        kin[KIN[k]] = entry
    for (k, evaluated, *_), (s, sigma) in raw["SIGMA"]:
        require(evaluated == sector, "sigma of point", n, "is that of sector", evaluated)
        kin[KIN[k]].update(S=s, sigma=sigma)
    require(("LINK" in raw) == (table["real"][i - 1] == 21), "links of point", n)
    me2, double, single, qes2, g = raw["BORN"][0][1]
    weights = raw.get("WEIGHT", [])
    require(len(weights) == count, "number of weights")
    scales = {tuple(r[1][4:7]) for r in weights}
    require(len(scales) <= 1, "scales", scales)
    return {
        "n": n, "sector": sector, "nbody_sector": nbody,
        "cuts": [bool(born_ok), bool(event_ok)],
        "probability": probability, "vegas": vegas,
        "xi": xi, "y": y, "phi": phi, "xi_max": xi_max, "delta": delta,
        "symmetry": symmetry, "enhance": raw["ENHANCE"][0][1][0],
        "f_n": raw["PREF_B"][0][1][0], "f": raw["PREF_R"][0][1], "f_deg": raw["PREF_DEG"][0][1],
        "kin": kin,
        "born": {"p": p_born, "me2": me2, "poles": [double, single], "g": g},
        "links": [[k, l, v] for (k, l, *_), (v,) in raw.get("LINK", [])],
        "weights": [[t, s, power, *r[:3], r[7]] for (t, s, power, _), r in weights],
    }, scales


def category(point):
    return {(True, True): "both", (True, False): "born_only",
            (False, True): "event_only"}[tuple(point["cuts"])]


def pattern(ids):
    """The legs with the light flavours renamed in order of appearance."""
    names = {}
    return tuple(math.copysign(names.setdefault(abs(q), len(names) + 1), q) if abs(q) < 6 else q
                 for q in ids)


def select(points, total, event_only, born_only):
    """The first `total` points, with places kept for the rarer ways through the
    cuts and, among those, for xi_min > 0."""
    chosen = []
    for kind, places in (("event_only", event_only), ("born_only", born_only)):
        some = [p for p in points if category(p) == kind]
        some.sort(key=lambda p: p["xi_max"] - p["delta"] <= 1e-9)
        chosen += some[:places]
    rest = [p for p in points if category(p) == "both"]
    chosen += rest[:total - len(chosen)]
    return sorted(chosen, key=lambda p: p["n"])


def in_loop_units(point, value):
    return value / (point["born"]["g"] ** 2 / (8 * math.pi**2) * point["born"]["me2"])


def check_poles(process, points):
    """The double pole is -sum(C) over the coloured Born legs."""
    expected = -8 / 3 if process == "ll" else -17 / 3
    for p in points:
        if p["cuts"][0]:
            double = in_loop_units(p, p["born"]["poles"][0])
            require(abs(double / expected - 1) < 1e-9, "double pole of point", p["n"], double)


def check_scale_dependence(at_mz, elsewhere):
    """The virtual at another Q_ES follows from the poles and beta0 of four flavours."""
    beta0 = (33 - 2 * 4) / 6
    log = 2 * math.log(elsewhere["scales"]["Q_ES"] / at_mz["scales"]["Q_ES"])
    compared = 0
    for name, directory in elsewhere["directories"].items():
        other = {p["n"]: p for p in at_mz["directories"][name]["points"]}
        for q in directory["points"]:
            p = other.get(q["n"])
            if p is None or not q["cuts"][0]:
                continue
            v = [in_loop_units(x, w[3] * x["born"]["g"] ** w[2] / x["f_n"])
                 for x in (p, q) for w in x["weights"] if w[0] == 14]
            double, single = (in_loop_units(p, x) for x in p["born"]["poles"])
            moved = v[0] + (single + beta0) * log + double * log**2 / 2
            require(abs(moved - v[1]) < TOLERANCE_LOOP * 10, "virtual at Q_ES of", name, q["n"],
                    moved, v[1])
            compared += 1
    require(compared, "no point to compare the scale dependence of the virtual at")


def build(work, variants):
    sectors = {}
    for process in dict.fromkeys(v[1] for v in variants):
        root = work / process / "SubProcesses"
        sectors[process] = {d.name: read_sectors(d) for d in sorted(root.glob("P0_*")) if d.is_dir()}
    out = {}
    for name, process, card in variants:
        directories, scales = {}, set()
        for path in sorted((work / "dumps" / name).glob("*.dat")):
            table = sectors[process][path.stem]
            points = []
            for raw in read_dump(path):
                point, s = convert(raw, table)
                points.append(point)
                scales |= s
            census, kept, seen = {}, [], set()
            for k in range(1, len(table) + 1):
                mine = [p for p in points if p["sector"] == k]
                shape = (tuple(table[k - 1]["ij"]), pattern(table[k - 1]["real"]))
                copy = path.stem in COPY_DIRECTORIES or shape in seen
                seen.add(shape)
                kept += select(mine, *(COPY if copy else PLACES[name]))
                census[str(k)] = {
                    "both": sum(category(p) == "both" for p in mine),
                    "born_only": sum(category(p) == "born_only" for p in mine),
                    "event_only": sum(category(p) == "event_only" for p in mine),
                    "xi_min_positive": sum(p["xi_max"] - p["delta"] > 1e-9 for p in mine),
                }
            check_poles(process, kept)
            directories[path.stem] = {"census": census, "points": kept}
        require(directories, "no dump of", name)
        require(len(scales) == 1, name, "has scales", scales)
        out[name] = {
            "process": PROCESSES[process],
            "heavy_loops_in_virtual": process != "llj_nobt",
            "sector_table": process,
            "run_card": dict(kv.split("=") for kv in card.split(",")),
            "scales": dict(zip(("Q_ES", "mu_R", "mu_F"), scales.pop())),
            "directories": directories,
        }
    for one_scale, three_scales in (("llj", "llj_scales"), ("llj_nobt", "llj_nobt_scales")):
        if one_scale in out and three_scales in out:
            check_scale_dependence(out[one_scale], out[three_scales])
    source = ("aMC@NLO (MadGraph 3.7.1, the pinned mg5amcnlo tree) with "
              "patches/fks-point-dump.patch; model loop_sm, four massless flavours")
    points = {
        "description": "The FKS subtraction of aMC@NLO at single phase-space points. Written by "
                       "validation/madgraph/gen_fks_points.sh.",
        "source": source,
        "cards": "validation/nlo/amcatnlo/{dy13_m60_120_mu_mz_run_card.dat,param_card.dat,"
                 "dy13_m60_120_mu_mz_cuts.f}: 13 TeV, 60 < m(e+ e-) < 120 GeV; each variant's "
                 "`run_card` states what it replaces",
        "pdf": "NNPDF23_lo_as_0130_qed (LHAPDF 247000), member 0",
        "fks_parameters": "a = b = 1.5 in S_ij, xi_cut = 0.5, delta = 1 (the collinear "
                          "subtraction covers the whole range of y)",
        "records": POINT_RECORDS,
        "notes": POINT_NOTES,
        "variants": out,
    }
    table = {
        "description": "The FKS sectors of aMC@NLO's generated code, per subprocess directory. "
                       "Written by validation/madgraph/gen_fks_points.sh.",
        "source": source,
        "records": SECTOR_RECORDS,
        "processes": sectors,
    }
    return {"points.json": points, "sectors.json": table}


# ── writing and comparing ────────────────────────────────────────────────────

def rounded(x, *where):
    if isinstance(x, float):
        return fmt(x, *where)
    if isinstance(x, dict):
        return {k: rounded(v, *where, k) for k, v in x.items()}
    if isinstance(x, (list, tuple)):
        return [rounded(v, *where, f"[{k}]") for k, v in enumerate(x)]
    return x


def dump(x, indent=0):
    """JSON with one point or one sector to a line."""
    pad = " " * (indent + 1)
    if isinstance(x, dict) and not {"n", "ij", "both"} & x.keys():
        body = ",\n".join(f"{pad}{json.dumps(k)}: {dump(v, indent + 1)}" for k, v in x.items())
        return "{\n" + body + "\n" + " " * indent + "}"
    if isinstance(x, list) and x and isinstance(x[0], (dict, str)):
        return "[\n" + ",\n".join(pad + dump(v, indent + 1) for v in x) + "\n" + " " * indent + "]"
    return json.dumps(x, separators=(",", ":"), ensure_ascii=False, allow_nan=False)


class Comparison:
    def __init__(self):
        self.worst = {}
        self.count = 0

    def numbers(self, where, a, b, scale, tol):
        self.count += 1
        size = max(abs(a), abs(b), scale)
        err = abs(a - b) / size if size else 0.0
        field = re.sub(r"\[\d+\]|/P0_\w+", "", "/".join(where[-3:]))
        if err >= self.worst.get(field, (-1,))[0]:
            self.worst[field] = (err, tol, "/".join(where))

    def walk(self, a, b, where=(), scale=0.0, tol=TOLERANCE):
        name = "/".join(where)
        number = lambda v: isinstance(v, (int, float)) and not isinstance(v, bool)
        if number(a) and number(b) and (isinstance(a, float) or isinstance(b, float)):
            self.numbers(where, a, b, scale, tol)
        elif isinstance(a, dict) and isinstance(b, dict):
            require(a.keys() == b.keys(), name, "has other entries")
            for k in a:
                real = where[-1:] == ("event",) and k == "sigma"
                self.walk(a[k], b[k], where + (k,), 0.0, TOLERANCE_REAL if real else tol)
        elif isinstance(a, list) and isinstance(b, list):
            require(len(a) == len(b), name, "has another length")
            floats = [abs(v) for v in a if isinstance(v, float)]
            if where[-1] == "weights" and a and a[0] and isinstance(a[0], list):
                for k, (u, v) in enumerate(zip(a, b)):
                    loose = (TOLERANCE_LOOP if u[0] in LOOP_TYPES else
                             TOLERANCE_REAL if u[0] == REAL_TYPE else tol)
                    require(u[:3] == v[:3], name, k)
                    self.walk(u[3:6], v[3:6], where + (f"type {u[0]}",), max(map(abs, u[3:6])), loose)
                    self.walk(u[6:], v[6:], where + (f"type {u[0]} pb",), 0.0, loose)
                return
            # The components of a momentum and the degenerate prefactors are held
            # to their largest one: f_3 is a difference that vanishes for
            # xi_max >= xi_cut, up to rounding.
            if floats and ("p" in where or where[-1] == "f_deg"):
                scale = max(floats)
            for k, (u, v) in enumerate(zip(a, b)):
                self.walk(u, v, where + (f"[{k}]",), scale, tol)
        else:
            require(a == b, name, "was", a, "is", b)


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("variants", nargs="+", metavar="NAME:PROCESS:KEY=VALUE,...")
    parser.add_argument("--work", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--verbose", action="store_true",
                        help="with --check, print the worst difference of every field")
    args = parser.parse_args()
    documents = {k: rounded(v, k) for k, v in
                 build(args.work, [v.split(":") for v in args.variants]).items()}
    failed = False
    for name, doc in documents.items():
        path = args.out / name
        if not args.check:
            args.out.mkdir(parents=True, exist_ok=True)
            path.write_text(dump(doc) + "\n")
            print(f"wrote {path.name}: {path.stat().st_size // 1024} kB")
            continue
        comparison = Comparison()
        comparison.walk(json.loads(path.read_text(), parse_constant=strict(name)), doc)
        for field, (err, tol, where) in sorted(comparison.worst.items()):
            if args.verbose:
                print(f"  {field:40s} {err:.1e} of {tol:.0e}")
            if err > tol:
                failed = True
                print(f"!!! {where}: differs by {err:.1e}, allowed {tol:.0e}")
        err, _, where = max(comparison.worst.values(), default=(0.0, 0, "-"),
                            key=lambda w: w[0] / w[1])
        print(f"{name}: {comparison.count} numbers compared, worst relative difference {err:.1e} "
              f"({where})")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    try:
        main()
    except Failure as e:
        sys.exit(f"!!! {e}")
