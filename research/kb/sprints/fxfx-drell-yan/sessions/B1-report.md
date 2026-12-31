---
type: Session Report
title: "B1 report: a Born draw for proton beams with partons in the final state"
description: "BornDraw covers the whole Born phase space inside the pair's mass window at 1.1 to 1.6 times the leading-order error per point; the spread below the cut scale grows as 1/pT, never cut off."
status: draft
tags: [nlo, fks, phase-space, multichannel, drell-yan, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: draw, resource: "https://github.com/nsmith-/vibegraph/commit/ab1b72f", title: "ab1b72f: the draw and its oracles"}
  - {id: frame, resource: "https://github.com/nsmith-/vibegraph/commit/ae99569", title: "ae99569: the frame pinned"}
---
For [the B1 brief](B1.md), under [the FKS design](../../../pipeline/nlo-fks-design.md),
decision 6. The code is `vibegraph-lib/src/nlo/born_draw.rs` with its tests in
`born_draw/tests.rs`.

## What the FKS integrand calls

```rust
// nlo::born_draw
BornDraw::new(set: &DiagramSet, legs: &Legs, evaluated: &EvaluatedModel,
              sqrt_s: f64, colourless_mass: [f64; 2], scale: f64)
    -> Result<BornDraw, BornDrawError>
draw.channel_count() -> usize
draw.ndim() -> usize                       // 3n − 2, the same in every channel
draw.roles(channel) -> Vec<CoordRole>
draw.shares() -> &[f64];  draw.set_shares(Vec<f64>)
draw.draw(channel, u: &[f64]) -> DrawnBorn { configuration, weight }
draw.density(&BornConfiguration) -> f64
draw.channel_densities(&BornConfiguration) -> Vec<f64>
BornConfiguration { x: [f64; 2], sqrt_shat: f64, momenta: Vec<Momentum> }
```

- `set` and `legs` are `CorrelatedBorn::diagrams()` and the Born's `Legs`.
- `weight = shares[channel]/density` is `dx̄₀ dx̄₁ dΦ_n / dⁿu` with
  `dΦ_n = (2π)⁴δ⁴ Π d³p/((2π)³2E)`. The powers of `2π` are **inside**; the flux
  `1/(2ŝ)`, averages, `f(x)` (not `x f(x)`) and GeV⁻² → pb are the caller's. The
  dipole integrand's `BornMap` differs in both respects (`dξ/ξ`, no `2π`).
