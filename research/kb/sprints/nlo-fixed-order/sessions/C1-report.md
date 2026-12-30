---
type: Session Report
title: "C1 report: colour-correlated Born"
description: "Exact ⟨f|T_i·T_k|f'⟩ matrices built on request and a BoundAmplitude entry point for B_ik, checked by conservation, closed forms and explicit SU(3) matrices."
status: draft
tags: [nlo, subtraction, colour, evaluator, sprint-nlo-fixed-order]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-30}
sources:
  - {id: brief, resource: "C1.md", title: "C1 brief"}
  - {id: design, resource: "../../../pipeline/nlo-subtraction-design.md", title: "Fixed-order NLO QCD by Catani–Seymour dipole subtraction"}
  - {id: commits, resource: "https://github.com/nsmith-/vibegraph/tree/nlo/C1", title: "branch nlo/C1: 2036208, 6b57549"}
---
## What was implemented

`vibegraph-lib/src/helas/color/correlate.rs` (new) builds the matrices;
`AmplitudeEvaluator::color_correlations` and
`BoundAmplitude::eval_color_correlated_m2` expose them. Public signatures:

```rust
// helas::eval
impl AmplitudeEvaluator {
    pub fn color_correlations(&self) -> Result<ColorCorrelations, ColorCorrelationError>;
}
impl<F: Real> BoundAmplitude<'_, F> {
    /// Returns B (= eval_m2, to the bit) and overwrites `out` with one B_ik per pair.
    pub fn eval_color_correlated_m2(
        &self,
        correlations: &BoundColorCorrelations<F>,
        momenta: &[LorentzVector<F>],
        scratch: &mut ScratchSpace<F>,
        out: &mut [F],
    ) -> F;
}

// helas::color
impl ColorCorrelations {
    pub fn pairs(&self) -> &ColoredLegPairs;
    pub fn n_flows(&self) -> usize;
    pub fn matrix(&self, pair: usize) -> &[Ratio<i64>];        // row-major over flows
    pub fn bind<F: Real + FromPrimitive>(&self) -> BoundColorCorrelations<F>;
}
impl<F: Real> BoundColorCorrelations<F> {
    pub fn pairs(&self) -> &ColoredLegPairs;
    pub fn n_flows(&self) -> usize;
    pub(crate) fn accumulate(&self, jamp: impl Fn(usize) -> C<F>, out: &mut [F]);
}
impl ColoredLegPairs {
    pub fn legs(&self) -> &[usize];                             // coloured legs, ascending
    pub fn len(&self) -> usize;                                 // n(n−1)/2
    pub fn is_empty(&self) -> bool;
    pub fn iter(&self) -> impl Iterator<Item = (usize, usize)>; // (i, k), i < k
    pub fn index(&self, i: usize, k: usize) -> Option<usize>;   // either order
    pub fn casimir(&self, leg: usize) -> Option<Ratio<i64>>;
}
pub enum ColorCorrelationError {
    SquaredOrderSplit(String), PrunedHelicities,
    UnsupportedLeg { leg, rep }, UnsupportedStructure { flow, kind },
    MisplacedIndex { flow, leg, rep },
}
```

Use:

```rust
let correlations = evaluator.color_correlations()?.bind::<f64>();   // once per subprocess
let mut out = vec![0.0; correlations.pairs().len()];
let b = bound.eval_color_correlated_m2(&correlations, &momenta, &mut scratch, &mut out);
let b_ik = out[correlations.pairs().index(i, k).unwrap()];
```

- **Legs and pairs.** Legs are 0-based process positions, incoming first,
  colourless legs included in the count. Pairs are the unordered pairs of distinct
  coloured legs, lexicographic with `i < k`. `index` is `None` for `i == k` and for
  a colourless leg.
- **Normalisation.** Colour- and helicity-summed, not averaged, as `eval_m2`:
  `Σ_{k≠i} B_ik = −C_i B`. The paper's `ccamp` has a `1/n_c` per initial-state
  parton; it is not here, as the design says.
- **Frame.** Any frame. The evaluator must be unpruned.
- **Refusals.** At build, typed: a squared-order split (`SquaredOrderSplit`), a
  pruned evaluator (`PrunedHelicities`), a sextet leg (`UnsupportedLeg`), a flow
  with an `ε` or sextet tensor (`UnsupportedStructure`). `MisplacedIndex` is a
  basis key inconsistent with the leg's representation. Through the evaluator the
  last three cannot be reached today, because `compile` already refuses such flows;
  they are tested on the builder. At evaluation, a wrong-length `out`, matrices of
  a subprocess with other leg colours or flow count, and an evaluator pruned after
  the build are panics. A wrong momentum count gives zeros, as `eval_m2` does.

