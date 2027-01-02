---
type: Session Report
title: "RB report: MadGraph cross sections for the loop-induced rows and the five-flavour jet row"
description: "p p > h j through the top loop is 11.939 ± 0.011 fb above 400 GeV (document: 11.9). Effective vertex, g g > a a and five-flavour Drell-Yan with a jet at NLO are banked with five seeds each."
status: draft
tags: [nlo, loop-induced, higgs, madgraph, amcatnlo, reference, seed-sweep, report, sprint-massive-loops-higgs-jet]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: machinery, resource: "https://github.com/nsmith-/vibegraph/commit/fcfb48a0", title: "Loop-induced MadEvent references: generator, cards and the di-photon row"}
  - {id: top, resource: "https://github.com/nsmith-/vibegraph/commit/c2e7ba0d", title: "Bank p p > h j through the top loop above 400 to 1250 GeV"}
  - {id: eft, resource: "https://github.com/nsmith-/vibegraph/commit/7ee476a6", title: "Bank the effective-vertex Higgs plus jet row and five-flavour Drell-Yan with a jet"}
---
Branch `claude/fxfx-R6`, merged with `feat-nlo` at `5b829a5a` (merge commit `708bfceb`).
Cloud container, four cores, MadGraph5_aMC@NLO 3.7.1 (the pinned submodule).

# Result

Every row has five seeds (101 to 105) and is their unweighted mean. The error is the larger of the
quoted errors in quadrature and the seeds' spread over √5.

## 1 and 2. `p p > h j`: the top loop and the effective vertex

Cumulative cross section in fb above each p_T(H). The document's numbers are the brief's copy of its
table 1. "Closed form" is the effective vertex by quadrature (below).

| p_T(H) > | top loop | document | ours / document − 1 | within its rounding | effective vertex | closed form | document |
|---|---|---|---|---|---|---|---|
| 400 | 11.939 ± 0.011 | 11.9 | +0.3% | yes | 32.461 ± 0.005 | 32.464 | 32 |
| 450 | 6.523 ± 0.006 | 6.5 | +0.4% | yes | 21.190 ± 0.003 | 21.195 | 21 |
| 500 | 3.690 ± 0.003 | 3.7 | −0.3% | yes | 14.223 ± 0.002 | 14.227 | 14.2 |
| 550 | 2.153 ± 0.002 | 2.1 | +2.5% | no | 9.770 ± 0.002 | 9.772 | 9.8 |
| 600 | 1.2906 ± 0.0011 | 1.28 | +0.8% | no | 6.843 ± 0.001 | 6.843 | 6.8 |
| 650 | 0.7914 ± 0.0009 | 0.79 | +0.2% | yes | 4.872 ± 0.001 | 4.873 | 4.9 |
| 700 | 0.4957 ± 0.0005 | 0.49 | +1.2% | no | 3.5185 ± 0.0008 | 3.5194 | 3.5 |
| 750 | 0.3165 ± 0.0003 | 0.32 | −1.1% | yes | 2.5727 ± 0.0006 | 2.5736 | 2.6 |
| 800 | 0.2053 ± 0.0002 | 0.20 | +2.6% | no | 1.9016 ± 0.0005 | 1.9025 | 1.90 |
| 850 | 0.1352 ± 0.0002 | 0.135 | +0.1% | yes | 1.4194 ± 0.0004 | 1.4198 | |
| 900 | 0.09020 ± 0.00008 | 0.090 | +0.2% | yes | 1.0682 ± 0.0003 | 1.0685 | |
| 950 | 0.06096 ± 0.00005 | 0.061 | −0.1% | yes | 0.8100 ± 0.0002 | 0.8101 | |
| 1000 | 0.04166 ± 0.00004 | 0.041 | +1.6% | no | 0.6184 ± 0.0001 | 0.6183 | |
| 1050 | 0.02876 ± 0.00003 | 0.029 | −0.8% | yes | 0.4748 ± 0.0001 | 0.4748 | |
| 1100 | 0.02003 ± 0.00002 | 0.0199 | +0.6% | no | 0.3665 ± 0.0001 | 0.3664 | |
| 1150 | 0.01405 ± 0.00002 | 0.0139 | +1.1% | no | 0.2842 ± 0.0001 | 0.2842 | |
| 1200 | 0.00994 ± 0.00002 | 0.0098 | +1.4% | no | 0.2214 ± 0.0001 | 0.2213 | |
| 1250 | 0.00708 ± 0.00001 | 0.0070 | +1.1% | no | 0.1731 ± 0.0001 | 0.1730 | |

Split by initial state above 400 GeV, in fb:

| | g g | q g | q q~ |
|---|---|---|---|
| top loop | 6.754 ± 0.007 | 5.060 ± 0.008 | 0.1242 ± 0.0005 |
| effective vertex | 14.557 ± 0.003 | 17.329 ± 0.005 | 0.5738 ± 0.0003 |

