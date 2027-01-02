---
type: Backlog Item
title: "Two classes of four-fermion contact have no MadGraph row: a CKM phase, and dim6top's ctlT"
description: "The corrected contacts are compared with MadGraph on SMEFTsim's topU3l and a toy. SMEFTsim U35/MFV with a CKM phase, and dim6top, rest on a census of their vertices, because the models are downloads."
area: validation
state: needs-user
priority: medium
closes_when: "One MadGraph row agrees for a contact whose coupling carries the CKM phase (SMEFTsim U35 or MFV), and one for dim6top's ctlT; or the owner decides that downloaded models stay out of MadGraph."
blocked_by: []
opened: 2027-01-02
tags: [four-fermion, smeft, dim6top, ckm, ufo]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
The [vertex rule](../../sprints/v06-backlog-sweep/decisions/P22-charged-vertices-follow-madgraphs-reading.md) covers contacts of four fermions. MadGraph agrees on
SMEFTsim's scalar and tensor operators in `topU3l`, per helicity and in σ, and on a toy with eight structures and a complex coupling.

Importing a model into MadGraph runs the model's Python. The owner has not yet said whether sessions may do that with models downloaded from public sites. The same answer decides the row that
[the neutral-fermion item](vertex-momentum-signs-wrong-on-neutral-fermion-vertices.md) waits for.
