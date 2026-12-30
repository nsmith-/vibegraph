---
type: Session Report
title: "V1 report: the virtual provider"
description: "The VirtualProvider trait and the analytic quark form factor behind it, the structural rules that admit or refuse a Born, and the checks on its poles and finite part."
status: draft
tags: [nlo, subtraction, virtual, one-loop, report, sprint-nlo-fixed-order]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-30}
sources:
  - {id: brief, resource: "V1.md", title: "V1 brief"}
  - {id: commit, resource: "https://github.com/nsmith-/vibegraph/tree/nlo/V1", title: "branch nlo/V1: c3d44c3 feat(nlo): virtual provider and the single-quark-line form factor; 7ab5369 test(nlo): a gamma matrix with a foreign index is no vector current"}
---
Worktree `/home/user/wt/nlo-V1`, branch `nlo/V1`, forked at `6b82071`. Files:
`vibegraph-lib/src/nlo/virtuals/{mod,tests}.rs`, which replace the stub
`virtuals.rs`; the module path is unchanged and nothing else in the code
changed. Equation names are the `\label`s of
`research/refs/papers/src_hep-ph_9605323/nlo.tex`.

## Public interface

`nlo::virtuals`:

```rust
pub trait VirtualProvider: Send + Sync {
    /// Once per Born subprocess, at setup.
    fn amplitude(&self, born: &DiagramSet, model: &EvaluatedModel)
        -> Result<Box<dyn VirtualAmplitude>, VirtualRefusal>;
}
pub trait VirtualAmplitude: Debug + Send + Sync {
    /// 2 Re⟨M₀|M₁⟩ at a point. `born` is eval_m2 there.
    fn interference(&self, momenta: &[LorentzVector<f64>], born: f64, mu_r2: f64)
        -> LaurentCoefficients;                    // I1's type and prefactor
}
pub struct QuarkLineProvider;                      // the one provider
impl QuarkLineProvider {
    pub fn admit(&self, born: &DiagramSet, model: &EvaluatedModel)
        -> Result<QuarkFormFactor, VirtualRefusal>;
}
pub enum QuarkFormFactor { Colourless, TimeLike { legs: [usize; 2] }, SpaceLike { legs: [usize; 2] } }
pub struct VirtualRefusal { pub subprocess: String, pub reason: OutsideClass }   // Error, Clone, PartialEq
pub enum OutsideClass { NoDiagrams, ColouredLegs(..), NotAQuarkPair(..), MassiveQuark{..}, QcdOrder{..},
                        SeparateVertices{..}, ContactVertex{..}, NotAVectorBoson{..}, NotAVectorCoupling{..} }
```

The refusal's `Display` is a sentence the CLI can print:

```text
no one-loop amplitude for 'u u~ > a a': in diagram 1 the quark and the antiquark do not meet
at one vertex; the only virtual provider covers one massless quark line joined once to a
colourless vector boson
```

## The amplitude

In units of `C_F B`, with `L = ln(μR²/Q²)` and `Q² = 2 p_q·p_q̄ > 0`, CDR, MS-bar,
multiplying `(αs/2π)·(4π)^ε/Γ(1−ε)`:

| Crossing | `1/ε²` | `1/ε` | finite |
|---|---|---|---|
| both outgoing or both incoming | `−2` | `−3 − 2L` | `−8 + π² − 3L − L²` |
| one incoming, one outgoing | `−2` | `−3 − 2L` | `−8 − 3L − L²` |

I1's statement of the `L` dependence is right. It follows from `m21loop`: the
paper multiplies `(−2, −3, −8 + π²)` by `(4πμ²/Q²)^ε = (4π)^ε (1 + εL + ½ε²L² + …)`,
and the product's coefficients are `−2`, `−3 − 2L` and `−8 + π² − 3L − L²`.
`form_factor_is_the_printed_one` does that multiplication as power series from the
printed numbers, and the cancellation test confirms it at `μR` = 40 and 700 GeV.

There is no ultraviolet counterterm: the Born has no power of `αs` (`n = 0` in
`mren`) and the current is conserved.

`V + ⟨I⟩` is `2 C_F B` time-like and `(2 − π²) C_F B` space-like, at every `μR`. The
first is the paper's statement `ee2`, `C_F αs/π`. With the integral of
`R − ΣD` from `ee3`, `−½ C_F αs/2π`, it gives `¾ C_F αs/π = αs/π`.

## Admission

Read from the diagrams and the UFO vertices, no particle names. The rustdoc of
`QuarkLineProvider` and of each `OutsideClass` variant gives the reason for each rule.
In the order they are tested:

1. The set has a diagram (an empty set must not qualify vacuously).
2. Two coloured external legs, or none.
3. They are spin ½, one triplet and one antitriplet in the all-incoming reading.
   Flavours may differ.
