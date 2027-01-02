---
type: Design Decision
title: "Phase-space map choices: --map-* flags, the auto rules and the measurements behind them"
description: "MapOptions/MapChoices (split angle, τ map, rung order); auto = soft-all / log τ, and 1/τ² on two legs without a resonance / derived order, banked in the artifact; why those are the defaults, from 20-seed evaluations-to-0.1%."
status: draft
tags: [phase-space, maps, vegas, madevent, configuration]
generated: {by: claude-code/claude-sonnet-5-5, at: 2026-10-17}
verified: [{by: claude-code/claude-opus-5-5, at: 2026-10-09}]
sources:
  - {id: n37-survey, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/37-madevent-map-survey-and-soft-angle.md#L26-L68", title: "Note 37 §1 (MadEvent's maps against ours)"}
  - {id: n37-s3, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/37-madevent-map-survey-and-soft-angle.md#L162-L249", title: "Note 37 §3 (fixed-beam measurements; ee_to_mumua)"}
  - {id: n37-dec, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/37-madevent-map-survey-and-soft-angle.md#L268-L296", title: "Note 37 §4 (decisions)"}
  - {id: n37-s5, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/37-madevent-map-survey-and-soft-angle.md#L297-L359", title: "Note 37 §5 (the map choices as configuration)"}
  - {id: n37-s6, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/37-madevent-map-survey-and-soft-angle.md#L400-L541", title: "Note 37 §6 (hadronic measurements, the rules, the held-back cells)"}
measured:
  - {host: "4-core Linux container", command: "vibegraph integrate <proc> --run-card <gu_to_epemu run card> --target-rel 0.001 --seed {20260719,20,21}, lpp = 0, ebeam = 250"}
  - {commit: 02e8b25, host: "M3 Max", command: "vibegraph integrate <banked card> --target-rel 0.001 -j 16 --map-*, seeds 20260719-38 (160 seeds for g u > e+ e- u)"}
---

# Phase-space map choices

## The choices

Every choice here is a different parametrisation of the same phase space: the
estimator is unbiased under any of them, and what moves is the variance of the
weight, i.e. the evaluations a run needs to reach an accuracy. The types are in
`vibegraph-lib/src/phasespace/maps.rs`:

| Choice | Enum | Values | `auto` |
|---|---|---|---|
| 2-body split angle | `SplitAngle` | `Isotropic`, `Windowed`, `SoftEmission`, `SoftAll` | `SoftAll` |
| `τ = ŝ/s` draw (proton beams) | `TauMap` (`:47`) | `Log` (∝ 1/τ), `InverseSquare` (∝ 1/τ²) | `Log`; `InverseSquare` on a core process of two legs with no finite-width resonance over both, no upper bound on the jets' HT and a floor on ŝ |
| peripheral chain rung order | `RungOrder` | `Derived`, `Reversed` | `Derived` |

- `Windowed`: the isotropic angle confined to the angles at which both
  daughters clear their cut-implied energy floors (`Cuts::energy_floor`), on
  every split whose parent moves. The floor without the shape.
- `SoftEmission`: the soft-shaped `∝ 1/(E₁E₂)` map, inside that window, on the
  splits with a single gluon or photon daughter; isotropic elsewhere.
- `SoftAll`: the soft-shaped map on every split whose parent moves.

The angular map itself is [phase-space/soft-shaped-split-angle](soft-shaped-split-angle.md);
the τ map's Jacobians are [phase-space/hadronic-tau-y-sampling](hadronic-tau-y-sampling.md);
rung chains are [phase-space/t-channel-spine](t-channel-spine.md). On a `2 → 2`
process no split moves and every split-angle choice is the same map.

**Flags**: `vibegraph integrate --map-split-angle`, `--map-tau`,
`--map-rung-order`, each accepting `auto` (default) or a named value
(`vibegraph-cli/src/integrate.rs`, `MapArgs`).

**Plumbing**: `MapOptions` is what a caller asks (`None` = auto);
`MapOptions::resolve(&ProcessShape)` settles it into `MapChoices`.
`ProcessShape::of` reads the channels a decomposition builds, not the process
string: soft-emission splits, moving splits, the longest chain, and whether a
finite-width resonance spans the whole final state (what the `auto` τ rule
reads). `MapChoices::channel`
(`maps.rs:143`) is the one place a channel is built for integration or replay,
so an integrator and the generator replaying its grids cannot disagree.

**Banked**: `IntegrateArtifact::maps` records the settled choices and
`generate` rebuilds its channels and τ draw from them (`MapOptions::fixed`),
never from whatever the current default is. An artifact from before the
choices were banked reads back `MapChoices::LEGACY` (isotropic, log, derived),
which is what every such run used.[^n37-s5] The version that added this is in
`artifact.rs`'s `FORMAT_VERSION` doc comment
([pipeline/artifact-format-versioning](../pipeline/artifact-format-versioning.md)).
A mixed-multiplicity run settles one set over the union of its parts' shapes
([phase-space/mixed-multiplicity-integrand](mixed-multiplicity-integrand.md)).

## The rule is a measurement

A rule picks the option that measured best on the process class it recognises,
and falls back to the option every gated row was banked under where no
measurement exists. A rule with no measurement behind it is not written down
(`maps.rs` module doc). The figure of merit is the evaluations the convergence
stop needs to reach a scaled 0.1% ([phase-space/convergence-stop-rule](convergence-stop-rule.md)),
as a ratio to the map replaced. Every table below was measured in September
2026 under the χ²/dof-scaled stop and before channels were merged by map
identity ([phase-space/channel-set](channel-set.md)); the ratios have not been
re-measured under the pooled consistency factor or the merged channel set.

### Twenty-seed hadronic measurements (M3 Max)

Seeds 20260719–38 per arm, banked cards, `-j 16`; σ per arm within 0.6σ of its
baseline.[^n37-s6] Where a row stops on the `--min-iters` floor on every seed
(`p p > b b~`), the ratio is of error² × evaluations instead.

| Row | Arm | Evaluations (M, mean ± sd) | Ratio to baseline |
|---|---|---|---|
| `p p > e+ e-` | log (baseline) | 2.14 ± 0.33 | — |
| | inverse-square | 2.28 ± 0.24 | 1.06 ± 0.05 |
| `p p > j j` | log (baseline) | 1.90 ± 0.22 | — |
| | inverse-square | 1.47 ± 0.14 | **0.77 ± 0.03** |
| `p p > b b~` | log (baseline) | 0.72 (floor) | — |
| | inverse-square | 0.72 (floor) | **0.65 ± 0.05** in error²·N |
| `p p > l+ l- j` | isotropic, log (baseline) | 18.3 ± 3.2 | — |
| | inverse-square | 18.8 ± 2.5 | 1.03 ± 0.05 |
| | windowed | 9.9 ± 3.0 | 0.54 ± 0.04 |
| | soft-all | 9.2 ± 0.8 | **0.50 ± 0.02** |
| | soft-all + inverse-square | 8.9 ± 0.5 | 0.48 ± 0.02 |
| `g u > e+ e- u` (160 seeds) | isotropic (baseline) | 1.06 ± 0.26 | — |
| | windowed | 0.96 ± 0.29 | 0.91 ± 0.03 |
| | soft-all | 0.90 ± 0.24 | **0.85 ± 0.02** |
| `g g > g u u~` | soft-emission (baseline) | 3.77 ± 0.97 | — |
| | soft-all | 3.85 ± 1.09 | 1.02 ± 0.09 |
| `u u~ > g g g` | derived rungs (baseline) | 3.23 ± 0.20 | — |
| | reversed rungs | 3.27 ± 0.26 | 1.01 ± 0.02 |

Readings:

- **llj's lever is the lepton pair.** `p p > l+ l- j` has no gluon-daughter
  split, so `SoftEmission` does nothing there; its one boosted composite split,
  `Z*/γ* → l⁺l⁻`, is where shaping pays. The window alone takes most of it, and
  the shape the rest with a far narrower seed spread (sd 0.8M against 3.0M):
  the isotropic draw spends its weight tail on leptons at the `pT` edge.
- **On two legs τ behaves as MadEvent's rule predicts.** `1/τ²` wins where nothing
  spans the final state (`j j`, `b b~`) and loses on Drell–Yan, where the Z peak sits
  in τ itself; neutral on llj.
- **A 2σ σ-pull that was noise.** On `g u > e+ e- u` both shaped arms read σ
  high: +1.6σ at 20 seeds, +2.2σ at 60, growing with statistics like a bias.
  160 seeds settled it at +0.36σ. Meanwhile the one mechanism that could bias a
  windowed map was pinned directly:
  `no_accepted_configuration_sits_below_an_energy_floor` (`cuts.rs:2041`) finds
  no accepted point below a subsystem's energy floor over 183,424 points in
  three boosted frames (closest approach 1.0007 of the floor).

### Fixed-beam measurements (4-core container, three seeds)

At fixed beams (`ebeam = 250`, MG default cuts, kT-clustered scale), evaluations
to 0.1% in millions, seeds 20260719/20/21:[^n37-s3]

| Process | isotropic | soft-emission, floored | soft-all, floored | soft-all, unfloored |
|---|---|---|---|---|
| `u u~ > g g g` (16 ch) | 5.04 / 4.80 / 4.80 | **3.48 / 3.36 / 3.12** | = soft-emission | 6.24 / 6.96 / 6.60 |
| `g g > g u u~` (16 ch) | 5.11 / 3.49 / 2.75 | 5.36 / 3.49 / 2.74 | 3.12 / 5.74 / 3.87 | 6.99 / — / — |
| `g u > e+ e- u` (4 ch) | 1.20 / 0.96 / 1.08 | bit-identical to isotropic | 1.20 / 0.72 / 0.72 | 1.44 / 0.84 / 0.84 |

- On `u u~ > g g g` (`g* → g g`, the `P_gg` case) the rule spends about a third
  fewer evaluations on every seed; σ unchanged across arms.
- **Unregulated, the shape is a loss** (+24% to +45%): `1/(E₁E₂)` runs far below
  the `ptj` threshold and spends its draws on rejected points. The cut-implied
  floor is what makes a `1/x` map pay,[^n37-dec] as for the invariant draw
  ([phase-space/cut-implied-timelike-floors](cut-implied-timelike-floors.md)).
- `SoftEmission` is inert where it selects no split: `g u > e+ e- u`
  reproduces isotropic bit for bit.
- The one gated Standard-Model row the rule touches is `ee_to_mumua`
  (`μ* → μ γ` splits). Over five seeds at 80,000 × 8 its quoted error is 12–21%
  smaller (variance −22% to −37%), χ²/dof 0.64–1.35, and its then +1.0% offset
  against a single MadEvent run is unmoved; that offset was the reference's
  ([gating exceptions](../validation/sigma-row-gating-exceptions.md)).

## Why `soft-all` is the default, and `1/τ²` on two legs

Both maps measured better than what they replaced (the tables above). Each had
been held back because, made the default, it took one banked gate cell over its
threshold, and a reference-free check said the map moved no physics. Both cells
were then re-read with the guards unchanged, and neither sits near its limit
under the flip ([decision](../sprints/map-default-guards/decisions/D1-flip-on-todays-statistics.md),
[V1 report](../sprints/map-default-guards/sessions/V1-report.md)):

- **`soft-all` and `pp_to_llj_dyn`'s scatter guard.** Under `soft-all` the
  five-seed χ²/dof guard (limit 4.0) once read 4.17, one seed ~3.6σ below the
  other four under *every* map. Forty seeds at the gate's configuration read
  χ²/dof 0.91 under both maps, and the gate's five had drawn a one-in-eight
  quintet (`probe_llj_dyn_scatter_guard_calibration`). Re-read on the later
  code, the quintet reads 1.96 under `soft-all` with `log τ`, and 1.03 under
  the shipped `soft-all` + `1/τ²`. `pp_to_llj_fixed`'s five-seed guard reads
  1.39, and eighty seeds of it read 0.92 under either map. The shipped-map
  80-seed calibration of the dynamical-scale row is still to be run
  ([backlog](../backlog/validation/llj-dyn-shipped-map-arm-uncalibrated.md)).
- **`1/τ²` and `pp_to_jj`'s samples cell.** The flavour χ² against MadGraph's
  banked events once crossed its `1e-4` floor on one seed (p = 2.8e-5; the
  three-seed sum was 325/212 against 267/210 under `log`, with the reference's
  own χ² already high). Two 200,000-event samples of our own, one per map,
  agree at χ² 40.5/47 (same-map controls 47.6/47 and 47.7/46; effective sample
  sizes ≈19,700 of 20,000 on both). Under the flip the cell's minimum p is
  5.6e-2 against the 1e-4 floor. Both maps read the same excess against
  MadGraph's one 10,000-event draw, which is the reference's composition, not
  the map's
  ([backlog](../backlog/validation/jj-flavour-composition-excess-vs-madgraph.md)).

The τ rule is decided once per process, over every diagram, where MadEvent
decides per channel, so `p p > b b~ QCD=2` stays on `Log`
([backlog](../backlog/performance/tau-rule-reads-whole-process.md)). A
finite-width resonance over the whole final state keeps `Log`, its peak sitting in
the τ draw (Drell–Yan reads 1.06 ± 0.05 the other way).

A comparison that replays one generation seed through two maps or grids is
paired, not independent
([backlog](../backlog/validation/seed-reuse-across-arms-audit.md)).

Probe names: the calibration probes without a map suffix now run the shipped
defaults, `soft-all` with `log τ` on `llj`. The `soft-all` + `1/τ²` readings above
name the map the probe ran when they were taken, and the arm the unsuffixed probe ran when 0.91 was measured (the isotropic,
`log τ` default of that time) is `…_legacy`.

Two three-seed readings did not survive twenty seeds: reversed rungs "4–14%
better" (1.01 ± 0.02 at twenty) and the lepton-pair window "worse than the
shape's floor alone". Three seeds do not set a rule; read a rung-to-rung or
arm-to-arm difference against a measured spread, as `AGENTS.md` requires.

## Three legs or more draw `log τ`

MadEvent takes `1/τ²` at any number of legs. Here `auto` takes it on two and the
logarithm from three on ([decision](../sprints/v06-backlog-sweep/decisions/P24-log-tau-from-three-legs-on.md)).
A particle that a decay chain decays is one leg, and a card of several
multiplicities goes by its highest. The log line gives the reason.

`1/τ²` seldom reaches high ŝ. A channel whose cross section lies there collects too
few accepted points to refine its grid, and keeps missing it. Weak-boson
scattering is such a process in the Standard Model, and any operator that grows
with energy makes one. At 13.6 TeV, `mmjj = 100`, `--neval 20000 --niter 8`, fixed
scales, five seeds, with the
[pair-mass bound](hadronic-tau-y-sampling.md) on ŝ in place (S/N is effective
points per point kept):

| Subprocess | S/N, `log` | S/N, `1/τ²` | σ, `log` | σ, `1/τ²` |
|---|---|---|---|---|
| `g g > t t~ g` | 0.29 | 0.28 | 1346.2(1.6) pb | 1343.1(1.7) pb |
| `g g > t t~ g g` | 0.026 | 0.024 | 710.1(1.6) pb | 709.5(1.4) pb |
| `u d > u d z QCD=0` | 0.41 | 0.31 | 3.139(2) pb | 3.124(5) pb |
| `u u > z z u u QCD=0` | 0.12 | 0.053 | 0.6011(9) fb | 0.6050(29) fb |
| the same, a dominating quartic operator | 0.12 | 0.003 | 3.133(4) pb | 3.075(30) pb |
| `u u > d d e+ mu+ ve vm QCD=0` | 0.005 | 0.0001 | 3.01(2) fb | 2.49(11) fb |
| the same, a quartic operator's interference | 0.003 | refused on 4 of 5 | −0.188(5) fb | (one seed) |

The errors are the scatter of the five seeds over √5. The price is on neutral
processes whose |M|² is slow: under `1/τ²` more points fail the cuts, which is cheap,
and `g g > t t~ g g` reaches one error in about 0.68 of the time.

Two alternatives lose. Drawing τ from the even mixture of both maps keeps most of
either's gain, but on the interference row its S/N is a third of `log`'s (read
before the pair-mass bound). A line at
four legs misses the three-leg rows, where `1/τ²` costs a factor 1.8 to 4 with an
operator.

## Under `1/τ²`, the setup probe draws τ logarithmically

`ProtonIntegrand::probe_scale` checks at setup that some cut-passing point
clears the factorisation-scale floor. Drawing through a `1/τ²` map crowds the
probe at `ŝ_min`, so a card whose support is only partly below the floor read
as wholly below it and was refused. The probe asks about support, not sampling,
so it always uses the `Log` map (`proton.rs:1846`), and
`both_tau_maps_integrate_a_known_function` (`proton.rs:3122`) pins both maps'
Jacobians against `∫ τ^(−1/2) dτ/τ` to 0.2%.

## MadEvent's maps, and what is still open

MadEvent's generator is the same recursive 2-body decomposition and
importance-samples by analytic `transpole` maps and pre-warped VEGAS grids
(`setgrid`). It has **no** shaped decay angle (flat `cos θ`, `φ`), uses `1/τ²`
unless a resonance spans the final state, and alternates beams on a t-channel
chain (`tstrategy` ping-pong) for ladders of three or more transfers with
massless ends.[^n37-survey] The full survey is
[references/codebases/madevent-phase-space-maps](../references/codebases/madevent-phase-space-maps.md).
Open items it named:

- ping-pong rung order for ≥ 3-rung ladders
  ([backlog](../backlog/performance/tchannel-pingpong-for-three-rung-ladders.md));
- a one-sided `1/E_g` shape for `q* → q g`, and llj's `1/(ŝ − ŝ_rest)`
  soft-gluon structure on the spine's remainder invariant, which would be a
  second channel per spine rather than a change to an existing draw
  ([backlog](../backlog/performance/soft-gluon-map-shapes-missing.md));
- MadEvent bins each invariant on the absolute dimensionless invariant, where
  this code bins the window-relative position
  (refused: [the joint seam design](sampler-and-map-seams.md#decisions), D2); the
  per-channel grids are [phase-space/per-channel-vegas-grids](per-channel-vegas-grids.md).

[^n37-survey]: Note 37 §1: MadEvent's maps against ours, at the pinned tree.
[^n37-s3]: Note 37 §3: fixed-beam evaluations to 0.1% and the `ee_to_mumua` row.
[^n37-s6]: Note 37 §6: the twenty-seed hadronic measurements, the rules and the two cells held back at the time.
[^n37-dec]: Note 37 §4: the soft-emission rule, and the unregulated map not adopted.
[^n37-s5]: Note 37 §5: the choices as flags, banked in the artifact, `MapChoices::LEGACY`.
