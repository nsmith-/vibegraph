---
type: Session Report
title: "C1 report: no production t-channel ladder draws on a rounding residue"
description: "A census of walk weight against 1/density over every distinct peripheral channel of five process classes finds no flat rung in 4.1e7 points, on the scalar or the lane path; the gaps at 2 -> 5 are the rounding of rebuilt masses. No map changed, so no sigma moves."
status: draft
tags: [sprint-p, report, phase-space, t-channel, reciprocity, numerics]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Branch `sprint-p/C1`. Brief: [C1](C1.md). Item:
`ladder-draw-branches-on-rounding-residue`.

## Result

**No production channel is affected, so the item closes on its second branch.**
`spine_chain` raises every rung's pole to at least 1e-3 of a scale (0.4 GeV² under
the default cuts, 1 GeV² with none). `t_max` then lies at least 1.8e7 roundings
below the pole, and the sign of a residue never decides the draw. The ladder in
the item is built by `from_topology_ladder`, which takes the pole as given.

No production line changed: outside tests, the diff is one
`#[cfg(test)] mod` line. So no map, digest, banked row or σ moves, and no σ
was re-run.

## The defect, reproduced on the production code of the starting commit

The item's ladder, 4000 points at √ŝ = 600, both paths:

| pole² of the last rung | points over 1e-6, scalar / lane | worst gap | points with a flat rung | moved by one ulp of an input |
|---|---|---|---|---|
| 0 (bare) | 2240 / 2181 | 2.0 | 2790 | 161 of 200 |
| 1 GeV² (the production default) | 0 / 0 | 1.9e-8 | 0 | 0 of 200 |

A gap is relative to the larger side, so 2.0 means a negative density.

## The census

Channels are `MapChoices::channel` under the rule's maps and the compiled cuts,
all subprocesses together and equal maps merged, as an integrand builds them;
channels with no rung are left out. 50 000 points a channel, √ŝ log-uniform from
the cuts' floor to 13 TeV except where fixed. The scalar and lane (`LaneField<4>`)
paths draw from the same coordinates.

| process | cuts | channels | points | worst gap, scalar / lane | over 1e-6, scalar / lane | gap ÷ one rounding | least margin (ulp) | worst walk move, one-ulp input |
|---|---|---|---|---|---|---|---|---|
| `u u~ > g g g`, 500 GeV | default | 12 | 6.0e5 | 2.3e-10 / 1.5e-10 | 0 / 0 | – | 3.0e12 | 1.2e-10 |
| `u u~ > g g g`, 500 GeV | none | 12 | 6.0e5 | 3.2e-8 / 3.2e-8 | 0 / 0 | – | 1.2e10 | 1.5e-9 |
| `u u~ > g g g` | default | 12 | 6.0e5 | 6.1e-10 / 6.1e-10 | 0 / 0 | – | 7.1e9 | 7.5e-11 |
| `u u~ > g g g` | none | 12 | 6.0e5 | 1.8e-7 / 1.8e-7 | 0 / 0 | – | 1.8e7 | 3.8e-7 |
| `p p > j j j` | default | 18 | 9.0e5 | 1.5e-8 / 1.5e-8 | 0 / 0 | – | 7.1e9 | 1.5e-10 |
| `p p > j j j` | none | 18 | 9.0e5 | 2.2e-7 / 2.2e-7 | 0 / 0 | – | 1.8e7 | 3.8e-7 |
| `p p > j j j`, reversed rungs | default | 18 | 9.0e5 | 1.5e-8 / 1.5e-8 | 0 / 0 | – | 7.1e9 | 1.5e-10 |
| `p p > j j j`, reversed rungs | none | 18 | 9.0e5 | 2.2e-7 / 2.2e-7 | 0 / 0 | – | 1.8e7 | 3.8e-7 |
| `g g > t t~ g` | default | 12 | 6.0e5 | 2.6e-6 / 2.6e-6 | 1 / 1 | 0.9 | 7.1e9 | 9.8e-10 |
| `g g > t t~ g` | none | 12 | 6.0e5 | 3.3e-8 / 3.9e-8 | 0 / 0 | – | 1.8e7 | 6.8e-8 |
| `u d > h u d` | default | 2 | 1.0e5 | 3.6e-10 / 3.6e-10 | 0 / 0 | – | 1.2e11 | 1.8e-12 |
| `u d > h u d` | none | 2 | 1.0e5 | 3.6e-10 / 3.6e-10 | 0 / 0 | – | 1.1e11 | 5.0e-12 |
| `u d > u d g g g` (up to 4 rungs) | default | 341 | 1.7e7 | 1.2e-3 / 1.2e-3 | 435 / 440 | 1.7 | 7.1e9 | 2.3e-8 |
| `u d > u d g g g` (up to 4 rungs) | none | 341 | 1.7e7 | 2.5e-2 / 2.5e-2 | 4299 / 4330 | 11.4 | 1.8e7 | 3.4e-3 |