4. Both masses are zero in the `EvaluatedModel`, so at the bound card's values.
5. In **every** diagram: QCD order zero.
6. In every diagram: both legs are rays of one vertex, which has three rays; the
   third is a colour-singlet spin-1 particle; every Lorentz structure with a
   coupling is, in every term, one `γ^μ` with `μ` the boson's index and only
   `ProjM`, `ProjP`, `Gamma5` or `Identity` beside it.

Decisions the brief left open:

- **One quark leg in, one out** (`e- u > e- u`) is **supported**, as `SpaceLike`,
  with the paper's deep-inelastic constant `−8`. Its poles and finite part have
  their own test rows.
- **No coloured leg** (`e+ e- > mu+ mu-`) is **admitted with a zero virtual**
  (`Colourless`), provided the QCD order is zero: with no external colour a gluon
  has nothing to end on at this order, and `⟨I⟩` of no legs is zero too. It is not
  a refusal because zero is the right number. Whether `[QCD]` on such a line should
  warn is for P1.
- `Gamma5` counts as chiral projectors (`P_R − P_L`).

Decided cases:

| Born | Outcome |
|---|---|
| `e+ e- > u u~`, `c c~`, `u u~ h`; `z h, z > u u~` | time-like |
| `u u~ > e+ e-`, `mu+ mu-`, `z`, `z h`; `u d~ > e+ ve`, `w+ h`; `d u~ > e- ve~`; `u s~ > e+ ve` with a CKM matrix | time-like |
| `e+ e- > b b~`, `b b~ > z h` in `no_b_mass` | time-like |
| `e- u > e- u`, `e- u > ve d` | space-like |
| `e+ e- > mu+ mu-`, `w+ w-` | zero |
| `e+ e- > b b~`, `t t~`; `e+ ve > t b~`; `e- u > ve b` | `MassiveQuark` |
| `u u~ > z z`, `a a`, `z a`, `w+ w-`, `e+ e- a`; `u d~ > w+ z`; `e+ e- > u u~ a`, `u u~ mu+ mu-` | `SeparateVertices` |
| `e+ e- > u u~ g`; `u u~ > g g`, `t t~`, `d d~`; `u g > u g`; `g g > g g`; `u u~ > z h, h > b b~` | `ColouredLegs` |
| `g g > h` | not reached: the SM has no tree diagram, `DiagramError::NoDiagrams` |

`u u~ > w+ w-` has three diagrams, two of which qualify by themselves (s-channel
`γ` and `Z`). The test asserts that count, so it does exercise *every* against
*any*. The Higgs has no coupling to a massless quark in the restricted models, so
`u u~ > z h` has the one `Z` diagram; in a model where it had one, rule 6 refuses.

## Deviations

- The brief's one trait is two: a provider opened once per subprocess, and the
  amplitude it returns. It keeps admission out of the per-point call, and an
  external library fits the same shape.
- Beyond the brief: the space-like crossing.

## Tests and what each cannot see

14, hermetic, 0.3 s at `opt-level = 0`.

| Test | Oracle | Blind to |
|---|---|---|
| `poles_cancel_the_insertion_operator` | I1's `⟨I⟩` at real Born points: ten processes, eight points, two `μR` | a finite error shared with `I` |
| `form_factor_is_the_printed_one` | `m21loop` and its DIS sibling, re-expanded | a misprint |
| `crossing_continues_the_form_factor` | `L → L + iπ` | the constant `−8` |
| `two_jet_rate_is_one_plus_alpha_s_over_pi` | the inclusive rate, with the paper's cancelled `ee3` integrand | our dipoles |
| `a_colourless_process_has_no_correction` | zero, and `⟨I⟩ = 0` | — |
| `single_vertex_quark_lines_are_admitted`, `two_vertices_…`, `other_coloured_legs_…`, `massive_quarks_…` | enumerated SM processes, legs and reason asserted | conditions no SM process fails alone |
| `standard_model_currents_are_recognised`, `only_vector_currents_…` | SM structures; hand-written UFO strings | — |
| `each_remaining_condition_…`, `malformed_and_contact_…` | an SM process admitted against an edited model or diagram | — |
| `refusals_read_as_sentences` | the text | — |

`e+ e- > u u~ h` matters among the pole rows: it is the time-like one with `Q² ≠ s`.

What none of them sees is a finite error made alike in `V` and `I`: the
integrated `1 + αs/π` gate covers the sum, MadLoop the virtual alone. In CDR, a
virtual in dimensional reduction would differ by a constant and pass every pole
test; only the finite-part tests here exclude it.

## Mutations

Each applied alone, `cargo test -p vibegraph-lib --lib nlo::virtuals` at
`opt-level = 0`, reverted. Unmutated: 14 of 14 pass.

