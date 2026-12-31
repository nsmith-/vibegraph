---
type: Session Report
title: "X1 report: the NLO integrand at fixed beams"
description: "e+ e- > j j at NLO: B, V + I and R − ΣD each match their closed form at three energies, and their sum gives 1 + αs/π to 0.06% of the correction or better."
status: draft
tags: [nlo, integrand, phase-space, report, sprint-nlo-fixed-order]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-30}
sources:
  - {id: brief, resource: "X1.md", title: "X1 brief"}
  - {id: design, resource: "../../../pipeline/nlo-subtraction-design.md", title: "Fixed-order NLO QCD by Catani–Seymour dipole subtraction"}
  - {id: commit, resource: "https://github.com/nsmith-/vibegraph/tree/nlo/X1", title: "branch nlo/X1: 65fbd88, a9444f5, d35eb21"}
---
`vibegraph-lib/src/nlo/integrand/` replaces the stub `integrand.rs`. The first
complete NLO cross section comes out right: `σ_NLO/σ_LO = 1 + αs/π`, with each
part checked against its own closed form. No defect was found in the code of S1,
I1, V1 or K1.

## Public interface

```rust
// nlo::integrand::process: does not know the beams
pub const TECHNICAL_CUT: f64 = 1e-9;
Renormalisation::at(&AlphaSSource, mu_r: f64);  .mu_r();  .alpha_s();
massless_quarks(&EvaluatedModel) -> Vec<i64>;
real_emissions(born: &Legs, quarks: &[i64], model: &UFOModel) -> Result<Vec<Legs>, SubtractionError>;
NloProcess::new(born: &[DiagramSet], &EvaluatedModel, &dyn VirtualProvider) -> Result<Self, NloError>;
NloProcess::{evaluated(), born() -> &[BornSubprocess], real() -> &[RealTerm], n_f()};
NloProcess::bind(&self, Renormalisation) -> Result<BoundProcess<'_>, NloError>;   // moves αs, then binds
pub struct BoundProcess { pub born: Vec<BoundBorn>, pub real: Vec<BoundReal> }
BornSubprocess::{legs(), correlated() -> &CorrelatedBorn, average()};
RealTerm::{legs(), subprocess() -> &RealSubprocess, average()};
BoundBorn::accepts(&self, momenta, &dyn Observable, &mut PointScratch) -> bool;
BoundBorn::point(&self, momenta, &mut PointScratch) -> BornPoint;   // B and correlations: input of I, K, P
BoundBorn::one_loop(&self, &BornPoint) -> f64;                      // αs/2π (V + ⟨I⟩)_finite
BoundReal::{resolved(momenta), set_technical_cut(f64)};
BoundReal::eval(&self, momenta, &dyn Observable, &mut PointScratch) -> f64;  // R·J − ΣD·J(mapped)

// nlo::integrand::observable
trait Observable: Send + Sync { fn accepts(&self, colourless: &[Momentum]) -> bool; }  // closures too
ColourlessCuts::compile(&RunCard, &Legs, &EvaluatedModel) -> Result<_, ObservableError>;
parton_cuts(&RunCard) -> Vec<(&'static str, f64)>;

// nlo::integrand: two colourless beams
FixedBeamNlo::new(&NloProcess, FixedBeams, Renormalisation, &RunCard) -> Result<_, FixedBeamError>;
FixedBeamNlo::with_observables(&NloProcess, FixedBeams, Renormalisation, &ObservableOf);
FixedBeamNlo::integrate(&self, Budget, seed: u64, &StopSignal) -> NloCrossSection;     // pb
NloCrossSection { parts: [PartResult; 3], terms: Vec<Term>, report }
    .lo()  .born_kinematics()  .part(Part)  .nlo()  .k_factor()      // each an Estimate { value, error }
PartResult { part, sigma, modulus /* Σ|w| */, chi2_per_dof };  enum Part { Born, OneLoop, Real }
```

`average()` is the spin and colour average over the subprocess's **own** incoming
legs times its **own** identical-particle factor. Values from `BoundBorn` and
`BoundReal` are summed over colour and helicity and do not include it.

## Changes outside the new module

All in `nlo/subtraction.rs`, all additive:

