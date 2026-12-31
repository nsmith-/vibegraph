---
type: Backlog Item
title: "MadGraph reference generators may download a PDF set into the pixi environment"
description: "gen_hadronic_sigma.sh lists validation/pdf before LHAPDF's data directory, but only the second holds pdfsets.index, where MadGraph looks for and installs the set. Read from code, not reproduced."
area: hygiene
state: open
priority: medium
closes_when: "A run of gen_hadronic_sigma.sh in a fresh madgraph environment leaves share/LHAPDF unchanged, and every generator that sets LHAPDF_DATA_PATH the same way stages the index beside the pinned set or is shown not to need it."
blocked_by: []
opened: 2026-12-31
tags: [pdf, madgraph, reference-generation, provenance]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: m1, resource: "../../sprints/nlo-fixed-order/sessions/M1-report.md", title: "nlo-fixed-order M1 report, A side effect, undone, and Found 1"}
---
Seen once, on the NLO path: a first Drell–Yan run downloaded
`NNPDF23_lo_as_0130_qed` into `.pixi/envs/madgraph/share/LHAPDF`. The copy was
byte-identical to the pinned set and was removed ([M1](../../sprints/nlo-fixed-order/sessions/M1-report.md)). MadGraph's
`copy_lhapdf_set` takes the first `LHAPDF_DATA_PATH` entry that holds a
`pdfsets.index`.

`gen_nlo_sigma.sh` now stages the index and a link to the pinned set in its own work
area (`stage_pdf`). The older pattern stands in `gen_hadronic_sigma.sh`,
`mg5_pinned.sh`, `bank_seeded_sigma.sh`, `gen_decay_chain_sigma.sh`,
`gen_decay_chain_events.sh`, `gen_kt_cluster_dumps.sh` and `gen_mlm_references.sh`.
The risk is a reference made with a set that is not the pinned file.
