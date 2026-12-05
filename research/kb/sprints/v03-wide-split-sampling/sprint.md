---
type: Sprint
title: "Sprint M: the first v0.3 sprint, wide-split sampling and CMS production output, with a v0.2.4 patch"
description: "Wide-split sampling (the γ+4j under-training, the floor and survey schedule, one MLM matrix element per point) and CMS production output (stored unweighting maxima, flat unit weights), plus two silent fixes backported as v0.2.4."
status: stable
active: false
tags: [v0.3, v0.2.4, sampling, multichannel, mlm, unweighting, cms-gridpacks, simshop, sprint-m]
generated: {by: claude-code/claude-opus-5-5, at: 2026-11-29}
sources:
  - {id: split, resource: "../../decisions/v03-branch-after-v023.md", title: "The v0.3 line splits from main at the v0.2.3 tag"}
  - {id: branches, resource: "../../tooling/release-branches.md", title: "Release branches and backports"}
  - {id: l, resource: "../v023-orders-majorana-timeouts/closeout.md", title: "Sprint L record"}
---
## Goal and scope

v0.2.3 is tagged at e4102398, and `release/v0.2` is cut there. `main` is
v0.3 development. The user set this sprint's scope on 2026-11-29:

- **Theme 1, wide-split sampling.** The sampler work the 2026-11-23 decision
  schedules first after the split, plus the γ+4j under-training found after
  the v0.2.3 tag. It fixes simshop's MLM production timeouts and the CMS 4-jet
  deficit.
- **Theme 3, CMS production output.** Stored unweighting maxima and flat unit
  weights, the two high items on how `generate` writes CMS samples.
- **Two silent wrong answers and one refusal, fixed on main and backported**
  to `release/v0.2` as v0.2.4: artifacts blind to UFO-reader changes, the
  squared order an amplitude-order `==`/`>` implies, and scale choice 3 at
  hadron beams (added 2026-11-30).

Out of scope, by the same ruling: lane batching (and its `Real`-mask design
session), and physics coverage (Majorana decay chains, the complex-mass
scheme, 7-gluon helicity memory).

The decision record's rule that lane prerequisites land "before the split"
no longer applies: the split happened without them. Lane work now lands on
`main` whenever it is scheduled, and the MLM one-matrix-element change below
still has to land before it.

## Exit criteria

- Every claimed item's `closes_when` holds, with its oracle measured on the PR
  head, not inferred.
- v0.3 may change sampler draw order. Every banked σ line that a PR's change
  can reach is re-read under the multi-seed criterion (≥5 seeds, unweighted
  mean, spread and seed χ²/dof), and the `banked` reference is re-recorded in
  the same PR, with old and new values in its description. Lines a change
  cannot reach stay bit for bit.
- Cards 232 and 252 read within 2σ of MadGraph per multiplicity over 5 seeds
  (`sampler-under-trains-thousand-channel-multiplicities`), and the 4-jet known
  issue is re-measured.
- v0.2.4 is tagged on `release/v0.2` with the two backports, after its own CI
  and the non-publishing dispatch.
- v0.3.0 is tagged on `main` at the end of the sprint, without lane batching
  (user ruling 2026-11-30), so simshop and the batch campaign get the sampler
  and output changes. Its notes list the v0.3 format changes (stored maxima,
  the UFO-reader version) under Upgrading.

## Sessions

Two sprint sessions and the validator, as in sprint L
([session roles](../../workflow/session-roles.md)):

- **`vg-sprint-M-sampler`** (performance-dev, Opus): PRs S1–S5, in order.
- **`vg-sprint-M-output`** (feature-dev, Opus): PRs O1–O5, then O6
  (validation-dev).
- **`vg-validator`**: every multi-seed ladder (≥10-seed cost × variance), the
  cards 232/252 gates, campaign-card timings and batch runs. Requests go through
  `vg-router` to `vg-planner`, naming branch, head SHA, cards, seeds and the
  expected answer. Batch time is approved by the user.

Each sprint container runs fmt, clippy, the hermetic suite and the touched
banked targets, one heavy job at a time. Every PR is based on `main`; none is
stacked. The two sessions touch different code (S: `budget.rs`, `proton.rs`,
the MLM integrand; O: the artifact, `generate`, the UFO reader and orders), so
`vg-planner` merges them independently, checking that no merge lands under a
`banked` run in flight.

## Sampler PRs (vg-sprint-M-sampler)

### S1: measurement before change (`sprintm-sampler-diagnostics`)

| Item | Pri |
|---|---|
| `vegas-chi2-per-dof-overflows-on-wide-splits` | medium |
| `convergence-report-lacks-iteration-split` | low |
| `survey-and-trained-estimates-not-compared` | medium |

The later PRs are judged by these numbers, so they land first.
- A run-level χ²/dof across kept iterations, from each kept iteration's own
  total, replacing the mean of per-channel values.
- A per-iteration record: each kept iteration's own σ ± δσ, per-channel points,
  accepted points and floors, and the floor-bound count. State which count the
  channel `neval` field carries.
