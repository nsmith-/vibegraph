---
type: Session Report
title: "M2 report: the matched point, S and H weights and their events"
description: "S and H contributions agree with aMC@NLO at every banked point and add up to the FKS integrand; integrate --matched pythia8 and generate run; with the reference densities S, H and the negative fraction are those of the banked samples."
status: draft
tags: [nlo, matching, mc-at-nlo, pythia, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: code, resource: "https://github.com/nsmith-/vibegraph/commit/379dc43", title: "The matched point, the integrand, the command and their oracles"}
  - {id: tests, resource: "https://github.com/nsmith-/vibegraph/commit/fb75521", title: "The frame of the events and the draw of the scale's sector"}
  - {id: signs, resource: "https://github.com/nsmith-/vibegraph/commit/f5c13f1", title: "The generated sample against the integrated parts"}
  - {id: loops, resource: "https://github.com/nsmith-/vibegraph/commit/fe43f5bc", title: "Matched runs with the loop engine's virtual"}
  - {id: r2, resource: "R2-report.md", title: "R2 report: the dump"}
  - {id: r7, resource: "R7-report.md", title: "R7 report: the banked samples"}
---
Brief: [M2](M2.md). Pieces: [M1](M1-report.md). Event layer: [E0](E0-report.md).

**State.** The whole brief is in, the command included, and since a second request of the
manager also the loop engine's virtual, so that a Born with a jet runs. Every
coefficient, momentum fraction and shower scale agrees with aMC@NLO's dump, and S + H is
the FKS integrand at every point and integrated. The manager ran the lepton-pair case
with the reference densities: S, H and the negative fraction are aMC@NLO's
([below](#against-the-banked-samples)). **Not measured: any matched cross section with a
jet against aMC@NLO.**

# Signatures

All under `vibegraph::nlo::mcatnlo`.

```rust
// start: where the shower starts; the argument for a scale from outside
struct StartPoint<'a> { born: &BornTerm, momenta: &[P], sector: &Sector, event: Option<&RealPoint> }   // Born's CM frame
struct ShowerStart { range: ScaleRange, scales: ShowerScales }
trait StartingScales: Send + Sync { fn start(&self, &StartPoint) -> ShowerStart }
FromKinematics::new(collider_energy)                          // aMC@NLO's; field `factor` is shower_scale_factor

// point
struct Modulations { corners: CornerParameters, no_emission: fn(f64) -> f64, damping: fn(f64, &ScaleRange) -> f64 }
enum Part { FixedOrder, MonteCarlo { partner }, Limit }
struct MatchedContribution { event: EventKind, part: Part, contribution: fks::point::Contribution }
enum Counterterm { NoEvent, NoBorn, Vetoed, Vanished, Present }
struct SectorShower { start, hardness, counterterm }          // written(kind, draw), written_for_born(draw)
MatchedPoint::new(&BoundFks, Modulations, Arc<dyn StartingScales>)
MatchedPoint::{born, born_terms, sector_terms, shower, colour}   // sector_terms(.., wanted: Both | Only(kind), ..) -> SectorShower

// integrand
struct MatchedSettings { modulations, start, born_spread: LikeEmission | Flat, bwcutoff }   // ::new(start)
MatchedIntegrand::new(FksIntegrand, MatchedSettings) -> Result<Self, LhefError>              // : EventIntegrand
MatchedIntegrand::from_run_card(&FksProcess, &PdfMember, AlphaSSource, &RunCard) -> Result<Self, MatchedRunError>
MatchedIntegrand::weights(channel, u) -> MatchedWeights { born, sectors: Vec<SectorWeight> } // sum(), sector_of_scale(draw)
colour::emission_flow(flow, n_in, father, radiated, sister, along_colour) -> Vec<[u32; 2]>
```

With `R`, `C_S`, `C_C`, `C_SC` the matrix element and its limits with their bare
prefactors, `MC` the sum over partners:

```text
H = Π R − Π MC − w_s C_S − w_c (C_C − C_SC)        w_s = (1 − G_s) Π
S = FKS − H                                        w_c = (1 − G_c)(1 − G_s) Π
```

- Born fails the cuts: `Π = 1`, no counterterm and no limit; all of `R` is in H.
- Event fails and the Born passes: `R` is gone from both, the rest stays.
- Radiation harder than the Born's softest jet: no `MC`; `Π` and `G` still act.

**The integrand.** Channels are the S copies of the FKS integrand's channels, then the H
copies. A point is a Born, `ξ̂`, `y`, `φ` and a *group* of sectors, those with the same
mother leg, drawn evenly; all sectors of the group are evaluated. S has one weight, the
sum of everything. H has one per sector, picked by `signed_pick` with the unadapted
draw. This is aMC@NLO's grouping, read off the dump, and it decides `Σ|w|`.

**Labels of `candidate`.** 0: Born flow, by `jamp2` among the leading ones. 1: which of
two gluons takes the colour line. 2: shower scale. 3: the sector whose scale an S event
takes, by the modulus of what each adds beyond the Born terms.

# The command

`integrate --matched pythia8` writes `<out>/matched.bin.zst`; `inspect` and `generate`
read it. `generate` enumerates the process again from the recorded card, rebuilds the
integrand from the recorded run card and densities, and E0's probe values check that it
is the same one. Refused in words: a card without `[QCD]`,
`--no-maxima-scan`, the leading-order sampler's options, `ickkw` other than 0,
fixed-energy beams, two different factorisation scales, more than 1 % of points without
a one-loop amplitude.

**`--virtual loops`.** The artifact has a new field, and its format is version 2:

```rust
// nlo::events::artifact
enum Virtuals { Analytic, Loops(ParsedLoopContent) }          // MatchedSetup::virtuals
Virtuals::provider(&self, &Arc<UFOModel>) -> Result<Box<dyn VirtualProvider>, LoopModelError>
LoopModel::content(&self) -> &ParsedLoopContent                // ufo::loop_model
```

It holds the counterterms and not the model's name alone, which also covers a loop model
from a directory; `integrate` itself builds its provider through this type, so both
commands have the same one. The stored probe values contain the virtual. The counting of
points without an amplitude is the merging session's commit `4bf2039d`, taken over as it
is.

Touched outside `nlo/mcatnlo/` (K4 works in the first two places):

| Where | What |
|---|---|
| `nlo/fks/point.rs` | `sector_terms` split into `event_value`, `sector_limits`, `counter_terms`, `emission`; same results |
| `nlo/fks/integrand.rs` | `FksChannel::born`, `Weigher` taken out of `evaluate`; fields and accessors `pub(in crate::nlo)` |
| `nlo/fks/limits.rs` | `Subtraction::bare_prefactors` |
| `vibegraph-cli/src/integrate.rs` | `--matched`, the artifact's name, one early return |
| `vibegraph-cli/src/integrate/nlo.rs` | `model_alpha_s`, `VirtualObject` and the lost-point checks visible; the refusal of `generate` names `--matched` |
| `vibegraph-cli/src/integrate/matched.rs` | new: the run |
| `vibegraph-cli/src/generate/matched.rs` | E0's hook replaced |
| `lhef/resonance.rs` | `ResonanceLine::is_resonant` |

# Oracles

**S + H is the FKS result** (`point_tests`, `integrand_tests`).

| Test | Compared | Off by | Cannot see |
|---|---|---|---|
| point by point, per term, coefficient by coefficient | 4 Borns (`u u~ > e+ e-`, `+ g`, `u g > u e+ e-`, `+ g g`), 3 settings | 2.6e-16 | the counterterm, `Π`, `G`, scales: they cancel |
| point of the hypercube, cuts, densities, a different scale per term | 0 jets, 1 jet; 1500 points, both spreads of the Born terms | 2.3e-16 | the same, and the grouping |

"Settings" are the defaults, wrong modulations, and wrong modulations with wrong starting
scales. 190 of the one-jet points have a Born that fails the cuts.

**The dump** (74 points, 215 sectors; `points_are_those_of_the_reference`). Limit 1e-9;
the test pins every count.

| Quantity | Nonzero, 0 / 1 jet | Off by |
|---|---|---|
| real in H (1) | 30 / 119 | 4e-12 |
| real in S (11) | 16 / 37 | 4e-12 |
| the same at `1 − y` or `ξ` below 1e-5, limit 1e-7 | 0 / 8 | 1.3e-8 |
| counterterm in S (12) and in H (13), each | 10 / 74 | 9e-13 |
| counter-events with the limits, in S (4, 5, 6) | 89 / 285 | 1.3e-11 |
| limits in H (8, 9, 10) | 13 / 30 | 3.9e-11 |
| Born and remnant (2, 3) | 60 / 216 | 5e-13 |
| virtual (14), 0 jets only | 20 | 1.2e-11 |
| momentum fractions, `x_B/z` included | 1658 | 4e-13 |
| `SCALUP` of S, of H, of the n-body terms, from the banked uniforms | 198, 198, 74 | 4e-13 |
| sector whose scale the S event takes | 69 draws | exact |

What it cannot see: the Born's measure (read off type 2, so that row only checks the
other factors), densities, several leading flows, a Born that fails the cuts,
`x_B/z > 1`. 17 terms at `ξ` or `1 − y` below 1e-6 are left out: aMC@NLO has a limit in
place of the matrix element there. The wider limit near a corner is the rounding of a
sum `1/√s` of diagrams `1/s`: `ε(1−y)^(−3/2)` is 3e-8 at the closest point.

**σ_S + σ_H against σ_NLO**, `p p > e+ e-` (u, d) at 13 TeV with toy densities. pb.

| | S | H | S + H | χ²/dof | pull | negative |
|---|---|---|---|---|---|---|
| FKS, 5 seeds | | | 5284.3 ± 5.1 | 0.39 | | |
| defaults, 5 seeds | 4679.3 ± 5.6 | 606.8 ± 3.3 | 5286.1 ± 6.5 | 2.87 | +0.22 | 2.8 % |
| other modulations, 5 seeds | 4502.6 ± 5.9 | 784.1 ± 4.9 | 5286.7 ± 7.6 | 2.26 | +0.26 | 3.9 % |
| FKS, 20 seeds, 4 times the points | | | 5287.4 ± 1.2 | 0.92 | | |
| defaults, 20 seeds | 4681.6 ± 1.4 | 607.3 ± 0.8 | 5288.9 ± 1.6 | 0.75 | +0.71 | 2.85 % |
| other modulations, 20 seeds | 4507.2 ± 1.5 | 782.8 ± 1.0 | 5290.0 ± 1.8 | 0.54 | +1.20 | 3.9 % |

The five-seed rows are the default test, the others its ignored sibling. The densities
are made up, so 2.85 % says nothing about 6.9 % or 7.8 %.

## Against the banked samples

Run by the manager on its host at `379dc43`, quoted from its message; this session has not
repeated it. `p p > e+ e-` at the reference setup, release build, `--fixed-budget --neval
400000 --niter 6`, 10 s a seed. pb.

| Seed | σ | S | H | negative |
|---|---|---|---|---|
| 21 | 1802.2 ± 1.7 | 1355.3 | 446.91 | 7.78 % |
| 22 | 1802.6 ± 1.8 | 1354.3 | 448.30 | 7.75 % |
| 23 | 1803.4 ± 1.8 | 1356.2 | 447.20 | 7.77 % |
| 24 | 1799.6 ± 1.7 | 1354.2 | 445.45 | 7.81 % |
| 25 | 1801.7 ± 1.7 | 1355.4 | 446.23 | 7.75 % |
| mean | 1801.9 | 1355.1 | 446.8 | 7.77 % |
| aMC@NLO (R7) | 1802.4 ± 1.2 | 1354.9 ± 1.3 | 447.5 ± 1.1 | 7.80 % |

`Σ|w|` is 2134.1 at seed 21 against 2138.7, 0.2 % low. The means are this report's
arithmetic. After Pythia 8, 100 000 events a seed, `nlo_bank.py compare --shower qed_off`:
pulls −0.36 (σ), +0.17, −0.55, −0.81, +1.50 (0, 1, 2, ≥ 3 jets); p from 0.07 to 0.81 over
the seven distributions; largest bin pull 2.63, where 4.03 is allowed. PASS.

**Events.**

| Test | Compared with | Cannot see |
|---|---|---|
| every splitting's flow, 184 of them, Borns with 0, 1 jet and with 2 gluons | the leading flows of the compiled real process | how often either gluon order is taken |
| 8831 random points made into records, 0 and 1 jet | E0's checks (momenta, shells, colour lines); beam energies from `x`; quark number; `Z` listed within `bwcutoff`; S unchanged by another emission | flavour and flow frequencies |
| an artifact with loops written, read, rebuilt; and with a stub for the virtual, which is refused | the integrand it is of, at the stored points | an error in the amplitudes |
| the binary with a jet and `--virtual loops`, both cards deleted before `generate` | σ_S and σ_H from 300 events | the size of the virtual |
| the shower driver's `read_nlo` on 60 such events, committed | its own checks | a later change of the writer |
| the binary: integrate, generate 2000 events | σ_S and σ_H from the signed events against the integration | the cross section itself |

**What the bank does not have.** The brief says the three cases below occur with one jet
in the Born. With a lepton pair they do not all: one jet means three coloured legs and
one leading flow. A wrong value in any of them changes S and H oppositely, so σ_S + σ_H
and every S + H test stay as they are; only the split, and the shower's double counting,
would be wrong.

| Case | Needs | Carried by |
|---|---|---|
| several leading flows | two jets | `the_flows_share_the_whole_born`, `partners_of_hand_written_flows` (M1); `a_splitting_gives_a_flow_of_the_real_process` for their events |
| a gluon joined twice to one partner | two gluons in a singlet, `g g > H` | `partners_of_hand_written_flows` (M1) |
| the global-dipole bound | an outgoing emitter; it is live with one jet, M1's bank has 60 dead partners, 6 of them by the Born dipole | `dead_zones` (dump), `the_softest_of_the_scales_bounds_the_emission` |

# Mutations

One change each, chosen at run time in a scratch build that is not committed. All are
caught; the unchanged build passes.

| Mutation | Caught by |
|---|---|
| soft-collinear limit missing in H | S + H (point and integrand), dump |
| `Π` missing on the limits | dump, integrated |
| shower draw decided after `Π` instead of before | **dump's scales alone** |
| counterterm at the event's `x`, not `x_B/z` | dump, integrated |
| real and counterterm at the Born's scales | **S + H of the integrand alone** |
| probability of a group left out | S + H of the integrand, integrated |
| no crossing of an incoming father's colours | flows, records |
| events left in the partonic frame | **records alone** |
| Born terms counted in the draw of the scale's sector | **that test alone** |
| `generate` with another `μR` than the artifact's | the binary's test |

The third one was a real error of this session, found by the dump. The
extended-validation test has no mutation, since it has not run here. For the loops, the
stub in the library test stands in for one.

# Costs

µs per random point of the hypercube on one core, 20 000 points, toy densities; a throwaway
timing in the test profile at `opt-level = 1`. An empty point costs little, hence the
second number.

| | FKS, one sector | S | H |
|---|---|---|---|
| `p p > e+ e-` | 5.0 (all nonzero) | 7.0 (all) | 6.9 (84 %) |
| `p p > e+ e- j`, `ptj` 20, virtual stubbed | 14.7 (66 %) | 16.4 (52 %) | 36 (61 %) |

H with a jet costs more than S because it is evaluated also where the Born fails the
cuts, and every sector of the group then needs its real matrix element. Integrated,
`p p > e+ e-` took 29 s against 21 s for the same number of points (14.4 M, 4 cores,
gate profile).

# Gates

The table is for the lepton-pair state, up to `f5c13f15`. **The full and the hermetic run on
`fe43f5bc`, with the loops, had not finished when this was written.**

| Command | Result |
|---|---|
| `cargo fmt --all --check` | clean |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| the same with `-p vibegraph-lib --features extended-validation`, and `-p vibegraph` | clean |
| `cargo test --workspace --no-fail-fast` | 3111 passed, 0 failed, 47 ignored |
| `cargo test --locked --workspace --no-fail-fast`, checkout without the submodule | 3109 passed, 2 failed, 47 ignored; see below |
| `python3 scripts/kb.py lint` | 0 errors |

The full run was on the first commit's tree, the hermetic one on the second's; later
commits change tests and this report. The two failures are
`cli_pdf_cache`'s tests that start the binary as another user, who could not enter the
private directory that checkout was in ("Permission denied" on the proc card). From
`../hermetic`, on the third commit, `cargo test --locked -p vibegraph --test cli_pdf_cache
--test cli_matched --test cli_reference_docs --test cli_nlo` passes: 12, 2, 1 and 14.

**For the manager**, with the PDF set (`pixi run fetch-pdf-4f`). The numbers above are not
this test's: its run card could not be read until `cec80e9d`.

```
cargo test -p vibegraph --features extended-validation --test validate_matched_amcatnlo -- --nocapture
```

Five seeds of 2.4 M points through the binary, card
`validation/nlo/dy13_4f_matched_run_card.dat`. It asserts σ, S and H within 3.5 combined
errors of R7's bank, each known to 0.4 %, and `Σ|w|` within 2 %; it prints the negative
fraction. If σ agrees and S does not, look at the counterterm's assembly before the
modulations: all of them agree with the dump. If only `Σ|w|` is off, it is the grouping
or `BornSpread`. The FKS refactoring also asks for `validate_nlo_fks`:

```
cargo test -p vibegraph-lib --features extended-validation --test validate_nlo_fks -- --nocapture
```

# Deviations and decisions

- **All sectors of a group at a point**, where the brief says one sector per point: aMC@NLO
  does so, and the modulus the brief wants compared depends on it.
- **Terms on Born kinematics carry `4 r_ξ r_y`**, aMC@NLO's sampling density of the
  radiation, which averages to one. `BornSpread::Flat` switches it off.
- `shower_scale_factor` is not a field of this program's run card; the factor is 1.
- `EventCandidate::matching` stays empty; it is for merged samples.
- `ALPHA_QCD` and `SCALUP` of an S event are at the Born, those of an H event at the event.

# For downstream sessions

- **Merging (X3).** Implement `StartingScales` and pass it as `MatchedSettings::start`;
  its `StartPoint` has the momenta that `lowest()` was defined on. Per-point `μR`, `μF`
  go through the FKS integrand's `ScaleChoice`; `Term::Event` is asked at the event also
  where that fails the cuts, since the counterterm needs it. Fill `matching` in
  `candidate`. A part per multiplicity needs one `MatchedIntegrand` each.
- **One jet at 13 TeV: read the lost-point warning.** With the made-up densities 1.2 % of
  65 869 points had no amplitude and the run was refused. They were all above 1 TeV with
  `pT²/ŝ` below about 1e-3; none of the 57 653 points below 1 TeV was lost. The share with
  real densities is unmeasured. The hermetic test therefore runs at 2 TeV.
- `integrate::matched::process` takes the provider; the merging's `processes` needs it in
  place of its fixed analytic one. K4 counts lost points in its own way in `fks/point.rs`.
- `MatchedIntegrand::fixed_order()` is the FKS integrand with the same settings, for a
  comparison at the same points.

# Errors found

- **Mine.** `dy13_4f_matched_run_card.dat` had the name and value of its run tag
  exchanged, which the reader refuses, and the first version of this report did not say
  that the card had never been read. The manager found it. A hermetic test reads it now.
- **Brief.** "They occur with one jet in the Born": see above. R2's correction about S
  and H drawing separately is its number 4, as the dispatch says, not 3 as the brief does.
- **M1's note that the vanished counterterm is judged before `Π`** is right and matters:
  `Π` is zero for every emission below its window, which is most of the soft region.

# Found

- `inspect --output-ldjson` still refuses a matched artifact, as E0 left it.
- A one-jet matched run has no σ gate: nothing integrates one, here or in the bank.
