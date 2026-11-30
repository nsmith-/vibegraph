---
type: Backlog Item
title: "build.sh reports a banked row built when its MadEvent launch failed"
description: "mg5_aMC exits 0 after a compile error, and build.sh prints ✓ Completed on that exit code, so a banked row with no results.dat and no event file passes as built."
area: hygiene
state: open
priority: medium
closes_when: "build.sh refuses a row whose launch left no positive finite σ in results.dat or an event file short of nevents (mes_check_run's rule), and a test or recorded run shows it refusing a deliberately broken launch."
blocked_by: []
opened: 2026-11-30
tags: [validation, madgraph, refdata, build]
generated: {by: claude-code/claude-opus-5-5, at: 2026-11-30}
---
`validation/madgraph/build.sh` trusts `mg5_aMC`'s exit status. MadGraph exits 0
after an internal compile failure, so on 2026-11-30 the first build of the O5
rows (`pp_to_ttx_dsc3`, `pp_to_zj_dsc3`) printed "✓ Completed" for both. That
launch had failed to link madevent on Linux
([build-sh-links-no-cxx-runtime-on-linux](build-sh-links-no-cxx-runtime-on-linux.md)),
so neither row had a `results.dat` or an event file. `vg-validator` caught it by
checking for the outputs.

`bank_seeded_sigma.sh` already checks each seed with `mes_check_run` (positive
finite σ, a complete event file). `build.sh` should apply the same check to every
row it launches. The other generators have the same gap:
[madevent-generators-accept-empty-results](../validation/madevent-generators-accept-empty-results.md).