- `CorrelatedBorn` keeps its `DiagramSet`; accessor `diagrams()`.
- `RealSubprocess::born_of(dipole) -> &CorrelatedBorn`.
- The private `compile` returns the diagram set with the evaluator.

## Deviations from the brief

1. **`B` and `V + I` are separate channels**, where the brief has one evaluating
   their sum. The m-body part is reported as `born_kinematics()`. σ_LO is then an
   ordinary channel of the same run. The cost: the errors of `B` and `V + I`
   add in quadrature although the two are proportional here.
2. **`integrand` is a directory** (`mod`, `process`, `observable`,
   `emission_map`, `tests`).
3. **The cut path is tested here on one point set**, not left to X2 (below).
4. **Refusals the brief does not name**: Borns of more than one coupling order;
   a line that selects part of an amplitude (excluded particles, decay chains,
   polarised legs, squared orders), because the real emission is enumerated
   without the restriction; a real subprocess that radiates from a Born the
   process does not contain.

## Sampling

Flat RAMBO does not converge. After subtraction a `1/√y` singularity is left, so
the variance diverges logarithmically. The designed escape is in use:
`FinalFinalChannel` draws a Born point from the Born's own diagram maps, then
`y = u²`, `z̃` and the azimuth of K1's inverse map. There is one channel per
dipole and Born map, combined as a multichannel. The real subprocess's diagram
channels were **not** tried.

Relative spread `σ_w/|⟨w⟩|` of the real part of `e+ e- > u u~`, no grid
adaptation (`emission_channels_against_flat_sampling`, ignored), seeds 0, 1, 2:

| points | flat RAMBO | emission channels |
|---|---|---|
| 10⁴ | 12.7, 5.8, 6.3 | 4.0, 3.2, 3.8 |
| 10⁵ | 16.8, 6.8, 8.9 | 3.6, 4.1, 3.6 |
| 10⁶ | 10.7, 21.0, 9.1 | 3.6, 3.7, 3.6 |

Flat: the spread does not settle, and single weights reach 12 000 means.
Emission: it settles at 3.6, with single weights up to 650 means.

## Results

`e+ e- > j j`, four massless flavours, two-loop running from `αs(M_Z) = 0.118`.
Every entry is the unweighted mean over seeds divided by its closed form, with
the quoted error; in brackets the pull and the seed χ²/dof. Closed forms: `LO`
from the electroweak couplings; `V + I` is `2 C_F αs/2π σ_LO`; `R − ΣD` is
`−½ C_F αs/2π σ_LO`; `K − 1` is `αs/π`.

Hermetic test, 5 seeds (1–5), 40 000 × 6 points:

| √s, μR (GeV) | LO | V + I | R − ΣD | K − 1 |
|---|---|---|---|---|
| 35, 20 | 0.99967(33) [−1.0, 0.95] | 0.9997(13) [−0.2, 0.84] | 0.9969(69) [−0.4, 0.72] | 1.0009(29) [+0.3, 0.81] |
| 91.188, 91.188 | 1.00002(32) [+0.1, 0.63] | 1.0003(14) [+0.2, 1.78] | 0.9867(77) [−1.7, 1.54] | 1.0048(32) [+1.5, 1.85] |
| 500, 300 | 0.99989(34) [−0.3, 0.96] | 1.0002(15) [+0.2, 1.98] | 0.980(14) [−1.4, 0.64] | 1.0070(51) [+1.4, 0.83] |
| 91.188, 160 000 × 6 | 0.99984(16) [−1.0, 0.74] | 0.9995(7) [−0.7, 1.15] | 0.9928(39) [−1.9, 1.73] | 1.0019(16) [+1.2, 2.50] |

`R − ΣD` is low in all four rows. That is one fluctuation, not four: the rows use
the same seeds, and so the same random numbers. To rule out a bias, the ignored
sweep `two_jet_rate_converges` takes other seeds and many more of them:

