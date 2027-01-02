---
type: Session Report
title: "L3 report: the vector-like-lepton excess was the decay-window floor, and it is already fixed"
description: "Cards 787 and 142 agree with MadGraph 3.7.1 at 1.0022 and 1.0017 on the sprint's head. The 4% on record is v0.3.0's floored decay-chain window, removed by #321 in v0.4.1; restoring that one line brings it back. A new σ row, ttx_wb_narrow, guards it; no production code changed."
status: draft
tags: [sprint-p, report, decay-chains, small-width, breit-wigner, validation]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Branch `sprint-p/L3`. Brief: [L3](L3.md). Item: `vlferm-4321-to-4b-reads-high`.

## Result

**The excess is explained, and the head does not have it.** All four cards force
two vector-like leptons whose width is 5e-8 to 2e-7 of their mass, below
MadGraph's `small_width_treatment` floor of 1e-6. Up to v0.4.0 vibegraph
floored the width in the decay-chain **window** but not in the **propagator**.
Its window was then 77 to 288 true widths wide instead of 15, and kept nearly
the whole line where MadGraph keeps (2/π)·atan(30) = 0.97879 of it, once per
lepton. PR #321 (v0.4.1) fixed this for card 653, which has one such line.
Cards 142, 786, 787 and 788 were not read again after it.

**The brief's premise is out of date:** it lists v0.3.0 and v0.2.2 readings as the
present state. No production change is needed, and none was made.

The predicted excess is the product over both leptons of
`atan(2·15·M·1e-6/Γ) / atan(30)`.

## The decisive runs

"Reverted" is the head with `ForcedLine::window_width` (`cuts.rs:165`) floored at
`M·1e-6` again, and nothing else changed.

| chain | build | vibegraph / MadGraph 3.7.1 | reverted / head | predicted |
|---|---|---|---|---|
| card 787 | head | **1.0022 ± 0.0017** | | 1 |
| card 787 | reverted | 1.0367 ± 0.0018 | **1.0344 ± 0.0016** | 1.0352 |
| `e+ e- > t t~`, both decayed, Γ_t = 2e-7·M | head | **0.9989 ± 0.0007** | | 1 |
| the same | reverted | 1.0339 ± 0.0007 | **1.0350 ± 0.0008** | 1.0350 |

The second chain is the reproduction on a public model: the built-in SM,
`decay_chain_ee500_run_card.dat`, and `DECAY 6 3.46e-05` in the param card.

## Ratios by level

Five seeds a side (MadGraph 11–15, vibegraph 1–5), unweighted means. The error is
the larger of the seed spread and the quoted errors, each over √5. σ in pb.

| build | card | σ | χ²/dof | over MadGraph 3.7.1 |
|---|---|---|---|---|
| MadGraph 3.7.1, refined | 787 | 8.574e-4 ± 1.1e-6 | 1.20 | |
| head, `all` | 787 | 8.593e-4 ± 1.0e-6 | 0.21 | 1.0022 ± 0.0017 |
| head, `single` | 787 | 8.600e-4 ± 1.1e-6 | 1.24 | 1.0030 ± 0.0018 |
| v0.3.0 | 787 | 8.901e-4 ± 0.8e-6 | 0.63 | 1.0381 ± 0.0016 |
| MadGraph 3.7.1, refined | 142 | 8.785e-3 ± 1.0e-5 | 0.57 | |
| head, `all` | 142 | 8.800e-3 ± 0.8e-5 | 0.72 | 1.0017 ± 0.0015 |
| head, `single` | 142 | 8.795e-3 ± 0.9e-5 | 0.34 | 1.0011 ± 0.0015 |
| v0.3.0 | 142 | 9.152e-3 ± 0.8e-5 | 0.60 | 1.0417 ± 0.0015 |

- **The record is reproduced.** v0.3.0 over the gridpack's σ reads 1.0420 and 1.0383
  here, against 1.0412 and 1.0382 in the item.
- **MadGraph's reference is not the cause.** 3.7.1 refined is 1.0038 and 0.9967 times the
  2.9.18 survey, inside the survey's 0.4% error. So 2.9.18 was not rerun.
- **Nor is the pairing:** `single` and `all` agree within 0.2% on both cards.

Card 787 per subprocess directory, head:

| directory | decays | vibegraph | MadGraph 3.7.1 | ratio |
|---|---|---|---|---|
| P1 | `vt t t~`, `vt~ t~ t` | 5.382e-5 | 5.365e-5 | 1.0032 ± 0.0034 |
| P2 | `t b~ ta-`, `vt~ t~ t` | 1.6083e-4 | 1.6106e-4 | 0.9985 ± 0.0026 |
| P3 | `t t~ vt`, `t~ b ta+` | 1.6131e-4 | 1.6110e-4 | 1.0013 ± 0.0030 |
| P4 | `t b~ ta-`, `t~ b ta+` (no second pair) | 4.840e-4 | 4.816e-4 | 1.0049 ± 0.0023 |

