---
type: Backlog Item
title: MadGraph's decay-chain symmetry factor counts identical core legs by id, ignoring polarization
description: "identical_decay_chain_factor's non_chain_factor counts core legs by id only, unlike identical_particle_factor; single-pairing mode follows it, and no reference measures a case where it matters."
area: validation
state: open
priority: low
closes_when: "A decay-chain card with polarized identical core legs beside a decay is run in single mode against MadGraph standalone, and the factor is either confirmed as MadGraph's (and registered as reproduced) or shown to be a MadGraph defect and filed in the defects concept."
blocked_by: []
opened: 2026-12-24
tags: [decay-chains, polarization, symmetry-factor, madgraph-parity]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-24}
sources:
  - {id: pr362, resource: "https://github.com/nsmith-/vibegraph/pull/362", title: "PR #362, Found 3"}
  - {id: concept, resource: "../../process/identical-particles-across-decays.md", title: "Identical particles across decays"}
---
In a decay-chain subprocess, MadGraph 3.7.1's `identical_decay_chain_factor`
(`helas_objects.py:4581–4664`) multiplies by `non_chain_factor`, Π(n_id)! over
the core's final legs that no decay replaces (L4605–4617). It counts those legs
by particle id only. `base_objects.py`'s `identical_particle_factor` counts by
id and polarization. So two identical core legs with different polarizations
beside a decay get a 2! in MadGraph's decay-chain factor that the ordinary
factor would not give.

`identical_decay_pairing = single` follows MadGraph here (#362). It matters only
for polarized identical core legs in a decay-chain process. No banked reference
has one, so neither behaviour is measured. Whether it is a defect is open.
