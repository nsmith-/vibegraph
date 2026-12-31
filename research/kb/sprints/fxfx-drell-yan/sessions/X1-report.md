---
type: Session Report
title: "X1 report: the FxFx clustering walk and its scales"
description: "The walk to 2→1, matched partons, scales and Sudakov intervals, checked against closed forms, the pinned cluster.f and every record of R3's dump; the frame matters; the round-off tie is rare and mostly harmless."
status: draft
tags: [nlo, fxfx, merging, clustering, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: code, resource: "https://github.com/nsmith-/vibegraph/commit/f6358eceb78bb8ee6361d5763617a6bb7202f236", title: "f6358ec: the FxFx clustering walk and its scales"}
  - {id: second, resource: "https://github.com/nsmith-/vibegraph/commit/1b0fa16eb17d50831898bfef42100baca5ee46fa", title: "1b0fa16: one interval type, the frame, and R3's points"}
  - {id: s3, resource: "S3-report.md", title: "S3: FxFx in aMC@NLO and Pythia 8"}
  - {id: design, resource: "../../../pipeline/nlo-fxfx-design.md", title: "FxFx merging: the design"}
---
Brief: [X1](X1.md). Built: `vibegraph-lib/src/nlo/fxfx/{mod,cluster,scales,tests}.rs`
and the comparison data in `vibegraph-lib/tests/data/fxfx_clustering/`.

All 105 records of R3's `points.json` agree, from the diagrams to the Sudakov
factor (`vibegraph-lib/tests/fxfx_points.rs`). The dump found one error of mine,
the frame (next section), which the earlier oracles had passed.

`cluster.f` below is `Template/NLO/SubProcesses/cluster.f` of the pinned tree
(`b7687064`), "the pin" is that code.

# Signatures

```rust
// nlo::fxfx::cluster
Species::new(&EvaluatedModel, maxjetflavor: i64) -> Species
Topologies::new(&ChannelSet, Species, bwcutoff: f64) -> Result<Topologies, FxfxError>
Topologies::cluster(&self, &[[f64; 4]], channel: Option<usize>) -> Result<Clustering, FxfxError>
Topologies::relabel(&self, &Clustering, topology: usize) -> Option<Clustering>
struct Clustering { merges: Vec<Vertex>, core: Vertex, topology: usize,
                    remaining: Vec<usize>, resonances: Vec<(u32, i64)>, .. }
Clustering::tied(&self) -> bool
struct Vertex { legs: u32, scale: f64, measure: f64, pdg: [i64; 3] }

// nlo::fxfx::scales
FxfxScales::new(&Topologies, &Clustering, Kinematics) -> Result<FxfxScales, FxfxError>
enum Kinematics { S, H }
struct FxfxScales { matching: Vec<Matching>, central: f64, nodes: Vec<f64>,
                    factorisation: f64, sudakov: Vec<LineInterval>,
                    start: Option<usize>, skipped: Option<usize> }
FxfxScales::renormalisation_scale(&self, born_power: u32) -> f64   // floor 2 GeV
FxfxScales::factorisation_scale(&self) -> f64                      // floor 2 GeV
FxfxScales::lowest(&self) -> f64                                   // min(μ_0 … μ_n)
// LineInterval and ColouredLine are X2's, in nlo::fxfx::sudakov
enum Matching { Colourless, Matched, Unmatched }                   // .code() = 0, 1, -1
with_soft_parton(&[[f64; 4]], &[Matching], i_fks: usize) -> (Vec<[f64; 4]>, Vec<Matching>)
```

- `ChannelSet` is `derive_channels(..)?.set` of the process's own diagrams: one
  `Topologies` for the Born, one per real process. Build once per process.
- **Sudakov:** `event_exponent(&scales.sudakov, &flavours, &alpha_s)` takes the
  list as it is.
- **Cut:** `lowest()` against `ptj`; the jets are the coloured legs whose
  `matching` is not `Unmatched`; for S use `with_soft_parton` first. Leg `i` of
  the event is `matching[i − 2]`.
- **Matching:** `lowest()` of the S kinematics is `shower_S`, of the H kinematics
  `shower_H`. `renormalisation_scale` takes the Born's power of `α_s` for both.
- **Momenta: beams first, S and H both in the centre-of-mass frame of the Born
  event.** That is what `nlo::fks::map` returns. The partonic centre of mass of
  the real event is wrong for an emission off a beam.

