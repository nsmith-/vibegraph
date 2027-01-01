#!/usr/bin/env python3
"""Write, or check, validation/nlo/fks/sectors_two_jets.json: the Borns and the
FKS sectors of every subprocess directory of a generated aMC@NLO process.

Nothing is run. The list of flavours summed in a sector is in the generated code
twice, in the table of the event record (leshouche_info.dat) and in the product
of parton densities (parton_lum_*.f), and the legs of the first one a third time
(fks_info.inc). The file is written only if they agree.
"""

import argparse
import json
import re
import sys
from collections import Counter
from math import factorial, prod
from pathlib import Path

from fks_points import SECTOR_RECORDS, Comparison, Failure, dump, joined, read_sectors, require, strict

PDG = {"g": 21, "d": 1, "u": 2, "s": 3, "c": 4, "e-": 11, "e+": -11}
PDG |= {name + "~": -PDG[name] for name in "dusc"}
# The densities are named by parton and beam, antiquarks with an X.
DENSITY = {name.replace("~", "x").upper(): pdg for name, pdg in PDG.items() if abs(pdg) != 11}
COLOURS = {21: 8, 11: 1}
TYPE = {21: 8, 11: 1}

RECORDS = SECTOR_RECORDS | {
    "symmetry": "the sector's symmetry factor: fkssymmetryfactor and fkssymmetryfactorDeg of the "
    "generated code, and its fkssymmetryfactorBorn where `color_links` is true (0 elsewhere)",
    "flavours": "the flavour copies summed in this sector's luminosity, as `real`, which is the "
    "first; absent if `real` is the only one",
    "types": "the colour type of each leg of `real`: 8, 3, -3 or 1",
    "born_sector": "the sector, from 1, the code uses for the n-body terms when it picks this one",
    "matrix": "the real matrix element (matrix_N.f). Sectors with the same number have the same "
    "`real` and split one matrix element between them",
    "average": "the factor that matrix element is divided by: spins, colours and identical "
    "particles",
    "borns": "per directory: `flavours`, the Born subprocesses folded into it, legs as in `real` "
    "without i; `spins` and `colours` averaged over; `identical`, the factor for identical "
    "particles; the Born is divided by the product of the three",
}


def identical(ids):
    return prod(factorial(n) for n in Counter(ids[2:]).values())


def colours(ids):
    return prod(COLOURS.get(abs(k), 3) for k in ids[:2])


def colour_type(pdg, incoming):
    if abs(pdg) in TYPE:
        return TYPE[abs(pdg)]
    return 3 if pdg > 0 else -3


def chosen(path, routine):
    """The number of the routine called for each sector, in order."""
    calls = re.findall(rf"NFKSPROCESS\.EQ\.(\d+)\) *THEN\s+CALL {routine}(\d+)\(", joined(path))
    require([int(k) for k, _ in calls] == list(range(1, len(calls) + 1)), path, "is not in order")
    return [int(n) for _, n in calls]


def summed(path):
    """The subprocesses whose densities a luminosity routine adds."""
    out = []
    text = re.sub(r"\n     \S", "", path.read_text())
    for comment, product in re.findall(r"IPROC=IPROC\+1 *! (.*)\n *PD\(IPROC\) *= *(\S+)", text):
        incoming, final = comment.split(" > ")
        ids = [PDG[name] for name in incoming.split() + final.split()]
        beams = [DENSITY[re.fullmatch(rf"([A-Z]+){n}", factor).group(1)]
                 for n, factor in enumerate(product.split("*"), 1)]
        require(beams == ids[:2], path, comment, "is given the densities", product)
        out.append(ids)
    require(len(out) == text.count("IPROC=IPROC+1"), path, "has products that were not read")
    return out


def born_sectors(rows):
    """The choice of get_born_nFKSprocess in driver_mintFO.f."""
    soft = [(k, row["ij"][1]) for k, row in enumerate(rows, 1) if row["color_links"]]
    out = []
    for k, row in enumerate(rows, 1):
        j = row["ij"][1]
        same = [n for n, other in soft if other == j]
        side = [n for n, other in soft if (other <= 2) == (j <= 2)]
        out.append(k if row["color_links"] else
                   same[0] if same else side[0] if side else soft[-1][0] if soft else k)
    return out


