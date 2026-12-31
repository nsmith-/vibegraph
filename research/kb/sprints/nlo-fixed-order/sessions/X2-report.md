---
type: Session Report
title: "X2 report: the NLO integrand at proton beams"
description: "p p > e+ e- at NLO matches the closed form in all four rows, q qbar and q g apart, within 5e-4 of the LO rate; no fault found in earlier sessions."
status: draft
tags: [nlo, integrand, pdf, drell-yan, report, sprint-nlo-fixed-order]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: brief, resource: "X2.md", title: "X2 brief"}
  - {id: design, resource: "../../../pipeline/nlo-subtraction-design.md", title: "Fixed-order NLO QCD by Catani–Seymour dipole subtraction"}
  - {id: reference, resource: "O1-report.md", title: "O1 report: the closed-form Drell–Yan reference"}
  - {id: commit, resource: "https://github.com/nsmith-/vibegraph/tree/claude/nlo-X2", title: "branch claude/nlo-X2: 70e83ce, ca670c5"}
---
`vibegraph-lib/src/nlo/integrand/proton.rs` integrates `B`, `V + I`, `K + P` and
`R − ΣD` at two proton beams. Every row of the closed-form reference is
reproduced, the `q q̄` and `q g` corrections separately and each split again by
quark charge. The comparison agreed the first time it ran, and no defect was
found in the code of S1, I1, V1, K1 or X1.

## Public interface

```rust
// nlo::integrand::proton
ProtonNlo::new(&NloProcess, &PdfMember, ProtonBeams, Renormalisation, mu_f: [f64; 2], &RunCard)
    -> Result<ProtonNlo, ProtonNloError>;
ProtonNlo::with_observables(&NloProcess, &PdfMember, ProtonBeams, Renormalisation, [f64; 2], &ObservableOf);
ProtonNlo::set_technical_cut(&mut self, f64);
ProtonNlo::integrate(&self, Budget, seed: u64, &StopSignal) -> NloCrossSection;       // pb
enum ProtonNloError { ColourlessBeam, ColouredFinalState, NoMassFloor, OutOfReach, Process, Observable }

// nlo::integrand
enum Part { Born, OneLoop, Real, Collinear }        // "K + P" is new, and last
NloCrossSection::correction(&self) -> Estimate;     // σ_NLO − σ_LO
NloCrossSection::correction_of(&self, impl Fn(&Legs) -> bool) -> Estimate;   // by initial state
//   born_kinematics() now includes K + P; parts has length Part::ALL.len() = 4

// nlo::integrand::process
CollinearTerm::{legs(), splittings() -> &[(usize, InitialSplitting)], average()};
BornSubprocess::{mirrored(), collinear() -> &[CollinearTerm]};   RealTerm::mirrored();
BoundBorn::colourless(&self, momenta, &mut PointScratch) -> &[Momentum];
BoundBorn::collinear(&self, &BornPoint, leg, InitialSplitting, mu_f) -> PlusDistribution;  // αs/2π (K + P)
BoundReal::eval_weighted(&self, momenta, &dyn Fn(&[Momentum]) -> f64, &mut PointScratch);

// nlo::integrand::observable
trait Observable { fn accepts(..); fn mass_range(&self) -> [f64; 2] { [0.0, f64::INFINITY] } }
```

A term's legs are the partons drawn from the beams: the `g ū` part of the
`u ū` Born's `K + P` is labelled with the legs of the real process `g ū > e+ e- ū`.
That is what `correction_of` selects on. Incoming partons are ordered as the Born
has them, and one label covers both beam orderings.

## Method

- **One Born point for all four parts.** `(τ, y)` and the final state are drawn by
  the maps of the leading-order proton integrand, so the `Z` peak is followed in
  the real part too.
- **`K + P`** keeps the Born point fixed under the `x` integral and moves the
  density to `ξ/x`. One matrix element and one cut verdict serve the
  distribution, its subtraction and the boundary term.
- **`R − ΣD`** emits from the Born point through K1's inverse initial–initial map.
  `1 − x = (1−ξ)t²` and `ṽ = (1−x) sin²(πr/2)` remove the leftover inverse square
  roots.
- **Beam orderings** are summed on each point, each with its own densities,
  laboratory momenta and cut verdict.

## Results

`p p > e+ e-` at 13 TeV, NNPDF23, in pb. Five seeds (1–5), 400 000 × 6 points, the
unweighted mean; the error is the larger of the quoted one and the seed spread. In
brackets the pull and the seed χ²/dof.

