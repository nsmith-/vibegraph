#!/usr/bin/env python3
"""MadGraph standalone amplitudes, per helicity and colour flow, on UFO models that are
downloaded rather than committed here.

The tables have the format of `gen_standalone_jamps.py`. In place of a model directory of
this repository each names the archive's URL and SHA-256 and the model's directory inside
it, and `tables_on_downloaded_models` in `vibegraph-lib/tests/standalone_jamps.rs`
compares them with this crate's amplitudes.

MadGraph imports a UFO model by running its Python, so run this only on models you may
run. An archive is used only if its hash is the one written here. Only the `.py` and
`.dat` files are unpacked: no compiled Python and no pickle, which could differ from the
source beside them.

Usage, in the `madgraph` pixi environment:
  python validation/madgraph/gen_downloaded_model_jamps.py --archives DIR --models DIR \\
      [--work DIR] [--out DIR] [--unpack-only] [KEY ...]

`--archives` holds `<model>.tar.gz` or `<model>/a.tar.gz`; `--models` is where they are
unpacked, outside the checkout.
"""

import argparse
import hashlib
import os
import sys
import tarfile
import types
from dataclasses import dataclass
from pathlib import Path, PurePosixPath

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import gen_standalone_jamps as standalone  # noqa: E402

STORE = "https://cms-project-generators.web.cern.ch/cms-project-generators"
U35 = "SMEFTsim_U35_MwScheme_UFO"
COMPOSITE = "SM_Composite_Top_Ops_UFO"
THDM = "2HDM_UFO"
SHA256 = {
    U35: "a7fc2fcb815bc918358cc69d7ec0cf646b184a741bc374d97f56d14a02c11af0",
    COMPOSITE: "45e26695d5914057a2de2a80901b61da6a8f3df59a66f13f2d45ba1d194d5000",
    THDM: "b391e094c05e1ea2580eae813a799a992c3552ed28415986fcf0706cb4eb728f",
}


@dataclass
class DownloadedRow(standalone.Row):
    """A row whose model is unpacked at `<models>/<model>/`, without a restrict card."""

    models: str = ""

    def import_model(self) -> str:
        return os.path.join(self.models, self.model)

    def ufo_paths(self) -> dict:
        return {
            "archive": f"{STORE}/{self.model}.tar.gz",
            "sha256": SHA256[self.model],
            "downloaded_dir": self.model,
        }


def rows(models: str) -> dict:
    def row(key, process, pdgs_in, pdgs_out, sqrt_s, seed, model, card=()):
        # Zero widths: standalone output keeps the width of a spacelike propagator.
        return DownloadedRow(key, process, pdgs_in, pdgs_out, sqrt_s, 3, seed, model=model,
                             zero_widths=True, card_edits=card, models=models)

    smeft = "NP<=1 NPprop=0 SMHLOOP=0"
    # `clequ1` and `clequ3` enter times the Yukawa couplings of the top quark and the tau
    # lepton: 98 makes each about 1/TeV^2. Every contact coupling here has the complex V_td.
    vector = (("smeft", 36, 0.3),)
    every = (*vector, ("smeft", 59, 98.0), ("smeft", 60, 98.0))
    # `t~ t g` and `t~ t g g` read the top quark's momentum in the operator of `Rt`, here
    # 1/TeV. By the gluon's equation of motion it vanishes in the sum of graphs with
    # external gluons only, and multiplies `u u~ > t t~` by `(1 + s Rt^2/6)^2`.
    composite = "NP<=2 QCD<=99"
    radius = (("npinputs", 1, 1e-3),)
    table = [
        row("dvt_to_tta_u35_clq3", f"d vt > t ta- {smeft}", (1, 16), (6, 15), 1000.0, 6001,
            U35, vector),
        row("dvt_to_tta_u35", f"d vt > t ta- {smeft}", (1, 16), (6, 15), 1000.0, 6002, U35,
            every),
        row("tta_to_dvt_u35", f"t ta- > d vt {smeft}", (6, 15), (1, 16), 1000.0, 6003, U35,
            every),
        # The two colour flows of `g g > t t~` hold the two orders of the gluons on the
        # quark line, so each of the quark's two off-shell readings has its own flow.
        row("ga_to_ttx_composite", f"g a > t t~ {composite} QED<=1", (21, 22), (6, -6), 1000.0,
            6006, COMPOSITE, radius),
        row("gg_to_ttx_composite", f"g g > t t~ {composite} QED=0", (21, 21), (6, -6), 1000.0,
            6007, COMPOSITE, radius),
        row("tg_to_tg_composite", f"t g > t g {composite} QED=0", (6, 21), (6, 21), 1000.0,
            6008, COMPOSITE, radius),
        row("uux_to_ttx_composite", f"u u~ > t t~ {composite} QED=0", (2, -2), (6, -6), 1000.0,
            6011, COMPOSITE, radius),
        row("bbx_to_wphm_2hdm", "b b~ > w+ h-", (5, -5), (24, -37), 1500.0, 6009, THDM),
        row("bbx_to_wmhp_2hdm", "b b~ > w- h+", (5, -5), (-24, 37), 1500.0, 6010, THDM),
    ]
    return {r.key: r for r in table}


def unpack(model: str, archives: Path, models: Path) -> None:
    """The model's `.py` and `.dat` files, from an archive whose hash is the one above."""
    target = models / model
    if target.exists():
        sys.exit(f"{target} exists; remove it so that its content is known to be the archive's")
    places = [archives / f"{model}.tar.gz", archives / model / "a.tar.gz"]
    archive = next((p for p in places if p.is_file()), None)
    if archive is None:
        sys.exit(f"no archive at {' or '.join(map(str, places))}")
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    if digest != SHA256[model]:
        sys.exit(f"{archive}: sha256 {digest}, expected {SHA256[model]}")
    target.mkdir(parents=True)
    with tarfile.open(archive) as tar:
        for member in tar:
            path = PurePosixPath(member.name)
            plain = member.isfile() and len(path.parts) == 2 and path.parts[0] == model
            if plain and path.suffix in (".py", ".dat") and not path.name.startswith("._"):
                (target / path.name).write_bytes(tar.extractfile(member).read())
    print(f"unpacked {model}: {len(list(target.iterdir()))} files")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("keys", nargs="*", metavar="KEY", help="rows; every row if none is named")
    ap.add_argument("--archives", required=True, type=Path)
    ap.add_argument("--models", required=True, type=Path)
    ap.add_argument("--work", default=os.path.join(HERE, "output", "downloaded"))
    ap.add_argument("--out", default=os.path.join(HERE, "downloaded_model_jamps"))
    ap.add_argument("--unpack-only", action="store_true")
    args = ap.parse_args()
    models = args.models.resolve()
    table = rows(str(models))
    unknown = [k for k in args.keys if k not in table]
    if unknown:
        ap.error(f"no row {', '.join(unknown)}; rows: {', '.join(table)}")
    chosen = [table[k] for k in args.keys or table]
    for model in dict.fromkeys(r.model for r in chosen):
        unpack(model, args.archives, models)
    if args.unpack_only:
        return
    os.makedirs(args.out, exist_ok=True)
    for r in chosen:
        out = os.path.join(args.out, f"{r.key}.json")
        standalone.bank(r, types.SimpleNamespace(work=args.work, amps=False, out=out))


if __name__ == "__main__":
    main()
