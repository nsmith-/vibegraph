---
type: Session Report
title: "L1 report: the low-mass Drell-Yan excess is a MadGraph 2.9.18 channel-weight defect"
description: "vibegraph agrees with a refined MadGraph 3.7.1 to 0.2% and 0.1% on cards 408 and 410. 2.9.18 reads low because its sde_strategy = 2 weight puts a false Z pole at m_ll = 9.55 GeV and hands the top of the window to Z channels it then drops. Replacing that one function restores the value; putting it back in 3.7.1 loses it. No vibegraph change."
status: draft
tags: [sprint-p, drell-yan, low-mass, madgraph-defect, sde-strategy, gridpack]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: brief, resource: "L1.md", title: "L1 brief"}
  - {id: register, resource: "../../../validation/madgraph-defects.md", title: "MadGraph defects found by this project"}
  - {id: mg-286feb8, resource: "https://github.com/mg5amcnlo/mg5amcnlo/commit/286feb8e606a4e55951f6ea10ea0e3d145213b13", title: "upstream fix, shipped in 3.6.2"}
---
Branch `sprint-p/L1`, off 55a0c862. vibegraph was built from that commit. No
Rust or script changed. Topic concepts corrected, at the orchestrator's request after the
hand-back: `validation/madgraph-defects.md` (the channel-weight entry, the leading-jet
pT-window entry, which said the cause was not located, and the VBS entry) and
`validation/madgraph-reference-runs.md` (the `sde_strategy` caution).

## Answer

**The reference is wrong, not vibegraph.** σ in pb, unweighted means of 5 seeds,
error from the seed spread, χ²/dof against the quoted errors:

| side | card 408 | χ²/dof | card 410 | χ²/dof |
|---|---|---|---|---|
| gridpack, 2.9.18, one survey | 0.3452(20) | | 0.01577(7) | |
| MadGraph 3.7.1, refined, 10 000 events, `hard_survey = 2` | **0.37564(21)** | 0.36 | **0.016928(21)** | 2.09 |
| MadGraph 3.7.1, the card's own settings, survey only | 0.3763(11) | 1.59 | 0.016910(19) | 0.25 |
| vibegraph, `--target-rel 0.001` | **0.37640(24)** | 2.2 | **0.016946(9)** | 1.4 |
| vibegraph / 3.7.1 refined | 1.0020(9) | | 1.0010(14) | |

The earlier 3.7.1 values (0.37578 and 0.016913) therefore repeat. A short survey
alone is not the cause: 3.7.1 with the gridpack's settings reads the full value.

## The cause

`get_channel_cut` (`genps.f`) is the channel weight at `sde_strategy = 2`. With
`t` already p², 2.9.18 computes `tmp = (t-Mass)*(t+Mass)`, which is `p⁴ − M²`. Its zero
is at p² = 91.188 GeV², so **m_ll = 9.55 GeV**, inside the 1 to 10 GeV window.

1. The weight hands the region around 9.55 GeV to the Z channels (G2, G4): half of it at
   8.0 GeV, 93% at 9.0 GeV. Over 3.7.1's events that is 10.5% of σ for e and μ and 26 to 27% for τ.
2. A Z channel maps m_ll on the real pole, 91 GeV, so almost no point passes `mmll < 10`.
3. `dsample.f` drops a channel that has at most 5 nonzero points after 5 000 000 tries.
   The log says "only 5 points passed the cut and they all returned zero
   therefore considering this contribution as zero".
4. A Z channel that survives is often poorly trained and reads short, so σ also depends on
   the seed when nothing is dropped.

In 3.7.1 the same channels are dropped as often. It costs nothing there, because
they carry about 1e-5 of σ.

## The decisive pair

Only the three lines of `get_channel_cut` are exchanged. Survey, the card's own settings, seeds 101 to 105:

| release | its weight | 408 (pb) | χ²/dof | 410 (pb) | χ²/dof |
|---|---|---|---|---|---|
| 2.9.18 as released | old | 0.3672(58) | 36.9 | 0.01609(31) | 99 |
| 2.9.18, 3.7.1's lines | new | 0.37548(62) | 0.47 | 0.016914(35) | 0.74 |
| 3.7.1 as released | new | 0.3763(11) | 1.59 | 0.016910(19) | 0.25 |
| 3.7.1, the old lines | old | 0.3687(35) | 16.2 | 0.01599(33) | 58 |

