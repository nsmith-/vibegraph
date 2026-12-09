---
type: Measurement
title: "SIMD matrix-element speedups: MadGraph7 madmatrix against vibegraph lanes"
description: "MG7 C++ AVX2 is 4.74× its Fortran on the 10 benchmark rows, of which 2.30× is helicity recycling and 2.39× lanes; same-code SIMD gains are 2.75× (MG) and 2.79× (vibegraph). vibegraph trails MG7 0.70–0.81× at matched ISA, worst on gg→tt̄gg, where 1.7–1.8× of the gap is MG7's zero-width default and the largest remaining cost is closing amplitudes at triple-gluon vertices."
status: draft
tags: [performance, simd, lanes, madgraph, benchmarks, helicity-recycling, rooting]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
measured:
  - {commit: 4bbfece, host: "Intel Xeon Emerald Rapids (family 6 model 207) at 2.1 GHz, 4-vCPU Firecracker VM", command: "scripts/mg7_simd_bench (gen.sh, gen2.sh, build_variants.sh, build_extra.sh, run_bench.py, final.py) against MadGraph7 6d9720fc81, gcc/gfortran 13.3, taskset -c 2"}
  - {commit: 4bbfece, host: "Intel Xeon Emerald Rapids (family 6 model 207) at 2.1 GHz, 4-vCPU Firecracker VM", command: "VIBEGRAPH_BENCH_EXTRA_PROCESSES rows + cargo bench -p vibegraph-lib --bench eval_strategies (forward, lanes4, lanes8), RUSTFLAGS default / -C target-cpu=x86-64-v3 / x86-64-v4, two runs"}
  - {commit: 4bbfece, host: "Intel Xeon Emerald Rapids (family 6 model 207) at 2.1 GHz, 4-vCPU Firecracker VM", command: "git apply scripts/mg7_simd_bench/rooting_probe.patch; RUSTFLAGS='-C target-cpu=x86-64-v3' taskset -c 2 cargo test -p vibegraph-lib --release --lib cparity_probe::rooting_probe -- --ignored --nocapture --test-threads 1"}
sources:
  - {id: mg7, resource: "https://github.com/MadGraphTeam/MadGraph7/tree/6d9720fc810b228e0bab88a923e9b2533acb6f8a", title: "MadGraph7 main at 6d9720fc81 (2026-12-08)"}
  - {id: mg7-hr-opts, resource: "https://github.com/MadGraphTeam/MadGraph7/blob/6d9720fc810b228e0bab88a923e9b2533acb6f8a/madgraph/interface/madgraph_interface.py#L1030-L1035", title: "MadGraph7 --hel_recycling options and their defaults"}
  - {id: mg7-zwe, resource: "https://github.com/MadGraphTeam/MadGraph7/blob/6d9720fc810b228e0bab88a923e9b2533acb6f8a/madgraph/interface/madgraph_interface.py#L4363", title: "MadGraph7 zerowidth_external default True"}
  - {id: mg7-avx, resource: "https://github.com/MadGraphTeam/MadGraph7/blob/6d9720fc810b228e0bab88a923e9b2533acb6f8a/madgraph/iolibs/template_files/madmatrix/madmatrix.mk#L615-L631", title: "madmatrix.mk: AVXFLAGS per x86 BACKEND"}
  - {id: mg7-flag, resource: "https://github.com/MadGraphTeam/MadGraph7/blob/6d9720fc810b228e0bab88a923e9b2533acb6f8a/madgraph/various/banner.py#L5168", title: "MadGraph7 run_card global_flag default -O"}
  - {id: mg7-csym, resource: "https://github.com/MadGraphTeam/MadGraph7/blob/6d9720fc810b228e0bab88a923e9b2533acb6f8a/madgraph/iolibs/export_cpp.py#L1566-L1580", title: "MadGraph7 C-parity helicity de-duplication (C++ export)"}
  - {id: p2106, resource: "https://arxiv.org/abs/2106.12631", title: "Valassi et al., Design and engineering of a simplified workflow execution for the MG5aMC event generator on GPUs and vector CPUs (vCHEP2021)"}
  - {id: p2303, resource: "https://arxiv.org/abs/2303.18244", title: "Valassi et al., Speeding up Madgraph5_aMC@NLO through CPU vectorization and GPU offloading: towards a first alpha release (ACAT2022)"}
  - {id: p2312, resource: "https://arxiv.org/abs/2312.02898", title: "Hageböck et al., Madgraph5_aMC@NLO on GPUs and vector CPUs: experience with the first alpha release (CHEP2023)"}
  - {id: p2503, resource: "https://arxiv.org/abs/2503.21935", title: "Valassi et al., Madgraph on GPUs and vector CPUs: towards production (CHEP2024)"}
  - {id: root, resource: "https://github.com/nsmith-/vibegraph/blob/4bbfece/vibegraph-lib/src/helas/eval/root_diagram.rs#L792-L852", title: "canonical_root and the test-only root override"}
  - {id: fold, resource: "https://github.com/nsmith-/vibegraph/blob/4bbfece/vibegraph-lib/src/helas/eval/fold.rs", title: "fold.rs: collect_constant_factors, fuse_scaled_sums"}
