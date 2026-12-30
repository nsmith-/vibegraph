---
type: Session Report
title: "S1 report: dipole enumeration and the subtraction term"
description: "Enumeration and evaluation of the dipoles of a real subprocess; R − ΣD cancels in every soft and collinear limit of sixteen subprocesses, confirming the 8/3 and 3/8 colour ratios and the spin term."
status: draft
tags: [nlo, subtraction, dipoles, report, sprint-nlo-fixed-order]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-30}
sources:
  - {id: brief, resource: "S1.md", title: "S1 brief"}
  - {id: design, resource: "../../../pipeline/nlo-subtraction-design.md", title: "Fixed-order NLO QCD by Catani–Seymour dipole subtraction"}
  - {id: commit, resource: "https://github.com/nsmith-/vibegraph/tree/nlo/S1", title: "branch nlo/S1: b2b8ab7"}
---
Worktree `/home/user/wt/nlo-S1`, branch `nlo/S1`, forked at `b109459`. Files:
`vibegraph-lib/src/nlo/subtraction.rs` and `nlo/subtraction/tests.rs`. Nothing
else in the code changed. No defect was found in the code of K1, C1 or C2: the
pieces cancelled on their first assembly, with the factors their reports state.

## Public interface

`nlo::subtraction`, all `f64`:

```rust
Legs::new(incoming: &[i64], outgoing: &[i64]);  .pdg() -> &[i64];  .n_in();  Display = "-11 11 > 2 -2 21"

pub fn dipoles(real: &Legs, evaluated: &EvaluatedModel) -> Result<Vec<Dipole>, SubtractionError>; // flavour only
pub struct Dipole { pub splitting: Splitting, pub spectator: usize, pub born: Legs }
pub enum Splitting { Final { kind: FinalSplitting, i, j }, Initial { kind: InitialSplitting, a, i } }

Subprocesses::new(evaluated: &EvaluatedModel, born_orders: &BTreeMap<String, u32>) -> Subprocesses;
Subprocesses::born(&mut self, &Legs) -> Result<Option<Arc<CorrelatedBorn>>, SubtractionError>;   // None: no diagram
Subprocesses::real(&mut self, &Legs) -> Result<Arc<RealSubprocess>, SubtractionError>;

CorrelatedBorn::{evaluator() -> &AmplitudeEvaluator, correlations() -> &BoundColorCorrelations<f64>}
RealSubprocess::{legs(), evaluator(), dipoles() -> &[Dipole], bind(&EvaluatedModel) -> Result<BoundSubtraction<'_>, _>}

BoundSubtraction::eval_real(&self, momenta, &mut SubtractionScratch) -> f64;
BoundSubtraction::eval_dipoles<'s>(&self, momenta, &'s mut SubtractionScratch) -> &'s [MappedDipole];
pub struct MappedDipole { pub value: f64, pub momenta: Vec<LorentzVector<f64>> }  // order of RealSubprocess::dipoles()
```

Use:

```rust
let mut subprocesses = Subprocesses::new(&evaluated, &born_orders);   // {"QCD": 0, "QED": 2}
let real = subprocesses.real(&Legs::new(&[-11, 11], &[2, -2, 21]))?;  // Arc, shared
evaluated.set_alpha_s(alpha_s_at_mu_r)?;
let bound = real.bind(&evaluated)?;                                    // borrows `real`
let mut scratch = SubtractionScratch::default();                       // one per thread
let r = bound.eval_real(&momenta, &mut scratch);
let mut sum = if cuts.pass(&momenta) { r } else { 0.0 };
for d in bound.eval_dipoles(&momenta, &mut scratch) {
    if cuts.pass(&d.momenta) { sum -= d.value; }
}
```

## For downstream sessions

1. **Factors outside.** `R` and every `D` are summed over colour and helicity of
   all legs. The integrand multiplies both by the same three things: flux, the
   average over the **real** subprocess's incoming legs, and the
   identical-particle factor of the **real** final state. The reduced Born's own
   symmetry factor is never wanted: the dipoles run over all unordered pairs, so
   `e+ e- > u u~ u u~` has eight and `e+ e- > u u~ g g` ten, and they match `R`
   without a factor. (The Born, virtual, `I`, `K`, `P` terms use the Born's own
   factors, as at LO.)
2. **`αs` is inside**, at the value of the `EvaluatedModel` given to `bind`: read it
   at `μR`, `set_alpha_s`, then bind. The masses must be those the
   `Subprocesses` was built with; `αs` does not matter there.