- Per seed, 2.9.18 gives 0.3484, 0.3776, 0.3723, 0.3784, 0.3591 on 408, and 0.01507, 0.01684,
  0.01635, 0.01647, 0.01574 on 410. The gridpack's 410 value is inside that range. Its
  408 value is 1σ below the lowest seed.
- **2.9.18 and 3.5.7 are one measurement, not two.** They give the same digits on all ten
  seeds, and so do their patched copies. The sources differ (checked by checksum in the run directories); the
  random sequence does not.
- **A refine does not repair it.** 3.5.7 with 10 000 events reads 0.3656(45), χ²/dof 79, and
  0.01600(29), χ²/dof 219.

## Ratios by level

**Per subprocess**, over the refined 3.7.1:

| card, subprocess | vibegraph | gridpack 2.9.18 | 2.9.18 here, 5 seeds |
|---|---|---|---|
| 408 `g q > l l q` | 1.0021(10) | 0.919(12) | 0.978(18) |
| 408 `g q > ta ta q` | 1.0047(18) | 1.005(16) | 0.996(8) |
| 408 `q q > l l g` | 0.9982(19) | 0.940(20) | 0.966(11) |
| 408 `q q > ta ta g` | 1.0010(66) | 0.844(19) | 0.917(45) |
| 410 `g q > l l q` | 1.0012(13) | 0.925(12) | 0.974(24) |
| 410 `g q > ta ta q` | 0.9999(14) | 1.009(21) | 0.860(61) |
| 410 `q q > l l g` | 1.0002(30) | 0.980(21) | 0.948(16) |
| 410 `q q > ta ta g` | 1.0061(49) | 0.852(21) | 0.821(23) |

The τ rows are not special in vibegraph. In 2.9.18 they can lose more, because a τ pair
starts at 3.55 GeV and a larger share of it lies near 9.55. The largest vibegraph
departure is 2.6σ, one of eight.

**Per m_ll**, 3.5.7 refined over 3.7.1 refined, from the events:

| card | 1–5 | 5–7 | 7–8 | 8–9 | 9–10 GeV |
|---|---|---|---|---|---|
| 408 | 1.015(6) | 0.979(18) | 0.906(54) | 0.855(81) | 0.707(103) |
| 410 | 1.011(7) | 1.012(13) | 0.889(50) | 0.588(90) | 0.487(127) |

**The size, without a fit.** For seed 101 the logs name the dropped channels. Their share of the
3.7.1 events under the old weight, less what the surviving Z channel of the same
subprocess carries, predicts the loss:

| card | predicted loss (pb) | measured loss (pb) |
|---|---|---|
| 408 | 0.0290 | 0.0272(23) |
| 410 | 0.00205 | 0.00186(6) |

410 loses 10% less than predicted. The old weight also changes which configuration
sets the event scale, which would explain that and the +1% at 1 to 5 GeV. I did not test it.

**|M|² was not compared.** The two sides agree per subprocess, and the failing side
is fixed by a sampling function that does not touch |M|².

## `sde_strategy = 1` is not a cross-check

It moves the true answer, because the same weight draws the configuration the
default scale is clustered in. Both programs agree on it:

| | 408 (pb) | 410 (pb) |
|---|---|---|
| MadGraph 3.5.7, `sde_strategy = 1` | 0.36046(70) | 0.016170(28) |
| vibegraph, `sde_strategy = 1` | 0.36170(24) | 0.016181(8) |
| vibegraph, 1 over 2 | 0.961 | 0.955 |

## A reduced public card

`import model sm-no_b_mass`, `generate g u > e+ e- u`, fixed scales at 91.188, the cuts of 408, 5 seeds:

| | fixed beams, √s = 1 TeV, refined (fb) | `p p`, 13.6 TeV, set 325300, survey (fb) |
|---|---|---|
| 3.7.1 | 1.1340(5) | 52.74(12), χ²/dof 0.47 |
| 3.5.7, 3.7.1's lines | 1.1338(6) | 52.77(21), χ²/dof 1.6 |
| 3.5.7 | 1.1332(5) | 50.98(87), χ²/dof **26** |
| vibegraph | 1.1345(7) | 52.85(4) |

