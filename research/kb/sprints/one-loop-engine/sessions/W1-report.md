---
type: Session Report
title: "W1 report: the engine as the virtual of the NLO integrand"
description: "OneLoopProvider reproduces the analytic virtual to 1e-15 at 9376 visited points and both cross sections; loop_sm's Born is the interned SM's bit for bit; pole assertion; cost; a CLI design."
status: draft
tags: [nlo, one-loop, virtual, validation, report, sprint-one-loop-engine]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: code, resource: "https://github.com/nsmith-/vibegraph/commit/ccf8e44b677147734a547ec128321d8e892e8968", title: "test(nlo): the one-loop engine as the virtual of the NLO integrand"}
  - {id: code2, resource: "https://github.com/nsmith-/vibegraph/commit/77101a38965a6271945f486341306e1c7d43e335", title: "test(nlo): the engine's own Born beside the integrand's"}
  - {id: merge, resource: "https://github.com/nsmith-/vibegraph/commit/13bb0cea3bda9b0ac13afee54f73ba18f934ea48", title: "Merge the sprint branch into W1"}
---
Branch `claude/one-loop-W1`, forked at `da3c531`, with the sprint branch merged in at
`deea508` (F1's numerator and the hygiene of `nlo`). Brief: [W1](W1.md). Every number below is
from the merged tree, except where it says otherwise.

**Result.** The engine works as the `VirtualProvider` of the NLO integrand with no change to
the wiring. On the points the integrations visit it gives the analytic virtual to 2.0e-15 at
worst, and none of the 9376 compared points failed or was flagged. The cross sections of
`e+ e- > j j` and of `p p > e+ e-` in the Z window do not move. The whole integrand runs on
`loop_sm`'s tree model, whose Born amplitudes are bit-identical to the interned SM's. The
engine takes 0.12 ms a point and is 75 to 90% of a run of these processes.

**What this does not show.** Both processes have one loop diagram topology, a vertex
correction on a massless quark line. The agreement tests the wiring and that one amplitude,
not boxes, pentagons or gluon self-interactions.

# Interface

```rust
trait VirtualAmplitude {
    fn rounding_bound(&self, momenta: &[LorentzVector<f64>], born: f64, mu_r2: f64) -> f64 { 0.0 }
}
```

New and defaulted, so no other provider changes. It bounds the rounding error of every
coefficient of `interference`; it is infinite where `interference` returns `NaN`, and zero for
a closed form. `RenormalisedAmplitude` implements it from the error it already computes. That
is the only change under `oneloop/`.

# 1. Point by point

A provider that answers with the analytic value and records the engine's at every fifth call,
so the points are the sampler's own. Deviation: the largest difference of the three
coefficients over the largest analytic coefficient.

| Run | Virtual points | Compared | Median | 90% | 99% | 99.9% | Worst | Failed | Flagged |
|---|---|---|---|---|---|---|---|---|---|
| `e+ e- > j j`, 91.188 GeV | 14096 | 2820 | 4.8e-16 | 8.9e-16 | 1.3e-15 | 1.6e-15 | 1.6e-15 | 0 | 0 |
| `e+ e- > j j`, 500 GeV, μR 91.188 | 14191 | 2839 | 5.0e-16 | 8.5e-16 | 1.2e-15 | 1.4e-15 | 1.7e-15 | 0 | 0 |
| `p p > e+ e-`, 60–120 GeV | 18582 | 3717 | 5.0e-16 | 9.5e-16 | 1.5e-15 | 1.7e-15 | 2.0e-15 | 0 | 0 |

- Four flavours in each run, at least 690 points each. "Flagged" is a bound of the engine
  above 1e-10 of the largest coefficient; the worst bound was 2.3e-12.
- Budgets: 40000 × 3 (`e+ e-`) and 100000 × 3 (`p p`), seed 1. Which points are the fifth
  ones depends on the threads, so the last digit of these numbers varies between runs.
- The engine's own Born agrees with the integrand's to 6.7e-16 in all three runs. Before the merge the worst
  deviations of `V` were 1.7e-15, 1.8e-15 and 2.4e-15, so F1 did not change the accuracy.

`V` over the Born depends on `s` alone here, so this comparison cannot see the order of the
momenta: a mutation that exchanged the beams inside the provider survived the first version of
the test. The Born comparison was added for that, and catches the exchange at the call.

# 2. Cross sections

`e+ e- > j j`, 2000 × 5 (10240 virtual points a run), in pb. Three runs a row: interned SM
with the form factor, `loop_sm` with the form factor, `loop_sm` with the engine. **All three
print the same nine digits**, so each row stands for the three.

| √s, seed | LO | V+I | R−ΣD | NLO |
|---|---|---|---|---|
| 91.188, 1 | 3.31120515e4 ± 1.2e2 | 1.65364186e3 ± 5.5 | −4.04506072e2 ± 9.3 | 3.43611872e4 ± 1.2e2 |
| 91.188, 2 | 3.30278128e4 ± 1.1e2 | 1.65001465e3 ± 5.4 | −4.05549774e2 ± 9.6 | 3.42722777e4 ± 1.1e2 |
| 500, 1 | 2.17365556 ± 8.2e-3 | 1.08661402e-1 ± 4.1e-4 | −2.77922235e-2 ± 1.0e-3 | 2.25452474 ± 8.2e-3 |
| 500, 2 | 2.17953961 ± 7.9e-3 | 1.08226071e-1 ± 4.3e-4 | −2.75243567e-2 ± 1.0e-3 | 2.26024133 ± 8.0e-3 |

The test asserts a shift below 1e-6 of the statistical error in every part.

`p p > e+ e-`, row `m60_120_mu_mz`, 40000 × 6, seeds 1–5, unweighted mean, in pb:

| Part | Engine on `loop_sm` | Analytic on the interned SM | Closed form | Pull |
|---|---|---|---|---|
| LO | 1455.368 ± 1.142 | the same | 1455.609 | −0.21 |
| q q̄ coefficient | 473.908 ± 0.732 | the same | 473.781 | +0.17 |
| q g coefficient | −276.036 ± 1.228 | the same | −277.345 | +1.07 |
| NLO | 1653.240 ± 1.971 | the same | 1652.045 | +0.61 (χ²/dof 1.17) |

"The same" is in every printed digit. The largest shift of a part at one seed is 1.4e-13 of
its error (V+I), and zero for the parts without a virtual. The pull against the closed form is
the weak statement (0.12%); the shift at equal points is the strong one.

# 3. The model question

**Parameters.** The two default restrictions have the same card entries by block, name and
value, but for `MU_R` (`LOOP 1`), which only `loop_sm` has and `LoopInputs` overrides. The 71
derived parameters both define are equal exactly. Only the interned SM has `vev` (`loop_sm`
calls it `v`); only `loop_sm` has `CKMij`, `Axial*`, `Vector*`, `CA`, `CF`, `TF`, `Ncol`,
`lhv` and `MU_R`.

**Born.** Fourteen processes, up to `e+ e- > ve ve~ u u~ g` (43 diagrams): same subprocesses
in the same order, same numbers of diagrams, and worst difference **0.0**. That is per
helicity as complex numbers for one colour flow, and per flow squared plus `|M|²` for several.

**Differences that are only labels.** The gluon is `G` in `loop_sm` and `g` in the interned
model, so compare by PDG code. The unrestricted files differ in the charm mass (1.27 against
1.42), which both default restrictions set to zero.

**The whole integrand runs on `loop_sm`**: Born, real emission, dipoles, collinear terms. The
shift from changing the model alone is zero in items 2 and 3.

**The CLI already does this with the analytic virtual.** `import model loop_sm` with
`--ufo-dir research/refs/mg5amcnlo/models`, `e+ e- > j j [QCD]`, 91.188 GeV, 40000 × 4, seed 1,
prints what `sm` prints (σ_NLO 34.218 ± 0.038 nb, K 1.03731 ± 0.00037). Only the model digest
differs. `p p > e+ e- [QCD]` passes `--check` on it; it was not integrated through the CLI.

## A design for the CLI (not implemented)

An option on `integrate`, `--virtual analytic|loops`, default `analytic`.

1. The user writes `import model loop_sm` and gives the directory with `--ufo-dir`. Nothing is
   bundled and nothing is chosen for them: `sm` stays the interned model.
2. `read_input` loads the tree model as today. For `loops` it then calls
   `LoopModel::over(loaded.model.clone(), <search path>/<name>)`. It has to be that same `Arc`,
   because the provider refuses any other load.
3. `integrate/nlo.rs` names `&QuarkLineProvider` in one place. A `&dyn VirtualProvider` in
   `NloInputs` replaces it.
4. `nlo.json` records which provider ran.
5. Refused by name: `sm` (no counterterms), a directory without `CT_vertices.py`
   (`LoopModelError::NoLoopContent` exists), and a diagram artifact as input, which embeds a
   tree model and no path to counterterms.

It depends on:

- **the directory name.** `load_model` decides between `<name>-<variant>` as a directory and as
  a restriction. That choice has to be shared, not repeated.
- **missing values.** A `NaN` reaches the sum and the CLI then refuses the result as
  non-finite. That is honest but useless to the user; it needs a count of such points.
- **a decision on massless `b`.** A restriction with five light flavours keeps the axial
  anomaly P1 describes, undetected. Refuse it until something detects it.

For the class the analytic provider covers the option gives the same numbers, slower. It pays
only with processes outside the class, which the CLI's jet definition does not admit yet.

# 4. The debug assertion

**At item 1's points it never fires**: 0 of 9376, the worst residual of the poles being
1.4e-15 against its 1e-10. It also held at the 41000 (`e+ e-`) and 76200 (`p p`) engine
virtuals of item 2, as debug builds run it.

Beyond the class it does. `e+ e- > u u~ g` at 500 GeV, 8 points a row; `y` is the gluon's
invariant with the quark over `s`, in the soft rows with both quarks:

| Kinematics | Old assertion fires | Worst residual | Worst bound | No value |
|---|---|---|---|---|
| 300 generic points | 0 | 3.0e-11 | 5.9e-5 (median 3.3e-10) | 0 |
| collinear, y = 5e-2 to 5e-4 | 0 | 4.0e-12 | 2.8e-6 | 0 |
| collinear, y = 5e-5 | 8 of 8 | 6.3e-10 | 3.0e-4 | 0 |
| collinear, y = 5e-6 to 5e-10 | 8 of 8 | | | 8 of 8 |
| soft, y = 5e-2 to 5e-6 | 0 | 5.0e-11 | 1.2e-10 | 0 |
| soft, y = 5e-7 | 6 of 8 | 5.4e-10 | 1.2e-9 | 0 |
| soft, y = 5e-8 to 5e-10 | 8 of 8 | 3.2e-7 | 1.1e-6 | 0 |

**What it is now.** The poles must cancel to 1e-10 as before, or to the provider's own
`rounding_bound`. A `NaN` passes only if the provider announced it with an infinite bound. The
bound is asked for only where 1e-10 fails, because it costs a second virtual. The analytic
provider has a bound of zero, so its check is unchanged. The new rule stops at none of the
points above. In the soft rows the residual reaches 8% of the bound (14% before the merge), so the bound is not
idle there.

**What is still missing** is a release-build answer: `one_loop` returns `NaN` and nothing
counts it. An integration beyond the class needs a rule for such points.

# 5. Cost

| Process | Per virtual point | Run with the form factor | Run with the engine | Share |
|---|---|---|---|---|
| `e+ e- > j j` | 0.11–0.12 ms | 0.04–0.05 s | 0.40–0.42 s | 88–89% |
| `p p > e+ e-` | 0.12 ms | 0.2 s | 0.7–0.8 s | ~75% |

Time per point is per thread; the runs use four threads on four cores, the dev profile
(`opt-level = 2`). Before F1 a point took 6.2 to 7.5 ms and the engine was 99% of a run, so F1
is a factor of about 50 here. The shares are of runs whose other parts are cheap; the release
profile was not measured.

# Oracles

| Test | Compares with | Cannot see |
|---|---|---|
| `the_engine_gives_the_analytic_virtual_at_the_points_of_the_two_jet_rate`, `…_in_the_z_window` | the closed form factor, and the integrand's Born | any other loop; an argument the integrand gives both providers wrongly, but for what the poles of V+I show |
| `the_two_jet_rate_depends_on_neither_the_provider_nor_the_model` | the same run with the closed form, on either model | an error common to the three runs |
| `the_z_window_agrees_with_the_engine` | the same, and the closed-form cross section | the same at the strong level; 0.12% at the other |
| `loop_sm_has_the_parameters_of_the_interned_model` | the interned SM | names only one model has (printed); other restrictions |
| `the_born_amplitudes_are_those_of_the_interned_model` | the interned SM | vertices of none of the 14 processes; relative phases of flows; an error common to both models |
| `the_poles_cancel_to_the_accuracy_the_provider_states` | a made-up provider of known error | whether a real provider's bound is right |
| `the_engine_states_the_accuracy_of_its_poles` | the insertion operator's poles | the finite part, which has no second value there |

# Mutations

Each alone, then reverted.

| Mutation | Caught by |
|---|---|
| Engine's finite part times 1 + 1e-9 | the `e+ e-` point-by-point test |
| Integrand gives `V` the momenta with the beams exchanged | the same, by the Born |
| Integrand gives `V` twice the Born | the same; the two-jet rate; the accuracy test |
| Integrand asks for `V` at 2μR² | those three, and eight hermetic integrand tests |
| Engine states no bound | the accuracy test |
| Engine does not announce a missing value | the accuracy test |
| Assertion always true; ignoring the bound; stopping at an announced missing value; accepting any `NaN` | the made-up provider's test, each |
| `loop_sm`'s `MZ` 91.2 | the parameters; the Born; the two-jet rate |
| `loop_sm`'s photon coupling to down quarks with the other sign | the Born; the point-by-point test; the two-jet rate |
| **Beams exchanged inside the engine's `interference`** | **nothing here**: `V` over the Born does not depend on it |

The "accuracy test" is `the_engine_states_the_accuracy_of_its_poles`. The mutations ran against `nlo_loop_provider` and, for `process.rs`, `nlo::integrand`. The
`p p` tests were not mutated. After the merge five were repeated, with the same result: no
bound, no announcement, assertion always true, beams exchanged at the call, and 1 + 1e-9.

# Gate

On the merge commit `13bb0ce`, which contains the sprint tip `deea508`; `CARGO_INCREMENTAL=0`,
no debug info, 07:41 to 07:59 UTC. The tip moved to `82e96ce` meanwhile, by two notes only.

| Command | Result |
|---|---|
| `cargo fmt --all --check` | rc 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | rc 0 |
| `cargo clippy -p vibegraph-lib --all-targets --features extended-validation -- -D warnings` | rc 0 |
| `cargo test --workspace --no-fail-fast` (submodule present) | rc 0: 89 result lines, 2899 passed, 0 failed, 39 ignored |
| `cargo test -p vibegraph-lib --features extended-validation --test nlo_loop_provider --test validate_nlo_drell_yan` | rc 0: 4 passed in 3 s; 6 passed, 1 ignored in 93 s |
| `cargo test -p vibegraph-lib --features extended-validation --lib nlo::integrand` | rc 0: 30 passed, 3 ignored |
| `python3 scripts/kb.py lint` | 0 errors |

Not run: `pixi run validate` and the other feature-gated comparisons with MadGraph (no
amplitude, colour, coupling or enumeration code changed). `pixi` is not installed here.

# Deviations

- The `e+ e-` tests are not in plain `cargo test`, as the brief's "hermetic" suggests: they
  read `loop_sm` from the submodule, which `ci.yml` keeps out of that job. They are behind
  `extended-validation`, registered in `validation/manifest.toml` as `nlo-loop-provider`.
- `VirtualAmplitude` gained a method (defaulted), because the assertion needs the accuracy.
- The two tests that need the insertion operator are in `nlo/integrand/loop_accuracy_tests.rs`,
  because the bound integrand is crate-private since the merge. The other tests take the
  operator's poles from the analytic virtual, whose poles are minus them.
- The study of item 4 goes beyond item 1's points, where there was nothing to measure.

# For downstream sessions

- `tests/common/loop_provider.rs` has the recording provider, usable for any process the
  analytic provider covers. Its points are the sampler's own.
- The banked tests compare at 1e-11 where 1e-15 was measured, so a loss of accuracy up to
  that passes. The printed distribution shows it.
- Any session that runs the integrand beyond the class has to decide first what a point
  without a value contributes.

# Errors in the brief

None in the physics. The tier of the `e+ e-` test is under Deviations.

# Found

1. **The sprint branch would fail the hermetic CI job.** 62 library tests of earlier sessions
   read the submodule without a feature gate, and `cargo test --locked --workspace` runs in a
   checkout without it. With the directory emptied, `oneloop:: ufo::loop_model nlo::` on the
   merged tree gives 165 passed, 62 failed (12 colour, 13 counterterm, 18 amplitude, 1 diagrams, 18 loop model).
   This session did not change them.
2. **The engine's bound is about 1e6 times too large in collinear limits** (the residual of the
   poles is 1e-6 of it), while in the soft limit it reaches 2% to 8% of it from y = 5e-4 down. The provider's
   cut therefore gives no value below y ≈ 5e-6, where the poles suggest that most digits are
   still there. The poles are no proof for the finite part.
3. **Nothing counts points without a value** in the integrand; one `NaN` spoils the sum.
4. **A quark line cannot test the order of the momenta** through `V` over the Born, which
   depends on `s` alone. Use the Born, or a process with a box.
