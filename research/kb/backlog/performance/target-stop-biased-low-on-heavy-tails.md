---
type: Backlog Item
title: "A relative-target stop biases σ low on heavy-tailed channels: runs that have missed the tail stop first"
description: "Card 665 at --target-rel 0.01 reads 1.6% low over 20 seeds, corr(log iterations, ratio) +0.85; at 0.003 it reads 0.8% low. A toy with tail index 1.5 reproduces it; fixed k is unbiased."
area: performance
state: open
priority: high
closes_when: "A stop rule whose reported iterations are not chosen by the same draws (e.g. a pilot that fixes k, then k fresh iterations) shows no bias on the toy and no corr(log iterations, ratio) on 665 over 20 seeds, with its point cost measured; or the rule is kept and its bias is documented and bounded."
blocked_by: []
opened: 2026-12-09
tags: [vegas, stop-rule, convergence, bias, heavy-tail, sigma]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
Diagnosed by `vg-sprint-O-physics` in sprint O's P2 from `vg-validator`'s
budget ladder (2026-12-09, v0.4.0, `--parallel-diagrams`).

**The mechanism (`vibegraph-lib/src/budget.rs`).**
- Iterations are combined by a plain unweighted mean per channel. A target run
  refuses a 1/σ² grid.
- The stop compares, per channel, max(quoted Σσᵢ²/k², the empirical scatter of
  the mean), summed over channels. It reads that once iteration ≥
  max(min_iters, warmup + 2).
- On a channel whose per-point weight has a tail index ≲ 2, an iteration that
  misses the tail is low, quotes a small error, and also scatters little. So
  the stop fires preferentially on low runs.
- This is optional stopping. At a k fixed in advance, the mean is unbiased.

**Evidence.**

| | mean vg/MG | corr(log k, ratio) | sd/quoted |
|---|--:|--:|--:|
| 665, `--target-rel 0.01`, 20 seeds | 0.9840 ± 0.0029 | +0.85 | 1.36 |
| 665, `--target-rel 0.003`, 5 seeds | 0.9922 ± 0.0008 | +0.19 | 0.59 |
| toy (tail index 1.5), 1% target, 300 seeds | 0.989 | +0.83 | 1.4 |
| toy, same k fixed in advance | 1.002 | | |
| toy, 0.3% target | 0.9996 | | |

On 665, seeds that stopped at 12–17 iterations average 0.972, and seeds that
ran ≥50 iterations average 0.997. Two runs ended by an outside stop (`Aborted`,
not chosen by the target) read 1.006 (665) and are the least biased in the set.

**Fix candidates.**
- A two-stage stop: a pilot chooses k, then k fresh iterations are reported.
  It removes the bias in the toy at about 2× points.
- A minimum budget after adaptation: this only shrinks the bias.
- A heavier error estimate or a different combination rule: these don't help,
  because both are already in place.

Every campaign run on a relative target is exposed in proportion to its
channels' tails. This changes the same stop code as the signed-σ target (Σ|w|).

Related: [vbf-heavy-resonance-low-at-campaign-budget](../validation/vbf-heavy-resonance-low-at-campaign-budget.md).