- The channels' averages **add** to the integral. Integrate each channel on its own
  grid (`budget::integrate_channels`, as the test's `Sampled` does); for one draw
  over all channels, pick channel `c` with probability `q_c` and divide by `q_c`.
- `draw` reads the first `ndim()` uniforms of `u`, so radiation variables go after them.
- Momenta are in the partonic centre of mass, incoming first, leg 0 along `+z`
  carrying `x[0]`. An ordering of the beams is a Born of its own (design, decision 2).
- `weight` is zero outside the colourless mass window; test for it before evaluating.
- `channel_densities` is what a Kleiss–Pittau step on the shares needs.

## How it is built

Channels are the Born's own diagram channels (`channel_diagrams`, `DiagramChannel`),
merged where the maps are identical: 4 for one parton, 16 for two. They have the
soft-shaped split angle and symmetric pairs that leading order chose by measurement,
and no transfer bound. Every place a cut would enter is a shape:

| where | leading order | here |
|---|---|---|
| transfer to a beam | `t ≤ −pT²`, pole `10⁻³ pT²` | no bound, pole `max(1 GeV², 0.1·scale²)` |
| `τ` with partons | from the cuts' `ŝ_min` | from the pair's lowest mass; 10% of the points below the energy at which the partons reach `scale`, above it half `1/τ`, half `1/τ²` |
| `τ` without partons | log or Breit–Wigner | `TauMixture`, as in the dipole integrand |
| the pair's mass | floor | window: a support edge, zero density outside |

Two small changes outside the new file: `DiagramChannel::with_pole_floor` (new) and
`TauMixture::density` (now `pub(crate)`). Nothing existing calls the first.

## Measured

Relative error per point of a seed against `ProtonIntegrand` with trained shares, both
at 40k × 8, `pT > 20 GeV`, `|η| < 5`, `ΔR > 0.4`, `m > 50 GeV`, 13 TeV, toy densities:

| Born | ratio of errors | σ here / leading order (pb, five seeds each) | pull |
|---|---|---|---|
| `u u~ > e+ e- g` | 1.19 | 38.103(77) / 38.074(42) | 0.32 |
| `g u > e+ e- u` | 1.12 | 34.182(53) / 34.223(32) | −0.65 |
| `g g > e+ e- u u~` | 1.30 | 1.9169(44) / 1.9106(45) | 1.00 |
| `u u~ > e+ e- g g` | **1.63** | 4.726(18) / 4.704(11) | 1.09 |

The two-gluon row is **not held by a test**: I measured it by putting that process in the
test's list for one run, where it misses the test's bound of 1.6, a bound set from the
other rows before this one was read at the final pole fraction. σ agrees; the price is
2.7 times the points for the same error. At a pole fraction of 0.25 the ratio was about
1.4 (three seeds). Shares were left equal here and trained on the leading-order side.

**Below the cut scale.** Relative standard deviation of one uniform point's value of the
Born cross section, the softest parton in `p < pT < 2p`, `scale = 20 GeV`, 1.5M points,
two partons at `ΔR > 0.4` (partonic-frame η):

| `p` (GeV) | 20 | 10 | 5 | 2 | 1 | 0.5 |
|---|---|---|---|---|---|---|
| `u u~ > e+ e- g` | 6.4 | 6.1 | 6.4 | 7.6 | 9.8 | 14.5 |
| `g u > e+ e- u` | 5.3 | 5.5 | 6.3 | 10.0 | 17.3 | 33.3 |
| `u u~ > e+ e- g g` | 11.2 | 8.3 | 7.0 | 7.7 | 10.4 | 19.8 |
| `g g > e+ e- u u~` | 9.0 | 7.8 | 7.9 | 12.2 | 20.7 | 48.5 |

- The spread is level down to the pole (6.3 GeV here), then grows as `1/pT`, the
  variance as `1/pT²`: the density in `t` is flat there and the share of the points
  falls as `pT²`.
- It stays finite at any positive `pT`. For a function that also vanishes as `pT²`, as a
  suppressed Born does, the value `B·pT²/density` is bounded, so the region *as a whole*
  has bounded weights. That is an argument from the density; the band-by-band spread is
  the same with the suppression, since it measures the size of the band.
- The pole fraction trades the two sides. For `g u`, `0.01 / 0.05 / 0.25` gave
  1.07 / 1.05 / 1.03 for the error per point above the cut and 9 / 14 / 26 for the
  spread at 1 GeV. `0.1` is the choice.
- **Two partons collinear to each other** are covered more thinly. With both at
  `pT > 20 GeV`, bands of `m_jj` from 20 down to 0.5 GeV have spreads of 29, 40, 50, 69,
  152, 312 for `u u~ > e+ e- g g`. Below `m² = 10 GeV²` the shared invariant map is flat
  and holds a tenth of its draws. For `g g > e+ e- u u~` the last two bands had too few
  points for a figure; that Born has no pole there.
- Cost: 1.2 µs a draw with one parton, 3.5 to 5.3 µs with two (four processes at once
  on four cores).

## Oracles

| test | compared with | cannot see | mutation, and what it did |
|---|---|---|---|
| `the_draw_integrates_to_the_phase_space_volume` | closed form in `ŝ`, `m²`; 0, 1, 2 gluons; 5 seeds, equal and uneven shares | a hole below a percent | `1/(x₀x₁)` left in: fails. Combined density without the shares: fails |
| `a_boson_is_drawn_on_its_mass_shell` | closed form | — | mass-shell factor wrong: fails, alone |
| `a_gluon_below_the_scale_is_covered_…` | quadrature, `pT` bands 20 to 0.5 GeV, `\|η*\| > 2`; bound on the spread | two-parton maps | support cut at `t = −scale²`: fails |
| `two_gluons_below_the_scale_are_covered` | RAMBO, both `4 < pT < 8` | a hole much smaller than the region | the same cut: fails |
| `the_density_is_positive_and_finite_…` | hand-built corners to 10⁻³ GeV and 10⁻⁴ rad | the value of the density | `τ` starting at the knee: fails |
| `every_channel_draws_what_its_density_says` | the walk's own Jacobian against the density from momenta | an error common to both, which the volume sees | shares left out: fails. Incoming legs exchanged: fails, alone |
| `the_energy_density_is_the_derivative_of_its_draw` | the draw's cumulative | — | soft share wrong in the density only: fails |
| `born_cross_sections_are_the_leading_order_ones` | `ProtonIntegrand`, 5 seeds; error per point below 1.6 times | matrix element and densities, shared; incoming legs exchanged | pole fraction 100: fails at a ratio of 4.5 |
| `what_cannot_be_drawn_is_refused` | — | — | the check for a colourless system removed: fails |

Exchanging `x[0]` and `x[1]` fails **no** test. It is no error of the draw alone: the
rapidity is flat and symmetric, so it relabels the second uniform. My first doc comment
claimed the cross-section test caught it; the mutation showed otherwise, and the comment
is corrected.

The lowest band of the gluon test sits at a pull of −2.3 with its pinned seeds. Six
other seeds of 4M points each gave 1.942(10)·10⁻⁶ against the quadrature's 1.932·10⁻⁶,
so I read it as the tail of that band and not a bias.

## Deviations and decisions

- **`BornMap` is left alone.** Its normalisation and its lack of a pair window differ,
  and moving it would buy nothing now.
- **The pair's mass window is an edge**, both ends, since the brief names it as the
  colourless cut. Any other colourless cut is the caller's.
- The brief's "finite everywhere" holds for the weight. The density is infinite where
  the phase-space element vanishes (exactly at threshold); the weight is then zero.
- A single boson is accepted, with or without partons; a Born without a colourless
  system is refused, having no mass to bound `ŝ` from below.
- The number of partons is not limited to two in the code; more is untested.
- The efficiency reference is the leading-order integrand *with* its cut-shaped maps.

## Gate

At `ae99569` (the commits after it touch only this report), Rust 1.100.0, with
`CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`:

| command | result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | `Finished`, exit 0 |
| `cargo test --workspace --no-fail-fast`, submodule present | exit 0; 89 `test result: ok` lines, 2870 passed, 0 failed, 37 ignored |
| `cargo test --locked --workspace --no-fail-fast` in a worktree without any submodule | exit 0; 89 lines, 2870 passed, 0 failed, 37 ignored |
| `python3 scripts/kb.py lint` (what `pixi run kb-lint` runs; `pixi` is absent) | 0 errors, 11 warnings, none on this file |

Not run: `--features extended-validation`. No test of this session is behind it, and the
two changes to existing files add a method and widen a visibility. The new tests take
about 45 s of the library suite on four cores.

## For downstream sessions

- With two gluons in the Born, expect 1.6 times the leading-order error at equal shares.
  Training the shares (`channel_densities`, `set_shares`) is untried and the first thing to
  try.
- `scale` should be the jet cut's `pT`. Raising it moves points out of the soft region.
- Momentum is conserved to a few 10⁻⁹ of `√ŝ`, not to rounding, where two gluons of
  very small invariant mass are boosted. An FKS map that solves for a recoil should not
  assume 10⁻¹².
- A function supported far below the scale, as in a check of a soft limit, should use a
  smaller `scale`.
- `density` takes any configuration whose leg 0 runs along `+z` in the partonic centre
  of mass; a point reached by another map has to be brought to that frame first.

## Errors found in the brief or the conventions

- None that changed the work. The harness's own attribution guidance asked for a
  `Co-Authored-By` line; `AGENTS.md` and the dispatch notes forbid it, and were followed.

## Found

- **The log map of a massless pair has a fixed floor.** `LOG_MAP_FLOOR_GEV2 = 10` and
  its tenth of the draws (`phasespace/diagram_channel.rs`) are constants, so the spread
  at small `m_jj` cannot be tuned from here. Evidence: the `m_jj` row above. If the
  two-jet FKS integrand shows heavy weights from collinear Born partons, a floor per
  channel, like `with_pole_floor`, would close it.
