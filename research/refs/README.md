# Reference Implementations & Papers

Git submodules for upstream code we study or adapt from. Fetched papers live in `papers/` (gitignored).

**Agents: keep this file up to date whenever submodules or paper references are added, removed, or changed.**

## Current Submodules

| Submodule | URL | Purpose |
|---|---|---|
| `refs/feyngraph` | https://github.com/nsmith-/feyngraph (fork of https://github.com/Jens-Braun/FeynGraph) | Rust Feynman diagram generator. Pinned at `f15ceb3b23ed4e060568176a09c40f24060c333b` (branch `vibegraph-from-parts`: upstream `fd5aa83` plus `Diagram::from_tree_parts`), the `rev` `vibegraph-lib/Cargo.toml` builds against; bump the two together |
| `refs/mg5amcnlo` | https://github.com/mg5amcnlo/mg5amcnlo | MadGraph5: HELAS routines, ALOHA code generation, SM UFO model |
| `refs/sherpa` | https://gitlab.com/sherpa-team/sherpa | Sherpa MC: COMIX Berends-Giele ME generator + UFO loader |
| `refs/powheg-box-v2` | https://gitlab.com/POWHEG-BOX/V2/POWHEG-BOX-V2 | POWHEG-BOX-V2: NLO+PS Fortran framework (MINT, B-tilde, LHE output) |

### Key paths in mg5amcnlo

| Path | Contents |
|---|---|
| `HELAS/` | Fortran77 HELAS subroutines (the originals described in KEK-91-11) |
| `aloha/` | ALOHA Python code — generates HELAS-style routines from UFO Lorentz structures |
| `models/sm/` | Standard Model UFO — the canonical input for testing |
| `madgraph/core/` | Diagram generation algorithm (Python) |

### Key paths in sherpa

| Path | Contents |
|---|---|
| `COMIX/Amplitude/` | `Amplitude.{H,C}` — main ME calculator; `CalcJL()` recursion |
| `METOOLS/Explicit/` | `Vertex.{H,C}`, `Current.{H,C}`, `Lorentz_Calculator.H`, `Color_Calculator.H` |
| `METOOLS/Currents/` | `C_Vector.H`, `F_C.C`, `V_C.C`, `S_C.C` — concrete wavefunction types |
| `MODEL/UFO/` | `UFO_Model.{H,C}` — native C++ UFO loader |
| `PHASIC++/Main/` | `Phase_Space_Integrator.H`, `Color_Integrator.H`, `Helicity_Integrator.H` |

### Key paths in powheg-box-v2

| Path | Contents |
|---|---|
| `pwhg_main.f` | Main program; event generation loop |
| `btilde.f` | B-tilde NLO integrand (core POWHEG formula) |
| `sigborn.f` | Born infrastructure (`allborn`, `setborn0`) |
| `sigreal.f` | Real-emission + local counterterm subtraction |
| `integrator.f` | MINT adaptive integration |
| `lhefwrite.f` | LHEF 3.0 output |
| `include/` | Fortran common block headers (pwhg_flst.h, pwhg_kn.h, LesHouches.h, …) |
| `hvq/` | Heavy-quark production — canonical complete example process |

### Vendored, not a submodule: SMEFTsim

