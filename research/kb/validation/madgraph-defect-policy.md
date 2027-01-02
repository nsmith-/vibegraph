---
type: Design Decision
title: Policy for MadGraph defects
description: "A MadGraph failure or approximation that changes a weight on a supported card is reproduced or refused, or kept as a registered deviation; never silently fixed."
status: stable
tags: [madgraph, defects, parity, policy, decision]
generated: {by: claude-code/claude-opus-5-5, at: 2026-10-09}
verified: [{by: claude-code/claude-opus-5-5, at: 2026-10-09}, {by: "human:nsmith-", at: 2026-10-09}]
sources:
  - {id: n41-15, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/41-mlm-feature-sprint-plan.md#L191-L205", title: "Note 41 §1.5 — MadGraph defects met, and the two-outcome policy"}
  - {id: n41-m1, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/41-mlm-feature-sprint-plan.md#L531-L757", title: "Note 41 M1 — the reweight.f:1138 refusal and the permuted first call found"}
  - {id: n41-m3, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/41-mlm-feature-sprint-plan.md#L1014-L1414", title: "Note 41 M3 — D2 diagnosis and the user's decisions of 2026-09-29"}
  - {id: n41-dec, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/41-mlm-feature-sprint-plan.md#L3490-L3512", title: "Note 41 §5 — decisions settled 2026-09-28"}
  - {id: code-scales, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/vibegraph-lib/src/coupling/scales.rs#L180-L195", title: "coupling/scales.rs — the reweight.f:1138 refusal"}
  - {id: code-manifest, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/validation/manifest.toml#L1272", title: "validation/manifest.toml — pp_to_ll_0j2j_mlm integrals note naming the deviation"}
---

# Policy for MadGraph defects

This crate's target is MadGraph LO parity
([release scope](../decisions/release-scope-lo-mlm.md),
[release scope in brief](../pipeline/release-scope.md)), so a defect in
MadGraph's own code is a question about what "parity" means on the cards it
reaches. The decision:

**A MadGraph defect that changes a weight on a card this crate supports has three
permitted outcomes, and "silently fixed" is not one of them.**

1. **Reproduce it bug-for-bug**, with a comment naming the defect at the site
   that reproduces it.
2. **Refuse the card** (or the card combination that reaches it) with an error
   naming the defect, consistent with
   [unsupported surfaces being hard errors](../pipeline/release-scope.md).
3. **Document a registered deviation** — this crate keeps the corrected
   behaviour — when reproducing is impractical and refusing would refuse a card
   users need. The deviation is measured, its size stated, and it is registered
   where every reader of an affected result sees it: the manifest notes of the
   affected rows, the per-event gates (which report affected events as `info`
   with the reason rather than failing or hiding them), and the defect report
   draft. This outcome was added by the user on 2026-09-29; the policy as first
   written had only the first two[^n41-15][^n41-m3].

Every defect found goes into the catalogue of
[MadGraph defects](madgraph-defects.md) with an upstream report draft
([madgraph-upstream-report-drafts](madgraph-upstream-report-drafts.md)); filing
them upstream is the user's
([madgraph-defect-reports-unfiled](../backlog/validation/madgraph-defect-reports-unfiled.md)).
A defect that changes no weight (grids only, Python systematics, a record-only
field) is catalogued and needs no outcome.

Outcomes 1 and 3 need not exclude each other. Where a defect is easy to
reproduce, the planned `--madgraph-compat` flag
([madgraph-compat-sites-unconditional](../backlog/feature/madgraph-compat-sites-unconditional.md))
lets the user choose: on, the defect is reproduced; off, the more robust
calculation runs. Upstream MadGraph may also fix defects over time, so a
reproduction is tied to the pinned MadGraph version
([oracle pinning](madgraph-oracle-pinning.md)); when the pin moves past a fix,
the reproduction becomes a deviation from the new reference and is
re-decided.

## Two kinds of defect

- **A failure.** MadGraph intends something and its code does not achieve it:
  an operator-precedence slip, a stale index, a truncated constant. The upstream
  report is a bug report. Reproducing it is the default; a deviation needs the
  case that reproducing is impractical and refusing would refuse a card users
  need.
- **An approximation.** MadGraph deliberately chooses an approximation, and
  this project has decided it can do better at no significant cost: the
  dropped interference between pairings of
  [identical particles across decays](../process/identical-particles-across-decays.md).
  The better calculation is a registered deviation when it moves a compared
  result; the upstream ask, if any, is an option or documentation, not a fix.
  An approximation not yet judged worth improving is matched: the fixed quark
  masses and Newton stop of MadGraph's αs evolution and the kT tie-break
  inflation are reproduced today
  ([madgraph-compat-sites-unconditional](../backlog/feature/madgraph-compat-sites-unconditional.md)).

Either kind, where it is cheap to reproduce, becomes a site of the planned
`--madgraph-compat` flag.

## The cases on record

| defect | changes a weight? | outcome |
|---|---|---|
| `reweight.f:1138`: `.not.fixed_fac_scale1.or.fixed_fac_scale2` precedence | yes, only with exactly one fixed μF | **refused** under `ickkw = 1` (`coupling/scales.rs`, the message names `reweight.f:1138`)[^n41-dec] |
| `super_auto_dsig_group_v4.inc:842`: grouped MadEvent's first `setclscales` call reads the unpermuted `PP` while the matrix element reads the permuted `P1` | yes: +1.8 % of `P2_qq_llqq`, ≈ +0.25 % of `pp_to_ll_0j2j_mlm`'s `@2`; on an unmatched default-scale `u q > z u q` grouped vs non-grouped differs by −4.0 % | **registered deviation** "permuted P1": this crate clusters `P1`. Reproducing needs MadEvent's per-channel symmetry permutation, which this crate's channels (its own diagrams) do not carry; refusing would refuse the canonical MLM card. See [the permuted first call](madgraph-permuted-first-call.md) |
| `cluster.f:421`: `checkbw` clears on-shell flags only for the current configuration's propagators, so a later event under another configuration can cluster a pair as a resonance it does not have | can, on a clustered card with α_s in \|M\|² or a PDF. On `uux_to_ccx_emmm_qcd0` it moves `μR` and `SCALUP` on 86 of 10 000 events and no σ (no α_s, no PDF). **Unmeasured on a card whose weight reads the scale.** As an indication, α_s(μR)² on those 86 events changes by a factor 0.84–1.34, +26 % on average, which is +0.22 % over the whole sample | **proposed: registered deviation, to be confirmed by the owner.** This crate clusters each event from its own flags. The flags depend on which events came before, so reproducing them would make a weight depend on event order; refusing would refuse every clustered card with a resonance. See [stale `isbw`](../scales-pdf/cluster-scale-channel-dependence.md#stale-isbw-across-events) |
| `cuts.f:1203-1207`: at `isoEM = T` the electromagnetic isolation sum is compared with the limit of the entry before, the photon's own zero first, so any charged lepton or second photon inside the cone rejects the event | yes: +1.1 % of σ on `u u~ > a e+ e-` once corrected | **reproduced** ([P3](../sprints/v06-backlog-sweep/decisions/P3-reproduce-isoem-nearest-neighbour-rule.md)), in `cuts::isolation::Isolation::electromagnetic_ok` |
| identical particles across decays: one pairing kept, the interference between pairings dropped (`helas_objects.py:4581`); an approximation, not a code bug | yes, about 0.2 % of σ | **registered deviation**: this crate keeps every pairing and the interference; the σ row is compared informationally. See [identical particles across decays](../process/identical-particles-across-decays.md) |
| MadEvent's default survey is sized for speed, and a channel's grid can miss part of it (`g q > t t~ q`: −0.55 % in G2); `hard_survey = 2` is inert when `mmjj > 0.01·(ebeam1+ebeam2)` (`madevent_interface.py:3526`); an approximation, not a code bug | yes, 0.5–1 % of σ | **references banked with `hard_survey = 2`**, the effective survey recorded per run, and rows whose channels still scatter kept `info`. See [default survey bias](madevent-default-survey-bias.md) |
| MadEvent's `smin`, the scale of its `τ` map, can exceed what the cuts allow: a ranked class of cut and uncut members under a single-leg minimum (`setcuts.f:534-566`, `:639-670`), three or more per-PDG codes (`:681`). It then draws the interval between with a probability of about `smin/s`; thin sampling, not a cut | the estimate of a run of ordinary length, with an error that does not show it: −0.6 % and −1.2 % on the two cards measured, at 1 TeV and 500 GeV | **registered deviation** ([P23](../sprints/v06-backlog-sweep/decisions/P23-two-smin-rows-compare-with-madevent-capped.md)): the cards run, and their rows compare with MadEvent runs whose `smin` is capped below the cuts |
| UFO literals printed at seven digits by the Fortran model writer (`gHza` → `GC_303`, 1.2e-8; `gHaa` → `GC_299`, 2.8e-8); an approximation, not a code bug | yes, ~1e-11 relative on amplitudes through the loop-induced h-Z-γ and h-γ-γ vertices | **registered deviation** (decided 2026-10-15, human:nsmith-): this crate evaluates the model's full-precision value, which MadGraph's own Python `model_reader` matches; the affected rows exempt only those graphs' modulus by name and are otherwise gated. See [madgraph-defects](madgraph-defects.md) |
| MadEvent's small-width treatment: a width below `M·1e-6` is floored at `fk_W = M·1e-6` in the matrix element and the Breit–Wigner map's Jacobian is scaled by `fk_W/Γ` (`transpole.f:44-47`); an approximation, not a code bug | σ by under 1.2e-3 without a window (`p p > h z`), and not on a decay chain, where each side measures the `bwcutoff` window in the width it propagates; the lineshape is the floored width's | **registered deviation** (user, 2026-11-04): this crate keeps the model's width in the propagator, the map and the window. See [the small-width treatment](../process/madevent-small-width-treatment.md) |
| `rewgt` reads the final-state `ipdgcl` left by the previous event | only if jet-ness differs between flavour combinations of one `IPROC` | not reached: a census found no such `IPROC` on any banked MLM row |
| `setcuts.f:939-942` duplicate `iforest(2)` test; `banner.py:1706` `setWeightName` | no | catalogued |
| `cuts.f:565` `ktdurham` precedence | CKKW-L only | out of scope (CKKW-L is refused) |
| `addmothers.f`: the colour lines of a diquark between two `ε` vertices, and of a pair of diquarks made by gluons | record only; Pythia 8.312 rejects, hangs or crashes on the events | **registered deviation**: the record is MadEvent's except where Pythia rejects it. See [resonance records](../events/resonance-records.md#where-the-record-departs-from-madevents) |
| `addmothers.f:115` compares `igraphs(1)` to a stale loop index | record only, and unreachable on the banked MLM rows: `vec_igraph` is never 0 on a written event (M0 census) | catalogued |

The permuted-first-call case also shows the outcome's discipline: before the
decision the per-event harness reported the affected events as
`info, permuted P1` without gating on them, and the σ gate carries no allowance
for the deviation. Together with the generic 2 → 4 offset (about +0.33 pb and
+0.6 pb, together about 0.7 % of `@2`) it sits inside 3σ only while this side's
`@2` error stays near the 0.66 pb measured, which the row's manifest note
says[^n41-m1].
A reproducer inside MadGraph alone (`research/upstream/madgraph-grouped-first-call-unpermuted/`)
and the one-line fix (`validation/madgraph/patches/first-call-unpermuted-momenta.patch`)
back the report. A consequence for references: grouped MadEvent references at
`dynamical_scale_choice = −1` whose directories carry non-identity permutations
are biased whether or not they are matched. A census of every banked grouped
row found only `pp_to_ll_0j2j_mlm` affected measurably
([the permuted first call](madgraph-permuted-first-call.md#census-of-the-banked-rows)).

## What this is not

- It is not a licence to diverge. A deviation needs a measurement and a user
  decision; the default is reproduce or refuse.
- Reference-side artefacts that this crate does not compute at all — MadGraph's
  Fortran rounding a UFO literal to seven digits, its `π` truncated to eight
  digits in `AQCDUP` — are not "fixed" by this crate either; they are recorded,
  and the affected comparisons stay informational or compare at the precision the
  reference wrote ([the coupling oracle](coupling-oracle.md)).

[^n41-15]: Note 41 §1.5.
[^n41-m1]: Note 41 M1, the permuted first call found and held as `info` pending the decision.
[^n41-m3]: Note 41 M3, "D2 decisions (user, 2026-09-29)" and R1.
[^n41-dec]: Note 41 §5 (c).