---

# SIMD matrix-element speedups: MadGraph7 madmatrix against vibegraph lanes

The CUDACPP papers report C++ SIMD matrix elements 3.5–4.7× faster than scalar code
with AVX2 in double precision, ME time only.[^p2106][^p2303][^p2312][^p2503] This
concept measures the same quantity on vibegraph's ten `eval_strategies` rows, with the
current MadGraph7 (whose `output standalone` is the madmatrix C++ descended from
CUDACPP), and splits the headline into its parts. It then compares vibegraph's own lane
path against MadGraph7 at matched ISA, and locates the gg→tt̄gg gap.

## Reading

- **The 4.7× is real but compound.** MadGraph7 AVX2 C++ is **4.74×** its own Fortran
  (geometric mean). By factor: 2.30× helicity recycling, 0.79× Fortran→C++ at equal
  recycling, 1.15× FMA, 2.39× four lanes. Against a *recycled* Fortran the AVX2 gain is
  about 2.1×. The papers compare unrecycled code on both sides. Measured that way it is
  2.81× here: 0.97× Fortran→C++ scalar, then 2.89× lanes plus FMA. The papers' hosts
  get more from AVX2 (3.5–4.6× over scalar C++) than this VM does.
- **SIMD over the same code's scalar build is the same in both codes**: MadGraph7 2.75×
  (AVX2), vibegraph 2.79× (`lanes4`, x86-64-v3). At eight lanes: MadGraph7 3.68×
  (512z), vibegraph 3.46× (`lanes8`, x86-64-v4).
- **vibegraph trails MadGraph7 at matched ISA**: 0.70× scalar, 0.81× four lanes,
  0.78× eight lanes. It is faster than *unrecycled* MadGraph7 (1.28×) and than the
  Fortran baseline at the papers' flags (1.38×). The electroweak rows are at parity or
  ahead (1.0–1.4×). The QCD rows trail: `uux_to_uux` 0.35–0.75×, `gg_to_gg`
  0.32–0.37×, `gg_to_ttxgg` 0.15–0.25×.
- **1.7–1.8× of the gg→tt̄gg gap is a convention difference**, not evaluator speed.
  MadGraph7's default `zerowidth_external` zeroes the internal top width, which makes an
  exact C-parity pairing halve the helicity sum. With widths kept, as vibegraph and
  MadGraph 3.x do, MadGraph7 is 1.7× slower on this row.
- **Most of the rest is where amplitudes are closed.** `canonical_root` closes many of
  gg→tt̄gg's diagrams at internal triple-gluon vertices, as `Σ (J·J)(p·J)`: these
  products are a third of the program. Rooting every diagram at a fermion vertex instead gives the same
  |M|² to 7e-15 and is measured 1.26× faster scalar and 1.43× faster at four lanes. A
  second pass-level gap, constant scalings whose result has several readers, is 44%
  of the re-rooted program.
- **MadGraph7 has a correctness bug**: recycled Fortran
  (`--hel_recycling=True`) is 1e-4 to 1e-3 low on `u u~ > c c~ e+ e- mu+ mu- QCD=0`.
  The other three outputs of that process agree to ≤ 2e-14.

## Setup

- **Host**: Intel Xeon Emerald Rapids (family 6 model 207), 4-vCPU Firecracker VM,
  the same host type as [lane throughput](lane-throughput.md). All runs single core,
  `taskset -c 2`.
