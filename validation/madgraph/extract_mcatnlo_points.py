"""Turn the records of patches/mc-counterterm-dump.patch into the banked file.

`gen_mcatnlo_points.sh` runs aMC@NLO in event mode with the dump on and calls
this script to

    extract  read each run's `vg_mc_dump.dat` (and the fixed-order replay of the
             same points), keep a few points per Born class, write the JSON
    replay   write `vg_mc_replay.in`, the points for the fixed-order program
    compare  compare two such files, value by value

The names of the JSON's fields and the traps in reading them are in
validation/nlo/mcatnlo/README.md.
"""

import argparse
import json
import re
import sys
from pathlib import Path

FIELDS = {
    "POINT": (("index", "n_groups"), ("vegas_wgt", "group_volume")),
    "SECTOR": (
        ("sector", "i", "j", "born_passes_cuts", "real_passes_cuts"),
        ("xi", "y"),
    ),
    "KIN": ((), ("s_real", "s_born", "x1_real", "x2_real", "x1_born", "x2_born", "boost", "pt_hardness")),
    "PREF": ((), ("f_r", "f_s", "f_c", "f_sc", "f_dc", "f_mc_s", "f_mc_h", "f_s_mc", "f_c_mc", "f_sc_mc")),
    "BORN": ((), ("born", "born_tilde", "iden_comp")),
    "DRAW": (("ileg",), ("r", "q_mc", "ref_scale", "scale_min", "scale_max", "emsca")),
    "PTHARD": ((), ("pt_hardness", "shower_s")),
    "PARTNER": (
        ("n", "partner", "father", "ileg", "live"),
        (
            "s", "xi", "y", "m2_recoil", "w2", "father_dot_partner", "q_mc", "z", "xi_shower", "jacobian",
            "kernel", "kernel_azimuthal", "g_soft", "g_coll", "g_azi", "wcc", "scale_min", "scale_max",
            "damping", "no_emission",
        ),
    ),
    "FLOW": (("n", "flow", "n_p"), ("born_bar", "born_bar_tilde", "mc")),
    "PICKPART": (("partner",), ("r", "emsca")),
    "LUM": (("n",), ("z", "factor", "h_ij", "x1", "x2", "g")),
    "REAL": ((), ("s_ij", "real", "no_emission", "g")),
    "CT": (("limit",), ("s_ij", "real", "replace", "g")),
    "SCALUP": (
        ("index", "h_event", "calls"),
        ("scalup", "emsca", "scale_max", "shower_s", "shower_h", "ref_h"),
    ),
    "SPICK": (("sector",), ("r_fold", "r_sector", "scale")),
    "WEIGHT": (
        ("n", "type", "sector", "h_event", "g_power"),
        ("c0", "c_mur", "c_muf", "g", "q_es", "mu_r", "mu_f", "x1", "x2", "pb", "shower_scale"),
    ),
    "MINT": ((), ("abs", "signed", "n1_body")),
}


# The same for every colour partner of a sector.
SHARED = (
    "father", "ileg", "s", "m2_recoil", "w2", "q_mc", "z", "xi_shower", "jacobian", "g_soft", "g_coll", "g_azi",
    "scale_min", "scale_max", "no_emission",
)
# The same for every weight of a run with fixed scales; kept once per file.
FIXED = ("g", "q_es", "mu_r", "mu_f")

# The long lists are stored as rows; these name the columns.
WEIGHT_FIELDS = ("n", "type", "sector", "h_event", "g_power", "c0", "c_mur", "c_muf", "x1", "x2", "pb", "shower_scale")
FIXED_ORDER_FIELDS = ("type", "sector", "pb")


def records(path):
    with open(path) as handle:
        for line in handle:
            word = line.split()
            ni, nr = int(word[1]), int(word[2])
            ints = [int(w) for w in word[3 : 3 + ni]]
            reals = [float(w) for w in word[3 + ni :]]
            if len(reals) != nr:
                raise ValueError(f"{path}: truncated record {line[:60]!r}")
            yield word[0], ints, reals


def named(key, ints, reals):
    ik, rk = FIELDS[key]
    if len(ik) != len(ints) or len(rk) != len(reals):
        raise ValueError(f"{key}: {len(ints)} integers and {len(reals)} reals")
    return dict(zip(ik, ints)) | dict(zip(rk, reals))


