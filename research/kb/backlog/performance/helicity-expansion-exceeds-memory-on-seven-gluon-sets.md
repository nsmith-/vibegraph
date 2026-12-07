---
type: Backlog Item
title: "Binding the g g > 5g evaluator expands all 128 helicities into a 4.5–4.9 GB arena"
description: "The first bind of a g g > g g g g g evaluator materialises nodes × helicities at once and peaks near 5 GB; QCD-5Jets was killed at the campaign's 4.5 GB memory cap."
area: performance
state: open
priority: high
closes_when: "Peak RSS of `integrate --check` on `g g > g g g g g` is below 2 GB (measured), with |M|² bit for bit or within 1e-12 on the amplitude oracle and σ unchanged on the banked layer; the compile phase's memory on a `p p > 5j` card (all sets held) is measured; and peak RSS of a many-set card (card 986, `p p > l+ l- + 0–4 j`, 2235 subprocesses) is measured through `amplitude_probe` and into VEGAS, under 12 GB."
blocked_by: []
opened: 2026-11-23
tags: [memory, helicity, evaluator, multijet, cms-gridpacks]
generated: {by: claude-code/claude-opus-5-5, at: 2026-11-23}
---
Card 37 (QCD-5Jets_HT-40) was killed at 4.60 GB in the amplitude probe
under `MemoryMax 4500M`. Locally (dev, `-j 2`), compiling `g g > 5g` (2485
diagrams, 138 323 arena nodes, 128 helicities) runs at 70 MB for 66.7 s;
RSS then grows from the first bind in `prune_zero_helicities`
(`expand_helicities` over all helicities) to a 4.93 GB peak, 5.00 GB in the
compile phase.

Pruning keeps ~112 of 128, so pruning first is not the fix: evaluate
without materialising nodes × helicities at once (by helicity chunk, or an
unexpanded arena for wide sets). The compile phase holds every set's
evaluator, so this is needed whether or not the probe's duplicate compile
goes. Evidence: [L-T2 report](../../sprints/v023-orders-majorana-timeouts/sessions/L-T2-report.md), [phase sample](../../sprints/v023-orders-majorana-timeouts/v022-1009-phase-sample.md).

The same mechanism holds many small sets at once. Seventeen Drell–Yan and
Z→qq 4-jet cards were held on batch at about 24 GB RSS against a 12 GB
request, in VEGAS iterations 4–16, in the v0.3.0 timeout rerun (2026-12-07):
- DYto2L-4Jets: 20, 21, 219, 221, 222;
- Zto2Q-4Jets: 65, 66, 359, 360, 361;
- DYJets_HT: 179, 180, 982, 983, 984, 985, 986.

`vg-validator` ran card 986 locally on v0.3.0 under a 4.5 GB cap. Enumeration
ends at 1.8 GB (443 490 diagrams, 2235 subprocesses). In `amplitude_probe`, RSS
then grows about 2.4 KB per compiled evaluator op, every set expanded over 2^8
helicities. The run was killed at 1538 of 2235 sets (1.54M ops). Not measured:
the 24 GB peak itself, and any growth during VEGAS. Data:
`nsmith-/vibegraph-valdb` 80639f0, `steering/survey-v030/rerun_report.json`.
