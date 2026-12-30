---
type: Session Report
title: "I1 report: the integrated dipole operators I, K and P"
description: "Poles and finite part of I, and K and P as distributions in x, checked by one-loop poles, sum rules and closure of the DIS and Drell–Yan coefficient functions; the conventions V1, X1 and X2 need."
status: draft
tags: [nlo, subtraction, insertion-operators, report, sprint-nlo-fixed-order]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-30}
sources:
  - {id: brief, resource: "I1.md", title: "I1 brief"}
  - {id: commit, resource: "https://github.com/nsmith-/vibegraph/tree/nlo/I1", title: "branch nlo/I1: 4d3c7ec feat(nlo): integrated dipole operators I, K and P"}
---
Worktree `/home/user/wt/nlo-I1`, branch `nlo/I1`, forked at `6e2bc96`. Files:
`vibegraph-lib/src/nlo/insertion/{mod,distribution,kernels,tests}.rs`, which
replace the stub `insertion.rs`; the module path is unchanged and nothing else
in the code changed. Equation names are the `\label`s of
`research/refs/papers/src_hep-ph_9605323/nlo.tex`.

## Public interface

`nlo::insertion`:

```rust
pub struct BornPoint<'a> {
    pub pairs: &'a ColoredLegPairs,            // C1's numbering
    pub momenta: &'a [LorentzVector<f64>],     // every leg, incoming first, physical
    pub born: f64,                             // B, colour- and helicity-summed
    pub correlated: &'a [f64],                 // B_ik, same
}
impl BornPoint<'_> {
    pub fn parton(&self, leg: usize) -> Option<Parton>;
    pub fn i_operator(&self, mu_r2: f64, n_f: u32) -> LaurentCoefficients;
    pub fn k_operator(&self, leg: usize, splitting: InitialSplitting, n_f: u32) -> PlusDistribution;
    pub fn p_operator(&self, leg: usize, splitting: InitialSplitting, mu_f2: f64, n_f: u32) -> PlusDistribution;
}
pub struct LaurentCoefficients { pub double_pole: f64, pub single_pole: f64, pub finite: f64 }
```

`nlo::insertion::distribution`:

```rust
impl PlusDistribution {                        // Copy; Add, AddAssign, Mul<f64>
    pub fn regular(&self, x: f64) -> f64;
    pub fn plus(&self, x: f64) -> f64;         // the function under [ ]_+
    pub fn delta(&self) -> f64;
    pub fn above(&self, x: f64) -> f64;        // regular + plus
    pub fn endpoint(&self, eta: f64) -> f64;   // delta − ∫₀^η plus
    pub fn convolve(&self, eta: f64, f: impl Fn(f64) -> f64) -> f64;   // quadrature
}
pub fn integrate(lo: f64, hi: f64, f: impl Fn(f64) -> f64) -> f64;     // tanh–sinh
```

`nlo::insertion::kernels`: `Parton` (`casimir`, `colors`, `gamma(n_f)`,
`k(n_f)`), `splitting_function`, `k_bar`, `k_tilde`, `final_state_recoil`,
`color_average_ratio`, `incoming`, `emitter`. Flavours are K1's
`InitialSplitting`, so S1's dipole and the operator that integrates it share a name:
`P^{gq}` is `GluonToQuark` (gluon beam, quark Born).

## Conventions, for V1

The three numbers of `i_operator` multiply

```text
(αs/2π) · (4π)^ε / Γ(1−ε)
```

in CDR with MS-bar `αs`. `μR` is **inside**: `(4πμR²/2p_i·p_k)^ε = (4π)^ε (1 + εL +
½ε²L²)`, `L = ln(μR²/2p_i·p_k)`. With summed `B` and `B_ik`:

```text
1/ε²:   −Σ_{i≠k} B_ik                                  = Σ_i C_i B
1/ε:    −Σ_{i≠k} B_ik [L_ik + γ_i/T_i²]
finite: −Σ_{i≠k} B_ik [½L_ik² + (γ_i/T_i²) L_ik + (γ_i + K_i)/T_i² − π²/3]
```

The result is summed over colour and helicity, like `eval_m2`. The provider must
return `2 Re⟨M₀|M₁⟩` summed the same way with the same factor. For a time-like
quark pair (`m21loop`; `e+ e- > q q̄` and `q q̄ > e+ e-`) and `L = ln(μR²/Q²)`,
the re-expanded virtual is, in units of `C_F B`,

```text
(−2,  −3 − 2L,  −8 + π² − 3L − L²)
```