3. **The colour ratios `n_c(a)/n_c(ãi)` are inside the dipoles** and confirmed:
   8/3 for a gluon beam feeding a quark Born, 3/8 for the reverse. `K` and `P`
   terms need the same ones.
4. **`born_orders` must name every coupling order the process uses.** One left out
   is unconstrained. `QCD` defaults to 0; the real emission has `QCD + 1`.
5. **A dipole diverges where its Born does.** `R − ΣD` is finite only with an
   observable that vanishes on singular Born points (equation `fjLO`). For
   `e+ e- > j j` and Drell–Yan at `O(αs)` the Born has no such points and nothing
   is needed. As soon as the Born has a radiated parton (a second gluon, or a
   `g → q q̄` pair that itself came from one), the dipole that merges *another* pair
   stays singular when that parton is unresolved, and only a cut on the dipole's own
   `momenta` removes it. See "Errors in the inputs" for A1.
6. **Mapped incoming momenta are rescaled** (`x p_a`) in every configuration with an
   incoming leg, so a dipole's Born point has another `ŝ` than the real one. With an
   incoming emitter and spectator the leptons move too. Cuts must see
   `MappedDipole::momenta` whole.
7. **Precision.** `R` limits the depth. The relative residual stops falling at a pair
   invariant of `1e-9` to `1e-10` of the hard scale squared in a collinear limit
   (residual near `2e-5`), and at a soft energy of `1e-6` to `1e-7` (residual near
   `1e-7` to `2e-6`), and then grows roughly like `1/λ`. A technical cut of `1e-9` on
   `2 p_i·p_j / ŝ` stays clear of it. On an exactly vanishing invariant the values
   are not finite.
8. `u u~ > e+ e- g` cancels faster than required in the soft limit, as `λ²`; the
   final-state `e+ e- > u u~ g` only as `λ`.
9. The evaluators are unpruned; pruning one would break the Borns.
10. A1's restriction belongs in `Dipole::map`, where each configuration's `y`, `1−x`,
    `u`, `ṽ` is in hand.

## How

The Born of a dipole is the real leg list with the emitter in the place of the pair's
lower-numbered leg and the other leg removed. It is written as a process line with PDG
codes and `==` orders and compiled by the ordinary path; the enumerated legs are checked
against the request. `NoDiagrams` drops the dipole; any other error is passed on.
Massive coloured legs, and coloured legs that are neither quarks nor gluons, are refused
with a typed error, in the real subprocess as in a Born.

## Tests

Eleven hermetic ones, 2 s for all of `nlo::` at the workspace profile, so the whole list runs by
default; `onset_of_rounding` is `#[ignore]` because it asserts nothing and prints the
residual down to `λ = 1e-13`.

Beyond the brief's eleven subprocesses:

- `u d > e+ e- u d`: **no process of the brief or the design has the 3/8 ratio**, because
  every `q → g` splitting there leads to a Born `g g > e+ e- (g)` that does not exist.
- `u u > e+ e- u u`: identical quarks crossing the beams.
- `u u~ > g g g`, `g g > g g g`: Borns with four coloured legs, whose separate `B_ik`
  colour conservation does not fix. The soft limits read each of them.
- `e- u > e- u g`: a quark line with one end in each state, for the final–initial and
  initial–final closed forms.

**The limits do not come from the dipole list.** Every pair of coloured legs is made
collinear and every coloured outgoing leg soft, by K1's inverse maps applied to a massless
hard point, with any other leg, leptons included, as the recoiler. Eight paths per limit.
The quantity asserted is the largest `|R − ΣD|/R` of the eight: the fitted slope over five
decades must reach 0.9 of the expected power, and the coefficient `residual/λ^p` may not
grow past 1.5 times its largest value in the first decade. A dipole whose Born has two partons
closer than `0.01 s` is left out (item 5 above); hard points have every invariant above
`0.04 s`.

`λ` is the pair variable that scales as `k_T²` in a collinear limit (`y`, `1−x`, `u`, `ṽ`)
and the soft leg's energy fraction in a soft one. Worst `|R − ΣD|/R` at the two ends:

