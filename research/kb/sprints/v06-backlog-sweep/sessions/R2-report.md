---
type: Session Report
title: "R2 report: cross sections and cut decisions for floors, missing ET, isolation and vetoes"
description: "Five MadEvent 3.7.1 tables and their readers: σ for cards without a lower bound on ŝ, for misset, for photon isolation and for three `$` forms, and 6000 accept/reject decisions of cuts.f. misset counts PDG 12, 14 and 16 alone; isoEM rejects any lepton or photon inside the cone; MadGraph's pairing is our `single` mode."
status: draft
tags: [sprint-p, oracle, madgraph, cuts, tau, isolation, misset, onshell-veto, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
measured:
  host: "cloud container, 4 vCPU, linux-64, 2027-01-01 and 02"
  command: "see each section"
sources:
  - {id: brief, resource: "R2.md", title: "R2 brief"}
---
Starting commit `f543d963`. Nothing in `vibegraph-lib/src` or `vibegraph-cli/src`
changes. MadGraph file:line references are to `Template/LO/SubProcesses/` at the
pinned 3.7.1 unless another path is given.

## What changed

| file | what it is |
|---|---|
| `gen_refused_card_sigma.sh` | σ generator, 18 rows in 4 tables; `GROUPS_TO_RUN`, `ROWS`, `SEEDS` select |
| `shat_floor_sigma_reference.json` | T1 |
| `met_isolation_sigma_reference.json` | K1, σ |
| `onshell_veto_chain_sigma_reference.json`, `onshell_veto_lists_sigma_reference.json` | V1 |
| `gen_cut_decisions.py`, `wrappers/cut_decisions_driver.f`, `cut_decisions_reference.json` | K1, decisions |
| `vibegraph-lib/tests/cut_decisions.rs` | reader of the decisions (hermetic) |
| `vibegraph-cli/tests/cli_refused_card_sigma.rs` | reader, fixed-energy σ rows (hermetic) |
| `vibegraph-cli/tests/cli_refused_card_sigma_proton.rs` | reader, proton σ rows (`extended-validation`) |
| `vibegraph-cli/tests/common/refused_cards.rs` | what the two σ readers share |

The σ readers are in `vibegraph-cli/tests/`, not `vibegraph-lib/tests/`, and one
`[[test]]` entry was added to `vibegraph-cli/Cargo.toml`: the rows go through the
shipped binary. The orchestrator agreed to both.

**Table fields.** σ rows: `proc_lines`, `run_card` (a committed base card),
`overrides`, `compiled` (what MadGraph wrote into `run_card.inc`), `smin` (what
`setcuts.f` printed), and per seed `iseed`, `value`, `err`, `min_sqrt_shat` (the
lowest √ŝ among the unweighted events), `lines` (σ per `P` directory). Decision
cases: `family`, `model`, `process`, `run_card`, `madgraph_run_card_inc`, `legs`,
and `points`, each `1` or `0` and then px py pz per final-state leg.

## Cross sections

Five seeds a side, unweighted means, pb. "Today" is this crate on the starting
code. MadEvent's seeds are 20270101 to 20270105, each the first run of its own copy
of the process directory; ours are 11, 22, 33, 44, 55.

| row | card | MadEvent | today |
|---|---|---|---|
| `w_mmnl_ptl0` | `p p > e+ ve`, mmnl 120 to 200, ptl 0 | 20.459(9) | refused: no lower bound on ŝ |
| `w_mmnl_ptl1` | the same, ptl 1 | 20.459(9) | **20.445(12)**, pull −0.93, χ²/dof 1.60 |
| `znunu_nocut` | `p p > vl vl~`, no cut | 8586.5(2.1) | refused: no lower bound on ŝ |
| `znunu_0j1j_mlm` | 0 + 1 jet, xqcut 20, htjmin 100 | 111.40(15), 0-jet line 0 | refused: no lower bound on ŝ |
| `znunu_1j_mlm` | the 1-jet line | 111.40(15) | **111.65(11)**, pull +1.35, χ²/dof 0.38 |
| `ee_photon_nocut` | `p p > e+ e- / z`, no cut | 9.54e6, not a σ | refused, rightly |
| `wj_met40` | `p p > e+ ve j`, misset 40 | 665.2(9) | refused: `misset` |
| `wj_met0` | the same, misset 0 | 1624.4(2.5) | **1624.8(1.7)**, pull +0.15, χ²/dof 1.23 |
| `ajj_iso` | `p p > a j j`, ptgmin 20 | 24899(35) | refused: `ptgmin` |
| `ajj_draj` | the same, pta 20 and draj 0.4 | 24548(36) | **24581(40)**, pull +0.61, χ²/dof 0.50 |
| `zh_h4l_veto` | `e+ e- > z h, h > e+ e- mu+ mu- $ z` | 8.051(6)e-8 | refused: `$` on a decay |
| `zh_h4l` | the same without `$` | 2.1191(26)e-6 | **2.1214(25)e-6**, pull +0.64, χ²/dof 0.55 |
| `dy_two_lists` | `uu uu > e+ e- $ z` + `dd dd > e+ e- $ h` | 481.89(34) | refused: lists differ |
| `dy_uu_noz` | first line alone | 176.00(15) | **176.18(9)**, pull +1.06, χ²/dof 1.00 |
| `dy_dd_noh` | second line alone | 305.72(22) | **305.79(16)**, pull +0.24, χ²/dof 0.07 |
| `dy_dd_noz` | second line, first list | 43.780(35) | **43.805(32)**, pull +0.53, χ²/dof 2.44 |
| `zev_veto` | `u d~ > z e+ ve $ w+, z > e+ e-`, cut_decays F | 1.4214(12)e-4 | refused; `single`: **1.4206(22)e-4**, pull −0.32 |
| `zev` | the same without `$` | 5.1775(33)e-3 | `single`: **5.1726(49)e-3**, pull −0.82; default: 5.2198(75)e-3, **+0.82%** |

The 1-jet MadEvent runs repeat the 0+1-jet runs digit for digit at each seed, so
those two rows are one measurement. `ajj_iso` and `ajj_draj` differ by 1.4%, 7σ:
enough to show the cut is applied, not to test its shape. The decisions do that.

**Which pairing mode MadGraph's number is.** `identical_decay_pairing = single`, as
expected, with and without the veto. The default mode is the registered deviation
([identical particles across decays](../../../process/identical-particles-across-decays.md)),
so **V1 must not gate `zev_veto` in the default mode against this number.** At
`cut_decays = T`, where the default mode does integrate the veto, it reads 124.4
against 123.5 ab for `single` (three seeds each, not banked).

## How MadEvent bounds τ

1. `smin` is the largest of the class sums (`setcuts.f:525-708`). The lepton term
   holds `mmnl²` (`:675`), so both W cards print `smin = 14400`.
2. That term counts leptons over `nincoming+1, nexternal-1` (`:639`), so it misses a
   lepton in the last leg. Measured: `u d~ > e+ ve` prints 14400, `u d~ > ve e+`
   prints 0, on the same card.
3. **`smin` is not a hard limit.** `GENCMS` sets `TAUMIN = 0` (`genps.f:1659`).
   `smin` enters as the scale of the 1/s map (`myamp.f:568-582`), and
   `Source/transpole.f:99-101` returns a draw below that scale unchanged. Calling
   `transpole` directly confirms it. τ below the scale is drawn with probability
   about `smin/s`. The lowest event of the W cards is at √ŝ = 120.000 GeV.
4. **No cut, with a resonance on ŝ** (`znunu_nocut`): a Breit–Wigner map over all of
   (0, 1), no lower limit (`transpole.f:43-67`). Lowest events over the seeds:
   0.77 to 1.66 GeV.
5. **No cut, no resonance** (`ee_photon_nocut`): `xo = 1 GeV²/s` (`myamp.f:544`), or
   4 GeV²/s with the default dynamical scale (`:546-551`). The lowest event is at
   exactly 1.0 GeV in all five seeds: σ is that edge, and the run exits cleanly with
   a small error. Keep refusing this case.

## The missing-ET rule

- `|PDG|` 12, 14 or 16 is the whole rule: `setcuts.f:235-237` is the only place the
  LO template sets `is_a_nu`, and no exporter or `banner.py` code touches it.
- The cut reads the vector sum of those legs, and only if there is one
  (`cuts.f:370`). It rejects below `misset`, or above `missetmax` when that is ≥ 0.
- A dark-matter particle is never counted. On `u u~ > n1 n1 g` (`MSSM_SLHA2`) with
  `misset = 150` the cut rejects nothing; on `e+ e- > n1 n1 ve ve~` only the
  neutrinos count.
- `cut_decays = F` does not exempt a neutrino from a decay (`met_from_a_decay`).
- The source is the same in 2.6.0 to 2.6.4, 2.6.7, 2.7.0, 2.7.3, 2.9.0, 2.9.25 and
  2.9.27 (read, not run).

**Not settled: why `misset = 150` mattered on the bbDM_2HDMa gridpacks.** Stock
MadGraph cannot have cut them unless they hold a neutrino. Whether CMS patches the cut was not
checked: this session was refused access to `cms-sw/genproductions`. The cards may
also differ by something else: `v021-fixes/closeout.md` lists bbDM_2HDMa 600/100
among the pulls that predate this (33.6).

## The photon-isolation rule

On when `ptgmin ≠ 0` (`cuts.f:1104`). Every photon needs `pT ≥ ptgmin`, and then the
cone condition against two sets of partners:

- **Hadronic**: the legs `setcuts.f` calls jets, so b only at `maxjetflavor = 5`.
  Sorted by ΔR, each partial sum of pT inside `R0gamma` must be at most
  `epsgamma·pT_γ·((1 − cos ΔR)/(1 − cos R0gamma))^|xn|` at its own ΔR. ΔR uses
  pseudorapidity and is held in single precision.
- **Electromagnetic** (`isoEM = T`): the other photons and the charged leptons.
  **Here MadGraph has an off-by-one.** The photon sorts first among its own partners;
  `cuts.f:1196` skips it in the sum, `:1202-1204` does not skip it in the limit. Each
  partial sum meets the limit at the *previous* partner's distance, which is 0 for
  the nearest. **So any lepton or other photon inside the cone rejects, whatever its
  pT.** 2.6.0, 2.9.0, 2.9.27 and the NLO template have the same code.

`draj` and `pta` are dropped only for `ptgmin > 0` (`banner.py:4516-4522`): every
isolation card was written with `draj = 0.4`, and all but the last with `pta = 50`;
`run_card.inc` holds 0 for both. The last has `ptgmin = -1`: `cuts.f` isolates, and
`draj` stays 0.4.

## The decision table

25 cases of 240 points: 2 `control`, 9 `met`, 14 `iso`. About a fifth of the points
lie within 1e-3 of a threshold and none within 2e-6. Momenta are rounded to nine
digits before the Fortran reads them. The generator states the rule a second time,
in Python, and stops if `cuts.f` disagrees on any point: that is how the isolation
defect was found (103 of 240 points of `iso_a_ll_j`). A second run reproduced the
table exactly. Two cases reject few points by design (`iso_a_bb_j_four_flavours` 8,
`iso_a_ll_j_no_em` 11): what they test is what the sums must ignore, and their
five-flavour and `isoEM` twins reject 101 and 195.

## Turning rows on

| row | line |
|---|---|
| decisions | add `"met"` or `"iso"` to `ENFORCED` in `cut_decisions.rs` |
| a σ row | change its `Today::Refuses(..)` to `Today::Agrees { target_rel: 2e-3 }` |
| `zev_veto`, default mode | `Today::Deviates`, not `Agrees` |

A refused row fails its test by itself once the card integrates or the case compiles.

## What the tests see

| test | compares | cannot see | mutation that fails it |
|---|---|---|---|
| `cut_decisions` | `Cuts::pass` with `cuts.f`, per point | a threshold off by < 5e-6; lab against partonic frame | see below |
| σ readers | seed means through the binary | compensating errors; an effect below about 0.3% | see below |

Mutations, each run and reverted:

- `cuts.rs`, pair ΔR² threshold × 1.001: `control_a_jj` differs at 19 points.
- `misset` taken out of `UNIMPLEMENTED_CUTS`: "compiles now: add its family". With
  `missetmax` also out and `"met"` enforced, 95 to 129 of 240 decisions differ in
  each of the neutrino cases shown.
- `cuts.rs`, `mmnl` threshold × 0.99: `w_mmnl_ptl1` reads 21.617(12), pull +76.
- The `zev` row in the default pairing mode is a standing known-wrong comparison:
  pull +5.1.
- No mutation was run against the two cards with a `$` on a decay or differing
  lists: they are refused, and nothing on this side computes them yet.

## Gate

On the merge `8df6c12c` of the integration branch; the commit after it changes
documentation and one word of a manifest rationale.

| command | result |
|---|---|
| `cargo fmt --all --check` | ok |
| `cargo clippy --workspace --all-targets -- -D warnings` | ok |
| the same with both `extended-validation` features | ok |
| `cargo test --workspace --no-fail-fast` | 2624 passed, 0 failed, 30 ignored |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | 2624 passed, 0 failed, 30 ignored |
| `cargo test -p vibegraph --features extended-validation --test cli_refused_card_sigma_proton` | 3 passed |
| `scripts/check-tracked-files.sh` | ok |
| `python3 scripts/kb.py lint` | 0 errors |

Not run: `pixi run validate`. No amplitude, sampler or existing reference changes.

## Items

None is closed here; this session supplies what T1, K1 and V1 are checked against.
`misset-cut-unimplemented`'s `closes_when` counts "the model's invisible particles",
which 3.7.1 does not. The brief's item 9 is met by `zev` rather than by
`e+ e- > z u u~, z > u u~`, which is refused even without `$` as ambiguous.

## Decisions wanted

1. `isoEM`: reproduce MadGraph's any-partner rejection, or the documented formula.
   Recommended: reproduce it, since it is what the samples were cut with.
2. `misset` on a dark-matter model: follow 3.7.1 and apply nothing, or wait for the
   CMS check. Recommended: implement the neutrino rule, and settle the gridpacks
   before claiming them.

## Found

- **The isolation off-by-one above** is a MadGraph defect and not in the
  [register](../../../validation/madgraph-defects.md).
- **A lepton in the last leg is missed by `smin`'s lepton term** (`setcuts.f:639`).
  Soft, since `smin` is not a hard limit.
- **Two source comments in `cuts.rs`** (`refuse_misset_floor`) call MadEvent's τ
  minimum a limit that can remove phase space. By the reading above it only makes
  that region unsampled. Not changed: not this session's file.
- **A fixed-energy card whose process lines have different external particles is
  refused** (`b b~ > ta+ ta-` with `b b~ > mu+ mu-`). No backlog item names it by that message.
- `generate_events` lost one seed to the known `libgammaUPC.a` compile race; the
  seed helper caught it and a rerun passed.

## Concepts corrected

[Cut-implied timelike floors](../../../phase-space/cut-implied-timelike-floors.md)
called MadEvent's τ minimum "the one hard limit"; it now says what the sampler does.