| √s | budget, seeds | LO | V + I | R − ΣD | K − 1 |
|---|---|---|---|---|---|
| 35 | 20 000 × 6, 200 | 1.00007(8) [+0.9, 0.93] | 1.0002(3) [+0.8, 0.97] | 1.0016(16) [+1.0, 1.02] | 0.9997(6) [−0.5, 0.97] |
| 35 | 160 000 × 6, 100 | 1.00002(4) [+0.6, 1.27] | 0.9999(1) [−0.7, 1.33] | 1.0005(8) [+0.6, 0.83] | 0.9997(3) [−0.9, 0.92] |
| 91.188 | 20 000 × 6, 200 | 1.00019(8) [+2.4, 1.00] | 1.0000(2) [−0.1, 1.10] | 0.9995(15) [−0.4, 1.01] | 1.0000(6) [−0.1, 1.09] |
| 91.188 | 160 000 × 6, 100 | 1.00000(4) [−0.0, 1.05] | 0.9996(2) [−2.3, 0.85] | 0.9999(8) [−0.1, 0.93] | 0.9996(4) [−1.3, 0.92] |
| 500 | 20 000 × 6, 200 | 1.00011(8) [+1.3, 1.01] | 1.0000(2) [−0.2, 0.97] | 0.9981(24) [−0.8, 1.02] | 1.0005(9) [+0.5, 0.97] |
| 500 | 160 000 × 6, 100 | 1.00000(4) [+0.0, 1.15] | 0.9996(2) [−2.0, 0.97] | 1.0004(16) [+0.2, 0.98] | 0.9994(6) [−1.0, 0.96] |

The seed scatter matches the quoted errors, and no mean moves when the budget
grows eightfold. The largest pulls are +2.4 (LO) and −2.3, −2.0 (`V + I`), out of
24 numbers; the last two share their seeds. `V + I` is also checked point by
point to 1e-11, so its integral cannot hide a constant.

Absolute numbers of one seed (1), 40 000 × 6, in pb:

| √s | αs(μR) | LO exact | LO | B + V + I | R − ΣD | Σ\|w\| of R − ΣD | NLO |
|---|---|---|---|---|---|---|---|
| 35 | 0.153287 | 254.358 | 254.40(19) | 270.97(20) | −4.084(66) | 7.84 | 266.89(21) |
| 91.188 | 0.118000 | 32970.9 | 32968(24) | 34621(25) | −394.9(74) | 762 | 34226(26) |
| 500 | 0.100091 | 2.1724 | 2.1723(16) | 2.2647(17) | −0.0230(7) | 0.0637 | 2.2418(18) |

**Wall time** per seed on 4 shared cores: 0.3 s at 40 000 × 6, 0.9–1.5 s at
160 000 × 6. About a fifth of the points go to the real part. The 15 hermetic
tests take 12.9 s run one after another.

**Technical cut**: `2 p_i·p_k > δ ŝ` for every pair of partons, `δ = 1e-9`.
`R − ΣD` over its closed form with the same five seeds, 160 000 × 6 at the Z:

| δ | 1e-11 | 1e-9 | 1e-7 | 1e-5 | 1e-3 |
|---|---|---|---|---|---|
| R − ΣD | 0.99990 | 0.99993 | 0.99954 | 0.99863 | 0.99294 |

The error is 0.0037 throughout, but it is common to the row. The shift from 1e-9
to 1e-11 is 3e-5.

## Gate

At `d35eb21`, with `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0`:

