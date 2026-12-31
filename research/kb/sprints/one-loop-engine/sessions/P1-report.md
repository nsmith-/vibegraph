---
type: Session Report
title: "P1 report: assembly of the one-loop amplitude"
description: "Stage 1: the bare loop sum has the poles of the insertion operator plus the coupling's, per helicity and colour flow, on eight processes; Ward identity, stability, and the seam for the counterterms."
status: draft
tags: [nlo, one-loop, virtual, report, sprint-one-loop-engine]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: code, resource: "https://github.com/nsmith-/vibegraph/commit/c1196b25faac80e3003fe55c122586515b9fe391", title: "feat(oneloop): the loop sum and its interference with the Born"}
---
Branch `claude/one-loop-P1`, forked at `82215d5`. Brief: [P1](P1.md). **Stage 1 only**;
stage 2 (counterterms, finite parts, `VirtualProvider`) waits for C1's merge.

Every pole test passed the first time the assembled amplitude ran. No earlier module
needed a fix.

## The relation

In units of `(αs/2π)(4π)^ε/Γ(1−ε)`, for a Born with `|M₀|² ∝ αs^n`:

```text
2 Re⟨M₀|M₁^bare⟩ = −⟨I⟩ + n γ_g/ε · B + O(ε⁰),    γ_g = 11/6 C_A − 2/3 T_R n_f = β₀/2
```

- *Wavefunctions.* Bare amplitude, massless on-shell legs: the residues are 1, because the
  self-energies are scaleless. The enumeration leaves them out.
- *Coupling.* The amplitude is `∝ g^n`, so its counterterm is `n δg/g · M₀` with
  `δg/g = −(αs/2π) γ_g/(2ε)`. In `2 Re⟨M₀|M₁⟩` that is `−n γ_g/ε · B`.
- Renormalised poles are `−⟨I⟩`, so the bare ones are `−⟨I⟩ + n γ_g B/ε`.

The brief's "`n·β₀/ε·B`" is right with `β₀` meaning `γ_g`. With `β₀ = 11 − 2n_f/3`, a
factor `1/2` belongs in front in these units.

The finer statement, tested per helicity `λ` and Born flow `f` as complex numbers:

```text
Σ_colours C_f* A_loop(λ) = αs/(4π) ⟨C_f| { Σ_{i≠k} T_i·T_k [1/ε² + (ln(μ²/(−s_ik−i0)) + γ_i/T_i²)/ε] + n γ_g/ε } |M₀(λ)⟩
```

**A flavour can be invisible.** `n_f` enters the bare single pole as
`(n − number of external gluons) γ_g`. It cancels for `u u~ > z g`, `u u~ > g g` and
`u g > u g`: their bare poles do not say how many flavours run in the loops. `g g > g g`
and the four-quark processes do.

## Poles

`B = 1`, `√s = 500` GeV, two points each, at `μR` = 91.188 / 350 GeV. "Bare" is the loop sum.

| Process | Double, bare = `−I` | Single, bare | Single, `−I` | Difference = `n γ_g` |
|---|---|---|---|---|
| `e+ e- > u u~` (both points) | −2.6666666667 | 5.0756522077 / −2.0977336323 | 5.0756522077 / −2.0977336323 | 0 |
| `u u~ > e+ e-` (both points) | −2.6666666667 | 5.0756522077 / −2.0977336323 | 5.0756522077 / −2.0977336323 | 0 |
| `u u~ > z g` | −5.6666666667 | 7.6630671704 / −7.5803777396 | 3.4964005038 / −11.7470444063 | 4.1666666667 |
| | | 9.5399128895 / −5.7035320206 | 5.3732462228 / −9.8701986873 | 4.1666666667 |
| `u u~ > g g` | −8.6666666667 | 11.6527702425 / −11.6607337377 | 3.3194369091 / −19.9940670710 | 8.3333333333 |
| | | 15.5048744664 / −7.8086295137 | 7.1715411331 / −16.1419628470 | 8.3333333333 |
| `u g > u g` | −8.6666666667 | 19.9113300952 / −3.4021738849 | 11.5779967619 / −11.7355072183 | 8.3333333333 |
| | | 16.3387123518 / −6.9747916283 | 8.0053790185 / −15.3081249617 | 8.3333333333 |
| `g g > g g` | −12.0000000000 | 23.2943054048 / −8.9859308754 | 14.9609720714 / −17.3192642088 | 8.3333333333 |
| | | 25.3420495931 / −6.9381866871 | 17.0087162598 / −15.2715200204 | 8.3333333333 |
| `u u~ > d d~` | −5.3333333333 | −4.8827867928 / −19.2295584729 | −13.2161201262 / −27.5628918063 | 8.3333333333 |
| | | 14.4581559325 / 0.1113842524 | 6.1248225991 / −8.2219490810 | 8.3333333333 |
| `u u~ > u u~` | −5.3333333333 | 8.4652147571 / −5.8815569230 | 0.1318814238 / −14.2148902563 | 8.3333333333 |
| | | 19.8733579795 / 5.5265862994 | 11.5400246461 / −2.8067470340 | 8.3333333333 |

