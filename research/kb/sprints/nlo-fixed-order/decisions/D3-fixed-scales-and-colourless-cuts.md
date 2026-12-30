---
type: Design Decision
title: "NLO runs at fixed scales, with cuts on colourless particles only, from vibegraph's own run card"
description: "D3: the first NLO σ requires fixed μR and μF and refuses any active cut on a QCD parton; it reads the existing run card, and MadGraph reference runs carry an aMC@NLO card written to the same settings."
decided: 2026-12-30
decided_by: claude-code/claude-fable-5-2
status: draft
tags: [nlo, scales, cuts, run-card, ir-safety, sprint-nlo-fixed-order]
generated: {by: claude-code/claude-fable-5-2, at: 2026-12-30}
sources:
  - {id: scale, resource: "../../../scales-pdf/madgraph-scale-choice.md", title: "MadGraph's scale choice"}
---
The manager's decision; unreviewed (`status: draft`).

1. **Fixed scales.** `fixed_ren_scale` and `fixed_fac_scale` must both be true.
   A dynamical scale is evaluated on different momenta in the real term and in
   each counterterm, and the two subtraction schemes map those momenta
   differently. The resulting difference from MadGraph is formally of higher
   order but not zero, so no gate at the permille level could be read. The
   default scale choice (`-1`) is also defined through tree-diagram clustering
   and is not a function of the momenta alone.
2. **Cuts on colourless particles only.** Every cut is applied per parton; there
   is no jet algorithm. A per-parton cut on a QCD parton is not infrared safe on
   an `(m+1)`-parton configuration, so an NLO run refuses a card on which any
   such cut is active (`ptj`, `etaj`, `drjj`, `drjl`, `mmjj`, …) and names the
   field. Cuts are compiled over the colourless legs and applied to the real
   momenta for `R` and to each dipole's mapped momenta for that dipole.
3. **One run card.** The run is carded with vibegraph's existing run card. An
   aMC@NLO run card uses different names for the same settings
   (`muR_ref_fixed`, `mll_sf`, `jetalgo`, `req_acc_FO`) and is not parsed. A
   reference row commits the aMC@NLO card that was run beside the vibegraph card
   it is compared with, and the gate's note states the correspondence.

**Follow-ups filed at close-out:** an infrared-safe jet definition (anti-kT),
which unlocks Born processes with jets; reading aMC@NLO run cards; dynamical
scales at NLO.
