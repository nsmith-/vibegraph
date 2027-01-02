---
type: Backlog Item
title: "Some four-fermion contact vertices get a wrong coupling or a wrong tensor structure, silently"
description: "Charged contacts use their own coupling instead of their partner's, 1 x gamma5 has the wrong sign, and some tensor contacts, neutral ones included, have the wrong structure. Nothing warns."
area: validation
state: open
priority: high
closes_when: "Every structure of the contact toy agrees with MadGraph per graph, flow and helicity, or is refused by name; the public models and SMEFT operators affected are listed; and the release notes say what was wrong and since when."
blocked_by: []
opened: 2027-01-02
tags: [four-fermion, smeft, ufo, coupling, tensor, aloha]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: charged, resource: "charged-non-vector-vertices-bind-own-coupling.md", title: "The same coupling defect on other vertices"}
---
Measured by sprint P's A1 with a new toy model: 8 MadGraph rows over 10 structures, charged and neutral. A1 has a binding with which all 8 agree; it is not
yet tested further or pushed. Not known: whether SMEFTsim's tensor operators (`lequ3` and its kind) are among the wrong ones, which would
reach the CMS cards that use them. SMEFTsim contacts that already have rows agree, `tata_to_ttx_tensor4f` among them.

**SMEFTsim's charged `O_lequ3` is affected** (A1, 2027-01-02, two new MadGraph rows `b vt > t ta-` and `t ta- > b vt` with `cleQt3` alone, 1 TeV): helicities that are zero in MadGraph are filled,
at 2.9% and 6.8% of the largest amplitude, and single helicities of |M|² are off by 0.35% and 1.4%. The neutral `O_lequ3` is right, because its error touches only the symmetric part of a product of two
gamma matrices, and the operator has none. No σ has been measured. **Required for v0.6**, as A1's second piece.