P4 is the largest, at 2.1σ of four. On card 142 neither pairing shows a residual. The comparison stops here:
no level below σ differs, so production alone, one decay alone and |M|² at
fixed momenta were **not** run.

The other two cards at head, `--target-rel 0.003`. Their references are the
gridpacks' surveys; 3.7.1 was not run on them.

| card | head, 5 seeds | χ²/dof | MadGraph | ratio | v0.3.0 (item) | predicted excess before #321 |
|---|---|---|---|---|---|---|
| 786 | 1.5793e-02 ± 2.6e-05 | 1.07 | 1.5636e-02 ± 1.2e-04 (2.9.18 survey) | **1.0100 ± 0.0079** | 1.0469 | 1.0406 |
| 788 | 1.4627e-02 ± 2.2e-05 | 1.02 | 1.4657e-02 ± 5.9e-05 (2.9.18 survey) | **0.9979 ± 0.0043** | 1.0383 | 1.0414 |

## Provenance

- **vibegraph:** head is `55a0c861`; v0.3.0 is `36c42ab2`; both release builds.
  Later commits on the integration branch were not measured. `window_width` is the same there.
- **Runs:** `integrate --target-rel 0.002` (0.001 on the top chain), `--seed 1..5`.
- **MadGraph:** the pinned tree `b7687064` (3.7.1), 10 000 events with its own refine.
- **Cards:** each card's `mg/` run and param cards and PDF 325300 on both sides. The only
  changes are `gridpack = False` and `use_syst = False`, on both sides, and
  MadGraph's `iseed` and `nevents`. A key-by-key read of the run card and a `diff` of the
  param card on card 787 show nothing else.
- **Discarded:** a first `single` set on card 787. Its key had landed on a comment line, so
  it had repeated `all` exactly. The set above is a rerun, in which the key takes effect (4 channels, not 9).

## What guards the fix

Two hermetic unit tests in `cuts.rs` guard #321. With the line reverted,
`cargo test -p vibegraph-lib --lib cuts::` gives 123 passed, **2 failed**; on the head, 125 passed:

- `the_window_is_measured_in_the_propagators_width`
- `a_whole_state_forced_line_bounds_shat_from_above`

**A σ row now sees it too:** `ttx_wb_narrow` in `decay_chain_sigma_reference.json`, added after the
orchestrator's approval. It is the top chain above, and the generator and `cli_decay_chain.rs` now take
`widths` per row.

- **Against:** five MadEvent 3.7.1 seeds (20260926–30), ten vibegraph seeds at 2e-3.
- **At the head:** +1.4e-4 ± 5.2e-4, pull +0.26.
- **Mutation:** with the line reverted, +3.51e-2 ± 5.3e-4, pull **+65.9**, and the test fails with
  `rows outside the gate: ["ttx_wb_narrow (all)"]`. `ttx_wb`, the same chain at the physical width, reads
  the same digits either way. This run was in a scratch copy with the other rows removed.
- **Cannot see:** the lineshape, which differs from MadEvent's by design, or anything that moves no weight.

## The item

`closes_when`: one card localised per subprocess against a MadGraph 3.7.1 run of
the same card, and the excess explained or fixed. **Met:** card 787 per
subprocess above; cause named, predicted and reproduced; fixed by #321 in v0.4.1.

## Gate

Measured on `8215be36`, which holds the integration branch with D1. Later commits change only the bundle.

- `cargo test -p vibegraph --profile release-debug --features extended-validation --test cli_decay_chain -- --nocapture`:
  exit 0, `test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2541.67s`.
  The time is inflated: an earlier, stopped run was still using the CPU and wrote to the same log. Only
  the second run counts; both read the same σ on every row they both list.
- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0; the same with
  `--features vibegraph/extended-validation,vibegraph-lib/extended-validation`: exit 0.
- `cargo fmt --all --check`: exit 0.
- `bash scripts/test-madevent-checks.sh` (the generators' result checks): "all MadEvent results cases passed".
- `pixi run kb-lint`: 0 errors, 11 warnings, none on a file changed here.

The orchestrator runs the full suite on the merge.

## Concepts corrected

Five said that the decay window is floored, or quoted the σ difference that followed:
[small-width treatment](../../../process/madevent-small-width-treatment.md),
[resonance and pole maps](../../../phase-space/resonance-and-pole-maps.md),
[defect policy](../../../validation/madgraph-defect-policy.md),
[MadGraph defects](../../../validation/madgraph-defects.md) and
[release scope](../../../pipeline/release-scope.md).

## Found

1. **Other campaign cards may carry the same stale excess.** Any decay chain with
   a forced line below Γ/M = 1e-6, last read before v0.4.1, reads high by up to 2.2% per line.
   Re-reading them on a current release closes this.
