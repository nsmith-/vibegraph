"""Evaluate the Pythia 8 matching formulae at the banked points.

Every quantity is computed here from the momenta, the flavours, the Born's
colour flows and the values upstream of it in the matching, and compared with
what aMC@NLO printed. The formulae are those of
research/kb/sprints/fxfx-drell-yan/sessions/S2-report.md with the corrections of
R2-report.md; nothing is read from MadGraph's code.

It takes as given: |M|² (`real`, `born`, `jamp2`), the spin-correlated Born
(`born_tilde`), S_ij, the FKS limits and prefactors, and the parton densities.

    python3 validation/madgraph/check_mcatnlo_points.py [FILE...]
"""

import json
import math
import sys
from collections import defaultdict
from pathlib import Path

CA, CF, TR = 3.0, 4.0 / 3.0, 0.5
# Below these the program uses the leading terms of the shower variables, and sets
# the kernel to zero.
NEAR_VARIABLES = 1e-5
NO_KERNEL = 1e-6
FROZEN = 3.0  # lowest shower scale
SQRT_S = 13000.0

# Per quantity: comparisons, those with a nonzero reference, largest deviation, where.
worst = defaultdict(lambda: [0, 0, 0.0, None])


def check(name, mine, theirs, where, size=None):
    size = max(abs(theirs), abs(mine), size or 0.0)
    off = abs(mine - theirs) / size if size else 0.0
    row = worst[name]
    row[0] += 1
    row[1] += theirs != 0
    if not off <= row[2]:
        row[2], row[3] = off, (where, mine, theirs)


def dot(p, q):
    return p[0] * q[0] - p[1] * q[1] - p[2] * q[2] - p[3] * q[3]


def transverse(p):
    return math.hypot(p[1], p[2])


def smooth(t, power):
    """1 at t = 0 and 0 at t = 1."""
    return (1 - t) ** power / (t**power + (1 - t) ** power)


def g_function(w):
    t = (abs(w) - 0.9) / 0.1
    return 1.0 if t <= 0 else 0.0 if abs(w) >= 0.99 else smooth(t, 2)


def no_emission(q):
    return 0.0 if q <= 0.5 else 1.0 if q > 10 else smooth((10 - q) / 9.5, 4)


def splitting(father, z):
    """(1-z) P(z) and the azimuthal (1-z) Q(z) of father -> j(z) + i(1-z).

    `father` names the pair (kind of splitting, spacelike)."""
    kind, spacelike = father
    if kind == "g_gg":
        p = 2 * CA * ((1 - z) ** 2 / z + z + z * (1 - z) ** 2)
        q = -4 * CA * (1 - z) ** 2 / z if spacelike else -4 * CA * z * (1 - z) ** 2
    elif kind == "g_qq":
        p = TR * (z**2 + (1 - z) ** 2) * (1 - z)
        q = 0.0 if spacelike else 4 * TR * z * (1 - z) ** 2
    elif kind == "q_qg":
        p, q = CF * (1 + z**2), 0.0
    else:
        p = CF * (1 + (1 - z) ** 2) * (1 - z) / z
        q = -4 * CF * (1 - z) ** 2 / z if spacelike else 0.0
    return p, q


def split_kind(pdg_i, pdg_j, initial):
    """Splitting whose daughter of fraction z is j (timelike) or the Born leg (spacelike)."""
    i_gluon, j_gluon = pdg_i == 21, pdg_j == 21
    if initial:
        # incoming j splits into the Born leg and the outgoing i
        if j_gluon:
            return "g_gg" if i_gluon else "g_qq"
        return "q_qg" if i_gluon else "q_gq"
    if i_gluon:
        return "g_gg" if j_gluon else "q_qg"
    return "q_gq" if j_gluon else "g_qq"