- **MadGraph7** `main` at `6d9720fc81`, gcc/gfortran 13.3, `import model sm`, default
  param card. RAMBO points at √s = 500 GeV.[^mg7]
  - **C++** is `output standalone`, timed with `check_sa.exe perf 64 256 N`, reading
    `EvtsPerSec[MatrixElems]`. Backends per `madmatrix.mk`:[^mg7-avx]
    - scalar is `-march=x86-64`;
    - scalar+FMA is the scalar backend with `OPTFLAGS="-O3 -mavx2 -mfma"`;
    - avx2 is `-march=haswell`, 4×f64;
    - 512y and 512z are the AVX-512 builds at 256 and 512 bit.

    All are `-O3 -ffast-math` with `FPTYPE=d` unless marked "mixed". Helicity
    recycling is on by default; "plain" is `--hel_recycling=False`.[^mg7-hr-opts]
  - **Fortran** is `output standalone_fortran`, which does not recycle by default.
    `check_sa.f` is patched to time `SMATRIX` over a 256-point pool after 64 warm-up
    calls. Flag sets:
    - "F paper" is `-O3 -ffast-math -fbounds-check`, the madgraph4gpu run card's
      setting "for a fair comparison to cudacpp";
    - `-O` is the madevent `global_flag` default;[^mg7-flag]
    - `-O0` is what MadGraph7 standalone builds with: no flag at all.

    The Source libraries are rebuilt per flag set, which the build logs confirm.
- **vibegraph** at `4bbfece`. The `eval_strategies` criterion bench (`forward`,
  `lanes4`, `lanes8`, ns ÷ 16 points) runs with `BENCH_ROWS` extended to the ten rows
  below. RUSTFLAGS default, `x86-64-v3` or `x86-64-v4`.
- **Repeats.** MadGraph cells are the geometric mean of two sweeps: the median of 3,
  then the median of 5 interleaved repeats. Across sweeps the per-cell ratio has median
  0.98 and 10–90% range 0.93–1.05. The recycled and plain variants are one sweep of 5.
  vibegraph cells are the geometric mean of two criterion runs.
- **Normalisation.** vibegraph's `eval_m2` sums over spins and colours where MadGraph
  averages (×256 for gg, ×36 for qq̄); timing is unaffected. The correctness check
  multiplies MadGraph's value back.

All C++ modes (recycled and plain) and plain Fortran agree to ≤ 2e-14 on every row.
The recycled Fortran agrees to ≤ 2e-16 on every row but `uux_to_ccx_emmm_qcd0` (see
the last section), whose recycled-Fortran cells are excluded.

## Time per matrix element

ns per helicity-summed |M|², f64, one core (µs where marked):

| process | F `-O0` | F `-O` | F paper | F paper+recyc | C++ scalar plain | C++ scalar | C++ scalar+FMA | C++ avx2 | C++ 512z | vg scalar v3 | vg lanes4 v3 | vg lanes8 v4 |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| `ee_to_mumu` | 1129 | 599 | 514 | 290 | 407 | 407 | 350 | 163 | 127 | 419 | 129 | 105 |
| `ee_to_wpwm` | 8886 | 5296 | 4022 | 1203 | 3915 | 2208 | 2020 | 751 | 547 | 1558 | 562 | 479 |
| `uux_to_uux` | 801 | 399 | 353 | 169 | 446 | 264 | 226 | 120 | 112 | 641 | 205 | 150 |
| `gg_to_gg` | 4902 | 2518 | 1997 | 675 | 1069 | 696 | 637 | 273 | 194 | 2008 | 744 | 539 |
| `gg_to_ttx` | 3904 | 2141 | 1553 | 670 | 1888 | 755 | 611 | 286 | 222 | 1170 | 388 | 276 |
| `ee_to_mumua` | 7828 | 3865 | 3259 | 1704 | 4053 | 2069 | 1844 | 681 | 459 | 1480 | 532 | 399 |
| `ee_to_mumu_tata_qcd0` | 50.7 µs | 25.8 µs | 19.8 µs | 7937 | 22.6 µs | 9114 | 7951 | 2979 | 2090 | 6554 | 2240 | 1646 |
| `uux_to_ccx_emmm_qcd0` | 457.7 µs | 281.2 µs | 200.2 µs | — | 239.9 µs | 187.9 µs | 155.0 µs | 70.7 µs | 53.1 µs | 134.1 µs | 51.4 µs | 39.8 µs |
| `ud_to_epemud_qcd0` | 39.3 µs | 16.3 µs | 12.1 µs | 5719 | 13.7 µs | 6961 | 6101 | 2301 | 1599 | 6065 | 2091 | 1611 |
| `gg_to_ttxgg` | 341.1 µs | 200.1 µs | 152.8 µs | 72.7 µs | 169.4 µs | 75.4 µs | 67.1 µs | 24.6 µs | 18.5 µs | 272.4 µs | 133.0 µs | 120.6 µs |

