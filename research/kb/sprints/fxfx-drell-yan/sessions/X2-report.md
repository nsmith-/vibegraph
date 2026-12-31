---
type: Session Report
title: "X2 report: the FxFx Sudakov factors"
description: "NLL Sudakov exponents per line, interval and event as the pinned aMC@NLO codes them, with first-order term and caps; compared with closed forms, MiNLO and the pin's own routine."
status: draft
tags: [nlo, fxfx, merging, sudakov, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: code, resource: "https://github.com/nsmith-/vibegraph/commit/670c171", title: "The module, its tests and the reference table"}
  - {id: s3, resource: "S3-report.md", title: "S3: FxFx in aMC@NLO and Pythia 8"}
  - {id: minlo, resource: "https://arxiv.org/abs/1206.3572", title: "Hamilton, Nason, Zanderighi: MINLO, appendix A"}
---
The Sudakov module is built and agrees with the pin's own `QCDsudakov` to
`6.4e-8`, inside that routine's quadrature tolerance, on every kind of line, the
gluon included. **Missing: the comparison with R3's dump**, which was not on the
sprint branch when this was written.

# Signatures

`vibegraph_lib::nlo::fxfx::sudakov` (crate name `vibegraph`):

```rust
pub enum ColouredLine { Quark, Gluon, MassiveQuark { mass }, HeavyTriplet { mass }, HeavyOctet { mass } }
pub struct SplittingFlavours { pub light: u32, pub heavy: Vec<f64> }
pub struct LineInterval { pub line: ColouredLine, pub lowest: f64, pub lower: f64, pub upper: f64 }
pub struct SudakovExponent { pub exponent: f64, pub first_order: f64 }  // both uncapped
impl SudakovExponent { fn factor(&self) -> f64; fn subtracted_first_order(&self) -> f64 }  // both capped
pub fn event_exponent(&[LineInterval], &SplittingFlavours, &impl Fn(f64) -> f64) -> Result<SudakovExponent, SudakovError>
pub fn line_exponent(LineInterval, &SplittingFlavours, &impl Fn(f64) -> f64) -> Result<SudakovExponent, SudakovError>
pub fn gamma(line, &flavours, &alpha_s, q, hard) -> f64          // GeV^-1
pub fn gamma_first_order(line, &flavours, q, hard) -> f64
```

`LineInterval` is this module's own type; X1's record maps onto it.

# For downstream sessions

- **One entry per line per interval.** Two quark lines are two equal entries;
  repeated integrals are computed once inside a call. An event without a factor is
  an empty list, giving `Δ = 1`, `E1 = 0`.
- **`lowest` is the event's `q0` on every entry**, not the interval's lower end.
  Only then do adjacent intervals compose.
- **Sign and use of `E1`.** `Δ = 1 + αs E1 + …`, `E1` in units of `αs`. The
  subtraction is `−αs(μ_R) · E1 · B · Δ` with the capped values.
- **The reference setup** is `SplittingFlavours { light: 4, heavy: vec![m_b, m_t] }`:
  the pin counts six flavours whatever the process leaves out, and `κ` counts only
  the light ones.
- **The caps** act on the event's sums, not per line.
- **`αs`** is any closure of a scale in GeV, for a PDF set
  `|q| grid_alpha_s.eval(q)`. It is never asked for below 0.5 GeV.

# Cost

Measured at the workspace's dev profile (`opt-level = 2`) on this session's host,
2000 repetitions, `αs` from a set's table:

| History | NNPDF23_lo_as_0130_qed | NNPDF31_lo_as_0130 |
|---|---|---|
| one jet: two quark lines, one interval | 315 `αs` calls, 19 µs | 147 calls, 9 µs |
| two jets: `q q̄ g`, then `q q̄` | 735 calls, 46 µs | 525 calls, 33 µs |

An event needs it for the S kinematics and once per real configuration. Whether
that matters depends on the two-jet matrix elements beside it, which were not
measured. If it does, a table is easy to build: `S(q0, Q)` is a function of two
scales and the line type, so for a fixed coupling two grids in `(ln q0, ln Q)`
serve all of massless QCD. Not built.

# Decisions the brief left open

- **Crate:** `integrate` 0.6 (MIT; depends on `num` and `num-traits`, both already
  locked), QUADPACK's QAGS. `rint` has the same rule but is GPL-3.0, which this
  library cannot take. `quadrature` does not subdivide, `gkquad` is unmaintained and
  uses `unsafe`. **Note for the manager:** 0.6.0 was five days old when added, and
  the adaptive routine does not exist in 0.4.1. I read its adaptive interface and
  searched the source for `unsafe`, file, network and process access (none).
- **Tolerance:** aims at `1e-9`, accepts `1e-8`, absolute below one and relative
  above. Above `1e-8` it is an error, never a value.
- **Variable:** `ln q`, split at the 0.5 GeV floor.
- **A table from the pin's routine**, `validation/nlo/fxfx_sudakov/`, not asked for:
  the Sudakov section of `cluster.f` cut out unmodified and linked with a driver.
  It covers what the dump cannot (massive lines, three flavour counts) and makes the
  gluon check hermetic.
- **Errors, not caps, on a NaN:** `f64::min(NaN, 1)` is 1, so a failed integral
  would otherwise pass as `Δ = 1`.

# Oracles