def kt_scales(partons):
    """Exclusive-kT merging scales, R = 1, largest first (running maximum)."""
    legs = [list(p) for p in partons]
    found = []
    while legs:
        best = None
        for a, p in enumerate(legs):
            pt = transverse(p)
            options = [(pt * pt, a, None)]
            for b in range(a):
                q = legs[b]
                dy = 0.5 * math.log((p[0] + p[3]) * (q[0] - q[3]) / ((p[0] - p[3]) * (q[0] + q[3])))
                dphi = abs(math.atan2(p[2], p[1]) - math.atan2(q[2], q[1]))
                dphi = min(dphi, 2 * math.pi - dphi)
                options.append((min(pt, transverse(q)) ** 2 * (dy * dy + dphi * dphi), a, b))
            best = min([best, *options] if best else options, key=lambda o: o[0])
        d, a, b = best
        found.append(max(d, found[-1] if found else 0.0))
        if b is None:
            legs.pop(a)
        else:
            legs[b] = [u + v for u, v in zip(legs[a], legs[b])]
            legs.pop(a)
    return [math.sqrt(d) for d in reversed(found)]


def coloured(pdg):
    return pdg == 21 or abs(pdg) <= 6


def scale_range(born):
    """Reference scale and window of the random shower scale."""
    ref = max(0.5 * sum(transverse(p) for p in born[2:]), 30.0)
    low = max(0.1 * ref, 10.0)
    high = min(max(ref, low + 20.0), SQRT_S)
    return ref, min(low, high), high


def draw(r, low, high, q):
    if r < 0:
        return high
    root = math.sqrt(r) / (math.sqrt(r) + math.sqrt(1 - r))
    return high if q >= high else low + root * (high - low)


def shower_variables(s, xi, y, initial, m2, w2):
    x = 1 - xi
    if initial:
        return x, s * xi * xi * (1 - y) / 2, s * xi * xi / 2
    if xi < NEAR_VARIABLES:
        return 1 - s * xi / (s - m2), s * xi**2 * (1 - y) / 2, s**2 * xi**2 / (2 * (s - m2))
    if 1 - y < NEAR_VARIABLES:
        r = (s * x - m2) / (s - m2)
        return (r + (1 - y) * xi**2 * s * r / (2 * (s - m2)), s * xi**2 * (1 - y) * r**2 / 2,
                s**2 * xi**2 * r**2 / (2 * (s - m2)))
    z = 1 - s * xi / (s + w2 - m2)
    dw2 = 2 * xi * (s * x - m2) / (1 + y + x * (1 - y)) ** 2
    return z, z * (1 - z) * w2, s / (s + w2 - m2) * dw2 * z * (1 - z)


def alive(initial, z, xi_sh, s, m2, w2, q, scale_max, shower_s, dipole2):
    if initial:
        a = xi_sh / (4 * z * s)
        limit = scale_max
        inside = z <= 1 - math.sqrt(xi_sh / (z * s)) * (math.sqrt(1 + a) - math.sqrt(a))
    else:
        gap = math.sqrt(s) - math.sqrt(m2)
        limit = min(scale_max, math.sqrt(dipole2) / 2, gap / 2)
        inside = True
        for b in (1 - 4 * s * w2 / (s - m2 + w2) ** 2, 1 - 4 * xi_sh / gap**2):
            if b < 0:
                return False
            inside = inside and (1 - math.sqrt(b)) / 2 <= z <= (1 + math.sqrt(b)) / 2
    return inside and q <= max(min(limit, shower_s), FROZEN)


def partners_of(flows, leading, father):
    """{partner: {flow: number of colour lines shared with the father}} (1-based legs)."""
    out = defaultdict(dict)
    for f, flow in enumerate(flows, 1):
        if not leading[f - 1]:
            continue
        for leg, labels in enumerate(flow, 1):
            shared = {c for c in labels if c} & {c for c in flow[father - 1] if c}
            if leg != father and shared:
                out[leg][f] = len(shared)
    return out


