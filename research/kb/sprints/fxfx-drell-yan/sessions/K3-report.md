---
type: Session Report
title: "K3 report: the FKS point and the fixed-order integrand"
description: "Labelled contributions equal to aMC@NLO's at all 421 banked points, and an integrand that agrees with the dipole code and closed forms for three subtraction settings."
status: draft
tags: [nlo, fks, subtraction, integration, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: point, resource: "https://github.com/nsmith-/vibegraph/commit/0d08a09", title: "A point as a list of labelled contributions"}
  - {id: integrand, resource: "https://github.com/nsmith-/vibegraph/commit/95b776b", title: "The integrand over FKS sectors"}
  - {id: scales, resource: "https://github.com/nsmith-/vibegraph/commit/8263387", title: "Scales by term; prefactors from the map"}
---
`vibegraph-lib/src/nlo/fks/` has two new modules, `point` and `integrand`. No
piece of K1, K2 or B1 needed a change.

# Signatures

```rust
// point.rs
impl FksProcess {
    pub fn new(born: &[DiagramSet], &EvaluatedModel, &dyn VirtualProvider) -> Result<Self, FksError>;
    /// `all` fixes the sectors; only the Borns that `wanted` accepts are compiled.
    pub fn of_borns(all: &[Legs], wanted: &dyn Fn(&Legs) -> bool, orders: &BTreeMap<String, u32>,
                    &EvaluatedModel, &dyn VirtualProvider) -> Result<Self, FksError>;
    evaluated(), borns() -> &[BornTerm], born_power(), bind() -> BoundFks
}
impl BornTerm   { legs(), correlated(), sectors() -> &[SectorTerm], outgoing_partons() }
impl SectorTerm { sector() -> &Sector, splitting() -> Splitting }

pub struct BornDrawn<'a> { born: usize, momenta: &'a [Momentum], fractions: [f64; 2], measure: f64 }
pub struct SectorDrawn { sector: usize, probability: f64, radiation: [f64; 3], tau_min: f64 }
pub enum Configuration { Born, Event, Soft, Collinear, SoftCollinear }
pub enum Term { Born, Virtual, Integrated, Event, Soft, Collinear, SoftCollinear,
                CollinearRemnant, SoftCollinearRemnant }       // .configuration(), Term::ALL
pub struct Contribution { term, sector: Option<usize>, incoming: [i64; 2], fractions: [f64; 2],
                          coefficients: ScaleCoefficients, coupling_power: u32 /* of g_s */ }
pub struct FksPoint { kinematics: PointKinematics, contributions: Vec<Contribution> }
impl BoundFks {
    pub fn point(&self, &BornDrawn, &SectorDrawn, &Subtraction, q2: f64, &mut FksScratch) -> FksPoint;
    // the same in pieces, so that a caller can skip what its cuts reject
    kinematics(..), born_value(..), born_terms(..), sector_terms(.., Needed { event, counter_events }, ..)
}

// integrand.rs
pub struct Scales { mu_r, mu_f }
pub trait ScaleChoice: Send + Sync {
    fn scales(&self, term: Term, momenta: &FinalState) -> Scales;   // of the term's own configuration
    fn ellis_sexton(&self, born: &FinalState) -> f64;     // of the point
}
pub struct ConstantScales { scales, ellis_sexton }        // ::new(scales): Q = μR
pub type Coupling = dyn Fn(f64) -> f64 + Send + Sync;     // α_s(μR)
pub enum Beams<'a> { Fixed(FixedBeams), Protons { beams: ProtonBeams, densities: &'a PdfMember } }
pub enum SectorChoice { Draw, Sum }
pub struct Settings { subtraction: Subtraction, sectors: SectorChoice, jet_pt: f64, technical_cut: f64 }
impl FksIntegrand {
    pub fn new(&FksProcess, Beams, Arc<dyn ScaleChoice>, Arc<Coupling>, Settings, &RunCard) -> Result<Self, _>;
    pub fn with_cuts(.., Settings, &CutsOf) -> Result<Self, _>;
    pub fn integrate(&self, Budget, seed: u64, &StopSignal) -> FksCrossSection;   // nlo, lo, correction, report
    pub fn weighted(&self, channel: usize, u: &[f64]) -> Vec<Weighted>;           // contribution, scales, weight
}
impl ChannelIntegrand for FksIntegrand { .. }             // uniforms: the Born's, then ξ̂, y, φ, sector
```

A weight is `coefficients.at(μR², μF², Q²) · g_s^coupling_power · f f`, in
GeV⁻²; `× GEV2_TO_PB` for pb. Signs are inside: a point is the plain sum.

# For downstream sessions