| Test | Compared with | Result | Cannot see |
|---|---|---|---|
| `constant_coupling_has_its_closed_form` | closed forms, quark and gluon with heavy flavours, `Σ` and `E1` | `< 1e-9` | where `αs` is read |
| `infinitely_heavy_lines_start_at_their_mass` | closed form | `< 1e-9` | the same |
| `mass_effects_vanish_in_both_limits` | massless and infinite-mass forms | limits hold | the region between |
| `massless_flavours_give_minlos_exponent` | MiNLO (A.1)–(A.5), its own coupling, Simpson in `q²` | `< 1e-8` | heavy flavours, floor |
| `first_order_is_the_exponents_expansion` | `Σ/αs` as `αs → 0`, five line types | linear | a common error in both |
| `adjacent_intervals_compose` | additivity | `1e-12` | `Γ` |
| `caps_act_below_their_thresholds` | sign change at `ln(Q/q0) = 3/2` | `±1e-4` around it | gluon thresholds |
| `coupling_is_frozen_below_its_floor` | the scales asked for | exact | — |
| `a_solved_coupling_never_stops_the_quadrature` | no refusal, 1 GeV to 13 TeV | 3600 integrations | accuracy |
| `madgraphs_own_routine_gives_the_same_exponents` | `QCDsudakov`, 360 rows | `Σ` 6.4e-8, `E1` 4.5e-13 | how the lists are built |
| `validate_fxfx_sudakov` (extended) | Simpson in `q`, two PDF sets | 1.2e-9 | `Γ`, shared by both sides |

# Mutations

Run on a copy of the module; every one fails a test. Short names: closed form, heavy,
limits, MiNLO, expansion, compose, caps, floor, no refusal, pin, PDF set are the rows
above in order, and *input* is `unusable_input_is_refused`.

| Mutation | Fails |
|---|---|
| B1 quark 3/4→2/3 | caps, closed form, pin, limits, MiNLO |
| B1 gluon 11/12 → 5/6 | closed form, pin, MiNLO |
| kappa flavour coefficient 5/9→10/9 | closed form, pin, MiNLO |
| light flavour 1/6→1/4 | closed form, pin, limits, MiNLO |
| heavy flavour 1/3→1/2 | closed form, pin, limits |
| dead cone sign | pin, limits |
| ln_1p → ln(1+) | limits |
| heavy line drops 1/2 | heavy, pin |
| kappa in first order | caps, closed form, expansion, pin, limits |
| no floor | floor, pin |
| coupling at hard | floor, pin, MiNLO |
| start ignores the mass | PDF set, heavy, pin |
| interval integrated on its own | PDF set, compose, closed form, heavy, pin |
| memo ignores the line | compose, pin |
| factor uncapped | caps |
| E1 cap reversed | caps |
| factor cap tied to E1 | caps |
| quadrature stops at one panel | no refusal, PDF set, closed form, expansion, pin |
| loose quadrature 1e-4 | no refusal, PDF set, closed form, expansion, pin |
| loose quadrature, accepted | PDF set, closed form, pin |
| error estimate ignored for NaN | input |

# Corrections to S3

1. **§2.4, "relative 1e-7".** `DGAUSS` accepts a panel at `1e-7 (1 + |I_panel|)`:
   absolute for the small exponents that occur, and per panel.
2. **The pin's quadrature misses its tolerance across the 0.5 GeV floor**, by up to
   `4e-6` relative (`1e-4` in the exponent) for a gluon from 0.3 to 100 GeV; a brute-force
   integral sides with this module to `4e-10`. FxFx scales never go there. From 2 GeV
   up the two agree to `6.4e-8`.
3. **§2.4, caps.** "`E1 > 0` exactly when `ℓ < 3/2`" holds for quark lines only; a
   gluon line with four light flavours alone changes sign at `ℓ = 11/6 − 4/9 = 1.39`.
   And the caps act at different places: with the running coupling and `κ` the raw
   `Δ` falls below 1 at a smaller `ℓ` than `E1` changes sign. Between the two the
   factor suppresses and nothing is subtracted. S3's 9285 points with raw `Δ > 1` are
   therefore fewer than those with `E1` capped.
4. **§2.4, the integral cache** does not hold `maxjetflavor` or the coupling in its
   key. Harmless in a run, where both are fixed; a driver that changes either in one
   process reads stale values.
5. **§2.4, massive lines.** The formulae are right. The logarithm of the heaviest
   kind, `ln(Q/m)`, does not depend on `q`, but its integral still starts at `q0`,
   below the mass.

Confirmed: every coefficient, `κ` with the light flavours only, the heavy flavours'
weights, the interval rule with `max(q1, m)`, the closed form of the quark's `E1`, and the
equality with MiNLO, now numerically.

# Gate

At `78710e3`, whose Rust is `e413cfd`'s, with
`CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`:

| Command | Result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo test --workspace --no-fail-fast` | 90 targets, 2872 passed, 0 failed, 37 ignored |
| `cargo test --locked --workspace --no-fail-fast`, checkout without the submodule | 90 targets, 2872 passed, 0 failed, 37 ignored |
| `cargo test -p vibegraph-lib --features extended-validation --test validate_fxfx_sudakov` | 1 passed, worst departure 1.2e-9 |

Only that one `extended-validation` target was run, not the rest of that layer.

`pixi` is not in this container; `python3 scripts/kb.py lint` was run instead: 0 errors, 11 warnings, none in this file.

# Missing

- Every comparison with R3's dump, `validation/nlo/fxfx/`: `Δ`, `E1` and the capped
  values per event for S and H kinematics, and R3's own evaluation of gluon lines.
  They would test the mapping from a clustered event to the list of intervals, with
  the coupling a real run uses. The integrals themselves are covered by the table.

# Errors in the brief

None that stopped the work. The first-order threshold it quotes is the quark line's,
as it says.

# Found

- `validation/nlo/fxfx_sudakov/` has no row in `validation/manifest.toml` and no pixi
  task; its generator is run by hand. `validate_fxfx_sudakov` likewise has no pixi task
  or manifest row, so only a direct `cargo test --features extended-validation` runs it.
