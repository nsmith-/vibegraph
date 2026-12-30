---
type: Session Report
title: "C2 report: spin-correlated Born"
description: "BoundAmplitude::eval_spin_correlated_m2 gives B(q) and every B_ik(q) of a gluon leg, pinned per flow against the amplitude with q as the gluon's polarisation vector."
status: draft
tags: [nlo, subtraction, helicity, evaluator, sprint-nlo-fixed-order]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-30}
sources:
  - {id: brief, resource: "C2.md", title: "C2 brief"}
  - {id: design, resource: "../../../pipeline/nlo-subtraction-design.md", title: "Fixed-order NLO QCD by Catani–Seymour dipole subtraction"}
  - {id: commit, resource: "https://github.com/nsmith-/vibegraph/tree/nlo/C2", title: "branch nlo/C2: 2a587fd"}
---
## What was implemented

```rust
// helas::eval
impl AmplitudeEvaluator {
    pub fn spin_correlated_leg(&self, leg: usize)
        -> Result<SpinCorrelatedLeg, SpinCorrelationError>;
}
impl<F: Real> BoundAmplitude<'_, F> {
    /// Returns B(q) and overwrites `out` with one B_ik(q) per pair of coloured legs.
    pub fn eval_spin_correlated_m2(
        &self,
        correlations: &BoundColorCorrelations<F>,
        gluon: &SpinCorrelatedLeg,
        q: &LorentzVector<F>,
        momenta: &[LorentzVector<F>],
        scratch: &mut ScratchSpace<F>,
        out: &mut [F],
    ) -> F;
}
impl SpinCorrelatedLeg { pub fn leg(&self) -> usize; }
pub enum SpinCorrelationError {
    Evaluator(ColorCorrelationError),   // pruned, or a squared-order split
    NotAGluon { leg }, Polarized { leg },
}
```

Use, beside C1's call:

```rust
let correlations = evaluator.color_correlations()?.bind::<f64>();  // once per subprocess
let gluon = evaluator.spin_correlated_leg(i)?;                     // once per gluon leg
let mut b_ik = vec![0.0; correlations.pairs().len()];
let mut b_ik_q = b_ik.clone();
bound.eval_color_correlated_m2(&correlations, &mapped, &mut scratch, &mut b_ik);
bound.eval_spin_correlated_m2(&correlations, &gluon, &q, &mapped, &mut scratch, &mut b_ik_q);
let pair = correlations.pairs().index(i, k).unwrap();
let contracted = kernel.diagonal * b_ik[pair] + coefficient * b_ik_q[pair];
```

## The definition

Write `M = V_μ(λ) M^μ`, `V(λ)` being the leg's polarisation vector as it enters the
amplitude: `ε(p,λ)` for an incoming gluon, `ε(p,λ)*` for an outgoing one. Then

```text
A_f      = q_μ M_f^μ = −Σ_λ (q·V(λ)*) J_f(λ)
B(q)     = Σ' Σ_ff' CF_ff' A_f A_f'^*
B_ik(q)  = Σ' Σ_ff' ⟨f|T_i·T_k|f'⟩ A_f A_f'^*
```

with `Σ'` over the helicities of the other legs; nothing is averaged. So:

- `q^μ q^ν` contracts the tensor whose contraction with `−g_μν` is `B_ik`. **No sign and
  no factor stands beside it:** the dipole is `diagonal·B_ik + coefficient·B_ik(q)`.
- `B(q) ≥ 0`. For `q₁² = q₂² = −1`, orthogonal to each other and to the gluon,
  `B(q₁) + B(q₂) = B` and `B_ik(q₁) + B_ik(q₂) = B_ik`. `B_ik(q)` is quadratic in `q`.
- `Σ_{k≠i} B_ik(q) = −C_i B(q)` for every coloured leg `i`.

The coefficient is the conjugate of the leg's own wavefunction: `−q·ε` for an outgoing
gluon and `−q·ε*` for an incoming one, `ε` meaning the incoming-convention vector. In
terms of `vxxxxx` it is `−(q·vxxxxx(p, 0, λ, nsv))*` in both cases, with the `nsv` the
evaluator uses for the leg (`−1` incoming, `+1` outgoing).

