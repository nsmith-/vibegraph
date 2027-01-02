---
type: Sprint Record
title: "massive-loops-higgs-jet: cards as shipped, massive quark loops, H + jet through the top loop"
description: "aMC@NLO cards read and the run chosen from them; massive quark loops and loop-induced leading order in the one-loop engine; p p > h j through the exact top loop against MadGraph and LHCHXSWG-2019-002."
closed: 2027-01-02
status: draft
tags: [nlo, one-loop, massive-quarks, loop-induced, higgs, cards, gridpacks, sprint-massive-loops-higgs-jet, sprint-record]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-02}
sources:
  - {id: plan, resource: "sprint.md", title: "The sprint plan and its exit criteria"}
  - {id: log, resource: "log.md", title: "The manager's running record"}
  - {id: g1, resource: "decisions/G1-scope-and-targets.md", title: "G1: scope, targets and the choices made for the owner"}
  - {id: c1, resource: "sessions/C1-report.md", title: "C1 report: aMC@NLO's run card, the mode from the cards"}
  - {id: m1, resource: "sessions/M1-report.md", title: "M1 report: scalar triangles and boxes with masses"}
  - {id: m2, resource: "sessions/M2-report.md", title: "M2 report: massive quark lines in closed loops"}
  - {id: i1, resource: "sessions/I1-report.md", title: "I1 report: loop-induced leading order"}
  - {id: h1, resource: "sessions/H1-report.md", title: "H1 report: p p > h j through the top loop"}
  - {id: m3, resource: "sessions/M3-report.md", title: "M3 report: five flavours with the top in the loops"}
  - {id: ra, resource: "sessions/RA-report.md", title: "RA report: MadLoop banks"}
  - {id: rb, resource: "sessions/RB-report.md", title: "RB report: MadGraph cross sections"}
---
Closed 2027-01-02 on its seven exit criteria, one day after it was planned. Eight
Opus sessions, each on its own branch, merged by the manager into `feat-nlo`; the
tip at closing is the commit that adds this record. Nothing was posted to GitHub.
In what follows *agent-run* is a session's own measurement, read from its report
and not repeated; *manager-run* was run on the manager's host on the merged tip.

## What was built

- **Cards** (C1, M3). aMC@NLO's run card is read for a `[QCD]` process. The run
  follows the cards: an aMC@NLO card means a matched run, `ickkw = 3` a merged one,
  and the one-loop engine is the virtual wherever the closed forms do not cover
  the process. Fixed order from such a card is asked for with `--matched none`,
  since every card aMC@NLO writes names a shower. The restriction
  `loop_sm-ckm_no_b_mass` loads. A run that leaves quark loops out says which, in
  the log and in the result record, and it asks the amplitudes, not a second
  enumeration.
- **Massive scalar integrals** (M1). `C_0` and `D_0` with every propagator massive,
  closed forms, each value with an error bound that the tensor reduction uses.
  Mixed massless and massive lines are refused by name.
- **Massive quark lines in closed loops** (M2, M3). b and t in loops, their
  counterterms with the top decoupled from the running of `α_s` (five running
  flavours, pinned by the scale dependence to 1e-13). A `[QCD]` run has every
  quark loop of the model; the decoupled theory is asked for on the card with
  `/ b t`, as aMC@NLO spells it, and the banked four-flavour cards say so. `/ t`
  with a massless b is refused as anomalous, where aMC@NLO computes it.
- **Loop-induced leading order** (I1, H1). `[noborn=QCD]`: a process without a
  tree amplitude, its colour basis and helicity sum, through cuts, scales and
  densities to a cross section. Subprocesses that do have a tree are left out
  with a warning naming them (MadGraph keeps them, though their squared loop has
  poles). Two outgoing particles. A scale `sqrt(m² + p_T²)` of the first outgoing
  particle, which MadGraph has no card value for.

In Rust: 91 files, about 11,600 lines added over the sprint.

## Exit criteria