| real subprocess | dipoles | collinear slopes (√λ = 0.5) | residual, `λ` 1e-3 → 1e-8 | soft slopes (λ = 1) | residual, `λ` 1e-1 → 1e-6 |
|---|---|---|---|---|---|
| `e+ e- > u u~ g` | 2 | 0.49–0.50 | 2e-2 → 5e-5 | 0.99 | 5e-2 → 6e-7 |
| `u u~ > e+ e- g` | 2 | 0.50 | 3e-2 → 9e-5 | 1.49 (floor; `λ²` before it) | 2e-3 → 3e-10 |
| `g u > e+ e- u` | 1 | 0.52 | 4e-2 → 9e-5 | – | – |
| `u~ g > e+ e- u~` | 1 | 0.50 | 5e-2 → 2e-4 | – | – |
| `e- u > e- u g` | 2 | 0.50–0.51 | 3e-2 → 1e-4 | 0.98 | 3e-1 → 4e-6 |
| `e+ e- > u u~ g g` | 10 | 0.49–0.57 | 5e-2 → 1e-4 | 1.08–1.17 | 2e-1 → 6e-7 |
| `e+ e- > u u~ d d~` | 4 | 0.47–0.51 | 8e-2 → 2e-4 | – | – |
| `e+ e- > u u~ u u~` | 8 | 0.55–0.68 | 3e-1 → 1e-4 | – | – |
| `u u~ > e+ e- g g` | 10 | 0.48–0.54 | 2e-1 → 9e-4 | 1.02–1.03 | 4e-1 → 2e-6 |
| `g g > e+ e- u u~` | 8 | 0.46–0.59 | 2e-1 → 3e-4 | – | – |
| `u g > e+ e- u g` | 8 | 0.49–0.59 | 3e-1 → 9e-4 | 1.01 | 6e-2 → 4e-7 |
| `u u~ > e+ e- d d~` | 2 | 0.53 | 3e-2 → 7e-5 | – | – |
| `u d > e+ e- u d` | 4 | 0.51 | 8e-2 → 2e-4 | – | – |
| `u u > e+ e- u u` | 8 | 0.48–0.51 | 3e-1 → 7e-4 | – | – |
| `u u~ > g g g` | 27 | 0.46–0.52 | 2e-1 → 6e-4 | 0.94–0.98 | 8e-2 → 2e-6 |
| `g g > g g g` | 27 | 0.59–0.72 | 4e-1 → 3e-4 | 1.01–1.16 | 3e0 → 2e-6 |

Slopes above the power come from the first decade, where a path still feels the resolution
cut or a subleading term.

The other tests:

- `no_singular_limit_is_uncovered`: at every conceivable limit, listed by hand or not, the
  powers with which `R` and `ΣD` diverge. The listed ones have `1/λ` and `1/λ²`; the others
  at most `λ^0` (collinear) and `1/λ` (soft quark, integrable).
- `every_dipole_is_needed`: hand counts, and with any one dipole removed some limit is
  left with at least 0.13 of `R`, against at most 6e-3 with all of them.
- `gluon_splittings_cancel_at_every_azimuth`: twelve angles at fixed `z` and `k_T`. The residual
  stays below `2e-3` while `R` varies by ±0.10 (`g → g g`), ±0.37 (`g → g g`, incoming),
  ±0.68 to ±0.93 (`g → q q̄` and `q → g`).
- `mapped_points_are_born_points`: on shell, momentum conserving, legs in the order of
  `Dipole::born`, at points far from limits.
- `two_parton_dipoles_match_the_printed_equations`: all four configurations with a quark
  emitter, written out from `dipff`, `dipfi`, `dipif`, `dipiif` in invariants. This is what
  sees factors that are 1 in every limit, such as the `1/x` of an outgoing emitter with an
  incoming spectator.
- `values_carry_the_bound_alpha_s`; `reduced_borns_are_shared`;
  `dipoles_without_a_born_are_dropped`; `unsupported_subprocesses_are_refused`.

