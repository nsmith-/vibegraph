---
type: Backlog Item
title: "A fixed-seed σ differs between the release asset and a local release build of the same commit on 3 of 10 rows"
description: "On the M3 Max, the v0.4.0 aarch64-darwin asset and a local release build of 346a61ee give different σ at the same seed on dy_mmll, ee_mumu and top_decay, all within errors."
area: hygiene
state: open
priority: low
closes_when: "The cause is identified (toolchain version, LTO inlining, libm, or the un-gating) by building the commit both ways without the un-gating, and either fixed-seed σ matches across the two builds or the kb records why it cannot and at what scale it differs."
blocked_by: []
opened: 2026-12-09
tags: [reproducibility, build, toolchain, macos, sigma]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
Found by the M3 Max session in the 1/2/4-lane measurement (2026-12-09). The
run is C4 (iii) (a): same host, seed, neval and card, `--fixed-budget --niter 4
--seed 1 -j 1`. Each binary gives one σ per row across all lane widths.

| row | v0.4.0 asset | local build | Δ | quoted rel. error |
|---|---|---|---|---|
| dy_mmll | 643.6735053 | 644.0245681 | 0.055% | 0.13% |
| ee_mumu | 0.1042596929 | 0.104268786 | 0.009% | 0.02% |
| top_decay | 0.1632598033 | 0.1632429096 | 0.010% | 0.03% |

The other 7 rows agree to every digit. The local build is
`cargo build --release --locked --target aarch64-apple-darwin --package
vibegraph`, with six `#[cfg(test)]` lines removed to enable 2 lanes. The asset
comes from CI. So the difference may be the toolchain, LTO inlining moved by
the un-gating, or the libm.

ULP exactness across builds is not a goal (AGENTS.md). This item asks only for
the cause, because a fixed-seed σ is what the banked lines and reruns compare.
Related: [the reference-data bundle](../../validation/refdata-bundle.md), whose
bytes depend on the zstd version.
