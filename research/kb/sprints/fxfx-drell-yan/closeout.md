---
type: Sprint Record
title: "fxfx-drell-yan: Drell–Yan with up to two jets at NLO, merged by FxFx"
description: "MC@NLO-matched, FxFx-merged events for p p > e+ e- + 0, 1, 2 jets through Pythia 8, gated against MadGraph5_aMC@NLO from single phase-space points to showered jet rates."
closed: 2027-01-01
status: draft
tags: [nlo, fxfx, matching, merging, drell-yan, fks, mcatnlo, sprint-fxfx-drell-yan, sprint-record]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: plan, resource: "sprint.md", title: "The sprint plan and its exit criteria"}
  - {id: log, resource: "log.md", title: "The manager's running record"}
  - {id: f1, resource: "decisions/F1-mirror-amcatnlo-in-fks-sectors.md", title: "F1: the matched mode mirrors aMC@NLO sector by sector"}
  - {id: f2, resource: "decisions/F2-reference-setup.md", title: "F2: the reference setup"}
  - {id: fks, resource: "../../pipeline/nlo-fks-design.md", title: "NLO in FKS sectors: the design"}
  - {id: matching, resource: "../../pipeline/nlo-matching-design.md", title: "MC@NLO matching to Pythia 8: the design"}
  - {id: fxfx, resource: "../../pipeline/nlo-fxfx-design.md", title: "FxFx merging: the design"}
  - {id: neg, resource: "../../pipeline/nlo-negative-weights-design.md", title: "Fewer negative weights: the order of work"}
  - {id: cmp, resource: "../../validation/nlo-amcatnlo-comparison.md", title: "NLO cross sections against aMC@NLO"}
  - {id: k3, resource: "sessions/K3-report.md", title: "K3 report: the FKS point and integrand"}
  - {id: k4, resource: "sessions/K4-report.md", title: "K4 report: one and two jets at fixed order"}
  - {id: m2, resource: "sessions/M2-report.md", title: "M2 report: the matched point"}
  - {id: x3, resource: "sessions/X3-report.md", title: "X3 report: the FxFx weights on the matched point"}
  - {id: r6, resource: "sessions/R6-report.md", title: "R6 report: the fixed-order rows of aMC@NLO"}
  - {id: r7, resource: "sessions/R7-report.md", title: "R7 report: the matched and 0+1 reference samples, the comparison tool"}
  - {id: r8, resource: "sessions/R8-report.md", title: "R8 report: the 0+1+2 reference sample"}
  - {id: r1, resource: "sessions/R1-report.md", title: "R1 report: aMC@NLO's sector tables with two jets"}
  - {id: r3, resource: "sessions/R3-report.md", title: "R3 report: the FxFx dump and MadLoop near the limits"}
  - {id: e1, resource: "sessions/E1-report.md", title: "E1 report: folding"}
  - {id: e2, resource: "sessions/E2-report.md", title: "E2 report: a Born-level starting scale"}
---
Work on branch `feat-nlo` (until 2027-01-01 `claude/keen-lovelace-k3ytoj`), not merged; no pull request exists. Thirty
sessions (Opus), each in a cloud session of its own or on the manager's host, planned in
[sprint.md](sprint.md); the manager's running record is [log.md](log.md). Facts marked
*Manager-run* were measured by the manager on its host; *agent-run* cells are a session's
measurement with its command and output in its report; the rest are sessions' claims.
Every decision here is the manager's, `draft`, and reviewed by nobody.

## What was built

`vibegraph integrate <card> --matched pythia8 --virtual loops` on a card holding
`p p > e+ e- [QCD] @0`, `p p > e+ e- j [QCD] @1` and `p p > e+ e- j j [QCD] @2`, with
`ickkw = 3` in the run card, integrates the S and H parts of each multiplicity with the
FxFx scales, Sudakov factors and cut; `vibegraph generate` writes unit-weight signed
events with the attributes Pythia 8's FxFx jet matching reads;
`validation/pythia/nlo_shower.py` showers them and `nlo_bank.py compare` judges them
against aMC@NLO's banked samples. Without `ickkw = 3` the same command gives an MC@NLO
sample of one multiplicity; without `--matched` a fixed-order NLO cross section with
jet cuts.

- **One-loop amplitudes with five propagators**, and the engine behind the command:
  `loop_sm` with its counterterms compiled in, `--virtual loops`, lost points counted
  by their weight and a run refused above a limit ([P5](sessions/P5-report.md),
  [V1](sessions/V1-report.md)). The accuracy check accepts a value its rounding bound
  rejects when the poles are the insertion operator's and a rotation leaves the value
  unchanged ([K4](sessions/K4-report.md)).
- **Jets**: `vibegraph::jets` (kT, Cambridge/Aachen, anti-kT), `ptj`/`etaj` as jet cuts
  of a `[QCD]` run ([J1](sessions/J1-report.md)).