The `q q~` seeds of the top loop scatter more than they quote (χ²/dof 6.1). It is 1% of the sum.

**Comparison with the document.** The effective vertex agrees with its rounding at all nine entries the
brief quotes. The top loop agrees at nine of eighteen. At the other nine ours is higher, by 0.1% to
0.9% beyond the edge of the rounding. The suspected setting is the **top mass**, and this is not proven:

- The densities, the scale and α_s are shared with the effective-vertex row, which agrees.
- One seed at `m_t` = 166 and 180 GeV gives σ ∝ m_t^1.3 (400–450 GeV), m_t^1.7 (600–650) and
  m_t^2.2 (1200–1250). A mass of 172.5 to 172.8 GeV would absorb most of the excess.
- No common shift fits every entry: 1200 GeV needs −0.9% and 750 GeV allows only −0.5%. The mass
  dependence grows with p_T, which helps but was not fitted.
- An integration error of a few per mille in the document would do as well.

A gate should read our numbers, not the table.

**The effective coupling.** `hgg_plugin`'s vertex is `GH = −α_s/(3πv) · F`, with α_s at the scale of the
event and v = 246.22 GeV from G_F. F = 1 + 7m_H²/(120m_t²) + …, which is 1.0321 at 173.2 GeV (6.5% in σ).
The row sets `MT = 10⁶` GeV in the card, so F = 1, the strict limit. |GH| is 4.14e-5/GeV at p_T(H) = 400 GeV
and 3.65e-5/GeV at 1250 GeV.

**b does not couple.** `loop_sm-no_b_mass` drops the `b b h` vertex and its counterterm on import, and the
generated `g g > h g` loop code contains only the top mass and zero.

## 3. Photon pairs

`g g > a a / t [noborn=QCD]`, p_T > 40 GeV, |η| < 2.5, μ = m_Z, `NNPDF30_nlo_as_0118_nf_4`:
**2.794 ± 0.006 pb**, χ²/dof 0.52. The closed form gives 2.7912 pb (+0.6σ).

## 4. Five flavours at NLO: `p p > e+ e- j [QCD]`