- **`BoundFks::point` is what the matching layer calls.** It reads no cut, scale
  or density. The n-body terms have `sector: None` and no probability; those of
  a sector are divided by `SectorDrawn::probability`.
- **Averages.** Event: `ς` × the real process's own average and identical-particle
  factor. Counter-events and remnants: the Born's average × `ς` ×
  `identical_ratio`. N-body: the Born's.
- **`incoming`** is the real process's for every term of a sector, remnants
  included, and the Born's for the n-body terms.
- **Counter-events are cut and scaled on the Born's momenta**, because an
  infrared-safe observable does not resolve the emission. An observable that is
  not safe is not detected.
- **Frame.** Every configuration of a point is in the Born's partonic centre of
  mass, the event included; one boost takes all to the laboratory. The rustdoc of
  `Contribution` says so.
- **Scales receive the `Term`**, so a matched rate can treat type 1 apart. An
  event and its counter-events still need equal scales in the limits. The Monte
  Carlo terms are not a `Term`; the matching layer adds them.
- **Nothing is clipped**: a weight is returned as it is.
- **`tau_min`** is `((lower mass edge + jet_pt · partons) / √s)²`; `jet_pt` is the
  run card's `ptj` in `new`, and the caller's in `with_cuts`. Too high a value cuts
  events away.
- **One `μF` for both beams.** The banked points and design have one; a run card
  with two different ones is not representable, and the caller has to reject it.
- **Cuts on a lepton make the variance grow logarithmically** with the technical
  cutoff in `1 − y`. The event and its counter-events differ by a recoil `∝ √(1−y)`,
  so with that probability only one passes, and its weight grows as `1/√(1−y)`.
  It is a property of the method and integrable, but shows as rare large weights.

# What the one-jet cross section still needs

- **Flavours that share an amplitude.** Each Born is a channel, so the virtual is
  evaluated once for each flavour copy instead of once for four or five densities.
- **Shares of the Born's maps.** They are equal and untrained (as B1 left them).
- **Beams with `μF1 ≠ μF2`**, if a card asks for it, and jet scales as a
  `ScaleChoice`.