| row | | result | reference | |
|---|---|---|---|---|
| 60–120, `μ = M_Z` | LO | 1455.32(34) | 1455.609 | [−0.87, 0.31] |
| | `q q̄` | 473.80(30) | 473.781 | [+0.06, 1.83] |
| | `q g` | −276.99(36) | −277.345 | [+0.96, 0.97] |
| | NLO | 1652.12(54) | 1652.045 | [+0.14, 0.32] |
| 200–400, `μ = M_Z` | LO | 1.88432(39) | 1.885218 | [−2.28, 0.03] |
| | `q q̄` | 0.42554(37) | 0.425585 | [−0.12, 0.63] |
| | `q g` | 0.06826(56) | 0.067469 | [+1.43, 1.37] |
| | NLO | 2.37812(72) | 2.378272 | [−0.21, 0.60] |
| 60–120, `μ = 2 M_Z` | LO | 1621.61(37) | 1621.904 | [−0.78, 0.38] |
| | `q q̄` | 581.99(32) | 582.171 | [−0.56, 1.40] |
| | `q g` | −536.22(32) | −536.362 | [+0.43, 0.77] |
| | NLO | 1667.38(56) | 1667.713 | [−0.59, 0.13] |
| 60–120, `μ = M_Z/2` | LO | 1275.21(30) | 1275.488 | [−0.91, 0.36] |
| | `q q̄` | 369.56(24) | 369.646 | [−0.37, 0.60] |
| | `q g` | 4.29(61) | 3.793 | [+0.81, 2.26] |
| | NLO | 1649.06(63) | 1648.927 | [+0.20, 1.26] |
| 60–120, `μ = M_Z`, 1 600 000 × 6 | LO | 1455.51(21) | 1455.609 | [−0.48, 1.52] |
| | `q q̄` | 473.77(11) | 473.781 | [−0.08, 0.31] |
| | `q g` | −277.43(18) | −277.345 | [−0.46, 0.36] |
| | NLO | 1651.85(30) | 1652.045 | [−0.64, 1.20] |

The up and down classes of `LO`, `q q̄` and `q g` are gated as well: all within 2.1σ.
The three `Z`-window rows share seeds, so their fluctuations are correlated. The
`q g` correction at `μ = M_Z/2` nearly cancels, so the gate bounds errors as
fractions of the LO rate (6e-4, and 1e-3 for `q g` and NLO), not of the reading.

**The low LO.** With these seeds LO is low in every 400 000 row, by 2.3σ and with
clustered seeds in the 200–400 window. Twenty other seeds (1000–1019) at three
budgets show that this is a fluctuation:

| row, points | LO | `q q̄` | `q g` | NLO |
|---|---|---|---|---|
| 200–400, 100 000 × 6 | [−0.33, 0.63] | [+0.51, 1.54] | [+0.87, 0.77] | [+0.72, 0.55] |
| 200–400, 400 000 × 6 | [+1.12, 1.27] | [−0.45, 0.76] | [+0.45, 0.66] | [+0.69, 1.17] |
| 200–400, 1 600 000 × 6 | [+0.08, 1.38] | [−1.59, 0.71] | [−1.65, 1.01] | [−1.52, 1.49] |
| 60–120, 100 000 × 6 | [−1.29, 1.28] | [+0.25, 1.26] | [−0.73, 0.44] | [−1.27, 0.92] |
| 60–120, 400 000 × 6 | [−0.62, 0.55] | [+0.87, 1.29] | [+0.24, 0.65] | [+0.17, 1.15] |
| 60–120, 1 600 000 × 6 | [+1.39, 0.87] | [−0.40, 1.58] | [−0.01, 0.80] | [+0.65, 0.83] |

At the top rung the errors are 6e-5 (LO, `q q̄`, `q g`) and 1e-4 (NLO) of the LO rate.

**Parts** of one seed (1000), 1 600 000 × 6, 60–120, `μ = M_Z`: `B` 1455.3,
`V + I` 80.4, `R − ΣD` 110.3 (`Σ|w|` 187), `K + P` 6.0 (`Σ|w|` 964). `K + P` sets
the error of the correction: its `q q̄` and `q g` pieces are large and cancel.

**Technical cut** `δ`, 60–120, `μ = M_Z`, seeds 1–5, 400 000 × 6. The error, 0.30 and
0.36, is common to the row:

| δ | 1e-7 | 1e-9 | 1e-11 |
|---|---|---|---|
| `q q̄` | 473.7993 | 473.7989 | 473.8043 |
| `q g` | −277.0015 | −276.9950 | −276.9994 |

**With lepton cuts** (`ptl 25`, `etal 2.4`, `drll 0.4`; 10 seeds from 100, 400 000 × 6):
LO 543.66(18), `q q̄` 144.13(30), `q g` −118.57(24), NLO 569.22(40); seed χ²/dof 0.74,
1.41, 1.09, 0.75. There is **no reference** for these numbers. They show that the
cuts leave the seeds consistent, nothing more.

