---
type: Backlog Item
title: "Card 32's γ+1j part reads 4–6% above its MadGraph gridpack sum"
description: "GJets HT 100–200 (card 32): γ+1j reads 1.039 under log τ and 1.057 under inverse-square, over 5 seeds each (+2.2σ, +4.4σ). Map-independent; 0.26% of σ. The reference or the part."
area: validation
state: open
priority: low
closes_when: "Either the 599.8 pb γ+1j reference is shown to be a gridpack artefact (MadGraph's own per-P scatter, or a refresh), or the part's offset is traced to a cut, PDF or scale difference and fixed. Either way, ≥5 seeds agree within 2σ."
blocked_by: []
opened: 2026-12-05
tags: [gjets, ht-binned, reference, single-jet]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-05}
---
**Where seen:** sprint M's τ-rule sweep on #260 (93381c9), on card 32
(GJets 4j, HT 100–200). Settings: ByAlpha, fixed budget 120k × 3, guard on,
seeds 1–5.

| τ map | γ+1j / MadGraph | sd | pull | χ²/dof |
|---|---|---|---|---|
| log (rule) | 1.039 | 0.040 | +2.2 | 1.02 |
| inverse-square | 1.057 | 0.029 | +4.4 | 0.35 |

MadGraph's γ+1j sum, from the gridpack's `results.dat`, is 599.8 pb out of
227945 pb. Both τ maps agree, so the τ map isn't the cause. It may be the
gridpack's single-survey γ+1j value, or a difference in how the part is cut
near the HT = 100 boundary, where a γ+1j event's HT is its single jet's pT.
