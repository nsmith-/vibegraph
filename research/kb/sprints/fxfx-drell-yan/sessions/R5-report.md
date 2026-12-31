---
type: Session Report
title: "R5 report: MadLoop points for a lepton pair with one and two partons"
description: "60 MadLoop points on eleven Drell-Yan-plus-jets processes, per helicity; the engine agrees with the one-parton ones to 1.4e-11, the seven with five propagators are banked, their poles checked."
status: draft
tags: [nlo, one-loop, madloop, madgraph, oracle, drell-yan, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: bank, resource: "https://github.com/nsmith-/vibegraph/commit/5033bf7", title: "test(oneloop): MadLoop points for a lepton pair with one and two partons"}
  - {id: r2, resource: "../../one-loop-engine/sessions/R2-report.md", title: "one-loop-engine R2: the bank's format, conventions and checks"}
---
Brief: [R5](R5.md). The engine's code is untouched. It neither refuses nor
disagrees on any one-parton process.

## The points

`validation/oneloop/madloop_reference.json` keeps its format and grows from 267 kB to
619 kB. The eleven old entries are unchanged (the file's diff removes only two
convention notes and the line of worst deviations). Conventions, helicity
labels and the split into loop, `R2` and `UV` are those of
[R2](../../one-loop-engine/sessions/R2-report.md). Every process has `/ b t`,
`loop_sm`, R2's parameter card, `μR` = 91.188 and 350 GeV, and every helicity with a
Born at every point.

| Final state | Points | (`√s`, pair mass), GeV |
|---|---|---|
| pair + 1 parton | 4 momenta × 2 `μR` | (200, 91.188), (640, 250), (430, 60, off the `z` axis), (1000, 91.188) |
| pair + 2 partons | 2 × 2 | (500, 91.188), (800, 220, off the `z` axis); the partons' masses 260 and 350 |
| `z g g` | 2 × 2 | the same with the `Z` on its shell |

New keys of a point: `pair_mass`, `pair`, `lepton`, `recoil_mass`, `parton` (the angles
that build it) in the place of `cos_theta` and `phi`. No two invariants of a point are
equal. Smallest `|s_ij|/s` between two partons: 0.20 with one parton, 0.034 with two.
`madloop_accuracy` and `madloop_return_code` are banked per point and per row; the
largest accuracy estimate on the new points is 9.9e-11, all codes 211 (stable) or 329
(rescued in quadruple precision, where the accuracy reads 0).

```text
python validation/madgraph/gen_madloop_poles.py --work DIR --only "u u~ > e+ e- g" reference
```

`--only` is new: it runs one process and keeps the committed entries of the others.

| Process | Diagrams: Born, loop, R2, UV | Rows | Generate, s | Build, s | Run, s | Total, s | Directory |
|---|---|---|---|---|---|---|---|
| `u u~ > e+ e- g` | 4, 26, 16, 20 | 8 | 8 | 2 | 1 | 11 | 13M |
| `u g > e+ e- u` | 4, 26, 16, 20 | 8 | 7 | 3 | 0 | 11 | 13M |
| `d d~ > e+ e- g` | 4, 26, 16, 20 | 8 | 8 | 2 | 1 | 11 | 13M |
| `g u~ > e+ e- u~` | 4, 26, 16, 20 | 8 | 8 | 2 | 1 | 11 | 13M |
| `u u~ > z g g` | 8, 154, 88, 80 | 24 | 9 | 4 | 87 | 100 | 14M |
| `u u~ > e+ e- d d~` | 8, 112, 76, 80 | 8 | 18 | 5 | 1 | 24 | 14M |
| `u u~ > e+ e- u u~` | 16, 224, 152, 160 | 12 | 23 | 7 | 2 | 32 | 14M |
| `u d > e+ e- u d` | 8, 112, 76, 80 | 8 | 17 | 4 | 0 | 22 | 14M |
| `u g > e+ e- u g` | 16, 280, 148, 160 | 16 | 17 | 7 | 71 | 96 | 15M |
| `u u~ > e+ e- g g` | 16, 280, 148, 160 | 16 | 23 | 10 | 74 | 108 | 15M |
| `g g > e+ e- u u~` | 16, 280, 148, 160 | 16 | 23 | 8 | 57 | 89 | 15M |

Measured from the files' times, whole seconds, at a load of 0.7 to 8.6 on four cores
shared with R0. The run is all four or eight points, every helicity one at a time; most
of it is probably the quadruple-precision rescue (inferred from the return codes).

The generator's own checks hold on every new point and row: `Σ C_i`, the closed single
pole with three partons, the `μR` shift with `n β₀(4)` (worst 2.1e-10, was 7.3e-11), the
ultraviolet pole, rows adding up to the sum, no Born, no interference; bound 1e-9.

## The one-parton processes: enforced

`every_helicity_is_madloops`, all eight points, 1e-9 enforced. Per helicity (label:
[R2](../../one-loop-engine/sessions/R2-report.md)), the worst over the points relative to
the row's Born and its largest coefficient: the finite part, the loops' finite part
alone, the single pole.