**How.** `T_l|f⟩` is formed for each leg and flow with the existing algebra, the
emitted gluon standing as external index `n_ext + 1`; then
`⟨f|T_i·T_k|f'⟩ = ⟨T_i f|T_k f'⟩` by Hermiticity, contracted by the existing
`cf_entry` and memoised per distinct pair of keys. The generator is chosen from the
leg's particle representation and its direction, and must meet the index the key
carries, so a wrong crossing is an error and not a wrong number.

**The signs, derived and tested.** With `T(A, i, j)` a basis key:

| leg | generator | on the key |
|---|---|---|
| outgoing quark, incoming antiquark (`3` slot, `i`) | `t^c_{ba}` | `+T([c, A], i, j)` |
| outgoing antiquark, incoming quark (`3̄` slot, `j`) | `−t^c_{ab}` | `−T([A, c], i, j)` |
| gluon `b`, either way | `i f_{bca}` | `…b,c… − …c,b…` |

The audit's suggestion was right; the index order of `f` is the part it left open.

**LO is untouched.** `compile` does no new colour work. The evaluator keeps the
basis keys it used to drop (moved, not cloned). `cf_entry` and `NC` became
`pub(super)`. No existing evaluation path changed.

## Cost

Best of repeated runs, workspace dev profile (`opt-level = 2`), one thread, on the
shared 4-core container with load above 6, so read ratios and orders of magnitude.
"Correlated" gives `B` and all pairs. From a throwaway test, not committed.

```text
g g > g g          flows   6 pairs  6 hel  16 compile 1.1 ms build 7.353 ms  eval_m2 4.28 us  correlated 7.42 us
u u~ > g g         flows   2 pairs  6 hel  16 compile 0.4 ms build 0.225 ms  eval_m2 1.56 us  correlated 2.11 us
e+ e- > u u~ g g   flows   2 pairs  6 hel  64 compile 2.5 ms build 0.168 ms  eval_m2 12.56 us  correlated 14.84 us
u u~ > g g g       flows   6 pairs 10 hel  32 compile 2.8 ms build 4.120 ms  eval_m2 13.81 us  correlated 24.30 us
g g > g g g        flows  24 pairs 10 hel  32 compile 25.0 ms build 362.922 ms  eval_m2 162.34 us  correlated 415.87 us
```

The build is once per subprocess. Five gluons already cost 0.36 s, and the
contraction then exceeds the helicity pass. This sprint's Borns have at most four
coloured legs, where neither matters.

## Deviations

- The design's module table says the matrices are built "at compile time beside the
  colour-factor matrix"; the brief says on request. The brief is followed.
- The brief suggests inserting both generators into `⟨f|…|f'⟩` and simplifying. One
  generator is applied per side instead, as above: the same number, with the
  generator action inspectable at the linear level.

## Tests

Unit, `helas/color/correlate_tests.rs`, over 17 subprocesses with two to five
coloured legs:

- the charges on `(t^{a3})_{12}` against a hand calculation;
- the crossing;
- `Σ_k T_k|f⟩ = 0` as a string identity, before squaring;
- `T_i·T_i = C_i CF` exactly;
- `Σ_{k≠i} = −C_i CF` and flow symmetry, exactly in rationals;
- **every matrix against explicit Gell-Mann matrices**, with the paper's own
  charge table;
- pair numbering; refusals.

Integration, `tests/color_correlations.rs`, at six points per process, half of them
boosted:

- conservation on 16 processes: all of the brief's, plus `g g > u u~`,
  `u u~ > u u~`, `e+ e- > u u~ d d~`, `u g > e+ e- u g` and two more; the worst
  residue is `1.7e-15 B`, against a tolerance of `1e-11`;
- closed forms for two and three legs (`colour1`, `colour2`);
- single gluon exchange between two quark lines: `1/6`, `−1/3`, `−7/6` in four
  crossings;
- `q q̄ g g` in four crossings, every pair as a function of `t` and `u`;
- `g g > g g`: `B_ik/B = −(3/2)(t²+u²)/(s²+t²+u²)`, `s` the pair's invariant;
- frame independence, with the returned `B` bit-equal to `eval_m2`;
- refusals.

**What conservation cannot see.** Six pairs, four row sums. Any error preserving
them, such as `B_12 ↔ B_13` with `B_34 ↔ B_24` at equal Casimirs, passes; so does
indexing the JAMPs by other flows than the matrices (measured below). The explicit
matrices close the first, the kinematic closed forms the second. **Not seen by
anything here:** an error in the JAMPs common to `B` and `B_ik`, which the existing
amplitude gates own; a common sign of all charges, which no `T_i·T_k` contains.

## Mutations

Each was made alone on the first commit, both suites run, then reverted. Prefix
`U:` unit, `I:` integration.

