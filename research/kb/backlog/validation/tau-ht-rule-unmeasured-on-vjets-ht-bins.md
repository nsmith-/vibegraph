---
type: Backlog Item
title: "The HT τ rule switches V+jets HT-bin cards to log τ without a measurement"
description: "Auto picks log τ on every card with 0 < htjmax < √s, including the 17 gpdb DY/W/Z + 0–4j HT bins. None was measured: 986's 0–4j enumeration exceeded a 4.5 GB host cap."
area: validation
state: open
priority: medium
closes_when: "One 0–4j DY or W HT-bin card (986 DYJets HT-70to100 first) reads within 2σ per multiplicity against MadGraph 2.6.1 or later (not a 2.4.0–2.6.0 reference) over at least 5 seeds under the rule, beside an inverse-square arm. If the rule loses, its criterion is narrowed."
blocked_by: []
opened: 2026-12-05
tags: [phase-space, tau-map, v-jets, ht-binned, batch]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-05}
---
**Why there is no measurement.** The HT τ rule (#260) was decided on γ+jets
cards: 252, 32, 232 and the banked `pp_to_aj_0j2j_mlm`. Card 986 was the
planned V+jets arm. It enumerated 443,490 diagrams in 2,235 subprocesses in
543 s, then was killed during compilation at 658 s under the host's 4.5 GB
cap. Every gpdb V+jets HT-bin card shares the 0–4j shape.

The user chose to ship v0.3.0 with these cards marked as unmeasured, and to
run the check afterwards on a larger host (batch).

**Reference:** MadGraph's per-multiplicity sums for 986, from its
`results.dat`:
- @1 96.89, @2 293.94, @3 298.13, @4 123.30 pb
- total 812.27 pb, against the 811.2 pb reference

**986 on v0.4.1** (job 4561ca41) ran log τ, but by the resonance rule, not
this one: `auto_tau` (`phasespace/maps.rs`) checks a whole-state resonance
first, and the process shape is OR-ed over multiplicities
(`multiplicity.rs`), so @0's Z decides for every group. On DY and Z HT bins
that include a 0-jet multiplicity, this rule never decides. Its σ read 1.35×
MG, which is the reference's own error: MadGraph 2.4.0–2.6.0 drops MLM's PDF
compensation ([the defect](../../validation/madgraph-24-mlm-pdfwgt-dropped.md)).
So 2.4.2 gridpack references for these bins read low, and any gate here needs
a reference from MadGraph 2.6.1 or later.