def read_dump(path):
    """Every point of a dump, as nested dictionaries, in the order written."""
    points = []
    sector = None
    for key, ints, reals in records(path):
        if key == "POINT":
            point = named(key, ints, reals) | {"n_body": {"scales": []}, "sectors": [], "weights": [], "merged": []}
            points.append(point)
            sector = None
        elif key == "GROUP":
            point["group"] = ints
        elif key == "X":
            point["x"] = reals
        elif key == "SECTOR":
            sector = named(key, ints, reals) | {
                "momenta": [], "born_momenta": [], "draws": [], "partners": [], "limits": [], "scales": [],
            }
            point["sectors"].append(sector)
        elif key == "PDG":
            sector["pdg"] = ints
        elif key in ("KIN", "PREF"):
            sector[{"KIN": "kinematics", "PREF": "prefactors"}[key]] = named(key, ints, reals)
        elif key == "P":
            sector["momenta"].append(reals)
        elif key == "PBORN":
            sector["born_momenta"].append(reals)
        elif key == "BORN":
            sector["born"] = named(key, ints, reals) | {"jamp2": [], "leading": []}
        elif key == "JAMP":
            sector["born"]["jamp2"].append(reals[0])
            sector["born"]["leading"].append(ints[1])
        elif key == "DRAW":
            home = sector["draws"] if sector is not None else point["n_body"].setdefault("draws", [])
            home.append(named(key, ints, reals))
        elif key == "PARTNER":
            partner = named(key, ints, reals)
            shared = {k: partner.pop(k) for k in SHARED}
            if sector.setdefault("shower", shared) != shared:
                raise ValueError("partners of one sector disagree on " + ", ".join(SHARED))
            partner.pop("n")
            sector["partners"].append(partner | {"flows": []})
        elif key == "FLOW":
            flow = named(key, ints, reals)
            sector["partners"][flow.pop("n") - 1]["flows"].append(flow)
        elif key == "MCSUM":
            for partner, value in zip(sector["partners"], reals):
                partner["mc"] = value
        elif key == "LUM":
            lum = named(key, ints, reals)
            sector["partners"][lum.pop("n") - 1]["luminosity"] = lum
        elif key in ("PTHARD", "PICKPART", "REAL"):
            sector[{"PTHARD": "pt_hard", "PICKPART": "partner_draw", "REAL": "real"}[key]] = named(key, ints, reals)
        elif key == "CT":
            sector["limits"].append(named(key, ints, reals))
        elif key == "SCALUP":
            (sector if sector is not None else point["n_body"])["scales"].append(named(key, ints, reals))
        elif key == "SPICK":
            point["s_scale_draw"] = named(key, ints, reals)
        elif key == "WEIGHT":
            point["weights"].append(named(key, ints, reals))
        elif key == "MERGED":
            point["merged"].append({"into": ints[0], "from": ints[1:], "per_flavour_pb": reals})
        elif key == "MINT":
            point["mint"] = named(key, ints, reals)
        else:
            raise ValueError(f"unknown record {key}")
    # An aborted run leaves an unfinished last point.
    return [p for p in points if "mint" in p and p["weights"]]


def features(point):
    """What a point exercises; the selection covers each of these."""
    out = {("group", tuple(point["group"]))}
    for s in point["sectors"]:
        # Sectors that differ in quark flavour only count as one.
        tag = (s["j"], s["pdg"][s["i"] - 1] == 21, s["pdg"][s["j"] - 1] == 21)
        out.add((tag, "real cut" if not s["real_passes_cuts"] else "real kept"))
        for scale in s["scales"]:
            if scale["h_event"] and scale["shower_h"] < scale["scalup"] < scale["scale_max"]:
                out.add((tag, "H scale from the draw"))
        if "pt_hard" in s:
            out.add((tag, "pt_hard"))
        for limit in s["limits"]:
            if limit["replace"] > 0:
                out.add((tag, "replaced", limit["limit"]))
        shower = s.get("shower")
        if shower:
            if s["j"] > 2 and s["xi"] < 1e-5:
                out.add((tag, "soft variables"))
            if s["j"] > 2 and s["xi"] >= 1e-5 and 1 - s["y"] < 1e-5:
                out.add((tag, "collinear variables"))
            if any(p["live"] and p["kernel"] == 0 for p in s["partners"]):
                out.add((tag, "no kernel"))
            if any(p.get("luminosity", {}).get("factor") == 0 for p in s["partners"]):
                out.add((tag, "momentum fraction above one"))
            if shower["g_azi"] > 0:
                out.add((tag, "azimuthal"))
            if 0 < shower["no_emission"] < 1:
                out.add((tag, "partial no-emission"))
        for p in s["partners"]:
            out.add((tag, "live" if p["live"] else "dead", p["partner"]))
            if p["kernel_azimuthal"] != 0:
                out.add((tag, "azimuthal kernel", p["partner"]))
            if 0 < p["damping"] < 1:
                out.add((tag, "damped"))
    return out


