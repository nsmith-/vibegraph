---
type: Backlog Item
title: "No command can use the one-loop engine"
description: "OneLoopProvider is reachable from the library only; vibegraph integrate names the analytic provider in one line and refuses every [QCD] process outside the single-quark-line class."
area: feature
state: open
priority: medium
closes_when: "vibegraph integrate takes the engine as its virtual by an option, counts and reports points without a value, records the provider in nlo.json, and a [QCD] process outside the analytic class agrees with an aMC@NLO row."
blocked_by: []
opened: 2026-12-31
tags: [nlo, one-loop, cli, virtual]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: w1, resource: "../../sprints/one-loop-engine/sessions/W1-report.md", title: "one-loop-engine W1 report, \"A design for the CLI\" and Found 3"}
  - {id: h1, resource: "../../sprints/one-loop-engine/sessions/H1-report.md", title: "one-loop-engine H1 report, Found 6"}
---
[W1](../../sprints/one-loop-engine/sessions/W1-report.md) ran the engine as the virtual of the NLO integrand through library calls and
left a design for an option, `--virtual analytic|loops`, default `analytic`:

- the user names `import model loop_sm` and gives its directory with `--ufo-dir`;
- `read_input` calls `LoopModel::over` on the same `Arc` of the loaded tree model, since
  the provider refuses any other load;
- a `&dyn VirtualProvider` in `NloInputs` replaces the name in `integrate/nlo.rs`;
- `nlo.json` records the provider; the interned `sm`, a directory without
  `CT_vertices.py` and a diagram artifact are refused by name.

It depends on:

- one shared rule for `<name>-<variant>` as a directory or a restriction, which
  `load_model` holds today;
- counting points without a value: one `NaN` spoils the sum
  ([the trait's accuracy](virtual-trait-has-no-accuracy-channel.md));
- a decision on massless `b`
  ([axial anomaly](../validation/one-loop-massless-b-axial-anomaly-undetected.md)).

Inside the analytic class the option gives the same numbers, slower. It pays with
processes outside it, which need a [jet definition](nlo-jet-definition-missing.md) or
[sampling maps](nlo-coloured-final-states-at-proton-beams-refused.md) first.
[Bundling the loop model](loop-model-not-bundled.md) would remove the directory.
