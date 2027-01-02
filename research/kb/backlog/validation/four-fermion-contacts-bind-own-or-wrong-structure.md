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
  - {id: charged, resource: "../../sprints/v06-backlog-sweep/decisions/P22-charged-vertices-follow-madgraphs-reading.md", title: "The same coupling defect on other vertices"}
---
Measured by sprint P's A1 with a new toy model: 8 MadGraph rows over 10 structures, charged and neutral. A1 has a binding with which all 8 agree; it is not
yet tested further or pushed. Not known: whether SMEFTsim's tensor operators (`lequ3` and its kind) are among the wrong ones, which would
reach the CMS cards that use them. SMEFTsim contacts that already have rows agree, `tata_to_ttx_tensor4f` among them.

**SMEFTsim's charged `O_lequ3` is affected** (A1, 2027-01-02, two new MadGraph rows `b vt > t ta-` and `t ta- > b vt` with `cleQt3` alone, 1 TeV): helicities that are zero in MadGraph are filled,
at 2.9% and 6.8% of the largest amplitude, and single helicities of |M|² are off by 0.35% and 1.4%. The neutral `O_lequ3` is right, because its error touches only the symmetric part of a product of two
gamma matrices, and the operator has none.

**In a cross section** (SMEFTsim `top`, `b vt > t ta-` at 1 TeV, coefficients at 1 TeV⁻², five seeds, no MadGraph number yet): the tensor alone moves from 93.20 to 93.44 pb. With the scalar operator `cleQt1` beside it, 93.79 becomes
**84.47** pb, and 93.83 becomes **103.62** with its sign reversed. The releases miss the interference of the two, 10%. v0.2.3 to v0.5.1 are wrong there; v0.2.0 to v0.2.2 are right within 0.3%.

**Which operators:** `cleju3` and `cleQt3` in the `top` and `topU3l` variants; `clequ3`, and others on vertices with a complex CKM element, in `U35` and `MFV`; 1222 coefficients in `general`; the `ctlT`, `cQtqdT` and
`cQbquT` families in dim6top. An imaginary coefficient of a scalar or vector operator has the wrong sign.

**Required for v0.6**, as A1's second piece. Evidence still wanted: a MadGraph σ for the scalar-with-tensor case, and one row for each class of change.

**Against MadGraph 3.7.1 (A1, 2027-01-02, interim),** `b vt > t ta-` at 1 TeV without cuts, each operator at 1 TeV⁻², on the committed `topU3l` with coefficients divided by the tau's Yukawa coupling, five seeds a side, pb:

| scalar, tensor | v0.5.1 | fixed | MadGraph |
|---|---|---|---|
| 0, 1 | 120.67 | 120.91(4) | 120.96(3) |
| 1, 1 | 121.26 | 111.86(3) | 111.90(3) |
| −1, 1 | 121.31 | 131.20(4) | 131.22(4) |

The numbers above this table had the default lepton cuts. Rows for a CKM phase (U35 or MFV) and for dim6top need MadGraph to import a downloaded model, which waits for the user.
