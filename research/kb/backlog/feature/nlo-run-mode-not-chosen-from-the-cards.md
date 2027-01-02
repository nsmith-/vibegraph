---
type: Backlog Item
title: "The NLO run mode and the source of the virtual are options, not read from the cards"
description: "A [QCD] card needs --virtual loops for any jet and --matched pythia8 for a merged or showered run; the survey runs every gridpack with one command line and counts a changed one as patched."
area: feature
state: open
priority: medium
closes_when: "With the cards alone, a [QCD] card takes the virtual that covers it and a card with parton_shower or ickkw = 3 runs matched; the options remain as overrides; a test pins each choice and the refusal when none fits."
blocked_by: []
opened: 2027-01-01
tags: [nlo, cards, cli, gridpacks, matching]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: log, resource: "../../sprints/fxfx-drell-yan/log.md", title: "fxfx-drell-yan manager's log, the card probes and the survey's answers"}
---
Measured on the sprint's tip ([log](../../sprints/fxfx-drell-yan/log.md)): without
options a merged card is refused ("Born diagrams have different coupling orders"),
and `p p > e+ e- j [QCD]` has no virtual, because the default source is the closed
form that covers a lepton pair alone.

The gridpack survey builds one command line for every gridpack and has no way to
pass options by class of card; a run whose command or cards were changed counts as
patched, not as a pass. So the choice has to come from what the gridpack ships:

- the virtual: the closed form where it covers the process, the loop engine
  elsewhere, and the record says which;
- the mode: aMC@NLO's gridpacks are event runs, with `parton_shower` in the run
  card and `ickkw = 3` for FxFx. A card with either is a matched run; its σ is the
  sum of S and H over the multiplicities, which is what the gridpack prints.

Depends on reading the run card ([item](amcatnlo-run-cards-not-read.md)). The
leading-order options `-j` and `--parallel-diagrams` of the survey's command line
are accepted by both NLO modes already, and both write a `result` record to
`--output-ldjson` (σ, its error, the order, the source of the virtual and the points
without a value).
