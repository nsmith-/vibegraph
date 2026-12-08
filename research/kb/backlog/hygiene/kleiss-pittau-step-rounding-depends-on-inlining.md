---
type: Backlog Item
title: "The Kleiss–Pittau α step rounds differently depending on whether its damping constant is inlined"
description: "kleiss_pittau_step computes w.powf(damping). When 0.5 reaches the call as a constant, LLVM rewrites pow to sqrt, which can round one ulp differently, so an unrelated change moved one σ cell."
area: hygiene
state: open
priority: low
closes_when: "kleiss_pittau_step's rounding no longer depends on inlining: damping 1/2 takes sqrt explicitly (or the step is reformulated so pow and sqrt agree). A test pins that the step gives the same bits for damping passed as a runtime value and as a constant. The integrals cells it moves are restamped in the same PR."
blocked_by: []
opened: 2026-12-08
tags: [numerics, multichannel, codegen, reproducibility, alphas]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-08}
---
Found by `vg-sprint-N-core` in sprint N's C4 (i) gates (PR 285). One integrals
cell out of 62, `ee_to_mumu_tata_qcd0` seed 11, moved σ by one ulp. The PR
does not touch the α survey.

Root cause, as reported:
- `use_multichannel` calls `adapt_alphas(…, 0.5)`, and
  `kleiss_pittau_step` (`phasespace/channel.rs`) computes `wj.powf(damping)`.
- In main's binary `adapt_alphas` stays out of line and calls glibc `pow`. In
  PR 285's binary it is inlined, the constant reaches the call, and LLVM
  rewrites `pow(w, 0.5)` as `sqrt(w)`.
- Dumping the survey's w from main's binary (5 seeds × 6 steps × 25
  channels), `pow` and `sqrt` differ only at seed 11's first step, channels 4
  and 6 (w = 204.977…), by one ulp. That is the seed that moved.

Every production caller passes 0.5. One ulp is below any tolerance the gates
use, so this is not a physics problem. It is a reproducibility trap: any
refactor that changes inlining around `adapt_alphas` can move this cell, and
a byte-identity gate then reports a change the PR did not make.