- Its cost is the virtual ([costs](#costs)): evaluating it on a fraction of the
  points is the obvious saving, and the terms are already separate.

# Decisions where the brief was silent

- The sector is picked with equal probabilities by a uniform to which the grid
  adapts, so there is no probability table to train.
- `σ_LO` and the correction are read off the same points as `σ_NLO`.
- The technical cutoff is a setting for the variance test and is 0 otherwise.
- Without densities only two outgoing legs are drawn, by a direction.
- Three additive visibility changes outside `fks/`: `restriction`, `legs_of`,
  `born_orders`, `exchanged` in `integrand/process.rs`, `OutgoingLegs` and
  `FinalStateBuffer` in `integrand/observable.rs`, and three test helpers
  (`toy_pdf`, `toy`, `closed_form_lo`) are now `pub(in crate::nlo)`.
- I added a `[[standalone]]` row for the new gated test to
  `validation/manifest.toml`, beside the one of `validate_nlo_drell_yan`.


# Against aMC@NLO

All 421 points in six variants, assembled by `BoundFks::point`. The Born measure
is taken from the bank, from `f_n`, or from the event's Jacobian where
`ξ_min > 0`. Deviations are divided by `1 + 10⁻³/(1 − y)`; the tolerance is 1e-9.

| entry | lepton pair | with a jet | worst coefficient |
|---|---|---|---|
| 1 event | 40 | 348 | 9.6e-11 |
| 2 Born | 40 | 283 | 2.2e-12 |
| 3 integrated | 40 | 283 | 2.2e-12 |
| 4 soft | 15 | 73 | 1.6e-12 |
| 5 collinear and remnant | 29 | 232 | 3.7e-12 |
| 6 soft-collinear and remnant | 10 | 56 | 1.6e-12 |
| 14 virtual | 40 | 72 (engine, variants without `b`, `t` loops) | 7.5e-12 |
| `f_R, f_S, f_C, f_SC` from K1's map | 40 to 22 | 381 to 187 | 3.7e-12 |

In pb, entries with the Born's partons and fractions are compared with the
luminosity that the Born's entry implies (worst 2.9e-11). The densities proper
need the PDF set: [not run](#not-run).

Two conventions of the bank had to be undone:

- **Its n-body weights contain `4 r₁ r₂`**, the derivatives of `ξ̂` and `y` by their
  uniforms, which average to one. Ours leave them out, which only lowers the
  variance.
- **A `g → q' q̄'` sector has several flavour copies with the same incoming
  partons**, and its luminosity counts each.

# Cross sections

Unweighted means, `max` not taken: errors are the quoted ones. The settings are
`(ξ_cut, δ_I, δ_O, ξ_Scut, δ_S; Q/μR)`: 0 = `(0.5, 1, 1, 0.5, 1; 1)`,
1 = `(1, 2, 1.6, 0.5, 1; 3)`, 2 = `(0.2, 0.3, 0.5, 0.3, 0.6; 0.25)`.

`p p > e+ e-` with toy densities, lepton cuts and `μR ≠ μF`, `σ_NLO − σ_LO` against
the dipole integrand:

| setting | 5 seeds × 6·10⁵: pull, χ²/dof | 20 seeds × 2.4·10⁶ | 20 other seeds |
|---|---|---|---|
| 0 | −0.54, 2.07 | 405.13 ± 0.46: +0.09, 1.48 | 404.88 ± 0.40: +0.04, 1.15 |
| 1 | −0.41, 0.25 | 405.23 ± 0.40: +0.29, 1.45 | 405.75 ± 0.43: +1.49, 0.82 |
| 2 | −0.74, 1.19 | 406.19 ± 0.35: **+2.45**, 0.84 | 405.21 ± 0.35: +0.64, 1.34 |
| dipoles | 405.84 ± 1.11 | 405.08 ± 0.29 | 404.86 ± 0.42 |

The +2.45 is why the last column exists. It did not persist; the two sets
together leave setting 2 high by about 2 errors, 0.2% of the correction and
0.04% of `σ_NLO`. I read it as a fluctuation among many correlated readings.
`σ_NLO` itself has pulls between −0.78 and +1.74.

`e+ e- > j j`, `σ_NLO − σ_LO` against `σ_LO α_s/π`:

| √s, setting | 5 seeds × 2.4·10⁵: pull, χ²/dof | 20 seeds × 9.6·10⁵ |
|---|---|---|
| 35 GeV: 0, 1, 2 | −2.36, −2.54, −1.95; 0.39, 0.18, 1.27 | +0.29, +0.38, −0.25; 0.63, 0.87, 0.69 |
| 500 GeV: 0, 1, 2 | −1.72, −1.84, −1.50; 0.69, 1.60, 1.18 | −0.44, −0.49, −0.61; 0.92, 0.79, 1.28 |

The five seeds are the same for every setting, so their common low pull is one
fluctuation, not six; it is gone at 16 times the points, where the correction is
known to 0.3%.

| aMC@NLO row, 5 seeds | here | aMC@NLO | pull |
|---|---|---|---|
| `ee91_jj` LO | 32976.0 ± 16.1 | 32970.18 ± 1.89 | +0.36 |
| `ee91_jj` NLO | 34204.8 ± 18.1 | 34205.58 ± 2.80 | −0.04 |
| `ee500_jj` LO | 2.17268 ± 0.00111 | 2.17230 ± 0.00014 | +0.33 |
| `ee500_jj` NLO | 2.25300 ± 0.00133 | 2.25419 ± 0.00023 | −0.88 |

The two `p p > e+ e-` rows need the PDF set: [not run](#not-run).

**Variance.** Root mean square of the emission's weight for a cutoff in `ξ̂` and
`1 − y` of 1e-2, 1e-4, 1e-6: `e+ e-` 3.547, 3.558, 3.559 (·10⁻⁹) where the event
alone has 58, 620, 4701; `p p` 7.11, 7.20, 7.20 (·10⁻⁷) against 42, 433, 3270.
The test first had lepton cuts at `p p` and failed, 5.50 → 10.0 for the last step;
the largest term was a single event whose counter-events fail the cuts, the
logarithm described [above](#for-downstream-sessions). It now cuts on the pair's
mass alone, so it does not test the variance with lepton cuts.

# Costs

Microseconds on one thread, optimised without debug information, mean over 500
points; the lower and upper of three runs of `costs_per_point` (an ignored test).

| part of a point | `u u~ > e+ e-`, analytic virtual | `u g > u e+ e-`, engine |
|---|---|---|
| draw of the Born | 0.2–0.3 | 0.8–1.1 |
| Born with colour links | 0.9–1.3 | 2.1–3.3 |
| virtual, with the integrated terms | 0.1 | **750–880** |
| integrated terms alone | 0.1–0.2 | 0.3–0.6 |
| four kinematics | 0.4–0.6 | 0.5–0.7 |
| event | 2.3–3.4 | 19–24 |
| counter-events and remnants, together | 0.1–0.2 | 1.6–2.1 |
| two toy densities | 0.05 | 0.05 |

With a jet the virtual is about 97% of a point. In the integrator on four
threads a point takes 1.2 μs for `p p > e+ e-`, where the dipole integrand takes
0.8 μs and at equal points has a correction with a 20–30% smaller error, and
1.3 μs for `e+ e- > j j`. Sums over sectors
instead of a draw (`SectorChoice::Sum`) were not timed.

# Oracles

Hermetic unless marked; under `fks/`.

| test | compares with | cannot see |
|---|---|---|
| `point_tests`: `drell_yan_points_…`, `one_jet_points_are_those_of_the_reference` | aMC@NLO's records at 40 and 381 points, prefactors included | the Born's measure, taken from the bank; other subtraction parameters; densities; the one-jet virtual |
| `…with_the_engines_virtual_…` (extended) | the same with one-loop amplitudes, 112 points | loops of `b` and `t` |
| `weights_in_pb_…` (extended, PDF) | weights in pb, all points | not run |
| `integrand_tests`: `two_jet_rate_matches_its_closed_form_for_every_setting` | `σ_LO(1 + α_s/π)`, 3 settings, 2 energies | initial-state terms, scales, cuts |
| `two_jet_rate_is_that_of_the_reference_program` | two aMC@NLO rows | a coupling wrong by less than some percent |
| `drell_yan_is_that_of_the_dipole_subtraction_for_every_setting` | the dipole integrand, 3 settings | what both share: amplitudes, densities, cuts |
| the two `…_with_the_statistics` (ignored, 13 min) | the same, 20 seeds, 4 times the points | the same |
| `the_subtracted_emission_has_a_finite_variance` | itself at smaller cutoffs | a finite error; lepton cuts |
| `picking_a_sector_is_an_unbiased_sum` | the sum over sectors | errors common to both |
| `every_term_is_counted_on_its_own_kinematics` | cuts, scales by term and densities written out by hand, one-jet Born | the coefficients |
| `tests/validate_nlo_fks.rs` (extended, PDF) | two aMC@NLO rows | not run |

# Mutations

Each applied alone in a scratch copy, whose unmutated tests pass.

| mutation | caught by |
|---|---|
| the event takes the Born's average | `drell_yan_points_…` |
| the spin-correlated Born is zero | `one_jet_points_…` |
| every configuration has `Δ = ξ_max` | `one_jet_points_…` (not the lepton pair's, where they are equal) |
| the integrated terms ignore the parameters | `two_jet_rate_matches_…`, setting 1 |
| the coupling is 10% high | `…of_the_reference_program`; **0.5% passes** |
| the collinear remnant at the Born's fractions | `drell_yan_is_that_of_the_dipole…` |
| no collinear counter-event for `1 − y < 0.05` | `the_subtracted_emission_…` |
| the probability of a sector left out | `picking_a_sector_…` |
| the event cut on the Born | `every_term_…` |
| the Born term's scales for all terms on its kinematics | `every_term_…` |

A first version of the remnant mutation passed, because it was never reached: the
luminosity is reused from the collinear term. The one listed changes the
contribution's fractions. The gated tests have no mutation of their own.

# Not run

`validation/pdf` is empty here and fetching needs the owner's consent. With
`NNPDF23_lo_as_0130_qed` present:

```
cargo test -p vibegraph-lib --lib --features extended-validation weights_in_pb_are_those_of_the_reference -- --nocapture
cargo test -p vibegraph-lib --features extended-validation --test validate_nlo_fks -- --nocapture
```

Neither has ever been executed beyond its missing file, so a failure may be
the test's own.

# Gate

On `0169535`, the sprint branch `079c563` merged in; later commits change this
report alone.

| command | result |
|---|---|
| `cargo fmt --all --check` | rc 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | rc 0 |
| the same for `-p vibegraph-lib --features extended-validation` | rc 0 |
| `cargo test --workspace --no-fail-fast` | rc 0; 92 binaries, 3019 passed, 0 failed, 41 ignored |
| `cargo test --locked --workspace --no-fail-fast` in a checkout without the submodule (`CARGO_PROFILE_DEV_DEBUG=0`) | rc 0; the same numbers |
| `cargo test -p vibegraph-lib --lib --features extended-validation -- nlo::fks nlo::mcatnlo nlo::fxfx` | **rc 101**; 95 passed, 1 failed, 4 ignored: `weights_in_pb_…`, for the missing PDF set |
| `python3 scripts/kb.py lint` (`pixi` is absent) | 0 errors |

The 20-seed runs were made on `95b776b`, before scales received the term; with
constant scales that changes no number, and the five-seed runs were repeated
after it. No other extended test of the workspace was run.

# Errors found

- None in the brief's physics or in K1's, K2's and B1's modules.
- K2 asked for a test of K1's `Kinematics` in its `Measure`; it is part of the
  comparison above.

# Found

- `reference_tests.rs`, `term_reference_tests.rs` and `point_tests.rs` each read
  the bank with a reader of their own.