Worst deviation, relative to the largest pole: 5.3e-14 here; 1.4e-14 per flow and helicity
(tolerance 1e-11 for both).

**MadLoop**, 28 banked points, seven processes: `bare − n γ_g(n_f = 4)` equals its double and
single poles to 1.5e-12. MadLoop's amplitude also has `b` and `t` loops, subtracted at zero
momentum, so the claim that they leave no pole is confirmed on the numbers.

## Ward identity

One external gluon's polarisation replaced by `p/E`; the worst flow and helicity, over the
sum of the moduli of the loops with different propagators:

| | Double pole | Single pole | Finite, without rational terms |
|---|---|---|---|
| `u u~ > g g`, leg 2 | 7.3e-16 | 1.3e-15 | 1.72e-2 |
| `u u~ > g g`, leg 3 | 5.8e-16 | 8.4e-16 | 1.76e-2 |
| `u u~ > z g`, leg 3 | 6.4e-16 | 4.8e-16 | **8.4e-16** |
| `u g > u g`, leg 1 | 3.3e-15 | 9.1e-16 | 7.7e-3 |
| `g g > g g`, leg 0 | 6.4e-14 | 5.0e-14 | 2.7e-3 |

The finite part of `u u~ > z g` vanishes already, so there the identity says nothing about
`R2` except that its sum must vanish by itself. Stage 2 has to rest on the other rows.

## Helicities without a Born

Configurations with a Born / with loops only / with neither: `e+ e- > u u~` 4/0/12,
`u u~ > z g` 12/0/12, `u u~ > g g` and `u g > u g` 4/4/8, `g g > g g` 6/10/0,
`u u~ > d d~` 4/0/12, `u u~ > u u~` 6/0/10. The loop-only ones have no pole, a finite part, and
do not interfere at this order. Pinned by a test. Their finite parts lack `R2`.

For `e+ e- > u u~`, `u u~ > e+ e-` and `e- u > e- u`, each helicity has the analytic
provider's three coefficients once `−2 C_F` is added to the finite part (tolerance 2e-10 of
the Born).

## Stability

Flat phase space without cuts, 500 GeV, 400 points per process, `μR² = 8100`
(`how_often_the_sum_is_inaccurate`, ignored). Per cent of points whose summed bound exceeds the
given fraction of the largest coefficient; "worst pole" is the actual deviation from the known
poles. One count is 0.25 %, so the small fractions are good to a factor of two or so.

| Process | > 1e-6 | > 1e-4 | > 1e-2 | Worst pole | ms per point |
|---|---|---|---|---|---|
| `e+ e- > u u~` | 0 | 0 | 0 | 1.7e-13 | 4 |
| `u u~ > e+ e-` | 0 | 0 | 0 | 1.3e-15 | 5 |
| `u u~ > z g` | 0 | 0 | 0 | 1.4e-12 | 294 |
| `u u~ > g g` | 0.50 | 0 | 0 | 3.8e-13 | 162 |
| `u g > u g` | 0.50 | 0 | 0 | 5.2e-13 | 157 |
| `g g > g g` | 0.75 | 0 | 0 | 8.0e-12 | **1597** |
| `u u~ > d d~` | 0.75 | 0 | 0 | 1.4e-12 | 29 |
| `u u~ > u u~` | 0 | 0 | 0 | 8.9e-14 | 81 |

Times are at the workspace dev profile (`opt-level = 2`), at most three threads on four cores.
An earlier run of 2000 points on six of the processes gave 0.55 % (`d d~`), 0.30 % (`g g`),
0.20 % (`u g`), 0 (the rest) at 1e-6 and nothing at 1e-4.

Close to the forward direction the bound of `u u~ > d d~` grows as `(1 − cos θ)^{−2}` and
passes the Born's size at `1 − cos θ ≈ 1e-5`; `u g > u g` still has 6e-7 at `1e-6`. The bounds
are generous: the poles are off by far less wherever I looked.