**Wall time** on 4 shared cores: about 2 s per seed at 400 000 × 6 and 6–12 s at
1 600 000 × 6. The banked target takes 60 s, the 23 hermetic `nlo::integrand` tests 15 s.

## Oracles

Hermetic tests use a toy density `x f = (a + b ln x)(1 + c ln Q²)` with constants per
flavour, and beams of 700 and 400 GeV.

| test | compares with | cannot see |
|---|---|---|
| `validate_nlo_drell_yan`, four tests, banked | the closed form, ten readings per row | what integrates to zero over the lepton angles or the pair's rapidity; which momenta a cut reads; `μR` against `μF`, equal in every row |
| `z_production_matches_the_coefficient_functions` | `p p > z` against the inclusive coefficient functions written in the test, per flavour and initial state, `μR = 45`, `μF = 130` | cuts; rapidity shape; which beam has which `μF` |
| `real_points_are_the_subtracted_matrix_element` | `prefactor·(R J − ΣD J(mapped))` built by hand on laboratory momenta for `u u~`, `g u~` and `u g`, with `ptl` and `etal` cuts | an error of the emission map, which it uses; the `Z` rate sees that |
| `the_factorisation_scale_undoes_the_evolution_of_the_densities` | `−αs/2π P ⊗ f` from the printed splitting functions, per beam | terms without `ln μF` |
| `the_convolution_keeps_its_boundary_term` | direct quadrature over `[0, 1]` | the coefficients of `K` and `P` |
| `born_points_count_each_beam_ordering_on_its_own` | `B` and `V + I` with an observable that tells the beams apart | the collinear and real parts |
| `proton_beams_expand_over_flavours_and_orderings` | the counted list: 4 Borns, 12 real and 12 collinear terms, averages 1/36 and 1/96 | values |
| `mass_cuts_bound_the_sampled_range`, `processes_outside_the_scope_are_refused` | the card | — |

The `Z` rate at 20 seeds and 400 000 × 5, two disjoint seed sets, 24 readings: the
largest pull is −3.06 (`c`, `q q̄`) in the first set, and +0.30 for the same reading in
the second, where no pull exceeds 1.12. The largest in the shipped five-seed test
was +3.25 (`d`, `q g`); it read +0.56 and −0.55 in the two sets. (All three with the
toy density before its evolution became flavour-dependent; the shipped test now has
its largest pull at +2.30, the same reading.)

## Mutations

Each applied alone; the unmutated build passes. "Banked" is the pair
`the_z_window_agrees`, `a_window_above_the_z_agrees`, with the pull of the worse
piece in the `Z` window.

| change | hermetic tests that fail | banked |
|---|---|---|
| gluon-beam `K + P` keeps the Born's colour average | expansion, scale, `Z` rate | fails, `q g` −1021σ |
| real part keeps the Born's average | real points, `Z` rate | fails, `q g` +318σ |
| boundary term of the lower limit dropped | convolution, scale, `Z` rate | fails, `q q̄` −8.8σ (+70σ above the `Z`) |
| the whole endpoint dropped | convolution, scale, `Z` rate | fails, `q q̄` +437σ |
| `1/x` missing in the convolution | convolution, scale, `Z` rate | fails, `q q̄` +599σ |
| real flux at the Born's `ŝ` | real points, `Z` rate | fails, `q g` +348σ |
| real densities at the Born's `ξ` | real points, `Z` rate | fails, `q g` +177σ |
| one beam ordering dropped | Born points, real points, scale, `Z` rate | fails, `q q̄` −1564σ |
| `P` with the wrong sign | scale, `Z` rate | fails, `q g` +24σ |
| `K` dropped | `Z` rate | fails, `q q̄` −3679σ |
| `K + P` of one leg only | scale, `Z` rate | fails, `q q̄` −685σ |
| densities at `μR` | Born points, real points, `Z` rate | **passes** |
| dipoles' cuts on the real momenta | real points, X1's `each_dipole_…` | **passes** |
| cuts in the partonic frame | Born points, real points | **passes** |
| the two beams' `μF` exchanged in the densities | Born points, scale, real points | **passes** |
| both orderings with the first one's `μF` | Born points, real points | **passes** |
| `P` at the other beam's `μF` | scale | not run |
| splitting parton's density at the other beam's `μF` | scale | not run |
| other parton's density at the splitting beam's `μF` | scale | not run |

The banked rows cannot see the five that pass: `μR = μF` and a pure mass window.
Only the hermetic tests hold them.