The paper factors `(4πμ²/Q²)^ε` there, so its printed `(−2, −3, −8+π²)` is only
the `L = 0` case. The space-like constant is `−8`, without the `π²`.

`B` stands for the `d`-dimensional Born; its `O(ε)` terms are dropped here and
must be dropped in the virtual too.

## Conventions, for X1 and X2

`k_operator` and `p_operator` return distributions in units of `αs/2π`, MS-bar
(`K_{F.S.} = 0`).

**The integral.**

```text
∫_η¹ dx D F = ∫_η¹ dx { above(x) F(x) − plus(x) F(1) } + endpoint(η) F(1)
```

`F` is everything that multiplies `D`. The caller supplies `F` at `x` and at 1.
Two layouts, both in the rustdoc and shown to agree by
`both_layouts_of_the_convolution_agree`:

1. *Fixed Born point*, `ξ = x η_a`: `F(x) = f_a(ξ/x)/x`, `η = ξ`. One Born
   evaluation, one `D`, and no cut or threshold differs between the two terms.
   This is the one I recommend to X2.
2. *Fixed real beam*, `η = 0`: `F(x)` is the LO integrand at `x p_a`. The two
   terms have two Born points, and each takes `D` from **its own**: `above(x)`
   from the point at `x`, `plus(x)` and `endpoint` from the point at 1. If the `x`
   integral is cut at a threshold, `endpoint(threshold)` belongs with it.

`F(x)` contains the flux factor of the Born, `1/(4 x p_a·p_b)`, not the real
process's. The `x p_a` in the `P` logarithm (`pdefpp`) is the Born leg's own
momentum, so `BornPoint::momenta` are simply the Born's.

**The colour average is already inside.** The results of `k_operator` and
`p_operator` are normalised as a colour-summed squared amplitude of the **real**
incoming partons: they contain `n_c(a)/n_c(a')`, 8/3 for `GluonToQuark` and 3/8 for
`QuarkToGluon`. X2 divides by the colours of `a` and of the other beam, once, as for
`R`, and applies nothing else. The bare functions in `kernels` do **not**
contain it. S1's dipoles need the same number from `color_average_ratio`.

**Which calls to make.** For each Born and each incoming coloured leg: `a' = q` or
`q̄` takes `QuarkToQuark` with `f_q` and `GluonToQuark` with `f_g`; `a' = g` takes
`GluonToGluon` with `f_g` and `QuarkToGluon` with `Σ (f_q + f_q̄)` over the active
flavours. The other beam enters `K` by itself, and with a colourless other beam the
`K̃` term is absent.

**`delta()` is not the printed coefficient.** `[ln((1−x)/x)/(1−x)]_+` is stored as
`[ln(1−x)/(1−x)]_+` plus a regular `−ln x/(1−x)`, with `∫₀¹ −ln x/(1−x) = π²/6`
moved into `delta`. That keeps `∫₀^η plus` elementary: the printed form would
need a dilogarithm in the boundary term.

## Deviations

- `insertion.rs` became a directory (the brief allowed it).
- `K` and `P` are assembled at a Born point into one distribution, not returned as
  separate kernels plus colour coefficients. The kernels are public as well.
- Beyond the brief: the Drell–Yan closure, the `d`-dimensional derivation of
  `K̄ + K̃`, the moments that give `γ_i` and `K_i`, and the collinear limit that
  measures the colour-average ratio on compiled amplitudes.

## Tests and what each cannot see

16, hermetic, 0.4 s at `opt-level = 0`; real Born points throughout.

| Test | Oracle | Blind to |
|---|---|---|
| `plus_parts_have_harmonic_moments` | `−H_n`, `(H_n² + H_n^{(2)})/2` | the boundary term |
| `the_lower_limit_leaves_a_boundary_term` | same integral from 0 and from `η` | the kernels |
| `both_layouts_of_the_convolution_agree` | the two recipes above, toy density and Born | the kernels |
| `splitting_functions_conserve_…` | quark number, momentum of `q` and `g` | normalisation; `K` |
| `constants_are_moments_…` | the paper's `ε` identity after `kcapp`, by quadrature, and the printed values | the printed splitting functions being wrong |
| `kernels_match_the_printed_forms` | `kbarqg`…`kbargg`, `wkdef`, as moments | a misprint |
| `kernels_follow_from_the_integrated_dipole` | `calvt`, `calvexp`, combined as `vabpab` and `wtcalv` | a shift between `K̄` and `K̃`; `γ`, `K` themselves |
| `poles_are_those_of_a_one_loop_amplitude` | `1lep` written out by hand, the brief's five processes | every finite part |
| `the_renormalisation_scale_exponentiates` | `e^{εt}`, exact in `t` | scale-independent constants |
| `two_quark_legs_…`, `a_quark_pair_and_a_gluon_…` | `I2ee`, `I2dis`, `ertinsop` | `K_g`, an input of the second |
| `deep_inelastic_coefficient_functions_close` | `hs2q`, `hs2g`, `f2qnlo`, `f2gnlo`, Adler sum rule | `K̃`; gluon Borns; `γ_i` from the wrong quark |
| `drell_yan_coefficient_functions_close` | the inclusive `q q̄` and `q g` functions of O1's sources | a constant moved between `I` and `K`; gluon Borns |
| `the_factorisation_scale_undoes_the_evolution` | `d⟨P⟩/d ln μF² = −P B` on a toy density | the logarithms' arguments |
| `correlated_terms_name_the_right_legs` | `kdefhad`, `pdefpp` spelled out for `u g > u g` | a misprint |
| `collinear_limits_need_the_colour_average_ratio` | `cafac` on compiled real and Born amplitudes, ratios 1, 8/3, 3/8 | finite terms |