def check_sector(point, run, sector, coupling):
    where = f"{run['subprocess']} point {point['index']} sector {sector['sector']}"
    p, born, pdg = sector["momenta"], point["born_momenta"], sector["pdg"]
    i, j = sector["i"], sector["j"]
    physical = p[0][0] > 0
    initial = j <= 2
    shower_s, shower_h, ref_h, hardness = born_scales(sector, born, physical)
    mine = {}
    if "shower" in sector:
        sh = sector["shower"]
        father = min(i, j)
        check("father", father, sh["father"], where)
        pi, pj = p[i - 1], p[j - 1]
        s = 2 * dot(p[0], p[1])
        check("s", s, sh["s"], where)
        w2 = 2 * dot(pi, pj)
        rest = [p[0][k] + p[1][k] - pi[k] - pj[k] for k in range(4)]
        m2 = 0.0 if initial else dot(rest, rest)
        if not initial:
            check("w2", w2, sh["w2"], where, s * 1e-6)
            check("recoil mass squared", m2, sh["m2_recoil"], where)
            # Both are differences of large numbers near a limit; go on with the same ones.
            w2, m2 = sh["w2"], sh["m2_recoil"]
        xi, y = sector["xi"], sector["y"]
        check("xi from momenta", 2 * dot(pi, [u + v for u, v in zip(p[0], p[1])]) / s, xi, where)
        z, xi_sh, jac = shower_variables(s, xi, y, initial, m2, w2)
        check("z", z, sh["z"], where)
        check("xi_shower", xi_sh, sh["xi_shower"], where)
        check("Jacobian", jac, sh["jacobian"], where)
        # For an outgoing emitter from z and the exact w2, also where xi_sh is a limit form.
        exact = s * xi * (1 - y) * (1 - xi - m2 / s) / (2 - xi * (1 - y))
        q = math.sqrt(xi_sh if initial else z * (1 - z) * exact)
        check("q_MC", q, sh["q_mc"], where)
        gluon_i = pdg[i - 1] == 21
        gs = g_function(1 - xi) if gluon_i else 1.0
        gc, ga = g_function(y), 1 - g_function(y)
        pi_ne = no_emission(q)
        check("G_soft", gs, sh["g_soft"], where, 1)
        check("G_coll", gc, sh["g_coll"], where, 1)
        check("G_azi", ga, sh["g_azi"], where, 1)
        check("no-emission factor", pi_ne, sh["no_emission"], where, 1)
        ref, low, high = scale_range(born)
        check("scale window", low, sh["scale_min"], where)
        check("scale window", high, sh["scale_max"], where)
        kind = split_kind(pdg[i - 1], pdg[j - 1], initial)
        ap, qq = (v * coupling**2 / (1 - z) for v in splitting((kind, initial), z))
        x = 1 - xi
        lines = 2 if (kind == "g_gg" or (kind == "g_qq" and not initial) or (kind == "q_gq" and initial)) else 1
        if initial:
            front = 4 / (s * lines) * (1 - y) * (1 - x) / x
        else:
            x_ij = 2 * (1 - m2 / s - xi) / (2 - xi * (1 - y))
            front = 2 / (s * lines) * (2 - xi * (1 - y)) / x_ij * (1 - m2 / s) * xi * (1 - y)
        kernel, kernel_azi = front * jac * ap / xi_sh, front * jac * qq / xi_sh
        b = sector["born"]
        total = sum(v for v, l in zip(b["jamp2"], b["leading"]) if l)
        links = partners_of(run["flows"], b["leading"], father)
        check("set of partners", sorted(links) == sorted(q["partner"] for q in sector["partners"]), True, where)
        h_ij = 1.0
        if not initial and gluon_i and pdg[j - 1] == 21:
            h_ij = h_damp(pi[0] / (pi[0] + pj[0]))
        for partner in sector["partners"]:
            leg = partner["partner"]
            here = f"{where} partner {leg}"
            dipole = 2 * dot(born[father - 1], born[leg - 1])
            check("father.partner", dipole / 2, partner["father_dot_partner"], here)
            live = alive(initial, z, xi_sh, s, m2, w2, q, high, shower_s, dipole)
            check("dead zone", live, bool(partner["live"]), here)
            k, ka = (kernel * gs, kernel_azi * gs * ga) if live and xi >= NO_KERNEL else (0.0, 0.0)
            tag = f"{'initial' if initial else 'final'} {kind}"
            check(f"kernel, {tag}", k, partner["kernel"], here)
            check(f"azimuthal kernel, {tag}", ka, partner["kernel_azimuthal"], here)
            t = min(max((q - low) / (high - low), 0.0), 1.0)
            damping = smooth(t, 2)
            check("damping D", damping, partner["damping"], here, 1)
            mc = 0.0
            check("flows of a partner", sorted(links[leg]) == sorted(f["flow"] for f in partner["flows"]), True, here)
            for flow in partner["flows"]:
                n = flow["flow"]
                share = b["jamp2"][n - 1] / total * b["iden_comp"]
                check("Born of a flow", share * b["born"], flow["born_bar"], here)
                check("azimuthal Born of a flow", share * b["born_tilde"], flow["born_bar_tilde"], here, 1e-6 * b["born"])
                check("lines shared", links[leg][n], flow["n_p"], here)
                value = damping * links[leg][n] * (k * share * b["born"] + ka * share * b["born_tilde"])
                check("counterterm of a flow", value, flow["mc"], here, abs(damping * k * share * b["born"]))
                mc += value
            mine[leg] = mc * pi_ne
            check("counterterm", mine[leg], partner["mc"], here, abs(damping * k * b["born"]))
            if "luminosity" in partner:
                lum, kin = partner["luminosity"], sector["kinematics"]
                x1, x2 = kin["x1_born"], kin["x2_born"]
                if initial:
                    x1, x2 = (x1 / z, x2) if j == 1 else (x1, x2 / z)
                check("density arguments", x1, lum["x1"], here)
                check("density arguments", x2, lum["x2"], here)
                check("H_ij", h_ij, lum["h_ij"], here)
                check("density factor", float(max(x1, x2) <= 1), lum["factor"], here)
    # Where the cuts leave no Born, the fields named after it hold the real event's values.
    if initial and physical and sector["born_passes_cuts"]:
        check("s of the Born", 2 * dot(born[0], born[1]), sector["kinematics"]["s_born"], where)
        kin, xi, y = sector["kinematics"], sector["xi"], sector["y"]
        w = math.sqrt((2 - xi * (1 + y)) / (2 - xi * (1 - y)))
        up, down = kin["x1_born"] / w / math.sqrt(1 - xi), kin["x2_born"] * w / math.sqrt(1 - xi)
        if j == 2:
            up, down = kin["x1_born"] * w / math.sqrt(1 - xi), kin["x2_born"] / w / math.sqrt(1 - xi)
        check("momentum fractions of the real event", up, kin["x1_real"], where)
        check("momentum fractions of the real event", down, kin["x2_real"], where)
    check_scales(point, sector, mine, shower_s, shower_h, ref_h, hardness, where)
    check_weights(point, sector, coupling, where)


