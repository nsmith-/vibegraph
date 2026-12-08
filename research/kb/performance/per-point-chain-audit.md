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
  - {commit: 2761641, host: "4-core cloud container", command: "bash scripts/per_point_census.sh <out> (twelve rows)"}
  - {commit: d9c87a6, host: "4-core cloud container", command: "CENSUS_ROWS=zj_closed_form_scale bash scripts/per_point_census.sh <out>; python3 scripts/census_signatures.py --audit research/kb/performance/per-point-chain-audit.tsv --write <out>/census.tsv"}
  - {commit: 2b70393, host: "4-core cloud container", command: "bash scripts/per_point_census.sh <out> (thirteen rows); python3 scripts/census_signatures.py --audit research/kb/performance/per-point-chain-audit.tsv --write <out>/census.tsv"}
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
thirteen rows, at a fixed budget (`--neval 600 --niter 2 --seed 1 -j 1`). Collection
is on only inside `value_in_channel`, which both `value_in_channel_shared` and
`generate`'s trial loop reach.
`scripts/callgrind_crate_functions.pl` then reads the profile's `fn=` records
directly and keeps every function under `vibegraph-lib/src` or
`vibegraph-cli/src` that carries **self cost**. The collected function's callers
have records too, but those hold only their call edges, so the self-cost rule
leaves them out. Generic arguments and closure suffixes are stripped, so each
monomorphisation of one source function is one row.

The rows cover:

| row | process; card | feature it reaches | functions |
|---|---|---|---|
| `dy_mmll` | `p p > e+ e-`; `dy13_mmll` | log τ map, lepton cuts, PDF lookup | 166 |
| `dy_breit_wigner_tau` | the same, `--map-tau breit-wigner` | the τ mixture | 202 |
| `dy_unequal_beams` | `p p > e+ e-`; 6500 × 4000 GeV beams | the lab boost at `r ≠ 1` | 197 |
| `jj_default` | `p p > j j`; MadGraph's default card | the QCD 2 → 2 groups, running αs | 301 |
| `llj_mlm_merged` | `p p > e+ e-` + `e+ e- j`; MLM card | clustering, matched reweighting | 365 |
| `ttx_decay_chain_dyn` | `p p > t t~` with both decays; dynamical scales | decay chains, clustered scales | 337 |
| `zz_identical_decays` | `p p > z z`, both to `e+ e-` | pairing weights | 236 |
| `onshell_veto` | `p p > e+ e- mu+ mu- $ z` | the on-shell veto | 348 |
| `ud_sde_strategy_2` | `u d > e+ e- u d QCD=0`; `sde_strategy = 2` | channel cuts as configuration weights | 185 |
| `zj_closed_form_scale` | `p p > z j`; `dynamical_scale_choice = 3` | closed-form scales | 239 |
| `ee_mumu` | `e+ e- > mu+ mu-` | fixed beams | 127 |
| `ee_uuxg` | `e+ e- > u u~ g`; configuration-share card | fixed beams, enhancement weights, αs solve | 234 |
| `top_decay` | `t > b e+ ve` | a decay at rest | 142 |

Some rows end in a refusal at this budget. `dy_mmll` is one: 54 of its 1200
points pass the cuts. The points they did evaluate are still the census, so
the exit status is recorded rather than acted on.

The binary is built at opt-level 0, so only `#[inline(always)]` functions are
folded into their callers. None of those are in the chain's files: every one is
in the matrix-element evaluator, which is generic and pinned per lane by
`eval_m2_lanes_match_scalar`. The census in the table ran all thirteen rows at
2b70393, after the PDF, coupling, phase-space and clustering ports. It found 463
entries, which are 458 functions once a recursive cycle's second entry and a
trait method's two spellings are merged.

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
| necessity | `f64` because of what it reads or writes: the PDF grid's storage, the event record, card constants | 20 |
| straight | no value-dependent branch: generic, or `f64` only by default | 157 |
| branching | a branch on a per-point value, which a lane port has to turn into one of the four forms | 150 |
| no-scalar | no scalar arithmetic: indexing, binding, counters | 137 |

