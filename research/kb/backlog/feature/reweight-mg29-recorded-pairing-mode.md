---
type: Backlog Item
title: "No reweight mode reproduces MadGraph 2.9's recorded-pairing, per-helicity ratio on events with identical particles under different mothers"
description: "MG 2.9.18 reweights the pairing an event records, per helicity; vibegraph (#349) takes the ratio of the whole pairing-weighted weight. They differ on 4 of 2000 TT01j2lBSMRef events."
area: feature
state: open
priority: low
closes_when: "Either a reweight option evaluates the recorded pairing's |M_rec(θ′)|²/|M_rec(θ)|² per helicity and matches MadGraph 2.9.18's weights on TT01j2lBSMRef's ambiguous events, or the user decides CMS parity on those events is not needed and this item is dropped."
blocked_by: []
opened: 2026-12-22
tags: [reweighting, decay-chains, identical-particles, madgraph-parity, cms]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-22}
sources:
  - {id: gluon, resource: "../validation/reweight-gluon-initial-ttbar-differs-from-cms-weights.md", title: "The gluon-initial residual, which holds the 4 ambiguous events"}
  - {id: concept, resource: "../../process/identical-particles-across-decays.md", title: "Identical particles across decays"}
---
Found by `vg-sprint-O-physics` in P4 (#349).

Take an event with identical particles under different mothers, such as a b
from both the core and a top decay. The three treatments differ:
- **MadGraph 2.9.18** evaluates its single-pairing matrix element in the
  assignment the event records, per helicity unless `change helicity False`.
- **MadGraph 3.7.1** averages over the assignments and turns per-helicity
  reweighting off.
- **vibegraph** takes the ratio of the whole pairing-weighted weight,
  \|M\|²·F, and refuses the per-event-helicity ratio on such events.

On CMS's TT01j2lBSMRef sample this affects 4 of 2000 events (0.2%). A mode
that copies 2.9 would match CMS's own weights on them, but it is the less
consistent ratio for vibegraph's samples. Low priority: only if CMS parity on
those events is ever needed.