def read_directory(pdir):
    rows = read_sectors(pdir)
    where = pdir.name
    luminosities = chosen(pdir / "parton_lum_chooser.f", "DLUM_")
    matrices = chosen(pdir / "real_me_chooser.f", "SMATRIX")
    require(len(rows) == len(luminosities) == len(matrices), where, "number of sectors")
    text = joined(pdir / "fks_info.inc")
    types = {int(k): [int(v) for v in vals.split(",")] for k, vals in re.findall(
        r"DATA \(PARTICLE_TYPE_D\((\d+), *IPOS\), *IPOS=1, *NEXTERNAL\) */([^/]*)/", text)}

    born = joined(pdir / "born_leshouche.inc")
    flavours = [[int(v) for v in vals.split(",")] for vals in re.findall(
        r"DATA \(IDUP\(I, *\d+\), *I=1, *\d+\) */([^/]*)/", born)]
    require(len(set(map(tuple, flavours))) == len(flavours), where, "a Born twice")
    factors = {(identical(b), colours(b)) for b in flavours}
    require(len(factors) == 1, where, "Borns with different averages")
    (same, colour), = factors
    idens = re.search(r"DATA IDEN_VALUES */([^/]*)/", joined(pdir / "born.f")).group(1)
    require({int(v) for v in idens.split(",")} == {4 * colour * same}, where, "Born average", idens)

    for k, (row, luminosity, matrix, partner) in enumerate(
            zip(rows, luminosities, matrices, born_sectors(rows)), 1):
        i, j = row["ij"]
        copies = row.get("flavours", [row["real"]])
        listed = summed(pdir / f"parton_lum_{luminosity}.f")
        require(sorted(listed) == sorted(copies), where, "sector", k, "sums the densities of",
                listed, "and records", copies)
        require(len(set(map(tuple, copies))) == len(copies), where, "sector", k, "a flavour twice")
        for ids in copies:
            # The symmetry factor and the average are evaluated for the first copy.
            pattern = [[a == b for b in ids[2:]] for a in ids[2:]]
            first = [[a == b for b in row["real"][2:]] for a in row["real"][2:]]
            require(pattern == first, where, "sector", k, "copies", ids, "of another pattern")
        average = int(re.search(r"DATA IDEN */(\d+)/",
                                joined(pdir / f"matrix_{matrix}.f")).group(1))
        require(average == 4 * colours(row["real"]) * identical(row["real"]), where, "sector", k,
                "average", average)
        require(types[k] == [colour_type(pdg, leg < 2) for leg, pdg in enumerate(row["real"])],
                where, "sector", k, "types", types[k])
        row.update(types=types[k], born_sector=partner, matrix=matrix, average=average)
    for matrix in set(matrices):
        reals = {tuple(row["real"]) for row in rows if row["matrix"] == matrix}
        require(len(reals) == 1, where, "matrix element", matrix, "has several subprocesses")
    return rows, {"flavours": flavours, "spins": 4, "colours": colour, "identical": same}


def build(process, name):
    directories = process / "SubProcesses"
    listed = (directories / "subproc.mg").read_text().split()
    sectors, borns = {}, {}
    for pdir in sorted(directories.glob("P0_*")):
        sectors[pdir.name], borns[pdir.name] = read_directory(pdir)
    require(sorted(listed) == sorted(sectors), "subproc.mg lists other directories")
    line = re.search(r"^generate (.*)$", (process / "Cards" / "proc_card_mg5.dat").read_text(), re.M)
    return {
        "description": "The Borns and FKS sectors of aMC@NLO's generated code, for every "
                       "subprocess directory of the whole process. Written by "
                       "validation/madgraph/gen_fks_sectors.sh.",
        "source": "aMC@NLO (MadGraph 3.7.1, the pinned mg5amcnlo tree); model loop_sm, four "
                  "massless flavours; generated from validation/nlo/fxfx/dy4f_2j.mg5",
        "process": {name: line.group(1).strip()},
        "records": RECORDS,
        "borns": {name: borns},
        "processes": {name: sectors},
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("process", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--name", default="lljj")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    doc = build(args.process, args.name)
    sectors, borns = doc["processes"][args.name], doc["borns"][args.name]
    rows = [(d, row) for d, table in sectors.items() for row in table]
    print(f"{len(sectors)} directories, {sum(len(b['flavours']) for b in borns.values())} Borns, "
          f"{len(rows)} sectors, {sum(len(r.get('flavours', [0])) for _, r in rows)} with their "
          "flavour copies")
    if args.check:
        Comparison().walk(json.loads(args.out.read_text(), parse_constant=strict(args.out.name)), doc)
        print(f"{args.out.name}: as generated")
    else:
        args.out.write_text(dump(doc) + "\n")
        print(f"wrote {args.out.name}: {args.out.stat().st_size // 1024} kB")


if __name__ == "__main__":
    try:
        main()
    except Failure as e:
        sys.exit(f"!!! {e}")
