---
type: Measurement
title: "The per-point chain's scalar audit: every function the integrand runs, by class and owner"
description: "A callgrind census of the crate functions value_in_channel reaches, each classed as necessary, straight-line, branching or scalar-free, with the decision form a lane port needs and the item that owns it; the straight-line class is generic in F."
status: draft
tags: [generics, simd, lanes, real-trait, audit, census, sprint-n]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-05}
sources:
  - {id: table, resource: "per-point-chain-audit.tsv", title: "The audit table: one row per function"}
  - {id: trait, resource: "lane-scalar-trait.md", title: "Per-lane decisions in the scalar trait: masks, select, indices"}
  - {id: lanes, resource: "simd-lane-evaluation.md", title: "Lane-batched evaluation of eval_m2"}
  - {id: sprint, resource: "../sprints/v04-lane-batching/sprint.md", title: "Sprint N: lane-batched integration to production"}
measured:
  - {commit: 2761641, host: "4-core cloud container", command: "bash scripts/per_point_census.sh <out>; python3 scripts/census_signatures.py --audit research/kb/performance/per-point-chain-audit.tsv <out>/census.tsv"}
---
# The per-point chain's scalar audit

A lane batch evaluates N phase-space points in one pass, so every function the
per-point integrand runs must take the batch's scalar, `F: Real`, or the batch
pays a scatter and gather at each `f64`-only boundary. This audit lists those
functions from a measurement rather than from reading. Each one is put in a
class, given the decision form its port needs, and assigned to the item that
owns the port. The table is [per-point-chain-audit.tsv](per-point-chain-audit.tsv).

## The census

`scripts/per_point_census.sh` runs `vibegraph integrate` under callgrind on
ROWS rows, at a fixed budget (`--neval 600 --niter 2 --seed 1 -j 1`). Collection
is on only inside `value_in_channel`, which both `value_in_channel_shared` and
`generate`'s trial loop reach.
`scripts/callgrind_crate_functions.pl` then reads the profile's `fn=` records
directly and keeps every function under `vibegraph-lib/src` or
`vibegraph-cli/src` that carries **self cost**. The collected function's callers
have records too, but those hold only their call edges, so the self-cost rule
leaves them out. Generic arguments and closure suffixes are stripped, so each
monomorphisation of one source function is one row.

The rows cover:

ROW_TABLE

The binary is built at opt-level 0, so only `#[inline(always)]` functions are
folded into their callers. None of those are in the chain's files: every one is
in the matrix-element evaluator, which is generic and pinned per lane by
`eval_m2_lanes_match_scalar`. The census found FUNCTIONS distinct functions.

`scripts/census_signatures.py` annotates each function with:
- its definition site at the current checkout;
- whether its signature reads `F: Real` (`generic`), names `f64` (`f64`), or
  neither (`none`);
- a branch-count screen.

The verdicts come from reading each function. With `--audit` the script also
checks the table against a census:
- every census function has a verdict;
- every verdict names a census function, or is marked `read` (listed by reading);
- every row marked `ported` reads `generic`, or names a helper (`ported via …`)
  that does.

## Classes and forms

| class | meaning | rows |
|---|---|---|
COUNTS_TABLE

A branching function takes one of four forms. The forms are those of
[the lane scalar trait](lane-scalar-trait.md):

- **select**: both arms are computed, and a lane mask picks per lane.
- **uniform**: the branch reads a card or model constant that is the same in
  every lane (`Mask::uniform`, which debug-asserts).
- **any-all**: an early exit taken only when every lane agrees.
- **fallback**: scalar per lane, with the reason recorded in the row.
  Clustering's merge sequence and the per-point group draw are the cases.

A comparison through `PartialOrd` on a lane pack compares the lanes in order,
so an already-generic function that branches that way is wrong on lanes. The
cut kernels and the map's sampling are the main cases. They are classed
branching and owned by the branch port, whatever their signature says.

## Owners

OWNERS_TABLE

## The straight-line class, ported

Each function below now takes any `F: Real`:

- **The outer map.**
  - `log_tau`, `inverse_square_tau` and `outer_point` (the rapidity and
    fractions; `OuterPoint<F = f64>`);
  - `TauMixture::density` and `TauPole::density`.

  `map_point_with` keeps its `f64` signature: the match on the run's `τ` map
  is uniform, but its Breit–Wigner arm draws a mixture component per point
  (`TauMixture::draw`, P3). Its other arms call the generic helpers.
- **Frames.**
  - `partonic_beams` (the massless branch reads the model's masses, so it is uniform);
  - `lab_beta`, `lab_frame_into` and `exchanged_lab_frame_into`, which
    `build_frames` and `exchanged_lab_into` call with the run's beams;
  - `hadronic::boost_z` and `exchange_into`.
- **Luminosity.**
  - `FlavorRow<F = f64>`, `term_luminosity`, `symmetry_weighted_luminosity_rows`,
    `member_luminosity_rows` and `mirrored_rewgts`.

  The mirror flag and the presence of reweighting factors are the member's
  and the run's, so they are uniform.
- **Scales and coupling.**
  - `transverse_mass` and `add` (`coupling/scales.rs`);
  - the integrated β functions `f2` and `f3`, which `newton1` iterates on.
- **Fixed beams and plumbing.**
  - `hadronic::components`;
  - `FixedBeamIntegrand::externals` (the beams cast from the card);
  - both `split_point`s, which only slice.
- **Map construction.** `MapChoices::channel<F>` builds a channel at any `F`.
  The cut-implied floors, windows and transfer bounds are read at `f64` and
  cast as they enter the builders.

The `f64` instantiations perform the same operations in the same order. That
includes sums, which fold from `−0.0` as `std`'s float `Sum` does. The
lane-vs-scalar tests evaluate each function on a four-lane pack whose lanes all
differ and compare every lane to its `f64` value, bit for bit:
- `proton::lane_tests`
- `coupling::alphas::lane_tests`
- `coupling::scales::lane_tests`
- `phasespace::maps::tests::a_channel_built_at_lanes_samples_as_the_f64_build`

Two mutations confirm the tests can see a lane fault. Collapsing the lab
velocity, or the reweighting factor, to lane 0 through `to_f64` fails the
frames test, or the luminosity test, at lane 1.

## Listed by reading

These rows have no census entry:

- `MapChoices::channel`: construction, which runs before collection starts.
  It is generic (above).
- `coupling::alphas::f3`, the three-loop integrated β function. No row runs
  `nloop = 3`. It is straight-line and generic (above).
- The new generic helpers `inverse_square_tau`, `outer_point`, `lab_beta`,
  `lab_frame_into` and `exchanged_lab_frame_into`. The census ran at
  2761641, before the port. Their callers are in the census.

## What the census cannot see

- **Unreached features.** A function only some run cards reach is listed
  only if a row's card reaches it. The rows were chosen feature by feature, and
  the gaps are filled by reading (above).
- **Release inlining.** At opt-level 0 a small helper is its own function. In
  release it may be inlined, but the source function still has to be generic,
  so the opt-0 list is the right one.
- **Construction.** Collection starts inside `value_in_channel`, so whatever
  is built once per run is outside the census: maps, cuts and PDF grids. The
  map construction under the banked choices (`MapChoices::channel`) is listed
  by reading and is generic. The containers that hold the built maps are not
  (see Found).

## Found

- **Per-point discrete draws make lanes disagree on the amplitude.** Four
  draws can pick a different amplitude in each lane:
  - the per-group draw (`per_group_sum`, `drawn_group_term`);
  - the configuration draw (`select_configuration`);
  - the on-shell veto's pattern (`vetoed_m2`);
  - `select_index`.

  `eval_m2_lanes` evaluates one amplitude per batch, so the batched driver
  must group lanes by draw, or draw once per batch.
- **The map containers are `f64`.** Map construction is generic, but the
  built maps are held at `f64`:
  - `Sampler::Flat(RamboChannel<f64>)` and `Multi(MultiChannel<f64>)` (`hadronic.rs`);
  - the proton integrand's `combiner: ScaledMultiChannel<f64>`;
  - the per-thread scratch buffers.

  A lane driver needs them at its own `F`.
