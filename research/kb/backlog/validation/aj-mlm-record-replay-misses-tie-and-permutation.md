---
type: Backlog Item
title: "pp_to_aj_0j2j_mlm: the LHE-only record replay cannot place 12% of events, and no aj kT dumps are banked"
description: "validate_mlm_records compares 87.8% of the γ+jets MLM row (bar 90%): exact kT ties, identical-flavour permutations and unexplained distinct-flavour histories are unresolvable from the LHE."
area: validation
state: open
priority: medium
closes_when: "aj kT dumps from the banked run are in a refdata cut and validate_mlm_dumps lists the aj row. Each of the 1217 no-candidate events is attributed: tie, permutation, or a named cause that is fixed or recorded as a MadGraph defect. The aj record fields are gated, not informational."
blocked_by: []
opened: 2026-12-02
tags: [mlm, photon, ktclustering, madgraph-parity, validation]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-02}
sources:
  - {id: ttx, resource: "ttx-mlm-record-seeding-scale-unexplained.md", title: "The tt̄ MLM record disagreement"}
  - {id: scales, resource: "../../scales-pdf/mlm-scales.md", title: "MLM scales"}
---
Sprint M's O6 added `pp_to_aj_0j2j_mlm` (refdata-15: 10000 events, 202
subprocesses) to `validate_mlm_records`. Its record fields land informational,
with the QCD power, stale-head subprocess check and cut-acceptance test gated.

**What the replay resolves.** In the 2→2 stage of a γ+jet event, pT(γ) equals
pT(recoil), so the kT clustering faces an exact tie between "quark radiates the
photon" and "gluon splits to the quark". MadEvent breaks it on double-precision
momenta, while the replay reads 11-digit LHE momenta. The test retries with the
photon's pT nudged by ±1e-9 to ±1e-7, which takes two-leg misses from 110/245 to
0/245. That brings the row to 8783 of 10000 events compared, 1263 of them via
the nudge.

**What it does not (1217 events, no configuration reproduces the header).**

| legs | flavours | misses |
|---|---|---|
| 3 | distinct | 314/4806 |
| 3 | shared | 22/137 |
| 4 | distinct | 373/1438 |
| 4 | shared | 508/3374 |

- The forests are ruled out: MadGraph's `configs.inc` gives identical tables.
- Most misses fail only on `pt_clust`, with SCALUP agreeing to <1e-7:
  - some are last-digit rounding;
  - many are different jet histories sharing the core scale.
- Shared-flavour misses are likely the symmetry permutation. The LHE does not
  record which permutation MadEvent read.
- The distinct-flavour history differences are unexplained.

A numeric `pt_clust` tolerance admits wrong candidates: 19 wrong QCD powers on
aj, and it moves the tt̄ pins. So the fine oracle is a per-event kT dump of the
banked run, as `validate_mlm_dumps` reads for the other MLM rows.

On compared events:
- `<totfact>` misses on 166 events, 25 of them by >1e-2.
- The pdfrwt count or codes miss on 119 events for beam 1 and 123 for beam 2.

These may share a cause with the tt̄ item.