def h_damp(z):
    if z < 0.01:
        return 1.0
    if z > 0.99:
        return 0.0
    return smooth((z - 0.01) / 0.98, 2)


def born_scales(sector, born, physical):
    """shower_S, shower_H, ref_H and the hardness of the emission, before the random scale."""
    pdg, kin = sector["pdg"], sector["kinematics"]
    p = sector["momenta"]
    jets = [k for k in range(2, len(pdg)) if coloured(pdg[k])]
    root_s = math.sqrt(kin["s_born"])
    if len(jets) == 1:
        pt = transverse(p[jets[0]]) if physical else 0.0
        return root_s, math.sqrt(kin["s_real"]) - pt, 0.0, 0.0
    # coloured Born legs are those left after i is removed; the leptons are 3 and 4 or keep their slots
    born_jets = [k for k in range(2, len(born)) if k in jets]
    shower_s = kt_scales([born[k] for k in born_jets])[-1]
    if not physical:
        return shower_s, shower_s, shower_s, 0.0
    d = kt_scales([p[k] for k in jets])
    return shower_s, d[-2] - d[-1] / 2, d[-2], d[-1]


def check_scales(point, sector, mine, shower_s, shower_h, ref_h, hardness, where):
    physical = sector["momenta"][0][0] > 0
    hard = "pt_hard" in sector
    called = "shower" in sector
    _, low, high = scale_range(point["born_momenta"])
    if physical and sector["born_passes_cuts"]:
        check("veto on hard emissions", hardness > shower_s, hard, where)
    draws = sector["draws"]
    for d in draws:
        check("reference scale", max(scale_range(point["born_momenta"])[0], 30.0), d["ref_scale"], where)
        check("drawn scale", draw(d["r"], low, high, d["q_mc"]), d["emsca"], where)
    emsca = draws[0]["emsca"] if called else None
    if called:
        pick, total = sector["partner_draw"], 0.0
        for partner in sector["partners"]:
            total += mine[partner["partner"]]
        if pick["r"] < 0:
            check("scale without a counterterm", high, pick["emsca"], where)
            emsca = high
        else:
            check("scale after the partner's draw", emsca, pick["emsca"], where)
            bare = [mine[q["partner"]] for q in sector["partners"]]
            if total > 0:
                target, run = pick["r"] * total, 0.0
                for q, value in zip(sector["partners"], bare):
                    run += value
                    if q["live"] and run >= target:
                        check("partner drawn", q["partner"], pick["partner"], where)
                        break
    for n, scale in enumerate(sector["scales"]):
        is_h = bool(scale["h_event"])
        if physical:
            check("shower_S", shower_s, scale["shower_s"], where) if not is_h else None
            if is_h:
                check("shower_H", shower_h, scale["shower_h"], where)
                check("ref_H", ref_h, scale["ref_h"], where)
        if hard:
            value = shower_h if is_h else shower_s
        elif not physical:
            value = scale["shower_s"]
        else:
            e = emsca if called else draws[n]["emsca"]
            value = min(high, max(shower_h, ref_h - min(e, high))) if is_h else min(e, high, shower_s)
        check(f"SCALUP, {'H' if is_h else 'S'}", max(value, FROZEN), scale["scalup"], where)