# The dump: what it showed

**1. The frame matters.** I boosted every event to its partonic centre of mass.
aMC@NLO clusters the real event in the frame of the *Born's* centre of mass: on
all 14888 sampled points where the two differ, the boost is the one of the FKS
mapping to 1e-7. A gluon prefers the beam it follows by the sign of its `p_z`, so
the frame can change its beam and with it the later scales. My version moved a
scale by more than 1e-5, or changed `n`, at 129 of 10491 one-jet and 270 of 12148
two-jet H points. Momenta are now taken as given. My 440 events were all in the
partonic centre of mass, so that comparison could not see it.

**2. Outside ties, everything agrees.** I repeated R3's run in scratch (variants
`ptj10` and `gluon_lines`, 300 calls per channel) and compared merges, scales and
flags at all 32084 sampled points: no difference without a tie. The committed test
runs on the banked 105 records.

**3. Ties, and R3's statement.** They do not contradict each other. R3's list of
alternatives keeps the order of merges (`cluster_ij`) and re-reads it under each
open topology (the `ALT` loop of the dump patch), so it never tries the other end
of a tie. R3's "all agree" is right for the topology choice and says nothing about
ties.

| Sampled points | Points | Tied | MadGraph took the other end | of these `μ_F` moves > 0.5% | flags differ |
|---|---|---|---|---|---|
| 0j S, 0j H, 1j S | 4962 | 0 | 0 | 0 | 0 |
| 1j H | 10491 | 58 | 30 | 0 | 17 |
| 2j S (two gluons) | 4483 | 92 | 39 | 11 | 0 |
| 2j H (two gluons) | 12148 | 157 | 88 | 15 | 10 |

- **My first report overstated it.** `n` differs at every one of the 39 S points,
  but at most of them the extra `μ_1` equals `μ_0`, so `μ_R`, `μ_F` and the factor
  are the same number. The applied `Δ` never differs (it is capped at 1 on both
  ends at all of them).
- Points, not cross section. By `|weight|` of the Born rows, passing all cuts, ties
  carry 0.12 ± 0.04% of the two-gluon Born, and half of that is the other end. One
  seed, one process.
- With one jet the scales never move; the flags do, for a quark that one end calls
  matched and the other not. That enters the jet count of the cut.
- The banked file holds one tie (`ptj30`, `u ū`, H 1), taken from the other end,
  with the same scales and flags. It is compared in everything but the merges.
- I see no reason here against the fixed rule; its effect on a merged sample was not
  measured.

**4. `μ_R` and `μ_F` of each term.** All 310 weight rows agree. The real term and
the three Monte Carlo rows (types 1, 11, 12, 13) use the scales of the H
kinematics, **also where they are part of an S event**; everything else uses S.

**5. The exponents** agree to 8.6e-6, all of it MadGraph's interpolated `α_s`: R3's
integration gives 7.6e-7 with that table and 8.6e-6 with the smooth curve.

# Decisions

1. **`channel: None` makes the result a function of the event.** The pin takes
   the required resonances from the integration channel, and prefers its topology
   at the end. With `None`, the first topology that has a resonance on shell says
   what is required and the first remaining one labels the result. `Some(channel)`
   follows the pin, for comparing with a dump. For Drell–Yan it makes no
   difference: over 7 processes with 0 to 3 partons, `m_ll` from 20 to 300 GeV,
   S and H, all 95200 event-and-channel pairs gave the scales of `None`.
2. **The topology choice is recorded** (`remaining`), and does not matter for
   Drell–Yan: those left differ in the photon or `Z`. Every remaining topology
   gave identical scales and flags in all 2020 cases with a choice.
3. **Ties up to round-off have a rule**, which the brief's "first minimum on a
   tie" does not cover; see the first item of the next section.
4. **Hadron beams only.** `dj_clus` and `DJB_clus` have a second form for lepton
   beams, which is not implemented.
5. **An extra oracle**, the pin's own routines compiled with a small driver
   (`regenerate.sh`, needs gfortran and the submodule; the test itself needs
   neither). R3's dump has no two-parton Born, and this reaches it.
6. `kt.rs`: `dj_hadronic` is split out of `dj`, and `boost`, `constr`, `rotate`,
   `Rotation`, `fortran_sign`, `BOOST_FLOOR` are visible in the crate. No
   arithmetic changed.
