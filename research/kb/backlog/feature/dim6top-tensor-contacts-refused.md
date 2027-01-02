---
type: Backlog Item
title: "dim6top's tensor contacts are refused: two gammas with one summed index on a single chain"
description: "ctlT, cQtqdT and cQbquT write a tensor contact with gamma^mu gamma_mu on one fermion chain. vibegraph refuses it as a cyclic Lorentz structure, in every release that loads the model."
area: feature
state: open
priority: medium
closes_when: "`b vt > t ta-` with `ctlT3` alone on dim6top agrees with MadGraph per helicity, and so does one four-quark tensor, `cQtqdT` or `cQbquT`."
blocked_by: []
opened: 2027-01-02
tags: [four-fermion, dim6top, smeft, tensor, ufo, refusal]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Found by sprint P's A1, which tried `b vt > t ta-` with `ctlT3`, and `u d~ > t b~` with `cQtqd1T` and with `cQbqu8T`, each alone in a restrict card. All three stop on "cyclic Lorentz structure", in v0.5.1 and after
[the contacts' correction](../../sprints/v06-backlog-sweep/decisions/P22-charged-vertices-follow-madgraphs-reading.md). So no σ was ever wrong here. The scalar `ctlS3` works.

MadGraph may import the model: the owner allows archives of the [CMS generator model store](https://cms-project-generators.web.cern.ch/cms-project-generators/), where it is `dim6top_LO_UFO.tar.gz`. The generator and the test for downloaded models come with A1's branch.
