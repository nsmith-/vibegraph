---
type: Session Report
title: "K1 report: FKS sectors, sector functions and phase-space maps"
description: "Sector enumeration, S_ij with its limits and both radiation maps, agreeing with aMC@NLO on every sector table and at all 319 banked points."
status: draft
tags: [nlo, fks, subtraction, phase-space, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: code, resource: "https://github.com/nsmith-/vibegraph/commit/869e3e7", title: "FKS sectors, sector functions and maps"}
  - {id: reference, resource: "https://github.com/nsmith-/vibegraph/commit/7a4a4f1", title: "The comparisons with aMC@NLO's points"}
---
`vibegraph-lib/src/nlo/fks/` holds `sectors`, `sfunction` and `map`, 23 tests
that all run by default, and one new line in `nlo/mod.rs`. The sectors equal
those of the generated code, one for one, and the maps and `S` agree with
aMC@NLO at all 319 banked points ([comparison](#against-amcnlo)). No formula of
S1's sections 1 to 3 was found wrong.

# Signatures

```rust
// sectors.rs
pub fn sectors(borns: &[Legs], massless_quarks: &[i64]) -> Result<Vec<BornSectors>, SectorError>;
pub struct BornSectors { pub born: Legs, pub sectors: Vec<Sector> }
pub struct Sector {
    pub real: Legs,                 // Born legs, j in the mother's place, i appended
    pub j: usize,                   // position in the real process and in the Born
    pub mother_pdg: i64,
    pub multiplicity: f64,          // ς
    pub identical_ratio: f64,       // iden_comp = N(Born)/N(real)
    pub singular_pairs: Vec<(usize, usize)>,
}
impl Sector { i(), i_pdg(), j_pdg(), is_initial(), is_soft_singular(), is_final_gluon_pair() }

// sfunction.rs
pub fn h(z: f64) -> f64;
impl SectorFunction {
    pub fn new(sector: &Sector) -> Self;
    pub fn event(&self, real: &[Momentum]) -> f64;                       // any frame
    pub fn soft(&self, real: &[Momentum], direction: &Momentum) -> f64;  // direction = k_i/E_i
    pub fn collinear(&self, real: &[Momentum]) -> f64;
    pub fn soft_collinear(&self) -> f64;
}

// map.rs
pub struct Born<'a> { pub momenta: &'a [Momentum], pub fractions: [f64; 2] }
pub struct Emission { pub xi: f64, pub one_minus_y: f64, pub phi: f64 }
impl RadiationMap<'_> {
    pub fn new(born: Born, j: usize) -> Self;
    pub fn xi_max(&self, one_minus_y: f64) -> f64;
    pub fn real(&self, emission: &Emission) -> RealPoint;
    pub fn point(&self, r: [f64; 3], tau_min: f64) -> PointKinematics;   // r for ξ̂, y, φ
}
pub struct RealPoint { momenta, s_hat, fractions, direction, transverse, jacobian }
pub struct PointKinematics { event, soft, collinear, soft_collinear: Option<Kinematics> }
pub struct Kinematics { real: RealPoint, emission: Emission, xi_max, width, measure }
pub fn project(real: &[Momentum], fractions: [f64; 2], j: usize) -> Projected;
```

# Leg numbering

`i` is the last leg of a real process and the others are the Born's legs in the
Born's order. aMC@NLO counts from 1 and inserts `i` among the outgoing legs. With
`i` at its position `i'`:

| aMC@NLO leg `l'` | here |
|---|---|
| `l' < i'` | `l' − 1` |
| `i'` | the last |
| `l' > i'` | `l' − 2` |

This holds if the Born is given in aMC@NLO's leg order (`u g > u e- e+`).

# For downstream sessions

- **`measure` is S1's `J_α` without the Born measure.** It holds the emission
  Jacobian, the flux `1/(2ŝ_α)` and the sampling derivatives. `Δ` is `width` and
  `ξ dξ` is excluded, as in the prefactors `f`. The Born draw supplies
  `dx̄₁ dx̄₂ dΦ_n` without a flux.
- **Frame.** The Born goes in in its partonic centre of mass, leg 0 along `+z`.
  Event and counter-events come out in the frame that the *Born's* rapidity
  `½ ln(x̄₁/x̄₂)` boosts to the laboratory. For an incoming `j` that is not the
  centre of mass of the event, so energies there need invariants.
- **An event and its collinear counter-event share `ξ̂`, not `ξ`**, for an
  incoming `j`. Read `ξ`, `ξ_max` and `Δ` from each `Kinematics`.
- **Absent entries.** With `τ̄ < tau_min` and an incoming `j` there is no soft
  or soft-collinear counter-event, and the collinear one may be absent.
  `tau_min` does nothing for an outgoing `j`: `τ` does not change.
- **Call `sectors` with every Born of the process**, both beam orderings: the
  denominators depend on the list.
- **One real process appears with several leg orders**, one per Born and mother.
  A cache of matrix elements should match legs, not compare the lists.
- `transverse` is the unit vector `q̂` of the azimuthal term.

# Decisions where the brief was silent

- `1 − y` is the variable, not `y`; `S` and the momenta use forms without
  cancellation, so MadGraph's expansions near the limits are not copied.
- `S` uses Lorentz products, equal to MadGraph's energies and angles because both
  exponents are 1.5. Its cut-offs (`S = 0` below `1e-8` in energy or angle of
  another pair) are not copied; `S` is of order `1e-12` there.
- The factors `1 − 10⁻⁶` and `1 − 5·10⁻⁷` of the shifted sampling are left out of
  the measure, as MadGraph leaves them out.
- A quark outside the massless list is an error, as is a Born without two
  incoming legs. Other coloured particles are not recognised: `sectors` has no
  model.
- `PLATEAU`, the exponents and the sampling shifts are constants. `ξ_cut` and
  `δ` do not enter these modules.

# Against aMC@NLO

`reference_tests.rs` reads `validation/nlo/fks/` and takes the Born and
`(ξ, y, φ)` from it. The file has 14 digits.

| quantity | values | largest deviation | tolerance |
|---|---|---|---|
| sector tables: pair, real legs, denominators, symmetry factor, whether `i` is a gluon | every flavour copy of 16 directories, no sector left over on either side | equal | exact |
| which of the four kinematics exist | 319 points, 55 with `ξ_min > 0` | equal | exact |
| momenta of event and collinear point, over `√ŝ` | 14992 | 1.2e-11 | 1e-10 |
| `ŝ`, `x1`, `x2` of event and collinear point | 1914 | 1.2e-11 | 1e-10 |
| the same of the soft and soft-collinear points | 1584 | 9.8e-14 | 1e-12 |
| `ξ`, `ξ_max`, `Δ` | 3498 | 1.4e-12 | 1e-11 |
| `J` over the event's `J` | 1166 | 9.5e-13 | 1e-11 |
| `S` at the four kinematics | 1166 | 2.5e-14 | 1e-12 |
| `ς` and `iden_comp` per point | 319 | equal | exact |

`ξ_min = 1 − τ̄/τ_low` holds with `τ_low = (60 GeV + ptj)²/S`, for a mass window
that starts at 60 GeV. That is the `tau_min` to pass to `RadiationMap::point`.

What this does not see:

- **the absolute `J`.** Only ratios are compared, so a factor common to the four
  kinematics (the Born's weight, the sampling) is tested by the hermetic
  determinant and volumes alone;
- **the range of `y` when `ξ_min > 0`.** It cancels in the ratios, and the
  mutation that ignores it passes here. The incoming volume test catches it;
- an absent collinear counter-event: all 319 points have one;
- Borns with two partons.

# Oracles

The hermetic ones, which need no reference file:


| test | compares with | cannot see |
|---|---|---|
| `sectors_of_a_lepton_pair`, `.._and_a_gluon`, `.._and_a_quark` | S1's lists from generated code, four flavours: exact set of sectors, real legs, pairs | a list not in S1's table |
| the same, `multiplicity` and `identical_ratio` | values worked out by hand from `setfksfactor` | a misreading of that routine; the partition test covers `ς` |
| `sectors_of_two_partons_generated_alone` | S1's lists with five flavours | – |
| `every_pair_merges_into_its_mother` | the splitting rules against the merging rules | an error in both |
| `the_sectors_of_a_real_process_add_to_one` | `Σ ς S = 1` for all 12, 34 and 50 real processes of zero, one and two Born partons (two flavours), and for one Born alone; `1e-11` | the exponent, the plateaus |
| `h_has_plateaus..`, `the_distance_has_the_power..` | values by hand | – |
| `limits_are_approached` | `S` near each limit, through the maps | an error common to `S` and its limit |
| `other_singularities_are_suppressed` | zero | – |
| `real_points_have_their_variables` | on-shell, conservation, `ξ`, `y` from invariants, `x₁x₂/ŝ` | which Born belongs to a real point |
| `projection_undoes_the_map` | the inverse, also in a boosted frame | an error shared by both directions |
| `limits_sit_on_the_born` | the Born, and `x̄/(1−ξ)` | – |
| `the_jacobian_is_that_of_the_momenta` | a finite-difference determinant in all momenta, `1e-5` | the edges of the region |
| `outgoing_sampling_fills_the_volume` | three-body volume with one mass, `1e-4` | the momenta |
| `incoming_sampling_fills_the_volume_above_a_cut` | `∫ dτ ln(1/τ) Φ₃(τS)` above `τ_min`, `2e-3` | the momenta |
| `xi_max_is_where_a_fraction_reaches_one`, `counter_events_share_the_draw` | the definitions | – |

**Mutations**, each made in the production code. All 16 were caught by the
hermetic tests; the unmutated build passed 19 of 19.

| mutation | caught by |
|---|---|
| `h` without plateaus | `h_has_plateaus..` only |
| exponent 1 for 1.5 | `the_distance_has_the_power..` only |
| no `h` for a gluon pair | partition, limits |
| soft limit keeps the pairs without `i` | limits |
| `ς = 1` | three sector lists, partition |
| denominators ignore the list of Borns | four sector lists, partition |
| `iden_comp = 1` | three sector lists |
| outgoing Jacobian without `E_j/Ē_m` | determinant, volume |
| `s̄` for `ŝ` in the incoming Jacobian | determinant, volume |
| no `1/(1−ξ)` in it | determinant, volume |
| `ξ_min = 0` | incoming volume only |
| full range of `y` below the cut | incoming volume only |
| the beams exchanged in `ξ_max` | `xi_max_is_where..`, volume |
| the event given the collinear `ξ_max` | `counter_events..`, volume |
| transverse recoil in the wrong direction | `real_points..` only |
| the Born's `ŝ` in the flux | `counter_events..`, volume |

Ten were also run against the reference tests alone. Caught: the exponent and
the plateaus (`S`); denominators that ignore the list and `ς = 1` (sector table
and `S`); `φ` measured from the opposite axis (momenta and soft `S`);
`E_j/Ē_m` and `1/(1−ξ)` dropped, `ξ_min = 0` (kinematics); `ω` inverted in the
fractions (both map tests). Not caught: the range of `y`, as above. The axis of
`φ` is seen by no hermetic test.

# Gates

On `7a4a4f1`, with incremental builds and debug information off. The commits
after it change this report only.

| command | result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo test --workspace --no-fail-fast` | exit 0; 2885 passed, 0 failed, 37 ignored, 89 test binaries |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | exit 0; 2885 passed, 0 failed, 37 ignored, 85 test binaries |
| `python3 scripts/kb.py lint` | 0 errors, 11 warnings, none on this file |

`pixi` is not installed here, so the lint was run directly. No test here is
behind `extended-validation`, and that layer was not run: nothing it measures
calls this code. The 23 tests of `nlo::fks` pass in both checkouts.

# Errors found in the brief or the formulae

None in S1's sections 1 to 3. The brief offers S1's printed point as an interim
oracle, but it lacks the momenta that `S` and the maps need.

# Found

- `validation/nlo/fks/points.json` is not valid JSON: 24 single poles
  (`born.poles[1]`, sectors of `d~ d` and `u u~ > e- e+ g`) are `-Infinity`.
  Python reads it and `serde_json` refuses the whole file. The tests here
  replace the token by `null`. All 24 are in the sectors with a quark `i` and an
  incoming `j`, `(5, 1)` and `(5, 2)`, and every banked point of those is
  affected. I did not look for the cause; the generator should at least write
  valid JSON. K2 will meet the same.

- `subtraction::colors` decides which legs are massless partons from the model
  and is private. The code that builds the FKS integrand from a model needs the
  same check before it calls `sectors`; making it `pub(super)` would do.