**How far Appendix D got.** All of it that involves the operators:

- `e+e- → 2 jets`: `I2ee`.
- `e+e- → 3 jets`: `ertinsop`. The one-loop function `F` is not needed.
- DIS `1+1 jets`: complete. The operators alone give `hs2q` and `hs2g`. Adding the
  one-loop `−8` and the `z₁` integral of the printed `R − ΣD` gives `f2qnlo` and
  `f2gnlo`. The zeroth moment vanishes (Adler), which uses no printed `δ(1−x)`
  coefficient except the virtual's.

The known gap, finite constants common to `I` and `K`, is therefore closed for
**quark** Borns: DIS closes with `−8` and one `K`, Drell–Yan with `−8 + π²`, two `K`
and `K̃`. For **gluon** Borns the constants of `K_g`, `K̄^{gg}` and `K̃^{gg}` are
derived from the paper's `d`-dimensional splitting functions, not closed against
physics; see Found.

## Mutations

Each applied alone to `4d3c7ec`, `cargo test -p vibegraph-lib --lib nlo::insertion`
run at `opt-level = 0`, reverted. Unmutated: 16 of 16 pass. Names are shortened.

| Change | Failed |
|---|---|
| plus coefficients exchanged | `harmonic_moments` and 8 others |
| boundary term dropped | `lower_limit`, `both_layouts` |
| its `½ ln²` → `ln²` | `lower_limit`, `both_layouts` |
| `F(1)` subtracted from the regular part too | `lower_limit`, `both_layouts`, `conserve`, `printed_forms`, `deep_inelastic`, `drell_yan`, `right_legs` |
| `γ_g`: `2/3 T_R n_f` → `1/3` | `conserve`, `constants`, `poles`, `quark_pair_and_a_gluon`, `printed_forms`, `right_legs` |
| `K_g`: `10/9` → `8/9` | `constants`, `quark_pair_and_a_gluon`, `printed_forms`, `right_legs` |
| `K_q`: `7/2` → `4` | `constants`, both `I` constants, `deep_inelastic`, `printed_forms`, `right_legs` (**not** `drell_yan`: `K_q` cancels between `I` and `K`) |
| `P̂′` of `g → q` dropped | `integrated_dipole`, `printed_forms`, `deep_inelastic`, `drell_yan`, `right_legs` |
| `π²/3` of the `ln x` regrouping dropped | the same five |
| sign of `K̃`'s `δ(1−x)` | `integrated_dipole`, `printed_forms`, `drell_yan`, `right_legs` |
| `[1/(1−x)]_+ + δ` without its `δ` | `deep_inelastic` only |
| colour-average ratio inverted | `collinear_limits`, `deep_inelastic`, `drell_yan`, `right_legs` |
| ratio left out of `K` | `deep_inelastic`, `drell_yan`, `right_legs` |
| `I`: `γ` taken from another leg, still over `T_i²` | `quark_pair_and_a_gluon` only |
| `I`: `½L²` → `L²` | `renormalisation_scale`, `quark_pair_and_a_gluon` |
| `I`: `π²/3` → `π²/6` | `two_quark_legs`, `quark_pair_and_a_gluon`, `deep_inelastic`, `drell_yan` |
| `I`: incoming legs not emitters | `poles`, `two_quark_legs`, `deep_inelastic`, `drell_yan` |
| `K`: other beam included in the `γ_i` sum | `drell_yan`, `right_legs` |
| `K`: `γ` of the incoming leg instead of `γ_i` | `right_legs` only |
| `K`: sign of the `K̃` term | `drell_yan`, `right_legs` |
| `K`: `K̃` term without `1/T²` | `drell_yan`, `right_legs` |
| `P`: `2p·p` → `p·p` in the logarithm | `deep_inelastic`, `drell_yan`, `right_legs` |
| `P`: other beam left out | `factorisation_scale`, `drell_yan`, `right_legs` |

