---
type: Backlog Item
title: "Subprocess::symmetry_factor() allocates and recomputes a constant at every point"
description: "symmetry_weighted_luminosity_rows calls symmetry_factor() per member per point, building a Vec each time. On card 653 production it is 27% of VEGAS self time, plus allocator cost."
area: performance
state: open
priority: medium
closes_when: "The identical-particle factor is computed once per subprocess at construction, the artifact and a fixed-seed LHE are byte-identical before and after, and VEGAS ns/point on a dynamic-scale multi-group card is measured before and after."
blocked_by: []
opened: 2026-12-09
tags: [luminosity, flavour-groups, allocation, hot-path]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
Found by the M3 session (main 58807408, release-debug, M3 Max, macOS `sample`
for 8 s in the VEGAS phase) while diagnosing why fixed-scale runs cost more
per point. They do so by design: `shared_scale_sum` evaluates every flavour
group at every point, while the dynamic path draws one, and at equal precision
the fixed scale costs the same or less.

The profile of the dynamic path on card 653's production (28 flavour groups;
cards in valdb `steering/sprinto-b4-inputs` @ acac027e), as self time:

| function | share |
|---|---|
| `identical_particle_factor` | 27% |
| malloc, free, memset | 30% |
| kT clustering | 13% |
| HELAS evaluation | 7% |

The fixed path spends 79% in HELAS and 6% in `identical_particle_factor`.

`Subprocess::symmetry_factor()` (`vibegraph-lib/src/proton.rs`) collects the
outgoing legs and their polarisations into a `Vec`, then counts identical
pairs. `symmetry_weighted_luminosity_rows` calls it for every member at every
point, and the drawn-group path forms every group's luminosity to draw one.
The factor is a per-subprocess constant. Caching it is estimated, not measured,
at 1.5–2× per dynamic-scale point on this card.