| Process | Helicities | finite | loop finite | single pole |
|---|---|---|---|---|
| `d d~ > e+ e- g` | `[-1, 1, -1, 1, -1]` | 1.4e-12 | 1.4e-12 | 1.4e-14 |
| `d d~ > e+ e- g` | `[-1, 1, -1, 1, 1]` | 1.2e-12 | 1.2e-12 | 3.9e-14 |
| `d d~ > e+ e- g` | `[-1, 1, 1, -1, -1]` | 7.3e-12 | 7.4e-12 | 4.8e-13 |
| `d d~ > e+ e- g` | `[-1, 1, 1, -1, 1]` | 7.4e-13 | 7.2e-13 | 6.9e-14 |
| `d d~ > e+ e- g` | `[1, -1, -1, 1, -1]` | 1.6e-12 | 1.6e-12 | 2.4e-14 |
| `d d~ > e+ e- g` | `[1, -1, -1, 1, 1]` | 8.3e-12 | 8.4e-12 | 2.1e-13 |
| `d d~ > e+ e- g` | `[1, -1, 1, -1, -1]` | 1.8e-12 | 1.8e-12 | 4.0e-14 |
| `d d~ > e+ e- g` | `[1, -1, 1, -1, 1]` | 1.2e-12 | 1.2e-12 | 6.6e-14 |
| `g u~ > e+ e- u~` | `[-1, -1, -1, 1, -1]` | 1.0e-12 | 1.1e-12 | 6.2e-14 |
| `g u~ > e+ e- u~` | `[-1, -1, 1, -1, -1]` | 2.6e-13 | 2.6e-13 | 3.2e-14 |
| `g u~ > e+ e- u~` | `[-1, 1, -1, 1, 1]` | 1.2e-12 | 1.2e-12 | 3.4e-14 |
| `g u~ > e+ e- u~` | `[-1, 1, 1, -1, 1]` | 4.9e-13 | 4.9e-13 | 5.9e-14 |
| `g u~ > e+ e- u~` | `[1, -1, -1, 1, -1]` | 7.9e-13 | 7.9e-13 | 1.7e-14 |
| `g u~ > e+ e- u~` | `[1, -1, 1, -1, -1]` | 1.9e-12 | 1.9e-12 | 9.2e-14 |
| `g u~ > e+ e- u~` | `[1, 1, -1, 1, 1]` | 3.4e-13 | 3.3e-13 | 1.9e-14 |
| `g u~ > e+ e- u~` | `[1, 1, 1, -1, 1]` | 1.6e-12 | 1.6e-12 | 1.3e-13 |
| `u g > e+ e- u` | `[-1, -1, -1, 1, -1]` | 1.9e-12 | 1.8e-12 | 2.0e-13 |
| `u g > e+ e- u` | `[-1, -1, 1, -1, -1]` | 5.1e-13 | 5.2e-13 | 8.3e-14 |
| `u g > e+ e- u` | `[-1, 1, -1, 1, -1]` | 9.4e-13 | 9.4e-13 | 1.4e-14 |
| `u g > e+ e- u` | `[-1, 1, 1, -1, -1]` | 5.4e-12 | 5.4e-12 | 2.2e-13 |
| `u g > e+ e- u` | `[1, -1, -1, 1, 1]` | 1.4e-11 | 1.4e-11 | 4.3e-13 |
| `u g > e+ e- u` | `[1, -1, 1, -1, 1]` | 8.3e-13 | 8.4e-13 | 4.7e-14 |
| `u g > e+ e- u` | `[1, 1, -1, 1, 1]` | 4.3e-13 | 4.3e-13 | 2.8e-14 |
| `u g > e+ e- u` | `[1, 1, 1, -1, 1]` | 6.3e-12 | 6.2e-12 | 1.4e-13 |
| `u u~ > e+ e- g` | `[-1, 1, -1, 1, -1]` | 3.3e-12 | 3.3e-12 | 3.3e-14 |
| `u u~ > e+ e- g` | `[-1, 1, -1, 1, 1]` | 5.5e-13 | 5.4e-13 | 5.8e-14 |
| `u u~ > e+ e- g` | `[-1, 1, 1, -1, -1]` | 7.5e-13 | 7.4e-13 | 4.2e-14 |
| `u u~ > e+ e- g` | `[-1, 1, 1, -1, 1]` | 7.6e-13 | 7.5e-13 | 6.4e-14 |
| `u u~ > e+ e- g` | `[1, -1, -1, 1, -1]` | 1.6e-12 | 1.6e-12 | 2.5e-14 |
| `u u~ > e+ e- g` | `[1, -1, -1, 1, 1]` | 8.3e-12 | 8.3e-12 | 2.2e-13 |
| `u u~ > e+ e- g` | `[1, -1, 1, -1, -1]` | 1.8e-12 | 1.8e-12 | 4.0e-14 |
| `u u~ > e+ e- g` | `[1, -1, 1, -1, 1]` | 1.2e-12 | 1.2e-12 | 6.6e-14 |