The exchanged `γ` passes every pole test, those on mixed quark and gluon legs
included: the single pole has only `Σ_i γ_i`, which a permutation does not change.
Only the logarithms of the finite part see it, so `ertinsop` is the one oracle for
it.

## Ambiguities in the paper, and how they were settled

No misprint was found in a formula used here.

- **`Σ_i` in `kdefhad`** runs over the outgoing partons only, while `Iapp` and
  `pinapp` run over all. The text implies it and Drell–Yan decides it: including
  the other beam fails there.
- **`T_b·T_a' / T²_a'` with `a ≠ a'`**: the charge is that of `a'`, the Born's
  leg. `b` keeps its own.
- **`P^{ab}` index order**: `a` is the beam's parton, `b` the Born's.
- **`x p_a` in `pdefpp`** is the Born momentum, so the logarithm at `x = 1` and at
  `x` differ in layout 2. `hs2q` confirms it (`ln(xμF²/zQ²)`).
- **`iee` against the brief**: the brief gives the `1/ε` coefficient as
  "`Σ γ_i B` plus the `ln(μ²/s_ik) B_ik` terms". The sign for `I` is
  `Σ γ_i B − Σ_{i≠k} ln(μ²/2p_i·p_k) B_ik`, with ordered pairs.
- The brief's "`μF` derivative equals `−(αs/2π) P ⊗ f`" holds up to the
  colour-average ratio for the off-diagonal terms.

## Gate results

At the workspace profile, code of `4d3c7ec`, with `CARGO_INCREMENTAL=0
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`.

```text
$ cargo fmt --all --check
(no output) rc=0

$ cargo clippy --workspace --all-targets -- -D warnings
    Finished `dev` profile [optimized] target(s) in 1m 49s
rc=0

$ cargo test -p vibegraph-lib --lib nlo::
test nlo::insertion::tests::constants_are_moments_of_the_splitting_functions ... ok
test nlo::insertion::tests::a_quark_pair_and_a_gluon_give_the_printed_operator ... ok
test nlo::insertion::tests::both_layouts_of_the_convolution_agree ... ok
test nlo::insertion::tests::correlated_terms_name_the_right_legs ... ok
test nlo::insertion::tests::kernels_follow_from_the_integrated_dipole ... ok
test nlo::insertion::tests::kernels_match_the_printed_forms ... ok
test nlo::insertion::tests::plus_parts_have_harmonic_moments ... ok
test nlo::insertion::tests::collinear_limits_need_the_colour_average_ratio ... ok
test nlo::insertion::tests::splitting_functions_conserve_quark_number_and_momentum ... ok
test nlo::insertion::tests::poles_are_those_of_a_one_loop_amplitude ... ok
test nlo::insertion::tests::the_lower_limit_leaves_a_boundary_term ... ok
test nlo::insertion::tests::the_renormalisation_scale_exponentiates ... ok
test nlo::insertion::tests::two_quark_legs_give_the_printed_operator ... ok
test nlo::insertion::tests::the_factorisation_scale_undoes_the_evolution ... ok
test nlo::insertion::tests::drell_yan_coefficient_functions_close ... ok
test nlo::insertion::tests::deep_inelastic_coefficient_functions_close ... ok
(and K1's 17 in nlo::dipole)
test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 1730 filtered out; finished in 0.23s
rc=0

$ cargo test --workspace --no-fail-fast
test result: ok. 1746 passed; 0 failed; 17 ignored; 0 measured; 0 filtered out; finished in 50.79s   (vibegraph-lib unit tests)
(83 "test result" lines: 2667 passed, 0 failed, 30 ignored, summed from the log)
rc=0
```

The MadGraph net was not run: no amplitude or evaluator code changed.

## Found

- **No closure test for a gluon Born.** `K_g`, `K̄^{gg}`, `K̃^{gg}` and the
  `q → g` kernels have transcription and derivation tests only, and the oracle rows
  8 and 9 have quark Borns only. This sprint's supported class does not use them.
  The NLO coefficient function of `g g > h` in the heavy-top limit (its moments are
  in hep-ph/0501178, the source O1 already reads) would close them as Drell–Yan
  does here; it needs an effective `g g h` vertex, or a synthetic two-gluon Born
  with `B_01 = −C_A B`.