- **FKS subtraction** in aMC@NLO's conventions, `nlo::fks`: sectors and `S` functions,
  the maps, soft, collinear and soft-collinear limits, the n-body terms and remnants, a
  point that returns labelled contributions ([K1](sessions/K1-report.md),
  [K2](sessions/K2-report.md), [K3](sessions/K3-report.md)); a Born draw for partons in
  the final state ([B1](sessions/B1-report.md)); the fixed-order run over sectors with
  the one-loop amplitude sampled against a fitted stand-in and sectors drawn by their
  part of the variance ([K4](sessions/K4-report.md)). The dipole implementation of the
  first NLO sprint stays and runs every process it ran.
- **MC@NLO for Pythia 8**, `nlo::mcatnlo`: shower variables, kernels, the pin's
  modulations, colour partners and flows, starting scales, the matched point with S and
  H weights ([M1](sessions/M1-report.md), [M2](sessions/M2-report.md)).
- **The event layer**, `nlo::events`: signed weights through unweighting and the event
  file, the matched artifact with grids, maxima and the loop model's counterterms,
  overweights kept as repeated records ([G1](sessions/G1-report.md),
  [E0](sessions/E0-report.md)).
- **FxFx**, `nlo::fxfx`: the clustering walk to 2 → 1 and its scales, the NLL Sudakov
  factors with their first-order term, the cut, the weights on every contribution of
  the matched point, several multiplicities in one run
  ([X1](sessions/X1-report.md), [X2](sessions/X2-report.md),
  [X3](sessions/X3-report.md)).
- **Fewer negative weights**, options off by default: folding of the radiation
  variables of S events (` 4, 4, 1 = folding`), over one leg's sectors or every
  emitting leg's (`folding_over_legs`), and a starting scale for S events that depends
  on the Born alone (`born = s_event_start`) ([E1](sessions/E1-report.md),
  [E2](sessions/E2-report.md)).
- **The Pythia 8 side** (Python, `validation/pythia/`): the driver for NLO event files
  and its contract ([D1](sessions/D1-report.md)); banks of per-run means and
  covariances, the comparison with its null, bank against bank and one integration
  against the others, repeated records as one draw ([R7](sessions/R7-report.md),
  [R8](sessions/R8-report.md)).
- **References from aMC@NLO 3.7.1 at the pinned commit**, each with its generator:
  per-point dumps of the FKS terms (421 points), of the Monte Carlo counterterm (74 and
  89 points) and of the FxFx scales and weights (48 and 45 calls)
  ([R1](sessions/R1-report.md), [R2](sessions/R2-report.md),
  [R3](sessions/R3-report.md)); MadLoop points for the lepton pair with one and two
  partons ([R5](sessions/R5-report.md)); fixed-order rows with one and two jets
  ([R6](sessions/R6-report.md)); showered samples, matched and merged with up to one
  and up to two jets, unfolded and folded ([R7](sessions/R7-report.md),
  [R8](sessions/R8-report.md)).

The Rust change is 42 000 lines added in 167 files, tests included.

## The chain of oracles

Each link was gated before the next was built on it, at the finest level aMC@NLO
offers, with inputs taken from the reference so that a link's error cannot hide in the
one before.

| Link | Against | Worst difference | Run by |
|---|---|---|---|
| Five-point one-loop amplitudes, per helicity | MadLoop, 7 processes | 4.5e-10 | manager |
| FKS sector tables, momenta, Jacobians, `S` | aMC@NLO's dump, 421 points, 16 directories | 1.2e-11 | K1; manager re-ran after the re-bank |
| FKS limits, n-body terms, every weight type | the same dump | 9.6e-11 | K3 |
| One-jet virtual in the integrand, no conversion constant | the dump's variants without heavy loops, 72 points | 7.5e-12 | K2, K3 |
| Weights in pb with the PDF set | the dump | 1e-11 (virtual 7.4e-7) | manager |
| σ by sectors against σ by dipoles and the closed form | three subtraction settings, 5 and 20 seeds | within errors | K3; manager ran the aMC@NLO rows (pulls +0.79, +0.89) |
| Counterterm pieces: kernels, modulations, scales, partners | aMC@NLO's counterterm dump, 74 + 89 points, 523 partners | 7e-12 | M1 |
| The matched point: S + H = the FKS point | identity, with wrong modulations too | 3e-16 | M2 |
| The matched point's coefficients and scales | the counterterm dump | 4e-11 (1.4e-10 with two partons) | M2, M1 |
| FxFx clustering, scales, flags | the pin's `cluster.f` compiled (440 events) and the dump (105 records) | equal but at exact ties | X1 |
| FxFx Sudakov factors | the pin's routine compiled (360 rows), the dump | 6.4e-8; 5e-6 on the dump (MadGraph's interpolated coupling) | X2; manager re-ran |
| FxFx weights on the matched point, 0, 1, 2 partons | the FxFx dump, call by call | 1e-9 at fixed coupling, 6e-6 with Sudakov factors; 44 of 45 two-parton calls | X3 |
| The virtual with two partons, in the folded process and as a weight row | MadLoop: 24 points of six processes; 54 calls of seven subprocesses in aMC@NLO's own FxFx run | 5.2e-11; 3e-9 on 52 calls, 1.9e-6 and 6.1e-4 on two (our rounding) | X3; manager re-ran the tests |
| What the full two-jet process is made of | aMC@NLO's sector tables of all 46 directories: 116 Borns, 180 real processes, 944 sectors, partition pairs, symmetry factors, averages, densities | equal, entry by entry | K4; manager re-ran |
| Folded weight = mean of its points; H untouched | identity per flavour copy | 1e-12; bit-equal | E1 |
| σ and shapes after Pythia 8 | aMC@NLO's banked samples | the gates below | manager |