The `gg_to_ttxgg` MadGraph7 cells use its default zero internal top width; see the
gg→tt̄gg section for the cells with widths kept.

## SIMD over the same code's scalar build

| process | MG avx2 / scalar | MG avx2 / scalar+FMA | MG 512y / scalar | MG 512z / scalar | MG avx2 plain / scalar plain | vg lanes4 / scalar (v3) | vg lanes8 / scalar (v4) | vg lanes4 / scalar (x86-64) |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `ee_to_mumu` | 2.50× | 2.15× | 2.93× | 3.22× | 2.24× | 3.24× | 3.56× | 1.87× |
| `ee_to_wpwm` | 2.94× | 2.69× | 3.22× | 4.04× | 2.98× | 2.77× | 3.09× | 1.89× |
| `uux_to_uux` | 2.19× | 1.87× | 2.38× | 2.35× | 2.47× | 3.13× | 3.88× | 2.08× |
| `gg_to_gg` | 2.55× | 2.33× | 2.98× | 3.59× | 2.50× | 2.70× | 3.96× | 2.09× |
| `gg_to_ttx` | 2.64× | 2.14× | 2.98× | 3.40× | 2.80× | 3.02× | 4.26× | 1.97× |
| `ee_to_mumua` | 3.04× | 2.71× | 3.75× | 4.51× | 3.14× | 2.78× | 3.54× | 1.57× |
| `ee_to_mumu_tata_qcd0` | 3.06× | 2.67× | 3.72× | 4.36× | 3.07× | 2.93× | 3.75× | 1.68× |
| `uux_to_ccx_emmm_qcd0` | 2.66× | 2.19× | 2.92× | 3.54× | 3.34× | 2.61× | 3.20× | 1.57× |
| `ud_to_epemud_qcd0` | 3.03× | 2.65× | 3.65× | 4.35× | 3.08× | 2.90× | 3.57× | 1.66× |
| `gg_to_ttxgg` | 3.07× | 2.73× | 3.36× | 4.09× | 3.57× | 2.05× | 2.24× | 1.56× |
| **geomean** | 2.75× | 2.39× | 3.16× | 3.68× | 2.89× | 2.79× | 3.46× | 1.78× |

vibegraph built for baseline x86-64 keeps only 1.78×, because the lanes then have no
FMA and only 128-bit vectors. `gg_to_ttxgg` is the one row where vibegraph's lanes
underdeliver (2.05×). Its 508 KiB arena and 6 MB of arena traffic per event put it past
the capacity cliff described in the [roofline census](roofline-census.md).

## Where the paper-style 4.7× comes from

C++ AVX2 over Fortran at the papers' flags, then the same ratio split into factors.
"F recycling" is Fortran paper+recyc over Fortran paper.

