---
type: Backlog Item
title: "generate refuses a reweight card on decay-chain cards whose cut_decays = F exemption is pairing-weighted"
description: "CMS reweights TT01j2lBSMRef (tt̄ dilepton, decay chains, SMEFTsim, cut_decays = F). vibegraph integrates it but refuses the reweight card; cut_decays = T would cut the top-decay b quarks."
area: feature
state: open
priority: medium
closes_when: "MadGraph's reweighting on a pairing-weighted cut_decays = F card is described from its source, and vibegraph either reweights such a card the same way (TT01j2lBSMRef's reweight card run against MadGraph's weights on shared events) or documents why its refusal is the consistent choice."
blocked_by: []
opened: 2026-12-09
tags: [reweighting, decay-chains, cut-decays, madgraph-parity, cms, smeft]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
sources:
  - {id: veto, resource: "onshell-veto-with-pairing-weighted-cut-refused.md", title: "The related refusal for a '$' veto"}
  - {id: concept, resource: "../../process/identical-particles-across-decays.md", title: "Identical particles across decays"}
---
Reported by `vg-simshop` against v0.3.0.

- **Gridpack:** TT_EFT/TT01j2lBSMRef_slc7_amd64_gcc10_CMSSW_12_4_25
  (request TOP-RunIISummer20UL18wmLHEGEN-00763).
- **Model:** `smeftsim_topu3l_mwscheme_ufo_ctgpatched-massless_2t`.
- **Process:** `p p > t t~` with `(t > l+ vl b …)` and `(t~ > l- vl~ b~ …)`,
  plus the same with `j`; MLM (`ickkw = 1`, `xqcut = 20`, `maxjetflavor = 5`,
  `auto_ptj_mjj`), and `cut_decays = F`.
- **The reweight card:** CMS's tarball carries
  `InputCards/TT01j2lBSMRef_reweight_card.dat`, and MadGraph's reweight module
  ran on it.

vibegraph integrates the card. `generate` with the reweight card is refused by
`GenerateError::ReweightPairingWeighted`. Each pairing's event weight carries
`Σ_p |M_p|² / Σ_q |M_q|²`, which moves with the reweighted parameters, while the
reweight ratio is taken on the whole |M|².

The suggested workaround, `cut_decays = T`, would put the 20 GeV jet cut on
the top-decay b quarks (`maxjetflavor = 5`), so the sample would differ from
CMS's. simshop's failing sample is `smeftsim-tt-0to1j-1209` (generate, seed 1).

Open question: whether MadGraph's reweighting recomputes this share, or
leaves it at the original parameters as an approximation. Settle it from
MadGraph's source before choosing the fix.