## Facts about the call

- `out` is in `correlations.pairs()` order, the same as C1's, and every pair is filled,
  those without the gluon included.
- `q` is upper-index, real. A multiple of the gluon's momentum drops out. A `q` not
  orthogonal to it is projected on the two polarisation vectors, which is frame
  dependent; nothing checks for it. `q = 0` gives zeros.
- Any frame, unpruned evaluator only.
- Typed refusals when the leg is prepared; panics at evaluation for a wrong-length
  `out`, an evaluator pruned since, or matrices or a leg built for another subprocess.
  A wrong momentum count gives zeros.
- Generic over `F`; no lane-batched wrapper.

**No existing path changed.** The one helicity pass is `eval_m2`'s, through the same
arena reuse. `ScratchSpace` gained one buffer, empty until this call is used.
`EvalEnv.ward_leg: Option<usize>` became `replaced_polarization: Option<(usize, &vector)>`,
the same size, still `None` in production; `eval_amplitude_ward` passes the momentum
through it. Its only caller with another vector, `flows_with_polarization`, is
`#[cfg(test)]`. The refusals of `color_correlations` moved unchanged to a shared helper.

## Cost

Best of repeated runs, `opt-level = 2`, one thread, on the shared container with load
near 7; ratios are what to read. "Colour" is C1's call, "colour+spin" both at one point,
which is what a gluon-emitter dipole costs. From a throwaway test, not committed.

```text
u u~ > g g         hel 16 eval_m2  1.38 colour  1.92 spin  1.68 colour+spin  2.36 us
e+ e- > u u~ g     hel 32 eval_m2  1.80 colour  2.14 spin  2.14 colour+spin  2.51 us
g g > g g          hel 16 eval_m2  3.89 colour  7.10 spin  5.03 colour+spin  8.85 us
e+ e- > u u~ g g   hel 64 eval_m2 11.95 colour 14.35 spin 13.02 colour+spin 15.85 us
```

Preparing a leg takes 1–5 µs.

K1's `q` carries a component along the emitter that grows like `1/k_T`. The same test
added `(X/E_g) p_g` to `q`; the change, relative to `B`, was:

```text
                    X = 1e2   1e4      1e6
u u~ > g g          4.3e-14   2.6e-12  3.1e-10
e+ e- > u u~ g      3.2e-14   4.1e-12  5.5e-10
g g > g g           3.5e-14   2.1e-12  2.7e-10
e+ e- > u u~ g g    3.5e-14   4.7e-12  4.2e-10
```

It is linear, about `5e-16 X`.

## Tests

Unit, `helas/eval/spin_correlation_tests.rs`:

- **The linear level.** The `A_f` the production path squares, per flow and helicity of
  the other legs, against the evaluator run with `q` as the gluon's polarisation vector.
  Ten processes, 17 gluon legs, incoming and outgoing, twelve points each: beams on `z`
  at rest, boosted, and rotated so that the gluon lies exactly along `+z` and along `−z`
  (`p_T = 0`). `q` has a component along the gluon. Worst difference `2.9e-13` of the
  largest flow amplitude of the point, tolerance `1e-10`.
- The substitution itself, given the evaluator's own polarisation vectors (real and
  imaginary parts in turn), returns the helicity amplitudes.
- Refusals.

Integration, `tests/spin_correlations.rs`, seven processes, half the points boosted,
tolerance `1e-10 B`; worst residues in brackets:

- trace over two orthonormal directions, `B` and every pair (`2.4e-15`);
- `q → q + c p` (`2.8e-15`);
- colour conservation at fixed `q` (`2.0e-15`);
- covariance: event and `q` boosted, and rotated (`2.3e-13`);
- **a soft gluon**, final-state radiation and initial: `B(q)/B = (q·J)²/(−J²)` with `J`
  the eikonal current, at `k⁰/√s = 1e-7`. A closed form in the direction of `q`, which
  does not use the evaluator's polarisation vectors;
- degenerate input; a leg of another subprocess.