| process | avx2 d / F | avx2 mixed / F | = F recycling | × F→C++ (both recycled) | × FMA | × lanes | F: bounds-check cost | F: `-march=haswell` | F: `-O3` over `-O` |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| `ee_to_mumu` | 3.16× | 3.12× | 1.77× | 0.71× | 1.17× | 2.15× | 1.07× | 0.97× | 1.17× |
| `ee_to_wpwm` | 5.36× | 5.21× | 3.34× | 0.54× | 1.09× | 2.69× | 1.00× | 1.01× | 1.32× |
| `uux_to_uux` | 2.93× | 2.88× | 2.08× | 0.64× | 1.17× | 1.87× | 1.07× | 0.92× | 1.13× |
| `gg_to_gg` | 7.30× | 7.23× | 2.96× | 0.97× | 1.09× | 2.33× | 1.03× | 1.07× | 1.26× |
| `gg_to_ttx` | 5.43× | 5.36× | 2.32× | 0.89× | 1.23× | 2.14× | 0.99× | 1.05× | 1.38× |
| `ee_to_mumua` | 4.78× | 4.79× | 1.91× | 0.82× | 1.12× | 2.71× | 1.06× | 1.02× | 1.19× |
| `ee_to_mumu_tata_qcd0` | 6.65× | 6.59× | 2.50× | 0.87× | 1.15× | 2.67× | 0.98× | 1.02× | 1.30× |
| `uux_to_ccx_emmm_qcd0` | 2.83× | 2.40× | — | — | 1.21× | 2.19× | 0.99× | 1.03× | 1.40× |
| `ud_to_epemud_qcd0` | 5.25× | 5.25× | 2.11× | 0.82× | 1.14× | 2.65× | 1.01× | 1.07× | 1.35× |
| `gg_to_ttxgg` | 6.22× | 6.47× | 2.10× | 0.96× | 1.12× | 2.73× | 1.04× | 1.12× | 1.31× |
| **geomean** | 4.74× | 4.65× | 2.30× | 0.79× | 1.15× | 2.39× | 1.02× | 1.03× | 1.28× |

The factor geomeans do not multiply exactly to 4.74×: the two recycled-Fortran columns
leave out `uux_to_ccx_emmm_qcd0`. Was the baseline weak?

- **The Fortran flags are not the weak point.** Bounds checking costs 2%, and
  `-march=haswell` buys 3%.
- **The `-O` baseline would add 1.28×.** That flag is MadGraph's madevent default, and
  the papers' run card raises it to `-O3`. The `-O0` of MadGraph7's own standalone
  build would add a further ~1.8×.
- **Helicity recycling is the factor the headline hides.** Unrecycled C++ against
  unrecycled Fortran, the papers' setup, gives 2.81×:

| process | avx2 / F | 512z / F | = F→C++ scalar | × avx2 lanes+FMA | C++ avx2 recycled / plain | C++ scalar recycled / plain |
|---|--:|--:|--:|--:|--:|--:|
| `ee_to_mumu` | 2.83× | 3.15× | 1.26× | 2.24× | 1.12× | 1.00× |
| `ee_to_wpwm` | 3.06× | 3.70× | 1.03× | 2.98× | 1.75× | 1.77× |
| `uux_to_uux` | 1.95× | 2.24× | 0.79× | 2.47× | 1.50× | 1.69× |
| `gg_to_gg` | 4.67× | 5.81× | 1.87× | 2.50× | 1.56× | 1.54× |
| `gg_to_ttx` | 2.30× | 2.74× | 0.82× | 2.80× | 2.36× | 2.50× |
| `ee_to_mumua` | 2.53× | 3.84× | 0.80× | 3.14× | 1.89× | 1.96× |
| `ee_to_mumu_tata_qcd0` | 2.69× | 4.05× | 0.88× | 3.07× | 2.47× | 2.48× |
| `uux_to_ccx_emmm_qcd0` | 2.79× | 4.18× | 0.83× | 3.34× | 1.02× | 1.28× |
| `ud_to_epemud_qcd0` | 2.73× | 4.06× | 0.88× | 3.08× | 1.93× | 1.96× |
| `gg_to_ttxgg` | 3.22× | 4.33× | 0.90× | 3.57× | 1.93× | 2.25× |
| **geomean** | 2.81× | 3.70× | 0.97× | 2.89× | 1.69× | 1.78× |

The papers' ME-only AVX2 figures:

- ×3.5 on `e+e−→μ+μ−` and ×4.6 on gg→tt̄gg, both over scalar C++ on Intel Silver 4216
  and Gold 6148;[^p2106][^p2303]
- ×4.2 on gg→tt̄gg over Fortran madevent;[^p2312]
- ×3.7 on gg→tt̄ggg and ×4.7 (mixed) on gū→τ⁺τ⁻ggū, both over Fortran
  madevent.[^p2503]

These run above this VM's 2.89× and are consistent with it in kind. The papers also
state the Amdahl caveat themselves: total-workflow gains are smaller whenever the
non-ME part is large, down to 1.00× total against 4.12× ME on `e+e−→μ+μ−`.[^p2312]

## vibegraph against MadGraph7 at matched ISA

(> 1: vibegraph faster)