Points with a flat rung, scalar or lane: **0 in every row**. Points whose own
channel prices them at density zero: 0 in every row. The bare ladder reads 6.6e13
in the "gap ÷ one rounding" column.

One line per channel: `CENSUS_VERBOSE=1`.

**The five-body gaps are ill-conditioned weights, not broken reciprocity.** The
density rebuilds each invariant from momenta carrying an error of order `ε·ŝ`.
In the worst points dumped, a soft system's mass² of about 63 GeV² lies within a
fraction of a GeV² of its window's edge at a √ŝ of several TeV, or is itself
below 10 GeV² in the uncut case. Stepping one momentum component by one rounding
of the hardest leg moves the density by as much, to within a factor 11.4. The
affected share (3e-5 and 3e-4 of the points) times the gap is far below any σ error.

## Tests

`vibegraph-lib/src/phasespace/diagram_channel/reciprocity_tests.rs`, in the crate
because `MapChoices::channel` is crate-private:

- `production_ladders_never_draw_on_a_rounding_residue`: the census at 1000
  points a channel, about 2 s. It compares the walk weight with `1/density` and
  the gap with the density's own conditioning. It cannot see an error that the walk
  and the density share, nor anything rarer than its points.
- `a_bare_massless_rung_draws_on_a_rounding_residue_and_a_floored_one_does_not`:
  the control, which shows the census sees the defect.
- `probe_the_reciprocity_of_production_ladders` (ignored): the table above, 35 s.

Mutations, on `639189e4`:

| mutation in `diagram_channel.rs` | result |
|---|---|
| `spine_chain`: `m2.max(pole_floor * 0)` | census fails, `u u~ > g g g: a rung drew flat` |
| `spine_jacobian` alone: `t_max` lowered by 1e-3 GeV² within 1e-3 of the pole | census fails, `a gap 537676953.1 times rounding`; the control fails too |

## Gate

Measured on `639189e4`, which has the integration branch merged at `a7b3494`.
Later commits on this branch change only this report. Debug info and incremental
builds were off (disk only).

| command | result |
|---|---|
| `cargo fmt --all --check` | rc 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | rc 0 |
| the same with `--features vibegraph/extended-validation,vibegraph-lib/extended-validation` | rc 0 |
| `cargo test --workspace --no-fail-fast` | 2620 passed, 0 failed, 31 ignored, 83 binaries |
| `cargo test --locked --workspace --no-fail-fast`, second checkout, submodule empty | 2620 passed, 0 failed, 31 ignored, 83 binaries |
| `python3 scripts/kb.py lint` | 0 errors, 11 warnings, none on a file of this session |

`validate-sigma` and `validate-hadronic` were not run: the brief asks for them
only if a map changed.

## The item's `closes_when`

- Census over `MapChoices` channels, at least `u u~ > g g g` and `p p > j j j`:
  **met**.
- A threshold or analytic `t_max` for any affected channel: none is affected.
- Test on the ill-conditioned geometry: **met**, by the control.
- σ re-gated where the map changes, *or* the census records that no production
  channel is affected: **met** by the second branch.

## Errors in the item and deviations

- The ladder is `ladder()` in `lane_tests`, with two rungs, not three. Its `t_max`
  sits on the pole because the last rung leaves a single massless leg against a
  massless beam. `a_three_rung_ladder_is_a_valid_map` is well posed: its last
  rung is massive.
- The test-local ladder is **not** fixed, because the fix is not free. With its pole
  at 1 or 80.4 GeV, lane and scalar weights differ by 5.3e-11 and 4.1e-12, over
  that test's 1e-12. The census covers the lane path on production channels instead.
- 50 000 points a channel see a 1e-4 fraction five times on average. An earlier
  run at 100 000 points a channel, without the reversed rows, also had no flat rung.

Concept corrected: [channel contract](../../../phase-space/channel-contract.md)
read as if walk and density always agree to 1e-7. It now gives the range that
holds for, and the five-body figures.

## Found

- **`from_topology_ladder` and `from_topology_tchannel` accept a bare massless
  pole.** Both are public, and a caller gets a channel whose density does not
  describe its draw. Only tests call them. Closes when they apply the pole floor,
  or their docs state the hazard.
- **`lane_tests` compares 6 of 192 draws of its mixed-remainder ladder**, as its
  doc says. Closes when that ladder has a regulated pole and a tolerance measured
  for it.