**It is slow.** The time must be nearly all in the walks (inferred, not profiled): 144 diagrams times six helicities for
`g g > g g`, against some forty microseconds per reduction (L4's figure) for each of the at
most 25 distinct propagator sets (counted by hand). See Found.

## Public interface

`oneloop::amplitude`:

```rust
LoopAmplitude::compile(&DiagramSet, &EvaluatedModel, &LoopContent) -> Result<LoopAmplitude, LoopAmplitudeRefusal>;
  .interference(momenta, mu_r2) -> Result<Interference, TensorError>;          // summed; one integral per propagator set
  .interference_by_diagram(momenta, mu_r2) -> Result<Vec<Interference>, _>;    // in enumeration order
  .flow_amplitudes(momenta, mu_r2) -> Result<FlowAmplitudes, _>;               // a_f(λ), complex
  .born_flows(momenta) -> BornFlows;                                           // J_f(λ)
  .interfere(&BornFlows, &FlowAmplitudes) -> Interference;                     // any part of M₁
  .interfere_by_helicity(&BornFlows, &FlowAmplitudes) -> Vec<Interference>;
  .helicities(), .n_diagrams(), .omitted()
pub struct Interference { pub value: LaurentCoefficients, pub error: f64 }     // .is_accurate_to(cut)
pub struct FlowTable<T>;  // new(n_flows, values), n_flows(), n_helicities(), flows(h)
pub type BornFlows = FlowTable<Complex64>;  pub type FlowAmplitudes = FlowTable<Estimate>;
enum LoopAmplitudeRefusal { Enumeration, Born, NoStrongCoupling, Numerator{..}, Colour{..} }
```

## The seam for the counterterm amplitude

A counterterm enters as a `FlowAmplitudes`:

```text
a_f(λ) = Σ_colours C_f* A_ct(λ) = Σ_attachments Σ_chain ⟨C_f|C_chain⟩ K_chain(λ)
```

- rows are `LoopAmplitude::helicities()`, columns the evaluator's flows; `helicity`-major;
- coefficients of `(4π)^ε/Γ(1−ε)` in the tree evaluator's convention, with the `g²/16π²` and
  the `i` **inside**. The loop UFO's couplings have both already, so nothing multiplies `K`.
  The loop part carries its own `i/(16π²)` in the table;
- `Estimate::from(Laurent)` wraps an exact value.

`interfere` then gives its share of `2 Re⟨M₀|M₁⟩`, to be added coefficient by coefficient.
`the_interference_has_the_poles_of_the_insertion_operator` runs this path today with
`n δg/g` times the Born as the table, and the renormalised poles are `−⟨I⟩`.

`BornColor` is built from `AmplitudeEvaluator::flow_structures()`, which stage 2 can use for the
attachments too.

## Changes outside the module

- `helas/eval/compile.rs`: `AmplitudeEvaluator::flow_structures()`, `pub(crate)` (Q1's request).
- `helas/eval/mod.rs`: `EvalError` re-exported; it was in a public signature and could not be named.
- `oneloop/numerator/mod.rs`: `LoopWalk::chains()`, `rank()`; `evaluate` split so that
  `evaluate_external` takes given external wavefunctions, for the Ward identity;
  `external_wavefunctions` visible in `oneloop`. No value changes.
- `oneloop/tensor/contraction.rs`: `Numerator::add_scaled`.

## Oracles

| Test | Compares against | Cannot see |
|---|---|---|
| `every_flow_has_the_poles_of_the_colour_charges` | the relation above per flow and helicity, complex; eight processes, two points, two scales | finite parts; a part of the loops outside the span of the Born flows; `n_f` on the three processes named above |
| `the_poles_follow_the_flavours_in_the_loops` | the same with `n_f = 1`, and against `n_f = 4`, on `u u~ > u u~`, `g g > g g`, and `u u~ > g g`, where the two agree | as above |
| `the_interference_has_the_poles_of_the_insertion_operator` | `i_operator` on the colour-correlated Borns; `Σ C_i`; the seam | imaginary parts; configurations without a Born; **the ghost box** (below) |
| `a_longitudinal_gluon_decouples_from_the_poles` | zero, on five legs | a gauge-invariant subset missing or misnormalised (closed quark loops); the Born |
| `the_poles_are_madloops` | the banked points | what the insertion operator cannot see |
| `a_quark_line_has_the_form_factor_at_each_helicity` | `QuarkLineProvider`, per helicity, both crossings | every loop but the one vertex correction |
| `the_order_of_summation_does_not_matter` | the sum taken three ways, within the bounds | anything before the weights |
| `helicities_without_a_born_can_have_loops` | the counts above | the values |
| `an_inaccurate_integral_is_judged_by_the_sum` | the poles within the bound at `1 − cos θ = 1e-6`, where single integrals exceed the cut | a bound too large by a factor |
| `other_subprocesses_are_refused` | the named refusals | `Born`, `Numerator` and `Colour`, which no process here reaches |

No test here sees a finite part outside the quark-line class.

## Mutations

25 mutants, one at a time, at `opt-level = 1`; the unmutated build passes. Short names:
*flows*, *flavours*, *operator*, *Ward*, *MadLoop*, *form factor*, *order*, *no Born*, *inaccurate*.
*Inaccurate* was written last and was run only on the two rows that name it.

| Change | Tests that failed |
|---|---|
| Dropped: all ghost loops; gluon bubbles; gluon triangle; gluon boxes; mixed bubbles; mixed boxes; quark triangles; quark boxes (eight mutants) | flows, flavours, operator, Ward, MadLoop, each |
| Mixed triangles dropped | the same, form factor, no Born |
| **Ghost boxes dropped** | flows, flavours, Ward; **not** operator, **not** MadLoop |
| All quark loops dropped | flows, flavours, operator, MadLoop; not Ward |
| The charm loops dropped (`n_f` of the content) | flows, operator, MadLoop; not flavours (no charm there), not Ward |
| A chain paired with the next chain's numerator | flows, flavours, operator, Ward, MadLoop |
| The `i` of the prefactor dropped | flows, flavours, operator, MadLoop, form factor; not Ward |
| Symmetry factor 1 | flows, flavours, operator, Ward, MadLoop |
| Closed-line sign dropped | flows, flavours, operator, Ward, MadLoop |
| Pairing sign dropped | flows, flavours, operator, MadLoop, form factor |
| Overlaps conjugated in the table | flows, flavours, order, Ward |
| Born not conjugated in `interfere` | operator (seam), order, form factor |
| Diagrams with other vertex orders merged | flows, flavours, operator, order, Ward, MadLoop |
| `Re` for `2 Re` | operator, MadLoop, form factor |
| `αs/π` for `αs/2π` | flows, flavours, operator, MadLoop, form factor |
| Weak Born configurations skipped | operator, order, MadLoop, form factor, no Born |
| Bounds not added up | order, inaccurate |
| An unstable integral dropped | inaccurate only (it survived until that test was written) |

N1 noted that the ghost box had no oracle of its own. It has two now, and both are at the level
of amplitudes: in the squared `g g > g g` its poles cancel.

## Gate

At the workspace profile, with `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0`.

| Command | Result |
|---|---|
| `cargo fmt --all --check` | rc 0, no output |
| `cargo clippy --workspace --all-targets -- -D warnings` | rc 0 |
| `cargo test --workspace --no-fail-fast` | rc 0; summed over its `test result` lines: 87 lines, 2844 passed, 0 failed, 35 ignored; `oneloop::amplitude`: 10 passed, 1 ignored |

`pixi` is not installed here; `python3 scripts/kb.py lint`: 0 errors, 11 warnings (none in this file). Not run: `pixi run validate`
and the feature-gated MadGraph comparisons. No evaluation path changed.

## Deviations and decisions

- **The linear pole test is beyond the brief** and is the strongest one here.
- **Numerators are added before they are integrated**, over helicities, and over diagrams with
  the same legs round the loop in the same order; the brief had one reduction per diagram and
  helicity. `interference_by_diagram` and `flow_amplitudes` keep the pieces.
- `Accuracy { target: 1e-9, cut: 1e-2 }`: L3's cut, and a lower target. An `Unstable` integral is
  used with its bound.
- Configurations whose Born flows are below 1e-13 of the largest are skipped in `interference`.
- The strong coupling is frozen at `compile`.
- The Ward identity is also tested on `u g > u g` and `g g > g g`; `e- u > e- u` is added to the
  per-helicity test.

## For stage 2 and later sessions

- `interference` returns an error for a refused scalar integral or a Gram matrix singular from
  every propagator; `VirtualAmplitude::interference` has no error channel. That needs a decision.
- MadLoop's finite part minus this one is −4.000000 at all four `u u~ > g g` points, and not
  constant on the other gluonic processes, whose banked numbers contain `b` and `t` loops. I have
  not explained the constant; it is what `R2` must add there if the heavy loops drop out.

## Errors in the brief or the conventions

- Test 2 cannot check the `n_f` of the loop content on three of its processes, above.
- Test 4 expects the finite part to need the rational terms on `u u~ > z g`; it does not.

## Found

- **The numerator walk dominates the cost.** `g g > g g` takes 1.6 s per point in the
  measurement above. In `oneloop/numerator`, every vertex operator is sampled again for each
  helicity and chain, the four flavours of a closed quark loop are walked separately, and the
  polynomial products allocate an index list per monomial. An integration over a proton channel
  with 10⁵ virtual points needs this to be faster. Closed by a performance session on
  `LoopWalk::evaluate` with the times under Stability as its baseline.
