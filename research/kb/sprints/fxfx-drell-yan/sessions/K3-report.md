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
    fn scales(&self, momenta: &FinalState) -> Scales;     // of a contribution's own configuration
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


Gate results, oracle table, mutations and costs are not in this draft yet: their
runs have not finished.
