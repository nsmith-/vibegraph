---
type: Backlog Item
title: "Two classes of four-fermion contact have no MadGraph row: a CKM phase, and dim6top's ctlT"
description: "The corrected contacts are compared with MadGraph on SMEFTsim's topU3l and a toy. SMEFTsim U35/MFV with a CKM phase, and dim6top, rest on a census of their vertices, because the models are downloads."
area: validation
state: open
priority: medium
closes_when: "One MadGraph row agrees for a contact whose coupling carries the CKM phase (SMEFTsim U35 or MFV), and one for dim6top's ctlT."
blocked_by: []
opened: 2027-01-02
tags: [four-fermion, smeft, dim6top, ckm, ufo]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
The [vertex rule](../../sprints/v06-backlog-sweep/decisions/P22-charged-vertices-follow-madgraphs-reading.md) covers contacts of four fermions. MadGraph agrees on
SMEFTsim's scalar and tensor operators in `topU3l`, per helicity and in σ, and on a toy with eight structures and a complex coupling.

Importing a model into MadGraph runs the model's Python. The owner allows it for models fetched from the
[CMS generator model store](https://cms-project-generators.web.cern.ch/cms-project-generators/), and for no other site (2027-01-02). The store has both models.
Sprint P's A1 has the two rows, and the one that [the neutral-fermion item](vertex-momentum-signs-wrong-on-neutral-fermion-vertices.md) waits for.