The `SMEFTsim_topU3l_MwScheme_UFO` model (SMEFTsim 3.0, tag `v3.0.2`, MIT)
lives at `validation/ufo/SMEFTsim_topU3l_MwScheme_UFO/`, copied byte for byte
with its licence and a `SHA256SUMS` manifest; `validation/ufo/README.md`
records the provenance. The upstream repository
(https://github.com/SMEFTsim/SMEFTsim) is ~100 MB of FeynRules sources and
notebooks around a sub-megabyte UFO, which is why it is vendored (note 35 §7
D1). The census that sized the `ufo-lorentz` sprint is in note 35 §1.

## Fetching submodules

After cloning, populate submodules with:

```bash
git submodule update --init --depth=1
```

To add a new submodule:

```bash
git submodule add --depth=1 <url> research/refs/<name>
git commit -m "research: add <name> reference"
```

## Papers

Fetched papers live in `papers/` (gitignored). Run the fetch script to download all reference PDFs and markdown snapshots:

```bash
bash research/refs/fetch-papers.sh
```

| Key | Description | Format |
|---|---|---|
| `aloha` | ALOHA helicity amplitude generator (arXiv:1108.2041) | markdown |
| `ufo` | Universal FeynRules Output format (arXiv:1108.2040) | markdown |
| `madgraph5` | MadGraph5_aMC@NLO | markdown |
| `madgraph_orig` | Original MadGraph (Stelzer & Long) | markdown |
| `helas` | HELAS manual (KEK-91-11, scanned PDF) | PDF |
| `vegas` | VEGAS+ adaptive importance sampling | markdown |
| `mcreview` | Monte Carlo methods review | markdown |
| `pyamplicol` | pyAmpliCol: colour-ordered Berends–Giele recursion, DDM basis and symmetric-group FFT colour sums (arXiv:2610.10729) | markdown |
| `egglog` | egglog: Better Together, Unifying Datalog and Equality Saturation (arXiv:2304.04332) | markdown |
| `egg` | egg: Fast and Extensible Equality Saturation (arXiv:2004.03082) | markdown |
| `madgraph5_beyond` | MadGraph 5: Going Beyond (arXiv:1106.0522) | markdown |
| `madevent` | MadEvent: single-diagram-enhanced multichannel integration (hep-ph/0208156) | markdown |
| `kleiss_pittau` | Weight optimisation in multichannel Monte Carlo (hep-ph/9405257) | markdown |
| `helicity_recycling` | Speeding up MadGraph5_aMC@NLO (arXiv:2102.00773) | markdown |
| `color_flow` | Color-flow decomposition of QCD amplitudes (hep-ph/0209271) | markdown |
| `lhapdf6` | LHAPDF6 (arXiv:1412.7420) | markdown |
| `ckkw` | CKKW: QCD matrix elements + parton showers (hep-ph/0109231) | markdown |
| `lha` | Les Houches Accord, generic user process interface (hep-ph/0109068) | markdown |
| `lhef` | Les Houches Event File format (hep-ph/0609017) | markdown |
| `feynrules2` | FeynRules 2.0 (arXiv:1310.1921) | markdown |
| `slha` | SUSY Les Houches Accord (hep-ph/0311123) | markdown |
| `foam` | FOAM cellular Monte Carlo generator (physics/0203033) | markdown |
| `foam206` | FOAM 2.06 upgrade (physics/0609068) | markdown |
| `bendavid_bdt` | MC integration with boosted decision trees and generative DNNs (arXiv:1707.00028) | markdown |
| `iflow` | i-flow: integration with normalizing flows (arXiv:2001.05486) | markdown |
| `nis` | Neural importance sampling (arXiv:2001.05478) | markdown |
| `madnis` | MadNIS: neural multi-channel importance sampling (arXiv:2212.06172) | markdown |

The papers behind the NLO code are read from their arXiv LaTeX source, since the
code and the knowledge bundle cite equations by `\label`. The fetch script does
not cover them; unpack one into `papers/` (gitignored) with

```bash
id=9605323; d=research/refs/papers/src_hep-ph_$id
mkdir -p $d && curl -sSL https://arxiv.org/e-print/hep-ph/$id | tar xz -C $d
```

| arXiv | Description | Used for |
|---|---|---|
| hep-ph/9605323 | Catani & Seymour: dipole subtraction for NLO QCD | dipoles, `I`, `K`, `P`, the quark form factor |
| hep-ph/0307268 | Nagy: NLO three-jet production in hadron collisions | the dipole cut `α` with incoming partons |
| hep-ph/9806317 | Nagy & Trócsányi: NLO four-jet observables in electron–positron annihilation | the dipole cut `α` for outgoing partons |
| hep-ph/0501178 | Blümlein & Ravindran: Mellin moments of the Drell–Yan and Higgs coefficient functions | the closed-form Drell–Yan reference |
| hep-ph/0306192 | Anastasiou, Dixon, Melnikov & Petriello: dilepton rapidity distribution at NNLO | the same, `z`-space forms |

The FKS subtraction ([design](../kb/pipeline/nlo-fks-design.md)) follows the generated
code of aMC@NLO; these are the papers its formulas come from.

| arXiv | Description | Used for |
|---|---|---|
| hep-ph/9512328 | Frixione, Kunszt & Signer: three-jet cross sections to next-to-leading order | the partition into sectors, the subtracted real, the integrated terms |
| hep-ph/9706545 | Frixione: a general approach to jet cross sections in QCD | the same with incoming hadrons, the degenerate remnants |
| 0908.4272 | Frederix, Frixione, Maltoni & Stelzer: MadFKS | the sector functions `S_ij`, the symmetry reduction, the integrated terms as coded |
| 1405.0301 | Alwall et al.: MadGraph5_aMC@NLO | the short-distance cross sections, the integration over sectors, scale dependence |

The jet algorithms (`vibegraph-lib/src/jets.rs`) are written from 0802.1189 (Cacciari,
Salam & Soyez: the anti-kt jet clustering algorithm), equation `eq:genkt`.

The one-loop engine (`vibegraph-lib/src/oneloop/`,
[design](../kb/pipeline/one-loop-engine-design.md)) cites these the same way. The snippet
above serves the `hep-ph` ones; for the others use `https://arxiv.org/e-print/$id`.

| arXiv | Description | Used for |
|---|---|---|
| 0712.1851 | Ellis & Zanderighi: scalar one-loop integrals for QCD | divergent triangles and boxes |
| hep-ph/9306240 | Bern, Dixon & Kosower: dimensionally regulated pentagon integrals | the triangle with three off-shell legs; the dimension shift that tests the boxes |
| 1005.2076 | Denner & Dittmaier: scalar one-loop 4-point integrals | argument order and conventions of the scalar integrals |
| hep-ph/0509141 | Denner & Dittmaier: reduction schemes for one-loop tensor integrals | the tensor reduction, by equation label |
| 1604.06792 | Denner, Dittmaier & Hofer: COLLIER | the reference tables for scalar and tensor integrals |
| 1007.4716 | van Hameren: OneLOop | the second opinion on the scalar tables |
| 0903.0356 | Draggiotis, Garzelli, Papadopoulos & Pittau: Feynman rules for the rational part of QCD one-loop amplitudes | the `R2` vertices `loop_sm` states |
| 1103.0621 | Hirschi et al.: MadLoop | normalisation and conventions of the one-loop references |
| 1111.5206 | Cascioli, Maierhöfer & Pozzorini: open loops | numerators as polynomials in the loop momentum |

The finite triangle's closed form follows 't Hooft & Veltman, Nucl. Phys. B153 (1979) 365,
which predates arXiv and is cited by journal only.

The documentation site's bibliography (`docs/src/bibliography.md`) cites a few
pre-arXiv or paywalled papers the script cannot fetch — RAMBO, Lepage's 1978
VEGAS paper, QGRAF, Byckling & Kajantie, Neyman, Schwartz, Zippel — by journal
reference only. The comment at the end of the script's table lists them.

The knowledge bundle cites one computer-architecture paper by reference only, not
fetched: Rohou, Swamy & Seznec, "Branch Prediction and the Performance of
Interpreters — Don't Trust Folklore", CGO 2015
(`kb/performance/threaded-dispatch-study.md`).

## OCR for scanned PDFs (HELAS)

The HELAS manual (`papers/helas.pdf`) is a scanned document and requires OCR.
We use [Nougat](https://github.com/facebookresearch/nougat) (Meta), which outputs markdown+LaTeX.

The `nougat` pixi environment is configured in `pixi.toml` with the required dependency pins:

| Package | Pin | Reason |
|---|---|---|
| `albumentations` | `<1.4` | `ImageCompression` API changed (int → string for `compression_type`) |
| `pypdfium2` | `<5` | `PdfDocument.render()` removed in v5 |
| `transformers` | `<4.36` | `cache_position` kwarg added to `generate()`, not handled by nougat |

To run OCR:

```bash
pixi run -e nougat ocr
```

Output is written to `papers/helas.mmd` (markdown+LaTeX). This takes several minutes on CPU;
runs faster with an MPS/CUDA GPU available.