With fixed beams no Z channel is dropped, and the old weight gives the right σ with the Z
channels carrying 10% of it. So the old weight is a valid partition, and it does
damage only through channels that are dropped or badly trained.

## Which releases, which gridpacks

Read from `genps.f` at every upstream tag from 2.9.10 to 3.8.2, and the history:

- **Old lines:** every 2.9.x tag from 2.9.10 to 2.9.27, 3.4.1 to 3.5.16, 3.6.0 and 3.6.1. They came
  with `sde_strategy` itself: a29eaca6f (2020-10-01), then 0e09a3951 (2020-12-31). Tags before 2.9.10 were not in the clone.
- **Fixed:** 3.6.2 (286feb8e6, 2025-01-27) and 3.5.17 (186052bbb, 2026-10-06). The 2.9 line was never fixed.
- `UpdateNotes.txt` of 3.7.1 does not mention it. No upstream report is needed.

A card is exposed when its MadGraph has the old lines, it has `sde_strategy = 2`, and a massive s-channel line has
p² = M (in GeV², so √M) inside the cuts: 9.55 GeV for a Z, 8.97 for a W, 11.2 for an H. The loss is
large when the cuts also exclude the real pole, as here. Of the sprint's card inputs, 27 have an old release and
`sde_strategy = 2`:
- 408 and 410, the only two with a low-mass window;
- 14, 100, 101, 112, 113, 136, 142, 478–482, 539–543, 703, 709, 726, 760, 764, 786, 787 and 788. Their loss is not
  measured here. The VBS deficit in the register has this weight as its candidate cause.

## How it was run

- MadGraph 3.7.1 is the pinned submodule (b7687064), 3.5.7 the `madgraph` pixi environment's package, and 2.9.18
  the upstream tag v2.9.18, fetched into the scratchpad with the orchestrator's agreement. All ran from
  copies, one fresh directory per seed.
- **The two sides' inputs.** The param card is byte-identical. `Source/run_card.inc`, compared line by line between 2.9.18 and
  3.7.1, differs only in `GRIDPACK`, `NEVENTS` and parameters 2.9.18 does not have. vibegraph read the same cards with `gridpack = False`.
- Set 325300 came from the LHAPDF site (sha256 `c090add31ec3…`). No other PDF was fetched.
- **One edit to both old releases:** Fortran print formats such as `(a$)` became `(a,$)`, because the environment's gfortran rejects them at run time.

## Gate

| command | result |
|---|---|
| `pixi run kb-lint` | `0 errors` (12 warnings, none in a file this session wrote) |
| cargo fmt, clippy, tests, hermetic, `validate` | not run: no Rust changed |

## `closes_when` of `dy1j-low-mass-reads-high`

- "localised per subprocess against a MadGraph 3.7.1 run of the same card": **met**, table above.
- "the m_ll ≤ 10 GeV cut path checked against cuts.f": **met by result, not by reading.** The compiled cut values
  match, and vibegraph agrees with 3.7.1 per subprocess to within 0.6%. I did not compare `cuts.rs` with
  `cuts.f` line by line.
- "explained or fixed": **met**, explained. The fix is upstream.

## Wanted from the orchestrator

Both were answered on 2027-01-02.

- **Register the defect:** done[^register]. Proven on 408 and 410. The VBS cards stay a candidate.
- **A test:** none, agreed. vibegraph has no defect to guard here. If a low-mass row is wanted, the reduced `p p` card above,
  banked from 3.7.1, is the one.

## Found

1. **The 2.9.18 VBS deficit can now be tested cheaply.** Run cards 134 and 700 on 2.9.18 with the three lines exchanged. That
   would prove or exclude the candidate cause in the register.
2. **Gridpack ratios against 2.9.x need a flag.** A survey that compares with a σ from an exposed card should mark it: its quoted
   error (0.6% on 408) is far below its seed spread (3.5%).
3. **vibegraph reads +0.20(9)% on 408**, the size of `llj-family-reads-high-vs-seed-records`. At 2.2σ it is not established here, and 410 reads +0.10(14)%.
4. **The `madgraph` environment's 3.5.7 does not run a process directory as shipped:** `gensym` aborts on the print formats above.

[^register]: The entries on the `sde_strategy = 2` channel weight, "CMS gridpacks' MadGraph 2.9.18 σ under a leading-jet pT window" and "CMS VBS gridpacks' MadGraph 2.9.18 σ".