Summed over helicity the finite parts agree to 1.8e-13, 4.0e-13, 5.1e-13, 4.1e-13 and the
double poles to 2.2e-14 (in the order `u u~`, `u g`, `d d~`, `g u~`). `R2` and `UV` alone
are compared by `rational_and_ultraviolet_parts_are_madloops`, which now takes these
processes too.

## The two-parton processes: informational

`every_helicity_with_five_propagators_is_madloops` prints its state. Today, for each of
the seven:

```text
INFORMATIONAL u u~ > e+ e- g g  nf4: Err("'u u~ > e+ e- G G' has a one-loop diagram with 5 loop propagators; the integrals stop at 4")
INFORMATIONAL: 0 of 7 processes agree with MadLoop to 1e-9
```

**The switch** is `ENFORCE_FIVE_POINT_PROCESSES` in `vibegraph-lib/src/oneloop/testing.rs`.
While it is off, the test accepts that refusal and no other, and prints the deviations of
a process that compiles. On, the seven processes are held to 1e-9 through the same
function as the one-parton ones, and join the `R2`/`UV` comparison.

**What holds of them already.** The poles need no loop.
`the_poles_without_heavy_quarks_are_madloops` (`tests/madloop_poles.rs`, hermetic) compares
the Born and the poles of `−I⊗B` with all 22 entries of the bank: on the seven the Born
agrees to 1.5e-14, the double pole to 4.7e-15 and the single pole to 8.8e-14, bound 1e-10.
This is the only independent check of the new single poles with four partons; their
finite parts are MadLoop's word alone, apart from the `μR` shift.

## Oracles

| Test | Layer | Against | Cannot see |
|---|---|---|---|
| `every_helicity_is_madloops` | `extended-validation` (submodule) | MadLoop per helicity | an imaginary part, a phase shared with the Born, rows without a Born, what both read from `loop_sm` |
| `every_helicity_with_five_propagators_is_madloops` | the same | MadLoop, once on | off: everything but the refusal's kind; on: as above |
| `rational_and_ultraviolet_parts_are_madloops` | the same | MadLoop's `R2` and `UV` | as above, and colour the Born does not have |
| `the_poles_without_heavy_quarks_are_madloops` | hermetic | MadLoop's Born and poles | every finite part, a single helicity |

## Mutations

Applied through an environment variable in a scratch copy of the tests, then removed.

| Change | Result |
|---|---|
| no `s` quark in the loops | every one-parton process fails: finite part per helicity off by 3.3 to 26, single pole by 0.059. The loops' finite part alone is off by 0.9 to 10, which I read as the unpaired axial triangle of `c` (inferred) |
| the switch on, today's engine | the five-propagator test fails and names the seven processes |
| `B_ik` of the first two pairs of legs exchanged | the single pole is off by 0.65 to 2.0 at the worst point of every four-parton process; three partons were left out of the mutation |

The switch has not been on with an engine that has five-point integrals; that it then
passes is not shown.

## Reproduction

The whole reference bank, old and new, against the committed file from a second work
area:

```text
$ python validation/madgraph/gen_madloop_poles.py --work DIR --check reference
validation/oneloop/madloop_reference.json: reproduced, worst difference 0.0e+00, 0.00 of its bound
```

The process directories of that area were generated from empty; the command was started
twice on them, because the first run compared a tuple with a list and stopped (fixed in
the table of points). They took 261 MB and are deleted.

## Gate

With `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`:

| Command | Result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo clippy -p vibegraph-lib --features extended-validation --all-targets -- -D warnings` | exit 0 |
| `cargo test -p vibegraph-lib --features extended-validation --lib -- oneloop::` | 121 passed, 0 failed, 3 ignored |
| `cargo test -p vibegraph-lib --lib -- oneloop::` | 92 passed, 0 failed, 1 ignored |
| `cargo test -p vibegraph-lib --test madloop_poles` | 2 passed, 0 failed |
| `cargo test --locked --workspace --no-fail-fast`, checkout without the submodule | 2862 passed, 0 failed, 37 ignored in 89 suites |

`pixi run validate` was not run: no code outside tests changed.

## Deviations

- Eight points for each one-parton process, and all helicities everywhere.
- One comparison more than the brief asks for (the poles), because it needs no
  five-point integral.
- One line of `validation/manifest.toml`: `nlo-madloop` names the second file it reads.

## For downstream sessions

- Turn the switch on when five-point integrals land. Start with `u d > e+ e- u d` and
  `u u~ > e+ e- d d~`: 112 loop diagrams, eight helicities, no external gluon.
- `u u~ > z g g` and the processes with gluons have a closed quark loop with a `Z` or a
  photon attached; the axial part cancels only within complete doublets.
- MadLoop at a point, one helicity at a time, costs seconds with two external gluons and
  almost nothing with four quarks, on this host.

## Errors in the brief

None that mattered. It expected builds of up to 40 minutes; the longest was 33 s for
generation and compilation.

## Found

- **One warning for the comparison to come.** MadLoop's accuracy threshold in this bank
  is 1e-10 per value and the enforced tolerance 1e-9 of the row's largest coefficient. A
  row that misses by a few 1e-10 should be read against its `madloop_accuracy` first.
- No new work item.