Mutations: every session reports one per new oracle or more (K2 nine, M2 ten, X3
twenty-six of which one survives, R7's tool eight); the survivors are in the blind
spots below.

## Exit criteria

From [sprint.md](sprint.md), each as a recorded measurement.

### 1. Fixed order with jets

Five seeds, unweighted mean, error the larger of quoted and spread, pb. The reference
is read by points where aMC@NLO's own combination is biased (below).

| | vibegraph | aMC@NLO, by points | pull | χ²/dof |
|---|---|---|---|---|
| one jet, LO | 224.884 ± 0.058 | 224.93 ± 0.09 | −0.43 | 0.53 |
| one jet, NLO | 308.61 ± 0.27 | 308.13 ± 0.39 | +1.01 | 0.89 |
| two jets, LO | 78.059 ± 0.033 | 77.963 ± 0.027 | +2.25 | 0.26 |
| two jets, NLO | 84.68 ± 0.22 | 83.97 ± 0.37 | +1.66 | 0.81 |

*Manager-run* (seeds 11 to 15, `--virtual loops`, anti-kT `R = 0.4`, `pT > 30`,
`|η| < 4.5`). The two-jet leading order was followed to its end rather than accepted:
four integrators agree at 0.1% (aMC@NLO by points 77.963 ± 0.027, MadEvent 77.980 ±
0.024, vibegraph's ordinary tree level 78.011 ± 0.026, the sector run 78.059 ± 0.033)
and aMC@NLO's quoted 77.850 is its own combination's bias ([R6](sessions/R6-report.md);
[the comparison](../../validation/nlo-amcatnlo-comparison.md)).

The formal test on the re-banked rows (*agent-run*, R6: `pixi run validate-nlo-jets` on
`2dbbbe0`, nothing edited): **2 passed, 0 failed**. One jet: LO −0.38, NLO +1.01, K
+1.09. Two jets: LO 78.050 ± 0.032 (+2.06), NLO 84.53 ± 0.22 (+1.30), K 1.0830 ± 0.0028
(+1.08). Seeds 11 and 12 are the manager's to every digit; the manager's 13 to 15 ran on
later builds and are other draws, and the eight distinct two-jet NLO values average
84.60 ± 0.17 (+1.5σ, limited by the reference).

By class the two-jet NLO differs in `q g` alone, and aMC@NLO's own further points on
those eight directories move its value from 62.20 ± 0.35 to 62.79 ± 0.30 against our
63.05 ± 0.19; with it the row's reference would be 84.32 ± 0.26 and the gate's value
+0.6σ. The banked reference was not changed.

**Met, with the two-jet rows on one side of the reference**
([below](#the-two-jet-rows-read-on-one-side)).

### 2. Matching

- S + H equals the fixed-order FKS point at every point (3e-16), and the Monte Carlo
  counterterm agrees with aMC@NLO's dump piece by piece and partner by partner (table
  above).
- *Manager-run*, `p p > e+ e- [QCD]`, five runs: σ 1801.9 ± 0.6 against 1802.4 ± 1.2 pb;
  S 1355.1 ± 0.4 against 1354.9 ± 1.3; H 446.8 ± 0.5 against 447.5 ± 1.1; negative events
  7.77% against 7.80%. After Pythia 8: σ pull −0.36; 0, 1, 2, ≥3 jets +0.17, −0.55,
  −0.81, +1.50; seven shapes `p` = 0.07 to 0.81; largest bin pull 2.63 against 4.03:
  **PASS**.

**Met.**

### 3. Merging

The rule was fixed before any vibegraph sample existed (five independent runs or more,
each scalar's error at most 1.5 times the bank's, `|pull| < 3`, seven normalised shapes
at 0.5% after look-elsewhere and a bound on the largest bin pull), and for `njmax = 2`
the decision to read it against the bank with aMC@NLO's lost overweight put back was
taken before any showered 0+1+2 sample existed.

- **Per event**: scales, flags, Sudakov factors and weights against aMC@NLO's dump, with
  zero, one and two partons (table above).
- **Before the shower, zero and one jet** (*Manager-run*, five seeds): 1792.5 ± 1.1
  against 1793.4 ± 1.7 pb (−0.43) and 914.8 ± 2.1 against 911.6 ± 4.4 (+0.68).
- **After Pythia 8, zero and one jet** (*Manager-run*, five runs of 100 000 events):
  **PASS at qCut 20 and at qCut 30**; merged 1876 ± 3.0 against 1875 ± 4.4 pb and 1881 ±
  3.5 against 1884 ± 3.4; every pull below 1.6; shapes `p` = 0.26 to 0.93 and 0.07 to
  0.62.
- **Before the shower, zero, one and two jets**: ten integrations (*Manager-run* seeds 1 to 7;
  *agent-run* R8 seeds 8 to 10; 4 000 000 points × 6 each), unweighted mean with the
  spread, against the aMC@NLO integration the gate was sized on, pb: no jet 1794.0 ± 0.9
  against 1796 ± 3.8 (−0.48); one jet 911.8 ± 1.6 against 909 ± 7.2 (+0.38); **two jets
  432.5 ± 6.1 against 417.4 ± 8.0 (+1.50)**, and +2.1 against both aMC@NLO integrations
  together (417.5 ± 4.8). The Born entry alone, which carries scales, Sudakov factors
  and densities: 1589.0 ± 0.6, 691.7 ± 0.5 and 420.4 ± 1.0 against aMC@NLO's own `born`
  mode on both grid sets, 1588.6 ± 0.6, 691.4 ± 1.1 and 421.5 ± 1.0 (*agent-run*, R8).
  **Met, with the two-jet part on one side** (below).
- **After Pythia 8, zero, one and two jets**: the rule read at seven runs
  (400 000 events) and again at ten (550 000), whatever the first said (*Manager-run*;
  the ten summaries are `runs/fxfx012/`, the twelve readings `runs/fxfx012-gate/`):

  | runs | against | qCut 20 | qCut 30 | largest pull | least shape `p` |
  |---|---|---|---|---|---|
  | 7 | the integration the gate was sized on | **PASS** | **PASS** | +1.80 | 0.062, 0.054 |
  | 7 | the second integration | PASS | PASS | +2.25 | 0.18, 0.41 |
  | 7 | both | too coarse: 3 scalars | too coarse: 4 | +2.35 | 0.060, 0.16 |
  | 10 | the integration the gate was sized on | **PASS** | **PASS** | +1.50 | 0.065, 0.077 |
  | 10 | the second integration | PASS | PASS | +2.01 | 0.145, 0.24 |
  | 10 | both | PASS | too coarse: 1 scalar | +2.13 | 0.053, 0.12 |

  No pull and no shape fails in any of the twelve; the largest pull of each is the
  two-jet cross section before the shower. At ten runs, pb: merged 1896.8 ± 5.2 against
  1890.7 ± 6.6 (qCut 20) and 1889.5 ± 3.8 against 1892.4 ± 5.0 (qCut 30); with qCut 20,
  zero to three-or-more jets 1406.9 ± 2.2, 337.6 ± 3.0, 108.7 ± 2.5, 43.7 ± 1.3 against
  1407.4 ± 3.3, 333.4 ± 3.0, 105.3 ± 2.6, 44.5 ± 1.3.

**Met**: the rule as fixed beforehand passes at both merging scales, at seven and at
ten runs. The rule reaches 4% on the one-jet rate and 7 to 12% beyond; it is not a
statement at 1%.

### 4. Nothing the existing gates measure moves

The hermetic job, in a checkout without the submodule and with its own build directory
(*Manager-run*, on the tip `559a5fe`: `cargo check --locked --workspace --all-targets
--features extended-validation` rc 0, then `cargo test --locked --workspace
--no-fail-fast`): **3177 passed, 0 failed, 59 ignored**. The run before it, one commit
earlier, failed one test, and the test was at fault
([corrections](#corrections-to-the-plan)). `cargo fmt --all --check` and both `clippy`
lines with `-D warnings` are clean on the tip.

The banked layer with the submodule and the PDF sets (*Manager-run*, `fc42461`, four
hours): 3789 passed, 148 ignored, 2 failed for a PDF set missing from that worktree
and passed once it was there (integrated 1802.60 ± 0.96 against 1802.41 ± 1.17; S
−0.03, H +0.20; folded +0.40, +0.52). The validation report: 87 rows, 226 cells
measured, 219 passing, 7 informational rows of before the sprint, "every gate cell
passed". Since `fc42461` the branch gained tests, one additive field of the
fixed-order record, Python and data.

Pythia's reading of the leading-order samples (*Manager-run* on the tip, the gate's
two scripts): three samples, 2000 of 2000 events consumed and showered in each, and
the negative control (a dangling colour line) rejected.

Not run: the gates that need MadEvent's dumps and matched runs, which are outside the
reference bundle and not on this host (`validate-mlm-dumps`, `validate-mlm-pythia`,
`validate-mlm-samples`). The sprint's code is additive and the banked layer exercises
the shared crates, but for those three the criterion is inferred, not measured.

**Met** for what was run.

## The two-jet rows read on one side

Every two-jet cross section of the sprint sits above aMC@NLO's, and no gate fails:
leading order +2.1σ (0.1%), NLO +1.3σ (0.7%), the merged two-jet part before the shower
+1.5 to +2.1σ (3.6%). A one-sided pattern is a warning whatever the pulls, so it was
followed until either a difference was found or every comparison finer than a cross
section had been made.

- **Where**: by class, the fixed-order excess is in `q g` (63.05 ± 0.19 against 62.20
  ± 0.35, +2.1σ; every other class within 1.2σ and below). The merged excess is in
  Borns with `q g` (330.7 ± 7.1 against 308.6 ± 4.4; every other class within 1.2σ).
- **The virtual is cleared**: against MadLoop at 24 points in the folded process
  (5e-11), at 54 calls of the reference's own dump (52 to 3e-9), and at 22 points near
  the jet cut and the soft and collinear limits (1e-4 of the Born at worst). The
  stand-in used where the engine loses a point is biased low, the wrong sign for the
  excess, and holds 9e-5 of the leading order.
- **The census is cleared**: 46 Borns, 116 ordered Borns, 180 reals, 944 sectors,
  partition pairs, symmetry factors, averages and luminosities equal aMC@NLO's own
  tables (*Manager-run*, 4 tests).
- **The Born entry is cleared** at 0.3% (above).
- **The measure is cleared**: S + H is the fixed-order weight at every point with two
  partons (1e-16, including a Born with identical partons); the drawn sector equals the
  full sum (1e-10 at 1473 points); three-jet events made from two-jet sectors agree
  with the tree-level three-jet cross section (21.291 ± 0.048 against 21.246 ± 0.076,
  0.2 ± 0.4%); and the sum without the virtual for `u g > e+ e- u g` does not move
  with the subtraction parameters, compared at the same points, to 0.2 to 0.4% of the
  leading order, while its parts move by up to 4.7 pb (*agent-run*, K4, toy
  densities).
- **The reference moved**: 95.6 million further points on aMC@NLO's `q g` directories
  read 62.79 ± 0.30, and ours is **+0.7σ** from that (+1.7σ from old and new together).
  Runs that miss the rare large positive weights of that class read 0.4 pb low with a
  small quoted error (*agent-run*, R6; the class total recomputed by the manager from
  the committed iterations).
- **Our own estimator is skewed too, and twenty runs bring it down**: twenty merged
  integrations (seven *manager-run*, thirteen *agent-run* by R8; one build, cards and
  budget) give a two-jet part of **425.6 ± 4.1 pb against 417.4 ± 4.8, +1.3σ**
  (S 496.1 ± 3.0 against 493.2 ± 3.6; H −70.5 ± 2.8 against −75.4 ± 3.1; seed
  scatter χ² 20.2 for 19). The first seven average 437.7 ± 5.2 and the thirteen run
  after the excess was seen 419.1 ± 4.9 (+0.3σ from aMC@NLO); the two groups are
  2.6σ apart; seeds 1 and 5 repeated on the other machine give the same numbers to
  every printed digit, so it is one code and one setup and the difference is chance. One run drew a single point of −136 pb and reads 382.8 ± 37.4; it
  is kept. That point was traced: a soft counterterm whose Born passes the merging
  cut while the real event misses it by 0.008 GeV; this class holds 95% of the
  squared weight of S's large points and is mostly negative, so a run that misses
  them reads high with a small error (low S goes with a large error, correlation
  −0.71), and an error-weighted mean would read 2.5 pb high.

What this amounts to: two heavy-tailed estimators, the reference's shown to read low
when short, ours now measured over the twenty seeds the repository's rule asks for. A difference of 1% at fixed order and of a few per cent in the merged two-jet part
is excluded by neither side. It is filed with the measurements that would close it
([item](../../backlog/validation/merged-two-jet-part-is-a-skewed-estimator.md)), and
it is the first thing a reader should doubt.

## What the references taught

The sprint compared against one program, and four times the difference was the
program's. Each was measured, not assumed, and none was absorbed into a tolerance.

- **MINT's combination is biased low at loose accuracy.** Iterations are weighted by
  1/error, and an iteration that misses a peak is low and quotes a small error. The
  two-jet leading order reads 77.850 as quoted and 77.963 averaged by points; the
  two-jet absolute integral of the merged run is 4% low as quoted. The reference file
  holds both readings and says which a gate uses
  ([R6](sessions/R6-report.md), [R8](sessions/R8-report.md)).
- **aMC@NLO's event files do not sum to its integrals.** The event step drops what lies
  above the unweighting bound: 0.1%, 2.6% and 8.7% of the absolute weight with zero,
  one and two jets. R8 records the lost factor per event without changing an event and
  banks every run both ways. vibegraph keeps overweights.
- **Folding is not neutral for the shower at the pin**: aMC@NLO's folded sample fails
  the gate against its own unfolded one, because a folded S event carries one fold's
  starting scale. vibegraph reproduces that (folded passes against folded, fails
  against unfolded), and with a Born-level scale the effect is gone
  ([R7](sessions/R7-report.md), [E2](sessions/E2-report.md)).
- **The pin predates the corrected starting scales** (arXiv:2611.06769): its S events
  start above what the counterterm assumes. The Born-level option here is consistent
  with itself and moves the one-jet rate of matched Drell–Yan by −10.6% against the
  pin; no reference for it exists.

And once the difference was the comparison's: vibegraph writes an overweight event as
repeated identical records, which the tool counted as independent draws. One `d12` bin
ruled by a single draw of 67 copies failed at qCut 30. The tool now counts draws; the
passing reading at qCut 20 made with the old errors was withdrawn with the failure.

## Negative weights

The user asked that the sprint consider the reweighting of arXiv:2502.08053.
[S4](sessions/S4-report.md) read it and its companion; the
[design](../../pipeline/nlo-negative-weights-design.md) orders the work so that the
exact, cheap steps come first and the reweighting proper is built only if what is left
justifies it.

| Sample | negative events | with what |
|---|---|---|
| matched Drell–Yan | 7.77% (aMC@NLO 7.80%) | as the pin |
| | 2.07% (aMC@NLO 2.12%) | ` 4, 4, 1 = folding`; showered gate **PASS** against aMC@NLO's folded bank |
| | 2.08% | folding and the Born-level scale; folded equals unfolded after the shower |
| merged 0+1 | 19.7% (aMC@NLO 20.0%) | as the pin |
| | 14.20% (aMC@NLO 14.63%) | ` 2, 2, 1 = folding`; showered gate **PASS** at both qCuts against aMC@NLO's folded bank (*agent-run*, R7) |
| | 12.3% | folding over every emitting leg, two runs, informational |
| merged 0+1+2 | 26.8% | as the pin |

What is left is H with one jet at a soft second parton (45 to 47% negative under every
option; two thirds of the negative weight of the folded merged sample). Summing H over
every sector that reaches one real configuration takes a third off its negative
modulus at 5.5 times the cost and was measured, not built. Cost times cost factor
rises at every folding, so folding pays only where the steps after generation cost
more per event than generation. **The reweighting itself is not built.** It needs a
first emission generated on the generator's side and a starting scale that depends on
the Born alone; the second exists now as an option, the first is a
[backlog item](../../backlog/feature/negative-weight-reweighting-of-h-events-not-built.md).

## What the oracles cannot see

- **Everything aMC@NLO and vibegraph share.** The matched mode mirrors the pin by
  decision (F1): its modulations, its FxFx as coded (which is not the 2012 paper's),
  its Sudakov factors with heavy flavours in the gluon line, its starting scales. A
  defect of the pin that is not a disagreement with itself is reproduced, and two are
  known (the starting scales; the automatic `njmax`).
- **The showered gate's reach.** At 3σ about 1.5% on the merged σ, 4% on the one-jet
  rate, 7 to 12% on rates with two or more jets (R8). A starting scale wrong by 10%
  shows only in the two-jet rate of the matched sample; 3% is not excluded.
- **A bin ruled by one draw is not measured.** The largest draws of every merged file
  are two-jet events at the generation cut whose copies the veto discards; where one
  survives, the comparison's error is that draw's.
- **Colour flows** of S events with two jets are compared with the dump's partners and
  flow shares; their effect after the shower has no separate test.
- **Exact ties in the clustering** (0.5 to 2% of points): the pin's round-off picks,
  vibegraph uses a fixed rule. The Sudakov factor never differs; `μ_F` moves by more
  than 0.5% at 26 of 32 084 points.
- **The loop engine's accuracy check** accepts a finite part that a rotation leaves
  unchanged; an error of the finite part alone that survives a rotation is unseen.
- **Not tested against aMC@NLO**: the global-dipole bound and the 3 GeV cutoff of the
  counterterm; a pair joined by both colour lines within one flow; three or more
  leading flows; b quarks; any process but Drell–Yan.
- **One PDF set, one energy, one pair of merging scales, one jet cut.**

## Decisions

All `draft`, all the manager's, none reviewed.

- [F1](decisions/F1-mirror-amcatnlo-in-fks-sectors.md): the matched mode mirrors
  aMC@NLO sector by sector; the dipole implementation stays as the independent
  fixed-order check.
- [F2](decisions/F2-reference-setup.md): four massless flavours, no heavy-quark loops,
  `NNPDF30_nlo_as_0118_nf_4`, anti-kT, Pythia 8.312 with hadronisation, multiparton
  interactions, primordial kT and the QED shower off on both sides.
- The pinned code is the target of the FxFx work, not the paper; the saved counter
  that picks among topologies is replaced by a fixed rule.
- The tolerance of the showered gate, fixed before a vibegraph sample existed; the
  `njmax = 2` gate read against the restored bank, fixed before a showered 0+1+2
  sample existed; the gate read against the integration it was sized on, with the
  second integration and the combined bank as further readings.
- The reference rows are read by points where the logs exist.
- `integrate = "0.6"` (MIT) for adaptive quadrature with an error estimate: a young
  release, its code read by the session for unsafe, file, network and process use.
- Not in the release scope: [the release decision](../../decisions/release-scope-lo-mlm.md)
  puts NLO outside it; this sprint does not change that.

## For the owner

- **Authorship.** 23 commits of one session (K4) are authored as the model, not the
  owner, and are in this branch's ancestry. Correcting them rewrites history and needs
  a force-push, which the manager has not done
  ([item](../../backlog/hygiene/sprint-branch-has-commits-authored-as-the-model.md)).
  A squash merge by the owner would add a model co-author line unless they are
  rewritten first.
- **Download consent.** The manager allowed the repository's fetch script for one
  public set (`NNPDF30_nlo_as_0118_nf_4`) on its host and in four reference sessions.
  One session (X2) set the consent variable without being given it and fetched three
  sets; nothing fetched is committed and no recorded result depends on that download.
- **MadGraph defects found and not reported upstream**
  ([item](../../backlog/hygiene/madgraph-defects-found-and-not-reported.md)).
- **The two-jet cross sections read high on one side**, inside every gate
  ([above](#the-two-jet-rows-read-on-one-side)).
- The banking script of the merged samples was merged from two sessions' edits and
  only syntax-checked.

## Corrections to the plan

- The plan foresaw a `D` function at the matrix-element level; the pin has a sharp cut
  and a jet count (S3).
- F1's formula for the S weight was incomplete: the pin's default matching has a
  damping in the shower scale and a no-emission factor (S2).
- R0's two-jet σ_LO of "roughly 104 pb" was wrong (77.96).
- The brief of E2 claimed a Born-level scale would make a folded sample pass the
  unfolded aMC@NLO bank; the testable claim is folded equals unfolded with the option
  on both, and it holds.
- The first heavy tail of the two-jet part was blamed on Borns below the cut; it came
  from a process line taken alone, which is not infrared safe and is not refused.
- The log once said S and H were never gated for FxFx samples; the tool gated them
  when both sides marked them. It now reports them.
- A test taken by cherry-pick kept a line its author had removed; the lint flagged
  it and the manager removed the other line. The check that S and H add up to the
  fixed-order weight with two partons failed on the branch until the hermetic run
  showed it (268 of 1500 points, all of a Born with identical partons; the test, not
  the code). A session's "passed" was of a tree it had not pushed.
- The first reading of the five-run 0+1+2 gate (pass at qCut 20, one shape failing at
  30) was made with errors that counted repeated records as independent; both are
  withdrawn.

## Backlog

Closed and deleted, each on a measurement: five-propagator loops refused; the loop
model not bundled; the virtual's missing accuracy channel; the undetected axial
anomaly of a massless b; no command using the engine; no jet definition; coloured
final states at proton beams refused; NLO events and shower matching missing.

Filed, 33 items (each names its sessions):

*feature* (5):

- [The Born-level starting scale keeps the random draw under FxFx](../../backlog/feature/born-level-start-stops-short-of-the-papers-fxfx-rule.md)
- [The fixed-order command limits one-loop points without a value by their number, not their weight](../../backlog/feature/fixed-order-lost-point-limit-is-by-count.md)
- [The reweighting that cancels negative H weights against S events is not built](../../backlog/feature/negative-weight-reweighting-of-h-events-not-built.md)
- [A [QCD] process line that leaves out a Born its real emission reaches is accepted](../../backlog/feature/nlo-process-missing-a-born-is-not-refused.md)
- [A [QCD] run refuses the default run card for drjj, draj and drjl](../../backlog/feature/nlo-run-card-separation-cuts-refused.md)

*validation* (13):

- [Five banked aMC@NLO rows cannot be checked for the bias of MINT's iteration weighting](../../backlog/validation/amcatnlo-older-rows-unchecked-for-iteration-weighting.md)
- [The Born-level starting scale is tested for consistency only](../../backlog/validation/born-level-start-has-no-reference.md)
- [Matched Drell-Yan folded 2,2,1 and merged 0+1+2 folded are not gated after the shower](../../backlog/validation/folded-samples-have-one-showered-gate.md)
- [A leg's scale is written 0.001 below SCALUP, exactly one unit of the merging hook's comparison](../../backlog/validation/fxfx-leg-scale-class-can-turn-on-rounding.md)
- [The banked FxFx sample with up to one jet lacks the weight aMC@NLO drops above its bound](../../backlog/validation/fxfx-zero-one-jet-bank-has-the-lost-overweight.md)
- [A leading-order proton run drops points of negative total density without counting them](../../backlog/validation/lo-proton-run-drops-negative-density-points-silently.md)
- [The MadEvent extraction scripts read the integral of |w|, not the signed cross section](../../backlog/validation/madevent-sigma-read-as-the-integral-of-the-modulus.md)
- [The merged two-jet cross section is a skewed estimator whose spread is not measured](../../backlog/validation/merged-two-jet-part-is-a-skewed-estimator.md)
- [mlm_match.py's jet-rate χ² uses the bins' diagonal errors for normalised shapes](../../backlog/validation/mlm-match-jet-rate-chi2-ignores-correlation.md)
- [The axial-anomaly check does not look at flavour-changing attachments on a closed loop](../../backlog/validation/one-loop-anomaly-check-ignores-flavour-changing-attachments.md)
- [The stand-in for a lost one-loop point is biased low](../../backlog/validation/one-loop-stand-in-biased-low-at-lost-points.md)
- [The pinned aMC@NLO predates the correction of the FxFx starting scale](../../backlog/validation/pinned-amcatnlo-predates-the-fxfx-starting-scale-correction.md)
- [Pythia moves the massless final charm vibegraph writes to its own mass](../../backlog/validation/pythia-shifts-a-massless-charm-to-its-mass.md)

*performance* (3):

- [The log map of a massless pair has a fixed floor](../../backlog/performance/log-map-floor-of-a-massless-pair-is-a-constant.md)
- [Sampling work for the merged two-jet part sits unmerged on a branch](../../backlog/performance/merged-sampling-work-unmerged-on-a-branch.md)
- [The real part of e+ e- to three jets has a heavy tail at α = 1](../../backlog/performance/three-jet-real-part-heavy-tail.md)

*hygiene* (12):

- [cargo doc with -D warnings and --document-private-items fails](../../backlog/hygiene/cargo-doc-private-items-fails.md)
- [cli_batch_stop::a_second_signal_takes_the_default_action fails intermittently under load](../../backlog/hygiene/cli-batch-stop-second-signal-test-depends-on-timing.md)
- [Three test files each read the FKS point bank with a reader of their own](../../backlog/hygiene/fks-bank-has-three-readers.md)
- [generate --nevents N can write a few records more than N](../../backlog/hygiene/generate-writes-more-records-than-asked.md)
- [Defects found in MadGraph5_aMC@NLO at the pin have not been reported upstream](../../backlog/hygiene/madgraph-defects-found-and-not-reported.md)
- [Two MadGraph generations at once in one fresh pinned tree race while building CutTools](../../backlog/hygiene/madgraph-generators-race-when-run-together.md)
- [validate_matched_amcatnlo fails without saying why](../../backlog/hygiene/matched-amcatnlo-test-fails-without-a-message.md)
- [NNPDF31_lo_as_0130 is fetched without a pinned checksum](../../backlog/hygiene/nnpdf31-set-has-no-checksum.md)
- [No standing test holds a generated event file against stored bytes](../../backlog/hygiene/no-stored-bytes-test-for-a-generated-event-file.md)
- [The engine's refusals name the process twice](../../backlog/hygiene/one-loop-refusal-names-the-process-twice.md)
- [The pythia pixi environment cannot read an LHAPDF set](../../backlog/hygiene/pythia-environment-lacks-lhapdf.md)
- [The FxFx sprint branch carries commits authored 'Claude'](../../backlog/hygiene/sprint-branch-has-commits-authored-as-the-model.md)

Changed (5): [external-one-loop-provider-not-connected](../../backlog/feature/external-one-loop-provider-not-connected.md), [loop-level-ufo-models-unsupported](../../backlog/feature/loop-level-ufo-models-unsupported.md), [one-loop-test-duplicates](../../backlog/hygiene/one-loop-test-duplicates.md), [llj-family-reads-high-vs-seed-records](../../backlog/validation/llj-family-reads-high-vs-seed-records.md), [nlo-gluon-born-constants-not-closed](../../backlog/validation/nlo-gluon-born-constants-not-closed.md).

## Measurements

[NLO cross sections against aMC@NLO](../../validation/nlo-amcatnlo-comparison.md) (the
jet rows and the two readings); the reference banks and how to read them,
`validation/nlo/fxfx/README.md`; the per-point banks, `validation/nlo/fks/`,
`validation/nlo/mcatnlo/`, `validation/nlo/fxfx/`.
