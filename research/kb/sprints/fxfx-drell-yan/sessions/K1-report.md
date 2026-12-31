---
type: Session Report
title: "K1 report: FKS sectors, sector functions and phase-space maps"
description: "The sector enumeration, S_ij with its limits and both radiation maps are in and pass hermetic oracles; the comparison with aMC@NLO's dump waits for the dump."
status: draft
tags: [nlo, fks, subtraction, phase-space, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: code, resource: "https://github.com/nsmith-/vibegraph/commit/869e3e7", title: "FKS sectors, sector functions and maps"}
---
`vibegraph-lib/src/nlo/fks/` holds `sectors`, `sfunction` and `map`, 19 hermetic
tests, and one new line in `nlo/mod.rs`. **Nothing has been compared with a
number printed by aMC@NLO yet**, except the sector lists, which are those S1
copied from generated code ([missing comparisons](#not-done)).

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

# Oracles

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

The incoming volume tests `ξ_min` and the range of `y`, which S1's dump did not
exercise (its open question 4). It shows that they cover the region once, not
that aMC@NLO's code gives the same numbers.

**Mutations**, each made in the production code; all 16 were caught, and the
unmutated build of the same binary passed 19 of 19.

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

# Gates

Running when this was committed; the results replace this line.

# Not done

These wait for `validation/nlo/fks/`, which was not on the sprint branch:

1. the sector table: sectors, real legs, pairs and factors of the whole run;
2. `SECTOR` and `KIN`: `ξ, y, φ, ξ_max, Δ, ŝ, x1, x2`, and ratios of `J`;
3. `P`: the momenta of the four kinematics from `PBORN`;
4. `SIGMA`'s `S` at the four kinematics;
5. the variant with `ξ_min > 0`.

S1's one printed point cannot stand in for any of them: it has no momenta.

# Errors found in the brief or the formulae

None in S1's sections 1 to 3. The brief points to S1's point "in full" as an
interim oracle; it lacks the momenta that `S` and the maps need.

# Found

- `subtraction::colors` decides which legs are massless partons from the model
  and is private. The code that builds the FKS integrand from a model needs the
  same check before it calls `sectors`; making it `pub(super)` would do.