| Change | Failed |
|---|---|
| sign of `2L` in the single pole | `poles_cancel`, `form_factor` |
| time-like `π²` dropped | `poles_cancel`, `form_factor`, `crossing`, `two_jet_rate` |
| `−8` → `−7` time-like | the same four |
| `L²` → `½L²` | `poles_cancel`, `form_factor`, `two_jet_rate` |
| `Q²` without its 2 | the same three |
| crossings exchanged | the same three and `single_vertex…admitted` |
| **only the first diagram checked** (admits `u u~ > w+ w-`) | `two_vertices…refused` |
| **separate vertices skipped, not refused** (admits `u u~ > z z`) | `two_vertices…refused`, `refusals_read…` |
| QCD order not checked | `each_remaining…` |
| mass of the first quark only | `massive_quarks…` |
| quark spin not checked | `each_remaining…` |
| boson spin not checked | `each_remaining…`, `malformed…` |
| boson colour not checked | `malformed…` |
| vertex arity not checked | `malformed…` |
| *any* term of a structure is `γ^μ` | `only_vector_currents…` |
| operators off the spinor chain ignored | `only_vector_currents…` |
| `γ` with any index | `only_vector_currents…` (survived at first; the string `Gamma(-1,2,1)` was added for it) |
| only the vertex's first Lorentz structure read | `each_remaining…` |

## Gate results

At the workspace profile, code of `7ab5369`, with `CARGO_INCREMENTAL=0
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`.

```text
$ cargo fmt --all --check
(no output) rc=0

$ cargo clippy --workspace --all-targets -- -D warnings
    Finished `dev` profile [optimized] target(s) in 23.26s
rc=0

$ cargo test -p vibegraph-lib --lib nlo::
test nlo::virtuals::tests::a_colourless_process_has_no_correction ... ok
test nlo::virtuals::tests::crossing_continues_the_form_factor ... ok
test nlo::virtuals::tests::each_remaining_condition_decides_alone ... ok
test nlo::virtuals::tests::form_factor_is_the_printed_one ... ok
test nlo::virtuals::tests::malformed_and_contact_vertices_are_refused ... ok
test nlo::virtuals::tests::massive_quarks_are_refused ... ok
test nlo::virtuals::tests::only_vector_currents_have_the_form_factor ... ok
test nlo::virtuals::tests::other_coloured_legs_are_refused ... ok
test nlo::virtuals::tests::poles_cancel_the_insertion_operator ... ok
test nlo::virtuals::tests::refusals_read_as_sentences ... ok
test nlo::virtuals::tests::single_vertex_quark_lines_are_admitted ... ok
test nlo::virtuals::tests::standard_model_currents_are_recognised ... ok
test nlo::virtuals::tests::two_jet_rate_is_one_plus_alpha_s_over_pi ... ok
test nlo::virtuals::tests::two_vertices_on_the_quark_line_are_refused ... ok
(and the 33 of nlo::dipole and nlo::insertion)
test result: ok. 47 passed; 0 failed; 0 ignored; 0 measured; 1733 filtered out; finished in 0.17s
rc=0

$ cargo test --workspace --no-fail-fast
test result: ok. 1763 passed; 0 failed; 17 ignored; 0 measured; 0 filtered out; finished in 81.26s   (vibegraph-lib unit tests)
(84 "test result" lines: 2691 passed, 0 failed, 30 ignored, summed from the log)
rc=0
```

The MadGraph net was not run: no amplitude or evaluator code changed.

## For downstream sessions

- **X1/X2.** Call `amplitude(&set, &evaluated)` once per Born subprocess with the
  `DiagramSet` the Born evaluator was compiled from, keep the box, and per point add
  `interference(momenta, b, mu_r2)` to `BornPoint::i_operator(mu_r2, n_f)`: same
  momenta, same `B`, same `μR²`. Only the sum of the `finite` fields enters, times
  `αs/2π`, with the LO average, flux and symmetry factor. The poles are worth a debug
  assertion.
- `B` must be the colour- and helicity-summed `eval_m2`, and the momenta the Born's
  own.
- An amplitude depends on nothing that moves with `αs`. If a card changes a quark's
  mass, ask again.
- **P1.** `VirtualRefusal` is `std::error::Error`; print it as it is. For a proton
  line, refuse if any Born subprocess is refused.
- **M1/M2.** MadLoop's finite part has to be read in CDR with this prefactor and with
  `μR` inside, or re-expanded first.

## Errors in the inputs

- The brief names `1lep` and `m1eefin` for the two-jet expression. `1lep` is the
  general pole form and `m1eefin` the real part; the one-loop two-jet amplitude is
  `m21loop`, `⟨I⟩` is `I2ee` and their sum `ee2`.
- The brief's `g g > h` admission example cannot be enumerated in the SM.

## Found

Nothing.