The two rows with exchanged `μF` first survived everything. The toy density then
evolved by one factor common to all flavours, and a product of two such densities
does not change when the scales are exchanged. The evolution now depends on the
flavour, and the scale test takes each beam's scale apart. The last five rows of
the table that concern `μF` per beam were run with that density; the others before.

## Deviations from the brief

1. **Colour singlets only.** A Born with coloured outgoing legs is refused
   (`ColouredFinalState`): its final–initial and initial–final dipoles need their
   own sampling maps. The matrix-element side (`process.rs`) has no such limit.
2. **A floor on the pair's mass is required**, from `mmll` or `mmnl` (or from a
   massive final state). `ptl` alone is refused with `NoMassFloor`: the
   leading-order bound `√ŝ ≥ 2 pT` does not hold for a pair recoiling against a
   jet, and using it would lose rate silently.
3. **`K + P` is a fourth part**, not a dimension on the Born channel, so that its
   terms carry the initial state of the real process.
4. **One factorisation scale per beam**, as the run card has it.
5. **Extra coverage**: `p p > z`, a one-body final state, runs through the same
   code and gives a hermetic oracle for every finite term with `μR ≠ μF`.
6. **Registered in `validation/manifest.toml`** as the standalone gate
   `nlo-drell-yan`, like the other banked targets. No pixi task was added.
7. `TauMixture`, `log_tau` and `outer_point` of `proton.rs` became `pub(crate)`.
   Their code is unchanged.

## Gate

At `ca670c5`, with `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0`:

| command | result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| the same for `-p vibegraph-lib --features extended-validation` | exit 0 |
| `cargo test --workspace --no-fail-fast` | exit 0; 87 test binaries, 2807 passed, 0 failed, 33 ignored |
| of these, `nlo::integrand` | 23 passed, 2 ignored |
| `cargo test -p vibegraph-lib --features extended-validation --test validate_nlo_drell_yan` | exit 0; 4 passed, 0 failed, 1 ignored (`budget_study`), 59.5 s |

`pixi` is not installed here; `python3 scripts/kb.py lint`, the script behind
`pixi run kb-lint`, reports 0 errors and 11 warnings, none in this file. `pixi run validate` was not run, and the
MadGraph net was not either: no amplitude or colour code changed.

## Errors in the brief

- The reference's run cards are not usable at NLO as committed. They leave
  `ptj`, `etaj`, `drjj`, `draj` and `drjl` at MadGraph's defaults, which act on
  partons and are refused. The banked test appends the lines that switch them off.
- "PDFs at `μR` instead of `μF`" cannot be caught by the reference, whose rows all
  have `μR = μF`.

## For downstream sessions

**P1**, for `p p > e+ e- [QCD]`:

```rust
let process = NloProcess::new(&sets, &evaluated, &QuarkLineProvider)?;   // sets of the Born line
let alpha_s = AlphaSSource::from_run_card(&card, evaluated.alpha_s()?, Some(&set.info.alpha_s))?;
let integrand = ProtonNlo::new(&process, &pdf, ProtonBeams::from_run_card(&card),
    Renormalisation::at(&alpha_s, card.scale), [card.dsqrt_q2fact1, card.dsqrt_q2fact2], &card)?;
let result = integrand.integrate(budget, seed, &StopSignal::default());
```

1. `validate_nlo_drell_yan.rs`, `Setup::integrand`, is a working example from cards.
2. The caller checks `fixed_ren_scale` and `fixed_fac_scale`; `ProtonNlo` does not
   read the card's scales or energies.
3. The card must switch the parton cuts off (`0 = ptj`, `-1 = etaj`, `0 = drjj`,
   `0 = draj`, `0 = drjl`) and set `mmll` (`mmnl` with a neutrino).

**A1**: a process with a jet at proton beams needs sampling maps for its
final-state dipoles first; `ProtonNlo` refuses it. `α` on `p p > e+ e-` works on
the existing maps: `eval_weighted` keeps X1's rule that a dipole outside the cut
stays in the list with value 0.

**M2**: `mirrored` Borns and unmirrored real subprocesses in one process are
refused with `MissingBorn`; `p p` and any fixed pair of partons are consistent.

## Found

- **O1's run cards leave the parton cuts on** (`validation/nlo/dy13_*_run_card.dat`).
  Adding the five lines to the cards would let the CLI read them unchanged. Not
  done here: they are O1's committed inputs.
- **No reference has `μR ≠ μF`.** One more row of `dy_closed_form.py` would let the
  banked gate see the two scales exchanged with real densities.
- **No NLO reference has lepton cuts.** The choice between real and mapped momenta
  is held by point tests alone; a fiducial cross section from another program would
  test it end to end.