**Not seen by anything here:** a term finite in every limit in a **gluon** emitter's dipole
beyond what K1 pins on the kernel alone (its prefactor `1/x` is the same code as the quark's); anything
common to `R` and the Borns, which the amplitude gates own; the integrated counterparts.

## Mutations

Each on the code commit (test comments changed since), `nlo::subtraction` at `opt-level = 0`, then reverted.

| change | tests that failed |
|---|---|
| `n_c` ratio 8/3 (`g → q`) set to 1 | `every_dipole_is_needed`, `gluon_emitters_cancel_every_limit`, `quark_emitters_cancel_every_limit` |
| `n_c` ratio 3/8 (`q → g`) set to 1 | `every_dipole_is_needed`, `gluon_emitters_cancel_every_limit`, `gluon_splittings_cancel_at_every_azimuth` |
| **spin-correlated kernel replaced by its spin average** | `every_dipole_is_needed`, `gluon_emitters_cancel_every_limit`, `gluon_splittings_cancel_at_every_azimuth` |
| sign of the spin-correlated term reversed | `every_dipole_is_needed`, `gluon_emitters_cancel_every_limit`, `gluon_splittings_cancel_at_every_azimuth` |
| `1/x` dropped, final-initial | `gluon_emitters_cancel_every_limit`, `two_parton_dipoles_match_the_printed_equations` |
| `1/x` dropped, initial-final | `every_dipole_is_needed`, `gluon_emitters_cancel_every_limit`, `gluon_splittings_cancel_at_every_azimuth`, `quark_emitters_cancel_every_limit`, `two_parton_dipoles_match_the_printed_equations` |
| `1/x` dropped, initial-initial | `every_dipole_is_needed`, `gluon_emitters_cancel_every_limit`, `gluon_splittings_cancel_at_every_azimuth`, `quark_emitters_cancel_every_limit`, `two_parton_dipoles_match_the_printed_equations` |
| initial–initial recoil not applied | `gluon_emitters_cancel_every_limit`, `mapped_points_are_born_points` |
| `8π αs` with a fixed `αs` | `values_carry_the_bound_alpha_s` |
| incoming spectators left out | `dipoles_without_a_born_are_dropped`, `every_dipole_is_needed`, `gluon_emitters_cancel_every_limit`, `gluon_splittings_cancel_at_every_azimuth`, `no_singular_limit_is_uncovered`, `quark_emitters_cancel_every_limit`, `two_parton_dipoles_match_the_printed_equations` |
| final-state `g → q q̄` left out | `dipoles_without_a_born_are_dropped`, `every_dipole_is_needed`, `gluon_emitters_cancel_every_limit`, `gluon_splittings_cancel_at_every_azimuth`, `reduced_borns_are_shared` |
| quark and antiquark of any flavours paired | `dipoles_without_a_born_are_dropped` |
| gluon pairs counted in both orders | `every_dipole_is_needed`, `gluon_emitters_cancel_every_limit`, `gluon_splittings_cancel_at_every_azimuth` |
| diagonal term reads `B_ik` of another spectator | `every_dipole_is_needed`, `gluon_emitters_cancel_every_limit` |
| `1/T²` of an outgoing gluon emitter with `C_F` | `every_dipole_is_needed`, `gluon_emitters_cancel_every_limit`, `gluon_splittings_cancel_at_every_azimuth` |

The two factors that are 1 in every limit (the final–initial `1/x`, the recoil) fail
`gluon_emitters_cancel_every_limit` as well, but only through the coefficient of the residual;
the closed-form and mapped-point tests are the ones that own them. A first run let the
"any flavours" change through, because such a pair's Born never exists; the flavour list is now
asserted directly.

## Gate results

`CARGO_INCREMENTAL=0`, debug info off, workspace profile.

```text
$ cargo fmt --all --check
rc 0
$ cargo clippy --workspace --all-targets -- -D warnings
    Finished `dev` profile [optimized] target(s) in 26.86s
rc 0
$ cargo test -p vibegraph-lib --lib nlo::
test result: ok. 28 passed; 0 failed; 1 ignored; 0 measured; 1733 filtered out; finished in 2.15s
$ cargo test --workspace --no-fail-fast # before a comments-only edit of tests.rs
85 "test result" lines, all ok: 2672 passed; 0 failed; 31 ignored (summed)
rc 0
```

The counts are C2's 2661 and 30 plus this session's eleven and one. `pixi run validate` was
not run: no amplitude, colour or enumeration code changed.

## Deviations

- The brief says a limit test compares `R` with `ΣD`. With two radiated partons that is
  false as stated: the dipoles must be weighted with a Born-level observable. The first run
  without it left residuals of 0.1 to 4 in every such process; the tests carry the
  resolution cut described above.
- The enumeration's `dipoles` lists what flavour allows; the Born-existence rule is applied by
  `Subprocesses::real`, which has the amplitudes.

## Errors in the inputs

- **Design oracle row 5 and this brief**: the resolution condition above, and the missing
  process for 3/8.
- **A1's brief** proposes `p p > e+ e- j` with only a lepton-pair mass window for the `α`
  test, arguing that the `α` difference is infrared safe although the total is not. The
  dipoles `α` removes each multiply a reduced Born that diverges at small jet `p_T`, and so
  do the integrated terms, so neither side of the comparison is integrable without a
  Born-level cut. The brief's fallback, a `p_T` requirement on the mapped lepton pair, is
  the one to use from the start: it is colourless, and it bounds the Born away from its
  singular points. This is an argument, not a measurement.

## Found

Nothing to file in the assigned area.