def by_type(weights, sector, key):
    out = defaultdict(float)
    for w in weights:
        if w["sector"] == sector:
            out[w["type"]] += w[key]
    return out


def check_weights(point, sector, coupling, where):
    """Coefficients (no densities) of the contributions that depend on the matching."""
    n = sector["sector"]
    c = defaultdict(float)
    for w in point["weights"]:
        if w["sector"] == n:
            c[w["type"]] += w["c0"] * coupling ** w["g_power"]
    f = sector["prefactors"]
    pi_ne = sector["shower"]["no_emission"] if "shower" in sector else 1.0
    if "pt_hard" in sector or "shower" not in sector:
        # the factors are computed before the veto on hard emissions returns
        q = sector["draws"][0]["q_mc"] if "pt_hard" in sector else None
        pi_ne = no_emission(q) if q is not None else 1.0
    if "real" in sector:
        r = sector["real"]
        check("no-emission factor on the real", pi_ne, r["no_emission"], where, 1)
        size = abs(r["s_ij"] * r["real"] * f["f_r"])
        check("type 1, real in H", pi_ne * size, c[1], where, size)
        check("type 11, real in S", (1 - pi_ne) * size, c[11], where, size)
    # A closed density range removes a counterterm that was computed.
    size = sum(q["mc"] * f["f_mc_s"] * q["luminosity"]["h_ij"] * q["luminosity"]["factor"]
               for q in sector["partners"] if "luminosity" in q)
    check("type 12, counterterm in S", size, c[12], where)
    check("type 13, counterterm in H", -size, c[13], where)
    gluon_i = sector["pdg"][sector["i"] - 1] == 21
    ws = (1 - (g_function(1 - sector["xi"]) if gluon_i else 1.0)) * pi_ne
    wc = ws * (1 - g_function(sector["y"]))
    for limit in sector["limits"]:
        k = limit["limit"]
        check("weight of the FKS limits in H", (ws, wc, wc)[k], limit["replace"], where, 1)
        if limit["replace"] > 0:
            size = limit["s_ij"] * limit["real"] * limit["replace"] * f[("f_s_mc", "f_c_mc", "f_sc_mc")[k]]
            check(f"type {8 + k}, FKS limit in H", (-1, -1, 1)[k] * size, c[8 + k], where)


N_BODY = (2, 3, 14, 15)