- Each multiplicity's α-survey estimate beside its trained σ, with a warning
  when they differ beyond their combined errors. Its test is a constructed
  integrand whose trained grids miss a region the survey sampled.
- Output only: σ and grids are bit for bit against main.

### S2: one MLM matrix element per point (`sprintm-mlm-one-term`)

| Item | Pri |
|---|---|
| `mlm-every-group-matrix-element-evaluated-per-point` | medium |
| `mlm-matrix-element-evaluated-twice-per-group` | low |

Lands before any lane work (decision 2026-11-23). The estimator stays unbiased;
the MLM σ and dump gates pass; cost × variance on `pp_to_ll_0j2j_mlm` against
the per-group sum is recorded over ≥10 seeds. If the per-group sum wins, the
measurement goes in the MLM cost concept and the item closes that way.

### S3: the floor and warm-up schedule on wide splits (`sprintm-floor-schedule`)

| Item | Pri |
|---|---|
| `target-runs-pay-six-channel-floor-iterations` | high |

The warning first (minimum wall time the stop rule implies, after warm-up 1).
Then a schedule change for wide splits, judged on the MLM σ rows and a
1068-channel GJ or TT card, with cost × variance over ≥10 seeds.

### S4: the α-survey budget (`sprintm-survey-budget`)

| Item | Pri |
|---|---|
| `alpha-survey-spends-240k-points-per-part` | medium |
| `adapt-survey-bounds-untested-at-hundreds-of-channels` | low |

Budget survey points across parts with a per-part floor, and make the 40000
cap channel-count-aware if the n_survey ∈ {10k, 40k, 160k, 640k} experiment
says so. It also explains card 232's equal 25% survey split (recorded in the
4-jet item).

### S5: the γ+4j under-training (`sprintm-wide-split-training`)

| Item | Pri |
|---|---|
| `sampler-under-trains-thousand-channel-multiplicities` | high |
| `four-jet-photon-cards-confidently-low-at-campaign-budget` | high |

After S1–S4, which may already move it. The candidate levers, in the order the
data weight them: an accepted-point floor that scales with channel count,
re-allocation during training, survey sizing, forward-jet channel coverage.
Judged per multiplicity against each gridpack's own `results.dat` survey, over
5 seeds on `vg-validator`. `channel-inverse-map-missing` is in scope only if a
coverage fix needs it.

## Output PRs (vg-sprint-M-output)

### O1: artifacts notice UFO-reader changes (`sprintm-ufo-reader-version`), backported

| Item | Pri |
|---|---|
| `artifact-version-blind-to-ufo-reader-changes` | high |

A model-reader version folded into the artifact compatibility check, with a
known-answer test on an edited toy UFO; a mutation that reverts #178's spelling
fix without a bump fails it. Backported to `release/v0.2` (the format version
there is 25, and the v0.2.x reader has to keep reading v0.2.3 artifacts unless
the reader version says otherwise).

### O2: implied squared orders (`sprintm-implied-squared-orders`), backported

| Item | Pri |
|---|---|
| `amplitude-order-equality-implied-squared-order-unset` | high |

Reproduce MadGraph's derived squared-order defaults for `==` and `>`, or refuse
the case by name; a test pins `p p > t t~ QED==0` against MadGraph's derived
orders. Backported.

### O3: unweighting maxima recorded at integrate (`sprintm-stored-maxima`)

| Item | Pri |
|---|---|
| `integrate-records-unweighting-maxima` | high |

`integrate` records each channel's unweighting maximum; `generate` uses it
without scanning unless asked; a changed truncation is re-derived or refused by
name; a statistical gate compares stored-maxima samples with fresh-scan ones
(σ̂ pull, overweight share). This is an artifact format bump on v0.3.

### O4: flat unit weights (`sprintm-uniform-weight`)

| Item | Pri |
|---|---|
| `uniform-unit-weight-cms-samples` | high |

After O3, on the same maxima. One weight across all parts and flavour channels,
selected per gridpack and recorded in `gridpack.json`; σ and per-channel shares
agree with the buffered sample statistically; the efficiency cost per extra
factor of scan points is measured.

### O5: scale choice 3 at hadron beams (`sprintm-hadron-scale-3`), backported

| Item | Pri |
|---|---|
| `hadron-beam-scale-choice-3-refused` | high |

Added by the user on 2026-11-30, with a backport to v0.2.4. A pp squared-order card
with no run card gets `dynamical_scale_choice = 3` from the #168 defaults and is
then refused at hadron beams (measured: `p p > t t~ QED^2==2`). MadGraph7 makes
HT/2 its default. The oracle is a banked MadEvent 3.7.1 pp row selecting
choice 3, regenerated on `vg-validator`, plus a per-event `SCALUP` replay in
`validate_scales`. Independent of O1–O4. Backported, since v0.2.3 advertises
the defaults that select it.

### O6: a banked γ + jets MLM row and a cut-acceptance replay (`sprintm-gamma-jets-banked-row`)

| Item | Pri |
|---|---|
| `gridpack-event-replay-gate-missing` | medium |