| process | scalar: MG scalar+FMA / vg v3 | 4 lanes: MG avx2 / vg lanes4 | 8 lanes: MG 512z / vg lanes8 | MG not recycled: MG scalar plain / vg base | vg v3 scalar vs F paper |
|---|--:|--:|--:|--:|--:|
| `ee_to_mumu` | 0.83× | 1.26× | 1.20× | 0.99× | 1.23× |
| `ee_to_wpwm` | 1.30× | 1.34× | 1.14× | 2.13× | 2.58× |
| `uux_to_uux` | 0.35× | 0.59× | 0.75× | 0.64× | 0.55× |
| `gg_to_gg` | 0.32× | 0.37× | 0.36× | 0.47× | 0.99× |
| `gg_to_ttx` | 0.52× | 0.74× | 0.81× | 1.42× | 1.33× |
| `ee_to_mumua` | 1.25× | 1.28× | 1.15× | 2.46× | 2.20× |
| `ee_to_mumu_tata_qcd0` | 1.21× | 1.33× | 1.27× | 2.96× | 3.02× |
| `uux_to_ccx_emmm_qcd0` | 1.16× | 1.37× | 1.33× | 1.52× | 1.49× |
| `ud_to_epemud_qcd0` | 1.01× | 1.10× | 0.99× | 1.96× | 1.99× |
| `gg_to_ttxgg` | 0.25× | 0.18× | 0.15× | 0.60× | 0.56× |
| **geomean** | 0.70× | 0.81× | 0.78× | 1.28× | 1.38× |

## The gg→tt̄gg gap

### Width convention and C-parity

MadGraph7 defaults `zerowidth_external` to true. That drops the width of an internal
propagator whose particle is also external, here the internal tops.[^mg7-zwe] It
changes |M|² by 3.5e-5 against MadGraph 3.x and vibegraph:

- MadGraph7 default: 6.40548e-7
- `set zerowidth_external False`: 6.40526e-7, which matches vibegraph to 1e-15

It also makes MadGraph7's C-parity de-duplication exact.[^mg7-csym] That
de-duplication pairs helicity row h with its all-flipped row, checks the pairs on a
20-call scan, and computes only one row of each pair. With zero widths every pair
matches and 32 of 64 rows are built; with widths kept no pair matches at the scan's
tolerance and all 64 are built.

| gg→tt̄gg, µs per ME | MG7 C++ default | MG7 C++ widths kept | vg `canonical_root` | vg fermion-vertex root |
|---|--:|--:|--:|--:|
| scalar | 75.4 | 128.7 | 272.8 | 217.1 |
| 4 lanes (MG avx2) | 24.6 | 45.3 | 132.5 | 92.7 |
| 8 lanes (MG 512z) | 18.5 | 38.6 | 120.6 (v4) | — |

The two vibegraph columns come from the rooting probe on the x86-64-v3 build: the
median of 7 interleaved rounds each. Every fermion-root round was below every canonical
round. The 120.6 µs cell is the v4 bench.

MadGraph7's plain Fortran (paper flags) with widths kept is 305.3 µs. A prototype of
the same flip pairing in vibegraph halves gg→tt̄gg only under zero widths; with widths
the pairs differ by 7e-4. On rows where the pairing is exact with widths kept it was
measured at 1.28–1.73×: `gg_to_ttx`, `gg_to_gg`, `uux_to_uux`.

At equal widths, then, the gap is 2.1× scalar (272.8 against 128.7 µs) to 2.9× at
four lanes (132.5 against 45.3 µs), not the 3.6–5.4× the main table shows.

### Instruction census

The compiled, helicity-pruned gg→tt̄gg program has 68,299 instructions. A replay of
`Program::dest` and the operand table attributes each multiply to the instructions
that produced its operands:

| instructions | what they are |
|--:|---|
| 23,040 `MulScalarC` | `Metric × Metric`, every one a `(J·J) × (p·J)` product: a triple-gluon vertex closed as a scalar. Each has a single reader, an `AddScaled`. |
| 14,400 `MulScalarC` | a complex pool constant times a `Metric` or a product, read by 2–3 sums |
| 6,912 `MulScalarR` | that result times a real pool constant, read by 2 `AddScalar`s |
| 11,324 `Metric` | dot products: 4,032 close an FFV line (`GammaVout · propagator`) |
| 5,376 `AddScaled`, 1,536 `AddScalar` | weighted sums: 3,840 `AddScaled` are the triple-gluon closure sums; 1,536 = 24 flows × 64 helicities |