def check_point(point, run):
    where = f"{run['subprocess']} point {point['index']}"
    pb = [w["pb"] for w in point["weights"]]
    size = max(map(abs, pb))
    total = sum(w["pb"] for w in point["fixed_order"])
    check("S + H against fixed order", sum(pb), total, where, size)
    for s in point["group"]:
        mc, fo = by_type(point["weights"], s, "pb"), by_type(point["fixed_order"], s, "pb")
        for name, types in (("real", (1, 11)), ("soft", (4, 8)), ("collinear", (5, 9)), ("soft-collinear", (6, 10)),
                            ("n-body", N_BODY)):
            check(f"fixed order, {name}", sum(mc[t] for t in types), fo[types[0]] if name != "n-body" else
                  sum(fo[t] for t in types), where, size)
        check("fixed order, counterterm", mc[12] + mc[13], 0.0, where, size)
    # MINT's function: absolute values after merging
    merged = [v for m in point["merged"] for v in m["per_flavour_pb"]]
    check("MINT, signed", sum(merged), point["mint"]["signed"], where, size)
    check("MINT, absolute", sum(map(abs, merged)), point["mint"]["abs"], where)
    # the S scale: a sector drawn with its weight without the n-body part
    if "s_scale_draw" in point:
        pick = point["s_scale_draw"]
        size_of = defaultdict(float)
        s_weights = [w for w in point["weights"] if not w["h_event"]]
        for only in (True, False):
            for w in s_weights:
                if (w["type"] not in N_BODY) == only:
                    size_of[w["sector"]] += w["pb"]
            if any(size_of.values()):
                break
        norm = sum(map(abs, size_of.values()))
        run_sum = 0.0
        for s in sorted(size_of):
            run_sum += abs(size_of[s])
            if run_sum > pick["r_sector"] * norm:
                check("sector of the S scale", s, pick["sector"], where)
                break
        scale = {s["sector"]: s["scales"][0]["scalup"] for s in point["sectors"] if s["scales"]}
        n_body = {(s["index"] + 1) // 2: s["scalup"] for s in point["n_body"]["scales"] if not s["h_event"]}
        check("S scale written", (n_body | scale)[pick["sector"]], pick["scale"], where)
        for m in point["merged"]:
            w = next(w for w in point["weights"] if w["n"] == m["into"])
            if not w["h_event"]:
                check("S scale written", pick["scale"], w["shower_scale"], where)
    for s in point["sectors"]:
        if s["scales"]:
            for w in point["weights"]:
                if w["sector"] == s["sector"] and w["h_event"]:
                    check("H scale written", s["scales"][1]["scalup"], w["shower_scale"], where)


def check_file(data):
    points = 0
    coupling = data["scales"]["g"]
    for run in data["runs"]:
        for point in run["points"]:
            points += 1
            for key in ("weight", "fixed_order"):
                rows = "weights" if key == "weight" else key
                point[rows] = [dict(zip(data[f"{key}_fields"], row, strict=True)) for row in point[rows]]
            check_point(point, run)
            for sector in point["sectors"]:
                check_sector(point, run, sector, coupling)
    return points


def main():
    banked = Path(__file__).parent.parent / "nlo/mcatnlo"
    points = 0
    for path in sys.argv[1:] or [banked / "pp_to_ll.json", banked / "pp_to_llj.json"]:
        points += check_file(json.loads(Path(path).read_text()))
    if not points:
        sys.exit("!!! no points")
    print(f"{points} points")
    print(f"    {'quantity':42} compared nonzero  largest relative deviation")
    failed = False
    for name, (n, nonzero, off, at) in worst.items():
        # A row that never saw a nonzero reference has tested nothing.
        bad = not off <= TOLERANCE or (nonzero == 0 and name not in ZERO_REFERENCE)
        failed |= bad
        print(f"{'!!!' if bad else '   '} {name:42} {n:8} {nonzero:7}  {off:.1e}" + (f"  {at}" if bad else ""))
    missing = [name for name in REQUIRED if name not in worst]
    if missing:
        sys.exit(f"!!! never compared: {missing}")
    if failed:
        sys.exit("!!! formulae and dump disagree")


TOLERANCE = 1e-9
# Azimuthal kernels that vanish for the splitting; the counterterm cancels between S and H.
ZERO_REFERENCE = {
    "fixed order, counterterm",
    "azimuthal kernel, initial q_qg",
    "azimuthal kernel, initial g_qq",
    "azimuthal kernel, final q_qg",
    "azimuthal kernel, final q_gq",
}
REQUIRED = [
    f"{a}kernel, {b}" for a in ("", "azimuthal ")
    for b in ("initial q_qg", "initial g_qq", "initial g_gg", "initial q_gq", "final q_qg", "final g_gg", "final g_qq")
]

if __name__ == "__main__":
    main()