Added by the user on 2026-11-30, at γ + 0–2 jets. `validate_mlm_records`
already replays the banked MadEvent MLM samples through vibegraph's clustering,
scales and `<totfact>`, but no banked row has a photon, an HT window or a
photon–jet ΔR cut, and the test never asks whether vibegraph's cuts accept
MadEvent's events.
- **The row.** A MadEvent 3.7.1 run of `p p > a j` + 0–2 jets, MLM-matched,
  with card 252's cuts (HT window, `draj`, `pta`, `ptj = xqcut` through
  `auto_ptj_mjj`) and `use_syst = T`, generated on `vg-validator` with a seed
  record. It goes into a new `refdata-15` bundle (`refdata-14` carries O5's rows, so v0.2.4 is not held behind O6); publishing the bundle's
  release asset waits for the user's confirmation.
- **The replay.** A cut-acceptance check over every banked event of the MLM
  rows (each event passes vibegraph's compiled cuts), non-vacuous by a cut
  mutation per cut that rejects events and is named as the rejector.
- **The candidate rule.** An event's field passes when the best-matching
  candidate configuration agrees, not every candidate. Matched rows whose
  fields then agree move from reported to gated.
- Integrals and samples for the new row follow the existing MLM rows' modes.

### O7: unit weights with each part drawn at its integrated σ, as the default (`sprintm-default-unit-quota`)

| Item | Pri |
|---|---|
| `stochastic-rounding-refuses-mixed-multiplicity` | high |

Added by the user on 2026-12-03. `generate`'s v0.3 default writes one weight
across every part, channel and process, and draws each part's events in
proportion to the σ the integration established for it. It does not leave the
split to the realised sample, as `--strategy unit` does, and it does not scale
each part to its σ at a different weight, as `buffer` does.
- **Counts.** Part k writes n_k events, each ⌊N·σ_k/σ⌋ or ⌈N·σ_k/σ⌉, drawn by
  systematic rounding with one uniform. Σ n_k = N exactly, and E[n_k] = N·σ_k/σ.
  Multinomial counts were rejected (user, 2026-12-03), since they add variance
  for nothing.
- **What it buys.** Shares pinned to the integration, and parts as independent
  passes. It buys no trials: today's draw picks channels ∝ w_max, so expected
  trials per event are Σ w_max / σ either way.
- **Order.** Events are interleaved: each written event's part is drawn without
  replacement ∝ the parts' remaining quotas, so any prefix of the file is a fair
  sample.
- **Truncation.** 0.003 (user, 2026-12-03), and `integrate` stores its maxima at
  0.003, so the default reads them.
- **Names.** The new strategy is `--strategy quota`, the default. `unit` and
  `buffer` stay. `stochastic-rounding` is refused for one release with a
  pointer to `quota`.
- **Overweights** are written as `⌊r⌋ + Bernoulli(frac r)` copies, as under
  unit.
- **MLM.** Each part's count follows its pre-shower integrated σ, as MadEvent's
  `@N` counts do. The shower's matching veto then removes events at each part's
  own efficiency, and that is what produces the merged σ. Drawing by the
  post-veto σ would apply the efficiency twice.
- **Shards.** Shards of one grid must concatenate to one weight, and that has
  to be checked.
- **The old strategies stay as named flags.** `buffer` keeps the per-part
  normalisation P12 introduced (note 41).
- **The default changes.** The release notes say so, and simshop is told.

### Stretch

`cms-gridpack-export-command` (low), if O3 and O4 land early.

## v0.2.4

O1, O2 and O5 are cherry-picked with `-x` from their squash commits on `main` into
PRs against `release/v0.2`
([release branches](../../tooling/release-branches.md)). v0.2.4's notes list
only those three fixes. The `release/v*` ruleset (user step,
`release-v02-branch-dry-run-and-ruleset`) should be active before the first
backport PR.

## Decisions

- 2026-11-29: scope (themes 1 and 3), two sessions plus `vg-validator`, and the
  v0.2.4 backports of O1 and O2.
- 2026-11-30: O5 joins with a backport; v0.3.0 is tagged at the end of the
  sprint without lanes; O6 joins at γ + 0–2 jets. The |M|² replay at gridpack
  events (`gridpack-event-amplitude-replay-missing`) stays in the backlog.
- 2026-11-30 (planner): O5's two MadEvent rows (`pp_to_ttx_dsc3`,
  `pp_to_zj_dsc3`) go into `refdata-14` and O6's row into `refdata-15`, so the
  v0.2.4 backport of O5 is not held behind O6. The run reads its `.mg5` scripts
  from a named commit on O5's branch. S1's `result.chi2_per_dof` changes
  meaning, so it bumps the result schema version.
- 2026-12-03 (user): S4's survey split is dropped. Card 655's 5+5 seeds show it
  saves about 11 s a run and adds a cap-out risk. The user's principle is
  recorded in `phase-space/multichannel.md`: start conservative, build
  confidence over the iterations, and get speed from better maps. O7 joins: unit
  weights with per-part draws at the integrated σ become v0.3's default
  `generate` strategy.