| command | result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo test --workspace --no-fail-fast` | exit 0; 84 test binaries, 2717 passed, 0 failed, 33 ignored |
| of these, `nlo::integrand` | 15 passed, 2 ignored |

The MadGraph net was not run: no amplitude or colour code changed.

## Mutations

Each applied alone to the code, `cargo test --lib nlo::integrand`, then reverted.
The unmutated code passes. Built at optimisation level 1; all but the two density
rows ran at `65fbd88`, before `a9444f5` changed the phase-space tests.

| change | failing tests |
|---|---|
| identical-particle factor dropped | `averages_belong_to_the_real_subprocess` |
| real part takes its Born's average | `averages_belong_to_the_real_subprocess` |
| dipoles added | five, among them `real_emission_points_…`, `two_jet_rate_matches_…` |
| dipoles' cuts read on the real momenta | `each_dipole_is_counted_on_its_own_mapped_momenta` |
| `V` dropped | `one_loop_points_…`, both `two_jet_rate_…` |
| finite `I` dropped | `one_loop_points_…`, both `two_jet_rate_…` |
| `V` at `2 μR²`, `I` at `μR²` | the pole assertion, in every test that evaluates `V + I` |
| the same for the finite part of `V` only | `one_loop_points_…`, both `two_jet_rate_…` |
| `αs` not moved before `bind` | `real_emission_points_…`, `each_dipole_…`, `two_jet_rate_matches_…` |
| `½ C_F B` moved out of `V + I`, real part set to 0 (total unchanged) | six, among them both `two_jet_rate_…` |
| emission density without `√y` | `emission_channels_sample_…`, `real_emission_points_…`, three statistical |
| Born density read with emitter and spectator exchanged | `emission_channels_read_the_born_density_at_the_mapped_point` |
| excluded-particle check removed | `processes_outside_the_scope_are_refused` |
| no boost to the laboratory | `observables_read_the_laboratory_frame` |
| technical cut 1e-2 | five |
| incoming antiquark splitting with the wrong charge | four, among them `radiation_patterns_…` |
| `etaj` taken off the parton-cut list | `cuts_on_partons_are_refused_by_name` |

The two density rows first went wrong, and the tests were changed for it. The
exchanged Born density survived, because every Born map in use was symmetric in
the two legs. The missing `√y` was not seen by the phase-space test, which looked
at the volume of the mixture: with three channels the error compensates to 1%,
where a single channel is off by a third. It now checks each channel.

**What the tests cannot see**: the factors of incoming partons enter only through
`averages_…` and one point set of `u u~ > e+ e- g`; no cross section with an
incoming parton is computed. An error common to `V + ⟨I⟩` and to the closed form
`2 C_F` would not show, but both are `ee2` and the total is the known rate.

## Errors in the brief

- "The cut path has no colourless final-state leg to act on here; X2 tests it on
  lepton cuts." A cross section with colourless beams can never test the choice
  between real and mapped momenta: final–final maps move no colourless leg. The
  test uses single points of `u u~ > e+ e- g`.
- Flat RAMBO was offered as a starting point; its variance is infinite.

## For downstream sessions

**X2**

1. Everything in `process` and `observable` already takes incoming partons.
   `NloProcess::new` expands `u u~ > e+ e-` into its three real subprocesses.
   `FixedBeamNlo` alone refuses coloured beams.
2. `average()` differs between a real subprocess and its Born: 1/96 against 1/36
   with a gluon beam. Dipoles take the real one.
3. `FinalFinalChannel::new` returns `None` for dipoles with an incoming leg. X2
   needs the initial-state counterparts. Expect the same leftover singularity in
   the splitting variable: map it by a square.
4. `BoundBorn::point` gives the `BornPoint` that `K` and `P` read. Use
   `NloProcess::n_f()`.
5. `NloCrossSection::collect` and `split_by_sign` are `pub(crate)` for reuse. A
   collinear part needs a fourth `Part`; `Part::ALL`, `SIGN_SHARES` and the
   `parts` array follow from it, their length 3 is written out in two types.
6. Observables read laboratory momenta. The caller boosts before `accepts` and
   `eval`.
7. The real list uses the model's massless quarks, not the proton definition of
   the card. If the Borns lack one of the flavours a dipole needs, `MissingBorn`
   refuses.

**P1**

1. Pass `generate_from_proc_card`'s sets of the **Born** line and
   `QuarkLineProvider`; then `FixedBeamNlo::new(...).integrate(...)`.
2. `RunCard::default()` is refused: its `ptj`, `etaj`, `drjj`, `draj` and `drjl`
   are active. The message lists each field with its value. The card must set
   `ptj`, `drjj`, `draj`, `drjl` to 0 and `etaj` to −1.
3. The card's energies and scales are not read here. Build `FixedBeams` and
   `Renormalisation` from it.
4. The results mean something only if `report.kept_iterations` is not zero.

**A1**: `BoundReal::eval` iterates over what `eval_dipoles` returns and zips it
with the full dipole list, so a dipole outside an α cut should stay in the list
with value 0. The point tests sum the same list.

## Found

Nothing to file beyond the hand-offs above.