7. **One interval type, X2's.** `SudakovInterval`, `LineKind` and my
   `ColouredLine` are gone; `scales.rs` builds `sudakov::LineInterval`. The rule
   `max(q1, m)` is now in the Sudakov module only. **X2's file is unchanged.**

# What the pin does that the design should know

- **A tie that round-off decides.** When the pair has been merged *onto a beam*
  and two massless partons are left, they are back to back: parton `a` with its
  beam and parton `b` with the other have the same scale to the last digit, and
  the pin's strict `<` picks by round-off. The choice can be physical: one end is a
  splitting of two external legs and can be the start vertex, the other contains
  the pair and cannot, so `n`, `μ_F`, `μ_R` and the Sudakov factors can differ. It
  needs both partons' `p_T` above the pair's `m_T`. Here scales within `1e-9` tie
  and the merge of fewer external legs wins; `tied()` reports it. In the sample
  below, 52 of 440 events tied (pure QCD processes included, where the last step
  always ties) and in 26 the pin took the other end.
- **On those points the H scales do not tend to the S scales** when the extra
  gluon goes soft: any recoil or mass, however small, decides the tie. The real
  term takes `Δ_H` and its counterterms `Δ_S`, so the cancellation is incomplete
  there. It starts at two partons in the Born. Elsewhere the limit holds (tested).
- **The pair merged onto a beam gets `√|t + m_ll²|`, not `√(m_ll² − t)`**.
  `update_cluster_scales` picks its two momenta by the position of the coloured
  lines in `cluster_pdg` (incoming line first), but `p_inter` holds the outgoing
  line first, so it multiplies the mother with the pair. Mirrored; needs a Born or
  real event with two or more partons.

# Corrections to S3

| S3 | The pin |
|---|---|
| 2.2: the Born is clustered on `p1_cnt(:,:,0)` | on `p_born`, without the FKS parton (`cluster_and_reweight`). The zero-momentum parton exists only for the cut. The brief's item 4 has the same slip; hence `with_soft_parton` is separate from the walk. |
| 2.2: a vertex with two coloured lines gets `√(2|p_a·p_b|)` | not for a pair merged onto a beam, above |
| 2.2: a light line against a heavy one gives the light one's `m_T²` | `× (1 + 10⁻⁶)`; "heavy" is ≥ 1 GeV for `maxjetflavor` 4 and ≥ 3 GeV for 5; and a line with no `p_T` gives 0 |
| 2.2: after a beam merge, boost and rotate | only if the new `ŝ` exceeds 100 GeV² |
| 2.2: for `q g → q Z` "the pair is first merged to `V`" | only if `m_ll < p_T(q)`. Otherwise the quark goes to its beam first, so an unmatched quark also needs `p_T(q) > m_ll`. |
| 2.2: merged mass | the pair mass if the *last pair measured* in that step is a required resonance, not if the merged one is. It moves scales with two resonances; none for Drell–Yan. |
| 2.3: the start vertex needs all its final-state legs matched | one fewer than its number of legs, so of a final-state pair one is enough |
| 2.3: three legs only if they contain the skipped vertex | also while none has been skipped yet. By reading: no event of mine reaches it, and with light partons I see no history that does. |
| 2.3's table | misses the 0j H row with an unmatched quark: `μ_R = μ_F = √ŝ`, `n = 0` |

S3's other rules of 2.2 and 2.3, and the two-parton row "read only", are
confirmed.

# Oracles

In `nlo/fxfx/tests.rs` unless named, all hermetic.

| Test | Against | Cannot see |
|---|---|---|
| `drell_yan_without_partons_…` | `m_ll`, 200 events | which of several equal scales is used |
| `drell_yan_with_one_parton_…` | closed forms for S and H, matched and unmatched, 4 processes × 500 | gluon lines, a second emission |
| `two_gluons_off_the_beams_…` | `p_T` from Gram determinants, running maximum, lines and intervals | final-state splittings |
| `the_walk_and_its_scales_…` | the pin's `cluster` and `Reweighting`: 440 events, 14 processes, up to 3 partons, massive lines, two resonances; 414 compared, every field to 1e-9 | the topologies (given to both sides) |
| `a_soft_gluon_…` | H of Born + soft gluon = S of the Born | hard emissions; tied points (left out) |
| `identical_partons_…`, `a_longitudinal_boost_…` | invariance; boosts that turn no line around | anything invariant |
| `the_frame_given_…` | a gluon's beam in two frames | which frame is MadGraph's |
| `madgraphs_points_…` (`tests/fxfx_points.rs`) | R3's 105 records: number and labels of the open topologies, merges, scales, flags, cut's parton count and scale, intervals, `Σ`, `E1`, caps, `μ_R`, `μ_F` per weight row | massive lines, final-state splittings in S, the jets themselves; `Σ` below 4.7 GeV |
| `the_choice_of_topology_…` | every remaining topology and every channel | — |
| `the_z_is_required_…`, `the_renormalisation_scale_…`, `the_soft_parton_…`, `bad_input_…`, `the_pin_input_…` | hand values; the topologies stored with the data are the derived ones | — |

