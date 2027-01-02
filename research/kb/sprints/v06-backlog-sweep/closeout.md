---
type: Sprint Record
title: "Sprint P close-out (draft)"
description: "What the backlog sweep for v0.6 changed, the design decisions for the owner to confirm or reverse, and what is left for the owner and the validator. Written while the last sessions run."
status: draft
tags: [sprint-p, sprint-record, closeout]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: plan, resource: "sprint.md", title: "Sprint P plan"}
  - {id: log, resource: "log.md", title: "Sprint P log"}
---
**Draft.** It is finished after the hygiene review and the last rehearsal.

## Decisions to confirm

Each has a file with the options, the precedent and the way back. "Confirmed by you" marks those the owner has answered.

### They change a default, a number or a file format

| | Decision | What users notice | To undo |
|---|---|---|---|
| [P24](decisions/P24-log-tau-from-three-legs-on.md) | The automatic τ map is logarithmic from three final-state legs on. ŝ is bounded from below by every pair-mass minimum. | Points and errors change on most hadronic cards; σ changes only where it read low. Some cards with pair-mass cuts need a new integration. | `--map-tau inverse-square` for one run; one commit each |
| [P22](decisions/P22-charged-vertices-follow-madgraphs-reading.md) | Charged vertices take the coupling and structure MadGraph binds. | σ of 2HDM, MSSM, NMSSM and similar models changes, by a factor of 30 on one row. Affected grids are refused. | Not meant to be undone |
| [P8](decisions/P8-scan-maxima-command-and-one-stored-scan.md) | `scan-maxima` stores one scan in the grid, and `generate` reads it. | Grid format 31. Older versions refuse such files; formats 24 to 30 are still read. | Revert M1's command; the field stays, absent |
| [P1](decisions/P1-result-record-drops-channel-rows.md) | The integrate record drops its per-channel rows. | ldjson schema 4. | Revert M2's commit |
| [P18](decisions/P18-enumerate-record-drops-per-diagram-rows.md) | The enumerate record drops its per-diagram rows. | Scripts read `diagrams.json` in their place. Same schema 4. | Revert f952a79 |
| [P10](decisions/P10-two-numbers-in-the-event-file-comments.md) | Event files name their scan and the largest excess weight. | One header line and two pairs in the closing comment. | One commit |
| [P5](decisions/P5-chi2-per-dof-over-the-residuals-own-variance.md) | χ²/dof divides by the residual's own variance. | Printed χ² moves by a few percent, and the absurd values go. | Three commits |
| [P11](decisions/P11-fixed-beam-labels-at-the-weights-scale.md) | A fixed-beam event's labels use the weight's scale. | Labels of about 0.5% of events of some mixed-order cards move; σ and momenta stay. | Revert 94f48e51 |
| [P12](decisions/P12-exact-angle-reference-for-two-samples-rows.md) | Two samples rows compare with an exact angular distribution. | None for users. Two validation cells gate again. | Revert the merge of `sprint-p/S2` |

### Cards that were refused now run

| | Decision | What users notice | To undo |
|---|---|---|---|
| [P19](decisions/P19-integrate-a-card-without-an-energy-floor.md) | A card without an energy floor integrates where its diagrams show σ finite. | `p p > vl vl~` runs without cuts. | Two commits |
| [P15](decisions/P15-accept-cancelling-cross-sections-with-a-warning.md) | A cross section that cancels gets a warning, not a refusal. | Operator interference runs. The warning says what the error can miss. | Two commits |
| [P20](decisions/P20-drop-three-refusals-that-rest-on-madevents-smin.md) | Three refusals that rest on MadEvent's `smin` go. | `misset = -1` and two kinds of minima run. | One commit each |
| [P23](decisions/P23-two-smin-rows-compare-with-madevent-capped.md) | Two of those rows compare with MadEvent with its `smin` capped. | Stock MadGraph may give about 1% less there. | One commit each |
| [P16](decisions/P16-drop-a-decay-without-a-parent-with-a-warning.md) | A decay without its parent is dropped with a warning, as MadGraph drops it. | Such cards run. | Revert L4's commit |
| [P4](decisions/P4-misset-counts-neutrinos-and-refuses-other-invisibles.md) | `misset` counts neutrinos. `pdgs_as_neutrinos` names more particles. | Dark-matter cards run once the card names the particle. **You asked for the flag; its name is ours.** | One check |
| [P3](decisions/P3-reproduce-isoem-nearest-neighbour-rule.md) | `isoEM = T` reproduces MadGraph's off-by-one. | **Confirmed by you.** An upstream report is drafted. | One function |

### Refusals, and smaller choices

| | Decision | What users notice | To undo |
|---|---|---|---|
| [P17](decisions/P17-refuse-two-lines-that-give-one-process.md) | Two lines that give one process stay an error that says why. | **Confirmed by you.** | Message only |
| [P14](decisions/P14-refuse-negative-values-under-equals-and-above.md) | A negative order under `==` or `>` is refused. | An error names the constraint. | Revert 2cca548f |
| [P7](decisions/P7-refuse-models-with-running-py.md) | A UFO model with `running.py` is refused. | The error says how to run with fixed parameters. | Revert c80f73a6 |
| [P2](decisions/P2-refuse-empty-integrand-after-enough-points.md) | An integrand without a passing point is refused after enough points. | Such runs end after about a fifth of the points. | Three commits |
| [P6](decisions/P6-undeclared-antiparticles-without-a-reader-bump.md) | Undeclared antiparticles resolve; only affected artifacts are refused. | Such models load. | Three commits |
| [P21](decisions/P21-leave-out-a-nested-diquark-line-that-showers-reject.md) | One nested diquark line is left out of the event, because Pythia rejects it. | The run warns with a count. | One commit |
| [P9](decisions/P9-no-refusal-above-a-weight-threshold.md) | `generate` never refuses a run over its largest weight. | Two numbers are reported. | Nothing to revert |
| [P13](decisions/P13-do-not-reproduce-stale-on-shell-flags.md) | MadEvent's stale on-shell flags are a registered deviation. | Nothing new. | No code |

## For the owner

- **Questions.** How much the public notes may say about CMS's private inputs. Which upstream reports to file: [the lepton isolation](../../../upstream/madgraph-isoem-nearest-neighbour/README.md) is ready.
- **The warning on the v0.5.1 release page** is approved and not posted: a cloud session may not edit releases.
- **The release notes** have to name, near the top: the charged-coupling error and its sizes; the four-fermion contacts; the new τ map and the grids it makes stale; that old event samples carry no mark.
- **A known weakness that stays:** a run over several multiplicities can read its highest one low and still meet its target.
  [CMS card 351](../../backlog/performance/sampler-under-trains-thousand-channel-multiplicities.md) reads 2.4% low for this reason. The warning about a trained σ below its survey is the sign.

## For the validator

Nothing blocks the release. These need the CMS machine or its batch system:

1. The 38 decay-chain cards, and cards 425 and 427, through `gpdb`. `gpdb/parse.py` has to read schema 4 first.
2. Longer batch runs of cards 199 and 351, and full runs of 709 and 764.
3. The seven missing-energy cards, with `52 = pdgs_as_neutrinos`.
4. The 25 cards whose reference comes from a MadGraph release with the old `sde_strategy = 2` weight, and those with a 2.6 reference on a high-energy operator. Compare with MadGraph 3.7.1 before reading a difference as ours.
5. Cards with very narrow forced resonances that were last read before v0.4.1.
6. The wall time that `four-jet-enumeration-walk-serial` named.
