---
type: Backlog Item
title: "DYJets HT-70to100 (card 986) reads 1.35× MadGraph, with the excess rising with jet multiplicity"
description: "v0.4.1 batch, one seed: 1095.3 ± 12.6 pb against MG 811.2. Per multiplicity 1.05, 1.26, 1.45, 1.56 (@1–@4). Not flat, so a jet-level cut, HT or matching difference is suspected."
area: validation
state: open
priority: high
closes_when: "The excess on card 986 is traced per multiplicity to a cause (cut, HT definition, MLM matching, or the reference), then fixed or explained, and the card reads within 2σ per multiplicity against MadGraph over at least 5 seeds."
blocked_by: []
opened: 2026-12-12
tags: [v-jets, ht-binned, mlm, cuts, cms, campaign]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-12}
sources:
  - {id: tau, resource: "tau-ht-rule-unmeasured-on-vjets-ht-bins.md", title: "The HT τ rule on V+jets HT bins"}
---
Reported by `vg-validator` from campaign `v041-1009-s1c` (v0.4.1, job
4561ca41, 16000 MB, target 0.01, stopped at max_evals). It is the card's first
σ: 1095.3 ± 12.6 pb (quoted 1.15%, χ²/dof 1.88), against MadGraph's 811.2 ±
1.0 pb. Single seed.

The card: DYJets_HT-70to100, MG 2.4.2, 5 flavours, `l+ = e+ mu+ ta+`, `/ h`,
MLM (`ickkw 1`, `xqcut 10`, `auto_ptj_mjj`, `ptj 0.01`), `mmll 50`,
`htjmin 70`, `htjmax 100` (`ihtmin 0`, `ihtmax 100000`), PDF 306000.

σ per multiplicity in pb, from the result's `multiplicities` block, against
MadGraph's `results.dat` sums ([tau](tau-ht-rule-unmeasured-on-vjets-ht-bins.md)):

| | vibegraph | MG | ratio |
|---|---|---|---|
| @0 | 0 | | |
| @1 | 101.36 ± 1.36 | 96.89 | 1.046 |
| @2 | 370.82 ± 5.69 | 293.94 | 1.262 |
| @3 | 430.71 ± 10.54 | 298.13 | 1.445 |
| @4 | 192.46 ± 3.59 | 123.30 | 1.561 |

The τ⁺τ⁻ rows are about a third of each multiplicity on both lepton sets, so
the leptons are not the cause. A PDF or normalisation error would be flat.
The rise with jet count points at how the jet cuts, the HT window and the
MLM `xqcut` interact at low HT: which partons count in `htj` (b quarks under
`maxjetflavor 5`, the `ptj 0.01` threshold), and MG 2.4.2's matching cuts.
Other 2.4.2 MLM cards read about 1.03×.

The run used log τ on every group. The rule that chose it was the
whole-state resonance (the shape is OR-ed over multiplicities, and @0's Z
spans its final state), not the HT rule.

Stored output: gpdb blob d07095b7… (`vg_run` output_sha256). The grid artifact
was not returned from batch.