def select(points, per_group):
    """Few points that together have every feature, then more until each group has `per_group`."""
    traits = [features(p) for p in points]
    missing = set().union(*traits)
    chosen, count = set(), {}
    while missing:
        best = max(range(len(points)), key=lambda k: (len(traits[k] & missing), -k))
        chosen.add(best)
        missing -= traits[best]
    for k in sorted(chosen):
        group = tuple(points[k]["group"])
        count[group] = count.get(group, 0) + 1
    for k, point in enumerate(points):
        group = tuple(point["group"])
        if k not in chosen and count.get(group, 0) < per_group:
            chosen.add(k)
            count[group] = count.get(group, 0) + 1
    return [points[k] for k in sorted(chosen)]


def write_replay(points, path):
    with open(path, "w") as out:
        for point in points:
            for s in point["group"]:
                out.write(f"{s} {len(point['x'])}\n")
                values = [point["vegas_wgt"], point["group_volume"], *point["x"]]
                out.write(" ".join(f"{v:.17e}" for v in values) + "\n")


N_BODY = (2, 3, 14, 15)


def read_replay(points, path):
    """Attach the fixed-order program's contributions to each point.

    It evaluates one sector at a time and the n-body part each time; the n-body
    part is kept from the group's first sector, the one event mode takes it from.
    """
    blocks = []
    with open(path) as handle:
        for line in handle:
            word = line.split()
            if word[0] == "POINT":
                blocks.append([])
            else:
                blocks[-1].append({"type": int(word[1]), "sector": int(word[2]), "pb": float(word[3])})
    if len(blocks) != sum(len(p["group"]) for p in points):
        raise ValueError(f"{path}: {len(blocks)} evaluations for {len(points)} points")
    it = iter(blocks)
    for point in points:
        point["fixed_order"] = []
        for k, _ in enumerate(point["group"]):
            point["fixed_order"] += [w for w in next(it) if k == 0 or w["type"] not in N_BODY]


def fortran_data(text, name):
    """`DATA (NAME(k,I,  n),I=1, m)/.../` lines, keyed by (k, n) or (n,)."""
    out = {}
    pattern = rf"DATA \({name}\(([^)]*)\),I=1,\s*\d+\)/([^/]*)/"
    for index, values in re.findall(pattern, text, re.S):
        key = tuple(int(i) for i in index.replace("I", " ").replace(",", " ").split())
        out[key] = [int(v) for v in values.replace("$", " ").replace(",", " ").split()]
    return out


def share_born(point):
    """The sectors of a group share the n-body variables, hence the Born momenta."""
    born = [s.pop("born_momenta") for s in point["sectors"]]
    if any(b != born[0] for b in born):
        raise ValueError(f"point {point['index']}: the Born momenta differ between sectors")
    return {"born_momenta": born[0]}


# Inputs of a comparison, some of them near a singular limit, are kept in full.
FULL = {"x", "vegas_wgt", "group_volume", "momenta", "born_momenta", "xi", "y", "r", "r_fold", "r_sector"}


def rounded(value):
    if isinstance(value, dict):
        return {k: v if k in FULL else rounded(v) for k, v in value.items()}
    if isinstance(value, (list, tuple)):
        return [rounded(v) for v in value]
    return float(f"{value:.12e}") if isinstance(value, float) else value


def born_class(pdir):
    text = (pdir / "born_leshouche.inc").read_text()
    text = re.sub(r"\n     \S", " ", text)
    pdg = fortran_data(text, "IDUP")
    colour = fortran_data(text, "ICOLUP")
    flows = sorted({n for (_, n) in colour})
    return {
        "born_flavours": [pdg[k] for k in sorted(pdg)],
        "flows": [[list(pair) for pair in zip(colour[(1, n)], colour[(2, n)])] for n in flows],
    }