| | LO (pb) | NLO (pb) | K |
|---|---|---|---|
| by points (the gate's reading) | 245.23 ± 0.08 | 338.52 ± 0.49 | 1.3804 ± 0.0020 |
| aMC@NLO's totals | 245.17 ± 0.10 | 338.19 ± 0.33 | 1.3794 ± 0.0015 |

α_s(m_Z) = 0.1180022, LHAPDF id 91500. Row `dy13_5f_j_ptj30` of `amcatnlo_sigma_reference.json`.
The LO seeds scatter more than quoted (χ²/dof 1.8 by points, 3.1 in the totals).
**`/ t` is accepted** by aMC@NLO for this process. The generated virtuals then have no top mass in them,
so no top runs in any loop. Only the generation was done, no cross section.

# Which subprocesses MadGraph keeps

Read from its own output (`display processes`, 3.7.1, `loop_sm-no_b_mass`):

| Line | Kept | Directories |
|---|---|---|
| `p p > a a / t [noborn=QCD]` | `g g` and all five `q q~`; the same six without `/ t` | `P0_gg_aa`, `P0_qq_aa` |
| `p p > h j [noborn=QCD]` | `g g > h g`, ten `g q > h q` and `g q~ > h q~`, five `q q~ > h g` | `P0_gg_hg`, `P0_gq_hq`, `P0_qq_hg` |
| `p p > h j` at tree level | none: "No amplitudes generated" | |

MadGraph does not discard `q q~ > a a` for having a tree, and **does not warn**. Its one warning, "Some loop
diagrams … are discarded because they are not pure (QCD)-perturbation", is about single diagrams. At one
phase-space point (√s = 1 TeV) MadLoop's squared loop is, unnormalised:

| | finite | 1/ε | 1/ε² |
|---|---|---|---|
| `u u~ > a a` | 4.396e-4 | 2.637e-4 | 4.469e-5 |
| `g g > a a` | 4.668e-5 | −2e-20 | −4e-21 |

The standalone check prints only the finite part; the poles are in `MATELEM(2:3,0)`. An integrated
`p p > a a [noborn=QCD]` therefore contains a meaningless `q q~` piece. No such number is banked. Row 3 is
exactly `g g > a a / t`.

# Commands and cost

| Row | Command (in the madgraph environment) | core-hours |
|---|---|---|
| `hj_top` | `bash validation/madgraph/gen_loop_induced.sh run hj_top` | 10.7 |
| `hj_eft` | the same, `run hj_eft` | 6.1, part of it sharing the cores |
| `aa` | `VG_LI_POINTS=2000 … run aa` | 2.7 |
| `dy13_5f_j_ptj30` | `VG_NLO_CORES=4 bash validation/madgraph/gen_nlo_sigma.sh run dy13_5f_j_ptj30` | 1.4 |

`extract` of the same scripts writes `validation/nlo/loop_induced_sigma_reference.json` and
`amcatnlo_sigma_reference.json`. Cards: `validation/nlo/loop_induced/`, `validation/nlo/amcatnlo/`.
Loop-induced runs are surveys read by points, because MadGraph cannot refine them to an accuracy.

# Oracles

| Check | Compares | Mutation | Cannot see |
|---|---|---|---|
| `validation/nlo/gg_aa_closed_form.py` | row 3 with analytic helicity amplitudes | dropping the single-minus helicities: 73σ; dropping the π²: caught | phases; a loop with masses |
| `validation/nlo/hj_eft_closed_form.py` | row 2 with analytic squared amplitudes, 18 thresholds, largest pull 1.8σ | α_s at m_H, and densities at 2μ: both caught, by over 500σ | **exchanging t and u in `q g`: the mutation survives** (32.46395 against 32.46391 fb). A cut on p_T alone weighs both directions alike |
| heavy top: `VG_LI_MT=5000.`, 400–450 GeV, two seeds | row 1's setup with the effective vertex: 11.20 ± 0.07 against 11.269 fb (−1.0σ) | none made | the dependence on the top mass, errors below 0.6% |
| the document's table | rows 1 and 2 | `m_t` ± 4% moves a slice by 5% to 9% | shifts below its rounding |

Rows 1 and 2 share the blindness to t ↔ u. A session that gates them needs amplitudes at points (RA) too.

# Gate

On `708bfceb`; only this report is added after it. The Rust change is one pinned set in `vibegraph-lib/src/cache/pinned.rs`.

| Command | Result |
|---|---|
| `cargo fmt --all --check` | rc 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | rc 0 |
| the same with `--features vibegraph/extended-validation,vibegraph-lib/extended-validation` | rc 0 |
| `cargo test --workspace --no-fail-fast` | rc 0: 3251 passed, 0 failed, 67 ignored |
| `cargo test --locked --workspace --no-fail-fast`, checkout without the submodule | rc 0: 3251 passed, 0 failed, 67 ignored |
| `validate_nlo_amcatnlo`, `two_jets_at_the_z` (reads the changed reference file) | 1 passed, rc 0 |

Earlier attempts at the test lines failed for reasons of this container: a full disk; then a second checkout under a
directory only root can read, where two tests of `cli_pdf_cache` run the binary as another user; then binaries
still compiled for that checkout's old path. The passing runs are clean builds with incremental builds and debug information off. Not run: `pixi run validate` (the dispatch forbids it) and the ignored
`pinned_checksums_match_the_upstream_archives`, which would download sets without consent.

# Deviations from the brief

- **Row 3 is `g g > a a`, not `p p > a a`.** `q q~ > a a` has a tree, and the square of its loop
  amplitude has infrared poles, so it is no cross section by itself.
- **The scale needs no patch of `setscales.f`.** The run card's `custom_fcts` takes it (`higgs_mt_scale.f`).
- **A patch was needed elsewhere**: `patches/loop-induced-survey.patch`. Loop-induced directories of the
  pinned version do not compile (`ivec` undeclared). It also records the points of each iteration.
- **The densities** came through `validation/pdf/fetch.sh PDF4LHC15_nnlo_mc`, with the checksum pinned in
  `pinned.rs` and `validation/manifest.toml`. The owner allowed the download directly.
- **The work is on `claude/fxfx-R6`**, the one branch this session may push to.
- **Row 4's top mass is 173 GeV**, as in the banked four-flavour card, not 173.2.
- **An effective-vertex row with the finite-m_t factor F was dropped** before it ran: it is the banked row times F².
- Older rows of `amcatnlo_sigma_reference.json` keep their bytes. Extracting them again changes only last digits.
- The merge commit `708bfceb` lacks the `Assisted-by` line. It was pushed before I noticed.

# For downstream sessions

- `loop_induced_sigma_reference.json`: `rows[].above_pt_higgs[]` has `pt_min_gev`, `sigma_pb`, `error_pb`,
  `seed_spread_error_pb`, `chi2_per_dof`, `by_group`, `seeds`. `slices[]` has the same per slice, and its slices
  are statistically independent, while the thresholds are not. The `aa` row has these fields at its top level.
- No Rust gate reads the new rows, and no `[[process]]` of the manifest lists them.
- The closed forms run in seconds and give per-initial-state numbers, a finer target than the sums.

# Errors in the brief

- No patch of `setscales.f` is needed, and `p p > a a [noborn=QCD]` is not what the row wants (both above).
- The pinned checkout has no `heft` model. `hgg_plugin` added to `sm` works.

# Found

- MadGraph's parallel MadLoop initialisation races on `MadLoopParams.dat` and can leave `..false.` in it. The
  generator initialises on one core.
- `run_card.inc` takes the PDF label from `run_card_default.dat` on its second writing. The generator installs the
  card as the default too.
- The disk allowance does not hold two checkouts' debug builds: `target/debug` reached 36 GB and more.