| | Criterion | State | Evidence |
|---|---|---|---|
| 1 | The mode comes from the cards | met | C1's tests; the validator's command line runs a four-flavour FxFx card set with no added option (an edited card: made-up densities, lower energy), and M3's five-flavour FxFx set (0 and 1 jets) runs unedited. Not run: a card taken from a gridpack |
| 2 | aMC@NLO run cards are read | met | C1; the fixed-order row from aMC@NLO's own card, five seeds, pulls +0.18, −0.74, −0.94 (*manager-run* again at close: +0.18, −0.74, −0.94) |
| 3 | Nothing is left out silently | met for quark loops | notice and record field follow the provider. **Not met in general**: see the silent wrong number below |
| 4 | Massive quark loops | met | scalar integrals against COLLIER: 868 compared, 77 refused by name; virtuals with b and t against MadLoop per helicity, seven processes, 20 points, three variants, worst 1e-10 of the Born, and a second bank at two scales, 1.3e-12 to 2.9e-10; `p p > e+ e- j` with five flavours against aMC@NLO, table below |
| 5 | Loop-induced leading order | met | `g g > a a` per helicity against closed forms and MadLoop; σ 2.7919 ± 0.0025 pb against MadGraph's 2.7944 ± 0.0057 (*manager-run*, five seeds, before the top was in those loops) |
| 6 | `p p > h j` through the top loop | met | next section |
| 7 | Nothing existing moves | met on the rows run | hermetic job on the final tip 3262 passed, 0 failed, 68 ignored (*manager-run*); seven aMC@NLO rows with real densities pass, table below; FxFx 0 and 1 jets +0.11 and +0.62σ. Not rerun: the two-jet fixed-order row (hours), the showered gates |

aMC@NLO rows on the final tip, five seeds each, *manager-run*
(`validate_nlo_amcatnlo`, pulls of LO, NLO, K):

| Row | NLO, ours | NLO, aMC@NLO | Pulls |
|---|---|---|---|
| `W+`, m > 50 | 10452.9 ± 4.8 pb | 10443.9 ± 3.0 | +1.17, +1.60, +0.60 |
| DY 200 to 400 | 2.37808 ± 0.00086 | 2.37879 ± 0.00054 | +0.03, −0.70, −0.68 |
| DY 60 to 120 | 1651.34 ± 0.54 | 1652.04 ± 0.44 | −2.35, −1.01, +0.40 |
| `e+ e- > j j`, 500 GeV | 1.81262 ± 0.00057 | 1.81263 ± 0.00023 | −0.28, −0.03, +0.19 |
| DY + jet, four flavours | 308.61 ± 0.27 | 308.13 ± 0.39 | −0.38, +1.01, +1.09 |
| **DY + jet, five flavours, top in loops** | **338.54 ± 0.27** | **338.52 ± 0.49** | **+0.09, +0.04, +0.02** |

The five-flavour row tests the five-flavour subtraction (four flavours there move
NLO by +0.7% on one seed). It does **not** test the top loops, whose effects on
up- and down-type quarks nearly cancel in the sum; the evidence for the top is
the comparison per point and helicity, where one helicity moves by up to 70% of
the Born. The leading-order pull of −2.35 in the `Z` window is one of 21 and was
there before this sprint.

## H + jet through the top loop

The owner's target: `p p > h j` at leading order with the exact top mass, against
the numbers of LHCHXSWG-2019-002 (arXiv:2005.07762, table 1). Setup: 13 TeV,
`m_H = 125`, `m_t = 173.2`, `PDF4LHC15_nnlo_mc`, `μ = sqrt(m_H² + p_T²)`, no jet
cut, cumulative in the Higgs's transverse momentum.

1. **Amplitudes, per point, helicity and colour structure**, against MadLoop in
   quadruple precision, 30 points each (*agent-run*): `g g > h` 3.5e-13,
   `g g > h g` 4.4e-11, `g u > h u` 4.7e-15, `u u~ > h g` 1.0e-12, up to one phase
   a process. Poles cancel; the Ward identity holds with the rational term and
   fails without it; the effective vertex is reached as `1/m_t²`. Extras on the
   same code: `g g > h g g` 8e-10, `g g > h h` 1.7e-6 with one of 30 points
   refused for rounding.
2. **Cross section against MadGraph's loop-induced run** (RB: five seeds, 18
   slices, 10.7 core-hours). Quadrature of our amplitudes without a sampler, on
   the final tip (*manager-run*): χ² 12.9 for 18 slices, mean pull +0.23 ± 0.24;
   above 400 GeV 11.925 fb against 11.939 ± 0.011; by initial state `g g` 6.748
   against 6.754 ± 0.007, `g q` 5.053 against 5.060 ± 0.008, `q q~` 0.1247 against
   0.1242 ± 0.0005. Through the shipped command, five seeds (*agent-run*; rerun by
   the manager, passing): 11.929 ± 0.014 fb above 400 GeV.
3. **The effective vertex at tree level in the same setup**, which has no loop in
   it: χ² 14.6 for 18 slices against MadGraph, and the table's heavy-top column at
   all 18 thresholds (17 round to it, one is 0.01% past the edge).
