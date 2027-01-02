---
type: Sprint
title: "Sprint P: backlog sweep for v0.6, run through cloud sub-sessions"
description: "Forty-seven backlog items in four waves: production maxima, CMS refusals, physics defects, memory, reporting and CI guards. One orchestrator, one PR at the end, one early request to the validator."
status: draft
active: true
tags: [v0.6, backlog, orchestration, cms, unweighting, refusals, memory, sprint-p]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-01}
sources:
  - {id: user, resource: "../../decisions/pr-per-backlog-item.md", title: "User's instructions of 2027-01-01: sub-sessions, one bundled PR, validator work last or not at all"}
  - {id: o, resource: "../v041-campaign-blockers/closeout.md", title: "Sprint O record"}
---
## Goal

Close as many of the items below as their `closes_when` allows, in one PR to
`main`. The user asked on 2027-01-01 for a sizeable sprint run through cloud
sub-sessions, and left the choice of items to `vg-planner`.

The items were chosen because their closing evidence can be produced on a cloud
machine: hermetic tests, MadGraph references built on the spot, cross sections
over seeds, instruction counts and peak memory. Eight of the ten open
high-priority items are in; the other two are under
[Not in this sprint](#not-in-this-sprint).

**This table is the claim** (there is no draft PR). How the sprint runs is in
[cloud sub-sessions](../../workflow/cloud-sub-sessions.md).

## Sessions

The orchestrator writes each brief (`sessions/<ID>.md`) from the items' files.
It may split, merge or reorder sessions, and records why in `log.md`. "Files"
names the area a session owns while it runs; two sessions that share one do not
run at the same time.

### Wave 1: independent of each other

| ID | Items | Files | Agent |
|---|---|---|---|
| G1 | `hygiene/ci-never-compiles-extended-validation-targets`, `hygiene/feature-gated-test-code-not-compiled-in-ci`, `hygiene/ci-does-not-refuse-tracked-ignored-files`, `hygiene/release-latest-flag-unset-across-lines`, `hygiene/build-sh-reports-success-without-results`, `validation/madevent-generators-accept-empty-results` | `.github/`, `validation/madgraph/*.sh` | hygiene-dev |
| G2 | `validation/selector-signed-constraint-arms-untested`, `validation/split-signed-m2-sites-untested`, `validation/transfer-bound-products-not-hermetically-tested`, `validation/chirality-exchange-has-no-hermetic-oracle`, `validation/validation-report-collator-thinly-tested` | tests only, `validation-report/` | validation-dev |
| R1 | none: banks amplitude references for D1, V1 and A1 | `validation/` tables and generators | validation-dev |
| R2 | none: banks cross sections and per-event cut decisions for T1, K1 and V1 | `validation/` tables and generators | validation-dev |
| M0 | design only, for `feature/stored-maxima-scan-chosen-once` **(high)** | a design concept | feature-dev |
| M2 | `feature/process-zeroed-by-cuts-not-flagged`, `hygiene/weight-scan-warning-counts-vanishing-channels-as-lost`, `feature/result-record-embeds-every-configuration`, `feature/sampled-point-fault-refused-only-at-end` | `vibegraph-cli/src/{integrate,generate,output}.rs`, `generate.rs`, `multiplicity.rs` | feature-dev |
| M3 | `performance/zero-weight-integrand-runs-to-point-cap`, `validation/vegas-printed-chi2-overflows` (split from M2) | `vegas.rs`, `stats.rs`, `support.rs`, `budget.rs` | performance-dev |
| U1 | `feature/ufo-antiname-without-anti-entry-unresolvable`, `feature/ufo-dict-propagator-without-key-0-ignored`, `feature/ufo-parameter-under-loop-or-try-ignored`, `hygiene/ufo-optional-files-and-running-py-unchecked`, `hygiene/cli-pdf-tests-resolve-cvmfs-sets`, `hygiene/pdf-refusal-tests-find-sets-on-cvmfs-hosts` | `ufo/`, PDF-set resolution and its tests | hygiene-dev |
| C1 | `validation/ladder-draw-branches-on-rounding-residue` **(high)** | `phase-space` maps | validation-dev |
| S1 | `validation/two-to-six-scale-spectrum-offset-vs-madevent` **(high)** | `coupling/cluster/`, diagnosis first | validation-dev |
| S2 | `validation/ee-to-wpwm-angular-shape-disagrees-with-madgraph-sample` **(high)** | `validate_samples`, diagnosis first | validation-dev |
| X1 | `validation/fixed-beam-reweight-audit-names-wrong-cause` | `reweight/` | validation-dev |
| H1 | `performance/helicity-expansion-exceeds-memory-on-seven-gluon-sets` **(high)** | `helas/eval/` | performance-dev |

### Wave 2: needs something from wave 1

| ID | Items | After | Files |
|---|---|---|---|
| M1 | `feature/stored-maxima-scan-chosen-once` **(high)** | M0 decided by the orchestrator; M2 merged | `integrate.rs`, `generate.rs`, `artifact.rs` |
| T1 | `feature/shat-floor-ignores-mmnl` **(high)**, `feature/zero-tau-floor-refuses-finite-cross-sections` | R2, M2 | `cuts.rs`, `proton.rs` |
| K1 | `feature/misset-cut-unimplemented`, `feature/photon-isolation-ptgmin-unimplemented` | R2, T1 | `cuts.rs` |
| D1 | `feature/majorana-in-decay-chain-refused` **(high)** | R1 | `diagrams/chain.rs` |
| V1 | `feature/onshell-veto-on-decay-refused`, `feature/onshell-veto-lists-differing-per-line-refused`, `feature/onshell-veto-with-pairing-weighted-cut-refused` | R1, R2, D1 | `diagrams/check.rs`, `onshell.rs` |
| A1 | `validation/charged-non-vector-vertices-bind-own-coupling`, `validation/smeftsim-charged-cp-odd-contacts-have-no-row` | R1, U1 | `ufo/mod.rs` |
| I1 | `validation/interference-only-vbs-card-refused-on-effective-sample` **(high)** | M1 | the effective-sample guard |
| E1 | `performance/ssww-enumerate-oom-in-teardown`, `performance/four-jet-enumeration-walk-serial` | D1, V1 | `diagrams/`, `enumerate.rs` |
| P1 | `performance/channels-phase-dominates-five-jet-setup` | H1, T1 | the channels phase |

### Wave 3: needs the validator's cards

| ID | Items | Question |
|---|---|---|
| L1 | `validation/dy1j-low-mass-reads-high` | +9.0% and +7.3% on two Drell–Yan cards at 1–10 GeV |
| L2 | `validation/aqgc-zlepzhadjj-reads-37-percent-high` | +37% on card 195, one seed |
| L3 | `validation/vlferm-4321-to-4b-reads-high` | +4% on four cards, uniform |
| L4 | `feature/decay-chain-without-nested-parentheses-refused` | what MadGraph does with the syntax |

L1–L4 start from diagnosis: build MadGraph 3.7.1's own reference for the card
here, then localise per subprocess. Each ends in a fix, or in an explanation
with its measurement. The CMS cards also serve the clauses of D1, K1, T1, V1
and E1 that name cards.

### Wave 4: close

| ID | Work |
|---|---|
| Y1, Y2 | One hygiene review over the whole diff in two halves (`hygiene-dev`), findings written before edits |
| Z1 | The CI rehearsal on the exact commit the PR opens from |

An intermediate rehearsal also runs after waves 1, 2 and 3.

## Design decisions

**The orchestrator decides, and the user confirms at the close-out** (the
user's rule, 2027-01-01). No session waits for an answer. Decisions expected:

1. **M0's design:** how a maxima scan is requested and stored, and whether
   `generate` may refuse a run instead of writing copies. Signed weights are in
   scope, because `feat-nlo` has them: the maximum is over |w|.
2. **I1's guard:** when a signed card is accepted.
3. Vendoring a UFO model, or adding a dependency.
4. Any other change of a default, or of a number users see for an unchanged
   card.

**Decide from precedent.** Search the bundle for how the same kind of question
was settled: the topic's concept, [decisions](../../decisions/), and the
sprint close-outs, whose user decisions are dated. Recurring ones:
- New behaviour is an option, and the default keeps today's numbers, as
  `identical_decay_pairing` does
  ([concept](../../process/identical-particles-across-decays.md)).
- What is not supported or not validated is refused by name. It never runs
  with a silently different meaning.
- A MadGraph defect is explained and recorded, not emulated.
- A standard primitive comes from a crate (`AGENTS.md`).
- Anything copied in needs its licence checked
  ([licensing](../../tooling/licensing.md)). A small toy model that shows the
  same structure is preferred to a vendored one.

**Record each one when it is made,** as `decisions/P<n>-<slug>.md`, type
`Design Decision`, `status: draft`, `decided_by` the orchestrator: the
question, the options, the choice, the precedent it rests on (or that there
was none), its evidence, what users will notice, and how to undo it. Where
there is no precedent, take the option that is easiest to undo. Keep each such
change in commits of its own, so that one decision can be reverted alone.

**The close-out collects them all** in one section, "Decisions to confirm",
with the ones that change a default, a number, a licence obligation or a file
format first. The PR description links to it. They become `stable` only when
the user confirms them.

## Rules for this sprint

- **The validator is asked once,** in wave 1, from
  [validator inputs](validator-inputs.md). Sessions do not wait for the answer
  unless they are in wave 3. Nothing else goes to it until the sprint's work is
  merged into the integration branch. What then remains is listed in the
  close-out, each line with the item that needs it.
- **Oracle before engine.** R1 and R2 bank what D1, V1, A1, T1 and K1 must
  match, and are merged first. References are small committed tables. A new
  refdata bundle would need a release, so it is avoided.
- **Diagnosis may end without a fix.** An item closes only on its
  `closes_when`. Otherwise it stays open with what was learned added to it.
- **Seeds.** At least five for a σ claim, read by spread and χ²/dof, as
  `AGENTS.md` says.
- **Two format numbers move at most once each,** in the whole sprint: the grid
  artifact (30 now) and the ldjson schema (3 now). M2 and M1 agree on the
  layout before either bumps one. `feat-nlo` takes its numbers from `main`.
- **Wall time goes last.** `four-jet-enumeration-walk-serial` names a wall time
  in its `closes_when`. Measure instructions and CPU here, and put the one wall
  reading on the close-out's list.
- **No lock refresh, no toolchain change, no version bump, no release.**
- **Private data stays private.** The CMS cards come through
  `nsmith-/vibegraph-valdb`, which is private. Cards and models from it are not
  committed here. A reduced card written for a test is fine.

## The NLO branch

`feat-nlo` runs in parallel and will land as one large PR. Its manager asked
for early notice of changes to `integrate.rs`, the run-card reader, the LHEF
writer, and the artifact and ldjson formats. It also modifies nine files under
`ufo/` and `diagrams/{parse,check}.rs`. So the orchestrator sends it one notice
when wave 1 starts (M2, U1), one with M0's design, and one before V1
and A1. Two claimed items, `shat-floor-ignores-mmnl` and
`feature-gated-test-code-not-compiled-in-ci`, carry an added note on that
branch. They close here, and the notice says so.

## Not in this sprint

- `validation/ttx-mlm-record-seeding-scale-unexplained` (high): its closing
  needs dumps that exist only on one Mac, or a new refdata cut, and a decision
  by the user.
- `performance/vbs-signed-cards-held-after-vegas` (high): its closing needs a
  batch run, and I1 comes first.
- Sampler changes that need the full σ regression on CMS cards
  (`vbf-double-peripheral-channel-starved`, `ttz2b-sigma-carried-by-one-point`).
- Items whose evidence is wall time, and everything in NLO's area.

## Exit criteria

1. Every claimed item is closed on its `closes_when`, or is open with this
   sprint's findings in its file and its claim dropped.
2. The hygiene review's findings are fixed or filed.
3. Every session has a report, and every Found entry is filed or declined with
   a reason.
4. The rehearsal passes on the commit the PR opens from.
5. The close-out lists every decision for the user to confirm.
6. The PR is open, its CI has run, and the user has the list of what remains
   for `vg-validator`, ideally empty.
