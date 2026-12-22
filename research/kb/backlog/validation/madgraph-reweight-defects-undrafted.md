---
type: Backlog Item
title: "MadGraph's reweight-module defects (3.7.1 and 2.9.18) have no drafted upstream report"
description: "Three defects: multi-launch cards keep only the last hypothesis; a compiled rwgt_dir cannot be reused; rw_me keeps Γt on t-channel tops that MadEvent zeroes. No upstream draft exists."
area: validation
state: open
priority: low
closes_when: "All three defects have a reproducer and a drafted upstream report beside the other MadGraph defect drafts, ready for the user to file."
blocked_by: []
opened: 2026-10-09
tags: [madgraph-defect, reweight, upstream-report]
generated: {by: claude-code/claude-opus-5-5, at: 2026-10-09}
sources:
  - {id: oracle, resource: "../../../../validation/madgraph/gen_reweight_oracle.py", title: "gen_reweight_oracle.py docstring (~:34-37)"}
  - {id: bench, resource: "../../../../validation/madgraph/bench_reweight.py", title: "bench_reweight.py docstring (~:17-20)"}
---
Two MadGraph 3.7.1 reweight-module defects are worked around and described
only in docstrings:

- **Multi-launch cards.** With several `launch` blocks in one card, each
  rewrites `events_out.lhe` from the unmodified input, so only the last
  hypothesis survives, and its weight is mislabelled
  (`ReweightInterface.import_command_file`). `gen_reweight_oracle.py` runs one
  hypothesis per work area because of it, and `bench_reweight.py` estimates
  setup + H × loop.
- **`rwgt_dir` reuse.** A compiled `rwgt_dir` cannot be reused:
  `setup_f2py_interface` reads an undefined `opts`.

- **t-channel top width (2.9.18 and 3.7.1).** MadEvent output zeroes the width
  of every top propagator whose momentum contains exactly one incoming leg
  (`zerowidth_tchannel`, default True since 2.8.0). `output standalone`, which
  the reweight module's `rw_me` is built from, keeps `MDL_WT` on those calls.
  So the reweight ratio is taken on a matrix element the events were not
  generated with. On TT01j2lBSMRef it shifts gluon-initial weights by
  O((Γt/mt)²) at 0j. It shifts them by up to 1e-2 at 1j, where a t-channel line
  can be timelike near the pole. Measured in Sprint O P4's gate 3
  ([Sprint O record, P4](../../sprints/v041-campaign-blockers/sprint.md);
  `vg-validator`, `vg-sprint-O-physics`):
  - qq̄ events, which have no t-channel top, agree with vibegraph's weights to 1e-8.
  - Gluon-initial medians: 5e-5 (0j gg) and 2.5e-4 to 5e-4 (1j); worst 14.6%.
  - On `g g > t t~` with both decays, MG with `ZERO` on the t-channel calls
    matches vibegraph to 1e-15 per helicity and flow, at the card and at
    ctG = 0. As generated, it misses by 1e-4.
  - At event 1246 (`g g > t t~ g`, 108 graphs), MG's width-on/zeroed ratio
    predicts the observed weight difference: +8.2433e-4 against +8.2439e-4.

  The 2.9.18 `matrix.f` lines for both outputs are on the validator host under
  `p4g3/bitexact/b2918/`. vibegraph follows MadEvent and has no option to copy
  `rw_me`.

None has a note 07 entry, a reproducer directory or a drafted report.
Filing upstream is the user's call
([madgraph-defect-reports-unfiled](madgraph-defect-reports-unfiled.md)).
Found by Phase 2 drafter D2.