**What the squared identities miss.** Conjugated coefficients mirror `q` in the plane of
the gluon and the `z` axis. Positivity, trace, gauge invariance and colour conservation
all still hold (first mutation below). The linear test sees it; so do covariance and the
soft limit, which the brief did not ask for. A global sign of `A_f` is visible at the
linear level only, and is harmless. **Not seen by anything here:** an error in the
helicity amplitudes common to `B(q)` and `B`, which the amplitude gates own.

## Mutations

Each alone on `2a587fd`, both suites run at `opt-level = 0`, then reverted. "Linear" is
`contracted_flows_are_the_amplitude_with_q_for_polarisation`.

| change | failed |
|---|---|
| coefficient not conjugated | linear, covariance, soft limit |
| incoming gluon given the outgoing conjugation | linear, covariance |
| overall minus dropped | linear |
| `λ = ±1` exchanged in every pair | linear, covariance, soft limit |
| neighbouring combinations paired | linear, covariance |
| polarisation vectors at another leg's momentum | linear, gauge invariance, covariance, soft limit |
| `λ = +1` coefficient doubled | linear, trace, soft limit |
| both coefficients doubled | linear, trace, soft limit |
| off-diagonal colour factors dropped from `B(q)` | trace, conservation |
| flows reversed in the pair contraction | trace |
| coefficients conjugated after being formed | linear, covariance, soft limit |
| substitution takes a lower-index vector | linear, the substitution test |
| polarized gluon accepted | refusals |
| leg of another subprocess accepted | its own test |
| pruned or split evaluator accepted | refusals |

## Deviations

- The brief writes `A_f = Σ_λ (q·ε_λ) J_f(λ)`. The amplitude with `q` substituted has the
  opposite overall sign, because `ε·ε* = −1`; the code carries the minus so that `A_f` is
  that amplitude. Nothing squared changes.
- A leg is prepared once by `spin_correlated_leg`, which is where the typed errors are, as
  C1 has them at `color_correlations`. The evaluation itself cannot return an error.
- The assignment asks for `B_ik(q)` per spectator; every pair is returned, in C1's order.

## Gate results

At the workspace profile with `CARGO_INCREMENTAL=0`, debug info off.

```text
$ cargo fmt --all --check
rc 0
$ cargo clippy --workspace --all-targets -- -D warnings
    Finished `dev` profile [optimized] target(s) in 1m 37s
rc 0
$ cargo test --workspace --no-fail-fast
85 "test result" lines, all ok: 2661 passed; 0 failed; 30 ignored (summed)
rc 0

tests/color_cf.rs: test result: ok. 9 passed; 0 failed; 0 ignored; finished in 0.01s
tests/color_correlations.rs: test result: ok. 8 passed; 0 failed; 0 ignored; finished in 0.11s
tests/amplitude_oracle.rs: test result: ok. 51 passed; 0 failed; 0 ignored; finished in 4.73s
tests/standalone_jamps.rs: test result: ok. 95 passed; 0 failed; 1 ignored; finished in 24.88s
tests/gluon_parke_taylor.rs: test result: ok. 2 passed; 0 failed; 0 ignored; finished in 1.38s
tests/spin_correlations.rs: test result: ok. 7 passed; 0 failed; 0 ignored; finished in 0.12s
test helas::eval::spin_correlation::tests::substituting_a_polarisation_vector_changes_nothing ... ok
test helas::eval::spin_correlation::tests::unsupported_legs_are_refused ... ok
test helas::eval::spin_correlation::tests::contracted_flows_are_the_amplitude_with_q_for_polarisation ... ok
```

`pixi run validate` was not run: no existing evaluation path changed and the container
has no reference bundle.

## For downstream sessions

- **S1.** The snippet above is the whole interface. Prepare one `SpinCorrelatedLeg` per
  gluon of the reduced Born. Call both evaluations with the same momenta and scratch: the
  second then adds only its contraction. Where K1's `correlation` is `None`, or `q` is
  zero, `B_ik(q)` is not needed.
- **S1.** The loss of precision from K1's large `q` is about `5e-16` times that
  component's size over the gluon's energy, relative to `B`; do not cut `q` off.

## Errors in the inputs

None that changed the work. The brief's sign of `A_f` is above.

## Found

Nothing to file.