The comparison with the pin found one error the closed forms had passed: a
colourless vertex raised the running hardness.

## Mutations

Each is one edit, run against all of the tests above.

| Mutation | Fails |
|---|---|
| core hard scale without its factor 2 | 0 partons, 1 parton, two gluons, pin |
| core hard scale not revised | 1 parton, two gluons, pin |
| pair mass halved | 1 parton, pin |
| no boost after a beam merge | two gluons, pin |
| `μ_n` the vertex's own scale, not the running maximum | two gluons, pin |
| H skips nothing | soft gluon, 1 parton, pin |
| strict `<` on a tie | boost, soft gluon, exchange, pin |
| photon coloured | choice of topology, pin |
| cutoff not multiplied by the width | `Z` required |
| `μ_0` with the wrong power in `μ_R` | renormalisation scale |
| soft parton one place early | soft parton |
| finiteness not checked | bad input |
| pair on a beam with `√(m² − t)` | pin only |
| start vertex needs every leg matched (S3's rule) | pin only |
| light–heavy arm of `dj` removed | pin only |
| pair mass for the merged resonance, not the last measured | pin only (two resonances) |
| three legs only with the skipped vertex (S3's rule) | **none** |

The last one survives: the branch is copied from the source and not tested.

Second round, against the tests as they are now:

| Mutation | Fails |
|---|---|
| the walk boosts to the partonic centre of mass itself | frame given, points |
| every interval starts at `μ_1` | two gluons, pin, points |
| gluon line classed as a quark | two gluons, pin, points |
| `lowest()` the last `μ`, not the smallest | renormalisation scale, points |
| `μ_R` without `μ_0` for a Born without `α_s` | 0 partons, 1 parton, renormalisation scale, points |
| `μ_F = μ_0` | 1 parton, two gluons, pin, points |
| H skips nothing | soft gluon, 1 parton, pin, points |
| strict `<` on a tie | boost, exchange |
| `E1` without the lower integral (X2's module) | points, of the tests in this file and `nlo::fxfx`; X2's were not run |

# Gates

All on `1b0fa16`, whose Rust is what is handed over:

| Command | Result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo test --workspace --no-fail-fast` | 92 suites, 2984 passed, 0 failed, 38 ignored |
| CI's hermetic job, `cargo test --locked --workspace --no-fail-fast`, second worktree, submodule directory empty | the same counts |
| `python3 scripts/kb.py lint` (`pixi` is absent here) | 0 errors |

**Not run:** the `extended-validation` gates `validate_kt_cluster`, `validate_mlm_dumps`,
`validate_mlm_records` and `validate_scales`. They need the pinned reference bundle,
which is not in this container; the manager decided against fetching it here and runs
the four on the merged tree. Until then the hermetic `coupling::cluster` tests are the
only evidence that the leading-order walk did not move.

# For downstream sessions

- **Not compared with the dump:** `reference_scale` and the prefactors, which
  belong to the matching.
- **S events take H scales in their Monte Carlo terms**, item 4 above.
- `derive_channels` merges diagrams into configurations; the NLO exporter writes
  one per diagram. The allowed merges are the same, the numbering is not.
- Leg order is free as long as momenta and process agree; aMC@NLO's own is not
  always leptons first (`u g > u e- e+`).

# Found

- The round-off tie and the `√|t + m²|` scale above are, as far as I can tell,
  unreported errors of MadGraph. Nothing was sent upstream. The manager should
  decide whether the merged mode keeps both; the second is one line here
  (`revise_scales`).
- The `_comment` of `points.json` says "momenta in the partonic centre of mass".
  For the H records of an emission off a beam they are in the Born's.