`canonical_root` roots each diagram at the vertex with the fewest attached external
legs.[^root] In gg→tt̄gg that is often an internal three-gluon vertex with no external
legs. There the root's Lorentz structure is evaluated as a scalar network over its
three incoming currents, a sum of `(J·J)((p−p′)·J)` products over every helicity
combination that reaches it.

MadGraph7 instead closes every amplitude as one off-shell current contracted with one
partner wavefunction. In its generated `HelRecyclingCalls.inc` for this process:

- 1,480 `*P1N_*` currents (`FFV1P1N`, `VVV1P1N`, `VVVV*P1N`), with the coupling
  inside the current;
- 1,480 `hr_p1n_fold` calls, each contracting one current with its partners and
  writing the amplitudes with a sign/phase flag;
- about 400 propagating wavefunctions (`VVV1P0_1`, `FFV1_1`, `FFV1_2`, `VVVV*P0_1`).

So MadGraph7 spends one dot product per amplitude, and the current is shared across
every helicity of the partner.

### Rooting probe

The probe in [`scripts/mg7_simd_bench/rooting_probe.patch`](../../../scripts/mg7_simd_bench/rooting_probe.patch)
installs a root override through the test-only hook in `root_diagram.rs`. The override
picks, among the vertices touching a spin-½ line, the one with the fewest external legs.

| row | instructions canonical → fermion root | scalar µs | 4 lanes µs | 8 lanes µs (v3) | max rel. Δ|M|² |
|---|--:|--:|--:|--:|--:|
| `gg_to_ttx` | 222 → 234 | 1.24 → 1.26 | 0.38 → 0.40 | 0.37 → 0.42 | 2e-16 |
| `gg_to_ttxg` | 3,142 → 2,839 | 11.77 → 10.95 | 4.46 → 4.30 | 3.96 → 3.95 | 3e-15 |
| `gg_to_ttxgg` | 68,299 → 48,882 | 272.8 → 217.1 | 132.5 → 92.7 | 136.8 → 105.6 | 7e-15 |

On gg→tt̄gg every `Metric × Metric` product and 3,840 `AddScaled` disappear. In their
place come 3,308 `ScaleVecC`, 428 `PropagateVector` and 480 `AddVector`: the
triple-gluon currents, now built once and shared. `Metric` stays at about 11.4k. The
fermion rule is a probe, not a design. It is neutral to slightly negative on
`gg_to_ttx`, and it cannot apply to pure-gluon rows (`gg_to_gg`, which also trails
MadGraph7 by about 3×), which have no fermion vertex.

The general form is MadGraph's: close an all-boson root as `J_c · V(J_a, J_b)`, with
the current built from two legs and shared across the third leg's helicities and
across the diagrams that share the pair. This is the "partial amplitude factors" level
of [helicity recycling](helicity-expansion.md). Choosing which leg to factor out by
reuse count is the rule the helicity-recycling paper describes.

### What remains after re-rooting

After re-rooting, 21,312 of the 48,882 instructions (44%) are the constant scalings in
rows two and three of the census. `collect_constant_factors` and `fuse_scaled_sums`
fold a constant only into a product or sum that is its single reader.[^fold] These
values are read by 2–3 colour-flow sums, so the constants stay as separate multiplies.
Distributing each into its readers' `AddScaled` weights would remove them, which is
the shape MadGraph's `JAMP += coef·AMP` already has (see
[constant collection](constant-collection-and-fused-sums.md)).

On the 2→6 the constant-collection work found such scalings cost about half their
instruction share in cycles. If that holds here, removing them is worth about 1.2–1.3×
on top of re-rooting. This is an estimate, not a measurement. It would bring the
scalar row to roughly 170 µs, against MadGraph7's 128.7 µs at equal widths. The
four-lane gap also depends on the arena capacity cliff above.

## MadGraph7 recycled-Fortran bug

`output standalone_fortran DIR --hel_recycling=True` of
`u u~ > c c~ e+ e- mu+ mu- QCD=0` returns a |M|² that is low at every point tried:

| √s | relative error |
|--:|--:|
| 300 | −1.03e-4 |
| 500 | −6.74e-4 |
| 1000 | −9.69e-4 |
| 3000 | −1.47e-4 |