The table has 464 rows: the 458 census functions and six listed by reading.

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

| owner | straight | branching | necessity | no-scalar |
|---|---|---|---|---|
| nothing to port (`-`) | 111 | 0 | 10 | 94 |
| ported (`ported`) | 35 | 50 | 0 | 0 |
| P4, the PDF lookup | 0 | 29 | 1 | 0 |
| P5, clustering | 1 | 33 | 3 | 38 |
| C4, the batched driver | 10 | 38 | 6 | 5 |

The five rows that bind the coupling (`apply_scale`, `apply_scale_to`,
`BoundSubprocess::set_alpha_s` and `alpha_s`) are C4's. Their lane form is a
loop over `LaneScaleAware::set_alpha_s_lanes`, which moves each lane's pools
to its own αs, and their inputs are the per-lane `mu_r`, the coupling cache
and the per-point fault, all of which the batched driver owns.

The cuts are ported on lane masks (P3's first part), and nine rows that read
them move to C4: the integrand methods that cut a point, keep its pairing
words, weight its pairings or zero its vetoed configurations
(`passes_cuts`, `cut_point`, `group_cut`, `group_passes`,
`cut_luminosities`, `group_term`, both `pairing_weights`, `mask_zeroed`).
Their per-point arithmetic is in generic kernels the f64 methods call
(`Cuts::pass_pairings`, `cut_indicators`, `cut_ordering_luminosities`,
`group_term_value`); the methods themselves hold the scratch the batched
driver owns. `mask_zeroed` only applies the on-shell veto's pattern, and the
pattern is C4's. The ported branching count includes five functions listed
by reading: `ht_ok` and `rank_ok`, which no census row reaches but `pass_own`
calls, and the three kernels.

The couplings, scales and flux are ported too (P3's second part).
- **αs.** `RunningAlphaS::eval` gives each lane the flavour number of its own
  scale by select. `newton1` iterates until every lane has converged and holds
  each converged lane, so a lane returns what a scalar solve of its point
  returns.
- **The closed-form scales.** `ScaleChoice::closed_form` is split. Its
  arithmetic is the generic `closed_form_value`, and `closed_form_scales` gives
  the per-lane scales, with the non-positive refusal as a lane mask and a
  finite filler (`REFUSED_LANE_SCALE`) on a refused lane. The f64
  `ScaleChoice::scales` calls it and so moves to C4.
- **`mg_dot`** is ported here rather than in P5 because the closed forms
  call it; the clustering consumes it.
- **`channel_cuts`** is straight-line, not branching: a line's spacelike or
  timelike form is the forest's, the same for every point.
- **The flux.** `inverse_flux_value` is the generic kernel, with the
  threshold as a lane mask and `1` on a closed lane. The method
  `ProtonIntegrand::inverse_flux` moves to C4.

`AlphaSSource::eval`, a uniform match on the αs source, is C4's: it dispatches
to the ported `RunningAlphaS::eval` or to P4's `GridAlphaS::try_eval`, and the
batched driver is what calls it per lane.

The phase-space draw is ported too (P3's third part), and P3 owns no row.
- **The diagram channels.** A comparison on a drawn or rebuilt quantity is a
  lane mask, and `pick` joins the two paths it chooses between: the one arm
  alone where every lane agrees (at `f64` that is the old `if`), both and a
  select on a mixed pack. What a channel was built with (its resonances,
  windows, floors, angle shapes and pair order) is the same in every lane and
  stays a branch, so `bw_scale` is a uniform fork. The maps that apply only
  to some points (`log_scale`'s log map, the shaped angle of `shaped_split`,
  `SoftSplit`, `angle_window`, `rest_log_map`) come with the lanes they apply
  to, and are `None` only when they apply to none.
- **Density zero.** The Jacobians (`branch_jacobian`, `spine_jacobian`,
  `ordered_pair_measure`) report a configuration outside a window or above a
  transfer cap as an infinite factor. A scalar walk returns there. A lane walk
  stops that lane at its value, carries on for the rest, and returns once every
  lane has stopped, so each lane reads what its scalar walk returns.
- **The outer map.** `TauMixture::draw` takes the log component or the pole
  draw by select, and the pole draw (`pole_draw`) gives
  each lane the first pole its `u₀` falls under. `map_point` and
  `map_point_with` are generic: their match is on the run's `τ` map.
- `MultiChannel::positive_density` asserts every lane's density positive.

Of the 111 straight rows with nothing to port, 61 are the matrix-element
evaluator. Of the other 50, 49 were already generic: the map's sampling
arithmetic, the multichannel densities, the beam kinematics, and the cut
kernels that do not compare. The last is `search_le`'s `f64` instance, the
scalar lane of the vocabulary the generic knot searches call.

Every straight row that is still `f64` has an owner that decides its scalar:
- the driver's bound subprocess, its coupling (`apply_scale`,
  `apply_scale_to`, `set_alpha_s`, `BoundSubprocess::alpha_s`) and its
  multiplicity routing (C4);
- `sum_dot`, which forms the pair's sum and calls `mg_dot`, the clustering's
  (P5).

## The proton driver at lanes

`ProtonIntegrand`'s lane methods (`value_in_channel_lanes` and its shared
form) evaluate a window of consecutive packs of `N` points from one channel.
The window runs in two stages: the first takes each pack through the draw,
the frames and the cuts; the second regroups the points that passed into packs
of passing points only, in point order, for everything after the cut. Where
each point draws a group and clusters its scale, the second stage draws every
passing point's group in point order, evaluates the matrix element and `AMP2`
of each group on the single-evaluation path in packs of the points that drew
it (a bucket), and finishes each point's term through its scalar path in point
order with its bucket's values. Each C4 row is either computed on a pack
(lane) or computed per live point through its scalar method and written back
to it (gather). Every point's value, shares, census and first fault are the
scalar point's, bit for bit.

| stage | form | rows |
|---|---|---|
| outer map, channel draw, channel weight | lane: the run's combiner at `N` (`LaneCombiner`) | `channel_weight` |
| flux, frames, cuts | lane, first stage: masks; a dead lane carries a live lane's kinematics | `shape` |
| everything after the cut, no configuration draw | lane, second stage: packs of passing points, regrouped across the window's packs; no cut mask and no stand-in kinematics | `shape` |
| constant and closed-form scales | lane: `EventScaleSource::closed_form_lanes`; a refused lane's fault comes from the scalar `scales_at` | `ScaleChoice::scales` |
| αs | lane: `AlphaSSource::eval_lanes` | `running_alpha_s`, `AlphaSSource::eval` |
| the matrix element of a plain group | lane: `LaneSubprocess` (`set_alpha_s_lanes`, `eval_m2`, `filled_amp2`) | `BoundSubprocess::eval_m2`, `filled_amp2`, `apply_scale_to`, `set_alpha_s` |
| a plain group's term | lane: `group_term_value`, added where the lane needs the group | `shared_scale_sum` |
| a group with an on-shell veto, pairings or a reference-path amplitude | gather: the scalar `group_term` per live lane | `vetoed_m2`, `BoundVetoed::part`, `OnShellVeto::{pattern, mask}`, `BwWindow::zeroes`, both `pairing_weights` |
| the group draw (clustered scales) | gather: the scalar proposal and `select_index` per passing point, in point order | `group_prior`, `group_proposal`, `select_index` |
| the drawn group's matrix element and `AMP2`, single-evaluation path | lane: per group, packs of the passing points that drew it, at the configuration draw's coupling (`LaneSubprocess`) | `BoundSubprocess::eval_m2`, `filled_amp2`, `set_alpha_s` |
| the drawn term: configuration draw, clustering, densities at the clustered scale, the coupling's rescaling | gather: the scalar `drawn_group_term` per passing point, in point order, with the bucket's matrix element and `AMP2` | `drawn_group_term`, `select_configuration`, `term_at`, `scale_channel` |
| a drawn group off the single-evaluation path (veto, pairings, configuration cuts, no single `αs` power) | gather: the scalar `drawn_group_term`, its own matrix element included | `vetoed_m2`, `pairing_weights` |
| shares | per lane: `ShareSplit::suspend`, then `finish_saved` once the value is known | `ShareSplit::finish` |
| census, faults, scale-draw fallbacks | per live point, replayed in point order after both stages | `CensusCell::{passed, rejected, close}` |
| multiplicity routing | lane: `locate`, then the part's lane method | `MultiplicitySum::value_in_channel(_shared)` |

## The fixed-beam driver at lanes

`FixedBeamIntegrand`'s lane methods (`hadronic/lanes.rs`) take the same two
stages over a window where the coupling reads no configuration drawn per
point, and keep the same guarantee: every point's value, shares, census, kept
fault and scale-draw fallbacks are the scalar point's, bit for bit.

| stage | form | rows |
|---|---|---|
| channel draw, channel weight | lane: the run's combiner at `N` (`LaneCombiner` over `FixedBeamChannels`) | `Sampler::channel_weight` |
| the flat map | gather: RAMBO per live lane (its massive rescaling solves iteratively), then packed | `Sampler::channel_weight` (flat) |
| beams, boost, cuts | lane, first stage: masks; a dead lane carries a live lane's kinematics | `externals`, `passes_cuts` |
| everything after the cut | lane, second stage: packs of passing points, regrouped across the window's packs | `value_in_channel(_shared)` |
| constant and closed-form scales | lane: `EventScaleSource::closed_form_lanes`; a refused lane's fault comes from the scalar `event_scales_of` | `apply_scale` |
| clustered scales without a configuration draw | gather: the scalar `event_scales_of` per live point | `event_scales_of`, `point_scales_of` |
| αs | lane: `AlphaSSource::eval_lanes` into `set_alpha_s_lanes` | `apply_scale`, `BoundSubprocess::set_alpha_s` |
| the matrix element | lane: `LaneSubprocess` (`eval_m2`, `filled_amp2`) | `matrix_element_at`, `BoundSubprocess::eval_m2`, `filled_amp2` |
| an on-shell veto, pairing weights or a reference-path amplitude | gather: the scalar `matrix_element_at` per live point | `BoundVetoed::part`, `pairing_weights` |
| a configuration draw with a running coupling | gather: the whole point through the scalar body per live lane, the draw and weight on the pack | `evaluation_channel`, `scale_channel` |
| shares | per point: `AMP2` lane `k` or the channel-cut weights at the point, `ShareSplit::suspend`, then `finish_saved` | `split_term`, `configuration_weights`, `enhancement_weights`, `ShareSplit::split` |
| census, faults, scale-draw fallbacks | per live point, replayed in point order after both stages | `CensusCell::{passed, rejected}` |

`FixedBeamChannels` is a second `ScaledChannelSource` beside the proton
one: the fixed-beam channels come from one diagram list at the run's fixed
`√s`, the proton channels from each flavour group's diagrams under an outer
map, so the two share the combiner and differ only in what they build.

## The straight-line class, ported

Each function below now takes any `F: Real`:

- **The outer map.**
  - `log_tau`, `inverse_square_tau` and `outer_point` (the rapidity and
    fractions; `OuterPoint<F = f64>`);
  - `TauMixture::density` and `TauPole::density`.

  `map_point_with`, whose Breit–Wigner arm draws a mixture component per
  point, is ported with the phase-space draw (above).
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
- **Kernels other items call.**
  - The clustering's `cross` and `spatial`.
  - The PDF interpolation's `cubic_hermite` and `cubic_x`, on the gathered
    knot values a lane lookup hands them.

  `mg_dot` is not among them: its near-zero clamp compares per point, so it is
  P5's.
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
- `coupling::cluster::kt::lane_tests`
- `pdf::interp::lane_tests`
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
- `coupling::scales::add`, which only `dynamical_scale_choice = 4` (the
  partonic energy) reads. It is straight-line and generic.
- `coupling::scales::transverse_energy`, which only `dynamical_scale_choice = 1`
  reads. A leg with no transverse momentum takes zero, so it is a select
  (P3).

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