| change | failed |
|---|---|
| antiquark charge `−` → `+` | U: hand charges, sum to zero, conservation, explicit matrices. I: conservation, two/three legs, quark exchange, `q q̄ g g` |
| `f(b,c,a)` → `f(b,a,c)` | U: the same four. I: conservation, two/three legs, `q q̄ g g` |
| incoming leg not crossed | U: crossing, sum to zero, Casimir, conservation, explicit matrices. I: five, by the typed error |
| generator dropped at the `3` slot | U: hand charges, sum to zero, Casimir, conservation, explicit matrices. I: four |
| every overlap doubled | U: Casimir, conservation, explicit matrices. I: conservation and all four closed forms |
| pairs `01↔02`, `13↔23` stored exchanged | U: conservation, explicit matrices. I: conservation, quark exchange, `q q̄ g g`, `g g > g g` |
| basis keys in reversed flow order | U: none. I: **conservation passes**; quark exchange, `q q̄ g g`, `g g > g g` fail |
| beams forced to rest on `z` | I: frame independence, `q q̄ g g`, `g g > g g` (conservation passes) |
| pair-index row offset wrong | U: pair numbering, conservation. I: conservation |
| pruned evaluator accepted | I: refusals |

The exchanged-pairs change is caught by conservation only on processes whose legs
have unequal Casimirs.

## Gate results

```text
$ cargo fmt --all --check
rc 0
$ cargo clippy --workspace --all-targets -- -D warnings
    Finished `dev` profile [optimized] target(s) in 21.61s
rc 0
$ cargo test --workspace          # CARGO_INCREMENTAL=0, debug info off, opt-level 2
83 "test result" lines, all ok: 2634 passed; 0 failed; 30 ignored (summed)
rc 0
```

`color_cf`, `amplitude_oracle`, `standalone_jamps` and `gluon_parke_taylor` are
unmodified; those four, this session's integration file and its unit tests:

```text
tests/color_cf.rs: test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
tests/amplitude_oracle.rs: test result: ok. 51 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.60s
tests/standalone_jamps.rs: test result: ok. 95 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 15.29s
tests/gluon_parke_taylor.rs: test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.85s
tests/color_correlations.rs: test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.07s
test helas::color::correlate::tests::an_incoming_leg_has_the_charge_of_the_crossed_outgoing_one ... ok
test helas::color::correlate::tests::charges_on_a_quark_line_with_one_gluon ... ok
test helas::color::correlate::tests::matrices_conserve_colour_exactly ... ok
test helas::color::correlate::tests::pair_numbering ... ok
test helas::color::correlate::tests::sextet_legs_and_baryonic_flows_are_refused ... ok
test helas::color::correlate::tests::matrices_match_explicit_generators ... ok
test helas::color::correlate::tests::the_charges_of_every_flow_sum_to_zero ... ok
test helas::color::correlate::tests::the_charge_squared_is_the_casimir ... ok
```

`pixi run validate` was not run: no existing evaluation path changed and the
container has no reference bundle.

## For downstream sessions

- **C2.** Form `J_f = Σ_λ (q·ε_λ) J_f^λ` per combination of the other legs'
  helicities and pass `|f| J[f]` to `BoundColorCorrelations::accumulate`
  (`pub(crate)`), which adds one colour vector's contribution to every pair.
  `eval_hel_jamps` gives the per-helicity rows in `helicities()` order. The
  matrices are real and symmetric, so which side is conjugated is immaterial.
- **I1.** `pairs().casimir(leg)` tells quark from gluon legs exactly, and `B` comes
  back with the `B_ik`.
- **S1.** Build and bind the matrices once per reduced Born. Do not prune that
  evaluator. A `ScaleAwareAmplitude` works through its `amplitude()`; the matrices
  do not depend on `αs`. For one subprocess the `eval_m2` and correlated calls at
  the same point and scratch share one helicity pass.
- A polarised leg is accepted and, for a massive one, inherits `eval_m2`'s frame
  dependence. None is in this sprint's scope.
- There is no SIMD-lane binding of the matrices.

## Errors in the inputs

- Design, module table: "built at compile time" contradicts the brief (above).
- Design oracle row 3 lists only constant closed forms. They and conservation do
  not see a flow-order mismatch between matrices and JAMPs; a kinematic form such as
  the `q q̄ g g` one does.

## Found

- **Broken rustdoc links in `vibegraph-lib`.** `RUSTDOCFLAGS="-D warnings" cargo doc
  --no-deps -p vibegraph-lib` fails on links that predate this session, among them
  `graph::ChannelSet` (`coupling/cluster/configs.rs`) and `VegasGrid::warmup`,
  `with_combination`, `adapt` (`vegas.rs`). None is in the new code. Closing it:
  fix the links and add the command to CI.