4. **The published table.** Nine of 18 thresholds agree within its rounding; at
   the other nine the table is lower than both MadGraph and us, by up to 0.6% past
   the rounding edge, more at high `p_T`. A top mass of 172.76 GeV in place of the
   stated 173.2 reproduces all 18 entries (H1's scan by quadrature): evidence that
   the table was made with another mass, not proof. The gate against the table
   allows 1%, **set after the numbers were seen**; the sharp gate is the one
   against MadGraph.

| `p_T(H) >` | ours, quadrature (fb) | MadGraph (fb) | table (fb) |
|---|---|---|---|
| 400 | 11.925 | 11.939 ± 0.011 | 11.9 |
| 450 | 6.515 | 6.523 ± 0.006 | 6.5 |
| 500 | 3.687 | 3.690 ± 0.003 | 3.7 |
| 600 | 1.2899 | 1.2906 ± 0.0011 | 1.28 |
| 700 | 0.4960 | 0.4957 ± 0.0005 | 0.49 |
| 800 | 0.2054 | 0.2053 ± 0.0002 | 0.20 |
| 1000 | 0.04168 (sampler) | 0.04166 ± 0.00004 | 0.041 |
| 1250 | 0.00705 | 0.00708 ± 0.00001 | 0.0070 |

**A scare that was a fluctuation.** The gate's five seeds read the thresholds from
700 to 900 GeV above the quadrature at +1.9 to +3.1σ. The manager took the
thresholds for independent runs; they are sums of the same slices. H1 then
measured: 20 fresh seeds above 700 GeV 0.495722 ± 0.000243 against 0.496001
(−1.15σ, seed spread over quoted error 1.00); 20 fresh seeds of every slice
summed, 0.496028 ± 0.000276; the command's own integrand on a grid without the
sampler, 0.495999; χ²/dof 0.99 on 361 over all slices. An offset of the gate's
size is excluded at 6σ; one below 0.1% is not. Gate, seeds and limits were not
changed.

Cost: 4.2 ms a point for `g g > h g`, 0.25 ms for `g q`; the table in at most 2.3
core-hours.

## What the oracles cannot see

- **A cross section in `p_T` alone** cannot see `t` and `u` exchanged in the
  `q g` amplitude (RB's mutation survives both rows), nor the gluon taken from the
  wrong beam (H1's mutation survives every cross section). The first is covered
  by the per-point bank, the second by a one-point test that the mutation moves by
  32%.
- **The published table** cannot see anything below its rounding (2 to 5%), and
  turned out to be 0.1 to 0.9% from MadGraph for a reason that is only suspected.
- **MadLoop and the engine share the model file**: the Yukawa's scheme and the
  rational terms are common to both sides.
- **The five-flavour cross section** cannot resolve the top loop.
- **"Nothing moves" with made-up densities** (eleven rows equal to 12 digits)
  checks the code path; the rows with real densities are the six in the table.
- **The cards** were written to the format or edited from a committed one; none
  came out of a gridpack.

## Tolerances changed after a reading

Five, each reported by the session that did it, each read by the manager:

| Where | From, to | Reason given |
|---|---|---|
| `g g > a a` against closed forms (I1) | 1e-9, to `1e-10 + 10 ε x⁻⁴`, `x = p_T²/ŝ` | four Gram divisions; the bank that arrived afterwards follows `x^-3.95` at 0.73 ε. The factor 10 is a choice |
| Heavy loops against MadLoop, per row (M2) | 5e-9, to 1e-9 of the point's Born and 1e-7 of the row's own | one helicity with 7e-4 of the Born at 700 GeV; the decoupled amplitude has the same noise there |
| `g g > h h` (H1) | 1e-8, to the rank-four bound above | two Yukawa vertices leave four powers of the loop momentum |
| `g g > h g g` (H1) | one phase a process, to one a pair of incoming helicities and point | MadLoop moves the momenta in their last digits and HELAS turns the helicity states; the test requires opposite configurations to cancel |
| The table's top-loop column (H1) | rounding, to 1% | the table itself is off by up to 0.6% past rounding |

## What the references taught

- MadGraph 3.7.1 keeps `q q~ > a a` under `[noborn=QCD]` and prints nothing,
  though MadLoop's own poles there are not zero; its check program shows only the
  finite part.
- The pinned MadGraph does not compile a loop-induced event directory without a
  small patch (an undeclared variable), and writes `nhel = 1` into its run card.
- MadLoop's double-precision accuracy estimate was wrong by a factor of 4000 at
  one `g g > a a` point; every bank is in quadruple precision.
- OneLOop 3.7.2 returns wrong finite parts for some orderings of four-mass boxes;
  COLLIER's DD branch loses all digits in forward massive boxes.
- aMC@NLO accepts `/ t` with a massless b and computes an anomalous theory.

## Decisions

[G1](decisions/G1-scope-and-targets.md). The owner's: the Higgs target is leading
order; the sprint stays on `feat-nlo`, parallel to mainline, to be merged as one
large pull request when the owner asks; `PDF4LHC15_nnlo_mc` may be downloaded
("yes, sessions may download PDF4LHC15_nnlo_mc", asked in words after a session
declined to act on the manager's reading of silence; two sessions then asked the
owner again in their own sessions). The manager's, **unreviewed**: the mode
follows the run card, with `--matched none` for fixed order; a `[QCD]` run has
every quark loop and the decoupled theory is asked for by `/ b t`; massive
integrals are in the tree, with real masses.

## For the owner

1. **A wrong number one card away from a right one.** With b in the proton's list
   and not in the jet's, `p p > e+ e- j [QCD]` prints 1180 ± 220 pb for about 340
   and says nothing
   ([item](../../backlog/validation/nlo-run-with-a-beam-parton-that-is-not-a-jet-is-silently-wrong.md)).
   This should be refused before any survey of NLO gridpacks.
2. **Behaviour that changed**: an aMC@NLO run card now means a matched run;
   `ickkw = 3` on a tree-level card is a matched FxFx run where it was refused;
   `--virtual` has no analytic default; matched event files are format version 6
   and older ones must be integrated again; `[noborn=QCD]` and `[QCD]` runs
   include the top.
3. **What a survey still lacks**: a card taken from a gridpack has not been run;
   cards with `custom_fcts` are refused by name; which σ a gridpack's log prints
   is not pinned ([item](../../backlog/validation/nlo-gridpack-reference-sigma-not-pinned.md));
   two jets with five flavours were not run.
4. **Not in scope and not done**: any NLO for `h j` (needs two loops), massive
   coloured external legs, mixed massless and massive loop lines, electroweak
   loops, loop models other than `loop_sm`.
5. Standing from earlier sprints: commits authored as the model in the branch's
   ancestry; NLO is outside the release scope decision; the old remote branch
   `claude/keen-lovelace-k3ytoj` is still there.

## Corrections to the plan

- The manager wrote a download consent into G1 from the owner's silence. RB
  refused it; the owner was asked and answered in words.
- RA and RB could push only their old branches (`claude/fxfx-S3`,
  `claude/fxfx-R6`); the briefs named others.
- The brief's "64 boxes with four masses" in the COLLIER bank are massless boxes
  with four off-shell legs (M1).
- `[noborn=QCD]` cannot be written as standalone by MadGraph; `[sqrvirt=QCD]` can
  (RA).
- The manager's request for the "loops left out" accessor reached M2 after its
  hand-back; it came in a second merge, and M3 took it from M2's branch.
- Three manager-run checks misfired before they measured anything (a missing path
  to the density sets, a job that died with its shell, a test named under the
  wrong package and feature); each was rerun and is reported as run.

## Backlog

Deleted (closed): `feature/amcatnlo-run-cards-not-read`,
`feature/nlo-run-mode-not-chosen-from-the-cards`,
`validation/nlo-run-does-not-say-heavy-loops-are-left-out`,
`feature/one-loop-massive-quark-loops-missing`.

Added:
[a beam parton that is not a jet](../../backlog/validation/nlo-run-with-a-beam-parton-that-is-not-a-jet-is-silently-wrong.md) (high),
[no value at small transverse momentum](../../backlog/feature/loop-induced-amplitude-has-no-value-at-small-pt.md),
[MadGraph's loop-induced cards need an edit](../../backlog/feature/loop-induced-cards-from-madgraph-need-an-edit.md),
[card messages name the wrong cause](../../backlog/feature/nlo-card-messages-name-the-wrong-cause.md),
[the anomaly check and flavour-changing vertices](../../backlog/validation/anomaly-check-ignores-flavour-changing-vertices.md),
[reference codes wrong in massive boxes](../../backlog/validation/reference-codes-wrong-in-massive-boxes.md).

Changed:
[the skewed two-jet estimator](../../backlog/validation/merged-two-jet-part-is-a-skewed-estimator.md)
(twenty seeds and the traced point, from the previous sprint's late runs).

Named in reports and not filed: the event artifact's record of the loop content
(M3 raised the format version for it; to confirm), the loop-induced run's own
list of quarks outside the loops, `pt_max_pdg` refused, no Rust gate on the
`g g > a a` cross-section row, H with one jet scattering beyond its errors in the
merged sample.