def extract(args):
    out = json.loads(Path(args.meta).read_text())
    out["runs"] = []
    scales = set()
    for run in args.runs:
        pdir, work = Path(run).parent, Path(run)
        points = select(read_dump(work / "vg_mc_dump.dat"), args.per_group)
        read_replay(points, work / "vg_mc_replay.out")
        scales |= {tuple(w[k] for k in FIXED) for p in points for w in p["weights"]}
        for point in points:
            point["weights"] = [[w[k] for k in WEIGHT_FIELDS] for w in point["weights"]]
            point["fixed_order"] = [[w[k] for k in FIXED_ORDER_FIELDS] for w in point["fixed_order"]]
        out["runs"].append(
            {"process": pdir.parent.parent.name, "subprocess": pdir.name} | born_class(pdir) | {"points": [rounded(p | share_born(p)) for p in points]}
        )
    if len(scales) != 1:
        raise ValueError(f"the scales are not fixed: {scales}")
    out["scales"] = dict(zip(FIXED, scales.pop()))
    out["weight_fields"] = WEIGHT_FIELDS
    out["fixed_order_fields"] = FIXED_ORDER_FIELDS
    Path(args.output).write_text(compact(out))


def compact(value):
    """JSON with one line per record, so that the file diffs and stays small."""
    out = [json.dumps({k: v for k, v in value.items() if k != "runs"}, indent=1)[:-2], ',\n "runs": [\n']
    for i, run in enumerate(value["runs"]):
        head = {k: v for k, v in run.items() if k != "points"}
        out.append("  " + json.dumps(head)[:-1] + ', "points": [\n')
        out.append(",\n".join("   " + json.dumps(p, separators=(",", ":")) for p in run["points"]))
        out.append("\n  ]}" + (",\n" if i + 1 < len(value["runs"]) else "\n"))
    out.append(" ]\n}\n")
    return "".join(out)


def walk(a, b, path=""):
    if isinstance(a, dict) and isinstance(b, dict):
        if a.keys() != b.keys():
            yield path, sorted(a.keys() ^ b.keys()), None
            return
        for k in a:
            yield from walk(a[k], b[k], f"{path}/{k}")
    elif isinstance(a, list) and isinstance(b, list):
        if len(a) != len(b):
            yield path, len(a), len(b)
            return
        for i, (u, v) in enumerate(zip(a, b)):
            yield from walk(u, v, f"{path}/{i}")
    else:
        yield path, a, b


# Weights are differences of larger terms and momentum components can vanish, so
# a value is compared against its own size or, failing that, the list it is in.
def compare(args):
    a, b = (json.loads(Path(p).read_text()) for p in (args.committed, args.fresh))
    worst, bad, n = 0.0, [], 0
    scale = {}
    for path, u, v in walk(a, b):
        if isinstance(u, float) or isinstance(v, float):
            if not isinstance(v, (int, float)):
                bad.append((path, u, v))
                continue
            n += 1
            parent = path.rsplit("/", 1)[0]
            scale[parent] = max(scale.get(parent, 0.0), abs(u)) if "momenta" in parent else abs(u)
            if u == v:
                continue
            size = max(scale[parent], abs(v), 1e-300)
            off = abs(u - v) / size
            worst = max(worst, off)
            if off > args.tolerance:
                bad.append((path, u, v))
        elif u != v:
            bad.append((path, u, v))
    print(f"{n} numbers compared, largest relative difference {worst:.2e}")
    for path, u, v in bad[:20]:
        print(f"!!! {path}: {u} against {v}")
    if bad or n == 0:
        sys.exit(f"!!! {len(bad)} of the values differ by more than {args.tolerance}")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = parser.add_subparsers(required=True)
    p = sub.add_parser("replay")
    p.add_argument("--per-group", type=int, default=6)
    p.add_argument("runs", nargs="+")
    p.set_defaults(func=lambda a: [
        write_replay(select(read_dump(Path(r) / "vg_mc_dump.dat"), a.per_group), Path(r) / "vg_mc_replay.in")
        for r in a.runs
    ])
    p = sub.add_parser("extract")
    p.add_argument("--per-group", type=int, default=6)
    p.add_argument("--meta", required=True)
    p.add_argument("--output", required=True)
    p.add_argument("runs", nargs="+")
    p.set_defaults(func=extract)
    p = sub.add_parser("compare")
    p.add_argument("--tolerance", type=float, default=1e-8)
    p.add_argument("committed")
    p.add_argument("fresh")
    p.set_defaults(func=compare)
    args = parser.parse_args()
    args.func(args)


if __name__ == "__main__":
    main()