The default Fortran and both C++ outputs agree with each other. The other nine rows'
recycled Fortran agrees with the default to ≤ 2e-16. The pattern (always low, varying
with the point) suggests a term dropped by the warm-up's zero classification, but that
is not diagnosed. The MadGraph7-only reproducer and a report draft, not yet filed,
are in [the upstream record](../../upstream/madgraph7-hel-recycling-fortran-low/README.md).

## Found

New work this measurement surfaced, for the backlog:
Items 1–4 are filed as [all-boson-roots-evaluated-as-scalar-networks](../backlog/performance/all-boson-roots-evaluated-as-scalar-networks.md), [constant-scalings-with-several-readers-not-folded](../backlog/performance/constant-scalings-with-several-readers-not-folded.md), [helicity-sum-ignores-exact-c-parity-pairs](../backlog/performance/helicity-sum-ignores-exact-c-parity-pairs.md) and [lanes-gain-less-on-large-programs](../backlog/performance/lanes-gain-less-on-large-programs.md). Item 5 is a rule for comparisons, recorded here.

1. **Close all-boson roots as current · leg.** A three-gluon (or four-gluon) root
   evaluated as a scalar network costs three dot-product products per amplitude.
   Factoring one leg out as `J_c · V(J_a, J_b)` shares the current. The fermion-root
   probe measured 1.26× scalar and 1.43× at four lanes on gg→tt̄gg, but it is neutral
   on gg→tt̄ and inapplicable to gg→gg. The design must re-check `canonical_root`'s
   cross-diagram CSE argument (see [diagram rooting](diagram-rooting.md)) and the
   rooting-soundness harness.
2. **Fold constants into multi-reader sums.** 44% of the re-rooted gg→tt̄gg program
   is constant scalings whose result has 2–3 readers, outside the single-reader rule of
   `collect_constant_factors` / `fuse_scaled_sums`.
3. **C-parity helicity pairing.** It is exact only where no width breaks the flip: it
   halves `gg_to_ttx`, `gg_to_gg` and `uux_to_uux` (1.28–1.73×) but not gg→tt̄gg with
   widths kept. It needs a structural exactness proof, not a numeric scan, to stay
   inside vibegraph's validation rules.
4. **Lane efficiency on large programs.** gg→tt̄gg gets 2.05× from four lanes against
   2.6–3.2× elsewhere. The 508 KiB arena is the suspect; it should be re-measured after
   items 1 and 2 shrink it.
5. **Throughput comparisons against MadGraph7 must state `zerowidth_external`.**
   [MG perf compare](../tooling/mg-perf-compare.md) generates with MadGraph 3.x, which
   keeps the widths, but a MadGraph7 comparison at defaults overstates the gap on any
   process with an external particle that also propagates.

## Reproducing

The scripts are in `scripts/mg7_simd_bench/`. Set `MG7_BENCH_ROOT` to a work
directory; optionally set `MG7_DIR` (a MadGraph7 checkout) and `MG7_VENV`.

1. `gen.sh` and `gen2.sh` generate the C++, Fortran, recycled-Fortran and plain-C++
   trees for `procs.txt`.
2. `build_variants.sh <key>` and `build_extra.sh <key>` build every backend and flag
   set.
3. `BENCH_REPS=5 python3 run_bench.py <keys…>` times them.
4. `vg_table.py` reads the criterion estimates; `final.py` builds the tables.
5. `classify_instrs.py` and `readers.py` produce the census from the instruction dump
   that `rooting_probe.patch` writes.

[^mg7]: MadGraph7 at 6d9720fc81.
[^mg7-hr-opts]: MadGraph7 `--hel_recycling` options.
[^mg7-zwe]: MadGraph7 `zerowidth_external` default.
[^mg7-avx]: `madmatrix.mk` AVXFLAGS.
[^mg7-flag]: MadGraph7 run card `global_flag` default.
[^mg7-csym]: MadGraph7 C-parity de-duplication.
[^p2106]: arXiv:2106.12631, Table 2.
[^p2303]: arXiv:2303.18244, Table 2.
[^p2312]: arXiv:2312.02898, §2 and Table 1.
[^p2503]: arXiv:2503.21935, Tables 1 and 4.
[^root]: `root_diagram.rs`, `canonical_root`.
[^fold]: `fold.rs`, `collect_constant_factors` and `fuse_scaled_sums`.
