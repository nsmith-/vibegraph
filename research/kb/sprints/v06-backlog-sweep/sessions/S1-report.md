---
type: Session Report
title: "S1 report: the 2→6 row's scale offset is MadEvent's, in two known defects"
description: "MadEvent's channels follow vibegraph's configuration draw on uux_to_ccx_emmm_qcd0. Its printed scales do not, because of the unpermuted first call and stale on-shell flags. MadEvent with both corrected agrees with the three seeds."
status: draft
tags: [sprint-p, scales, clustering, configuration-draw, madgraph-parity, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
measured:
  host: "cloud container, 4 vCPU, linux-64, 2027-01-02"
  command: "see each section"
sources:
  - {id: brief, resource: "S1.md", title: "S1 brief"}
---
Starting commit `f543d963`. Gate commit: `9b193b1b`, which merges the integration
branch at `73993bfb`. Later commits change only bundle files.

**Outcome: MadEvent's side.** vibegraph's draw is right, so no scale, σ or sample
changes. `SCALUP` and `AQCDUP` stay at info on this row, with the measurement in
the cell note.

## What changed

- **`tests/validate_kt_cluster.rs`**: one new oracle-layer test,
  `madevents_printed_scales_miss_the_draw_its_channels_follow`. `compare_run`
  gave up three helpers for it (`RunConstants::settings`, `read_constants`,
  `read_directories`) and does the same as before.
- **`ChannelSet::channel_cuts`** (`coupling/cluster/graph.rs`) is `pub` instead of
  `pub(crate)`, so the test can read the draw's weights. It is the only
  production line changed.
- **`validation/manifest.toml`**: this row's `samples` note.

Concepts corrected:
- `scales-pdf/cluster-scale-channel-dependence.md`: new section, "The printed
  scales of the 2 → 6 row". It holds the full measurement.
- `validation/madgraph-permuted-first-call.md`: "The event record is unaffected"
  holds only with matching on, and its census is about σ alone.
- `validation/kt-cluster-dump-oracle.md`: the new test, and that the dump cannot
  see whether the clustered momenta are the record's.
- `scales-pdf/channel-cut-madgraph-versions.md`: said the offset "has another
  cause"; now names it.

## The defect, on the starting commit

The samples gate on this row alone. The only source differences from `f543d963` were
the `pub` and a print of the samples:

| seed | SCALUP p (D) | AQCDUP p (D) | n_eff | worst kinematic KS p |
|---|---|---|---|---|
| 0x5a4d0001 | 2.9e-4 (0.0263) | 3.0e-4 (0.0263) | 17413 | 0.134 |
| 0x5a4d0002 | 1.6e-2 (0.0192) | 1.3e-2 (0.0196) | 19072 | 0.036 |
| 0x5a4d0003 | 2.6e-4 (0.0265) | 4.2e-4 (0.0259) | 17177 | 3.6e-3 |

On this host all three seeds sit above the 1e-4 floor. The item had one below it. The
offset is there on all three, with the same sign and size.

## The data

`steering/sprint-p-inputs` was not in valdb (checked once), so I regenerated the dump.
- σ equals the bank's, 7.142754e-7 ± 2.167e-9 pb. The event sample does not: 4481
  of 10 000 events are shared. The row is on the script's off-host exclusion list,
  and its dump's hash differs from the manifest's for that reason.
- **The harness reproduces MadEvent first.** The existing engine test passes on this
  dump: 10 000 of 10 000 merge sequences and scale pairs, worst deviation 0, with 142
  events needing the carried flags. I gave it this dump's own branch counts through a
  temporary manifest, since restored.

## The measurement

On MadEvent's 10 000 events, with each configuration's scale and share at the
record's own momenta:

| effect alone | D | events moved |
|---|---|---|
| draw rule: MadEvent's channel against the shares | 0.0006 (draws from the shares: median 0.0008, largest 0.0019 of 200) | none |
| unpermuted first call | 0.0107 | 323 |
| stale `isbw` | 0.0070 | 86 |
| both, the printed `SCALUP` against the draw | 0.0174 | 404 |

- **The item's third candidate**, `checkbw` of the drawn configuration, has no effect
  of its own: the configurations do not differ in distribution, and given the channel
  the tagging reproduces.
- **The unpermuted first call was not one of the three candidates.** Grouped
  MadEvent clusters the sampled point under the folded configuration, then writes the
  permuted legs. It is registered already, for σ under matching.
- **By channel:** configuration 115 (221 events) moves the mean by −5.5 GeV per
  event of the sample; all others together by +1.6. Putting 115 and 440–445 right takes
  D to 0.0010.
- **Channel frequencies:** 27 channels expecting more than 20 events, pull rms 1.01,
  worst +3.2σ. The other 552 hold 351 events against 362 expected.

**End to end**, MadEvent with both states corrected in its own source (a scratch
directory, nothing committed), against vibegraph's three seeds:

| MadEvent sample | `SCALUP` p (D) | `AQCDUP` p |
|---|---|---|
| banked | 2.9e-4, 1.6e-2, 2.6e-4 (0.019–0.027) | 3.0e-4, 1.3e-2, 4.2e-4 |
| replay, as shipped | 1.4e-4, 7.7e-3, 1.6e-4 (0.021–0.027) | 1.7e-4, 1.0e-2, 1.5e-4 |
| corrected, seed 21 | 0.77, 0.86, 0.46 (0.008–0.011) | 0.38, 0.46, 0.86 |
| corrected, seed 22 | 0.50, 0.89, 0.17 (0.007–0.014) | 0.18, 0.67, 0.23 |

Seed 21 is the replay's seed. Its corrected run shares 4619 events with the replay, and
on all 4619 it prints exactly the scale vibegraph computes for that channel and those
legs. Seed 22 is an independent sample.

**What a KS distance can see here.** At 10 000 reference events and n_eff ≈ 17 000,
p = 0.05 is D ≈ 0.017 and the 1e-4 floor is D ≈ 0.028. An offset of 0.0174 sits
below the floor, so whether a seed fails is sampling noise: three passing seeds are
no evidence that it has gone. Scoring MadEvent's own events against the draw removes
the kinematic noise and resolves D ≈ 0.002. KS is weakest in the tails, and it cannot
say which events moved.

## The new test

- **Compares** MadEvent's channel counts, and the mean of its channels' scales, with
  the draw. Every printed scale that differs must be on a permuted event or one with
  carried flags. The printed scales themselves are the control: they must miss.
- **Output:** own scales −0.24σ, printed −26.99σ, worst of 28 channel counts 3.16σ,
  404 events differ, 0 unexplained.
- **Mutations of `channel_cuts`:** equal weights, −25.7σ, **fails**; the pre-3.7
  form `q⁴ − M²`, −5.5σ and channel counts off by more than 10⁴σ, **fails**.
- **Cannot see:** every propagator width doubled **passes** (−0.24σ, 3.43σ). Nor can it
  see a change of the scale's higher moments at fixed channel totals and mean, or an
  error common to all configurations' clustering.

## Gate

On `9b193b1b`. The hermetic checkout was `f0eded03`, which adds only this report.

| command | result |
|---|---|
| `cargo fmt --all --check` | rc 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | rc 0 |
| the same with both `extended-validation` features | rc 0 |
| `cargo test --workspace --no-fail-fast`, with the submodule | 2620 passed, 0 failed, 30 ignored, 83 binaries |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | 2620 passed, 0 failed, 30 ignored, 83 binaries |
| `pixi run --skip-deps -e madgraph validate-alphas` | 2 passed, 0 failed |
| `pixi run --skip-deps -e madgraph validate-scales` | 10 passed, 0 failed, 1 ignored |
| `pixi run --skip-deps -e madgraph validate-scale-couplings` | 1 passed, 0 failed |
| `validate_kt_cluster`, this row's dump and its own counts | **2 passed, 1 failed** |
| `pixi run kb-lint` | 0 errors, 11 warnings (backlog item lengths) |

- **The kT failure is missing data.** `derived_channel_forests_match_the_generated_ones`
  needs six runs' dumps and the brief allows one (`left: 1, right: 6`). The full
  `validate-kt-cluster` has not run on this branch, so the other seven rows are untested
  here. No clustering code changed.
- `validate-alphas` and `validate-scales` each failed before they passed: first for want
  of the NNPDF23 set, which I then fetched, and `validate-scales` once more because
  it read my temporary manifest.
- The 2 → 6 samples gate ran once, before the merge (the table above).
- The integration branch has moved on since `73993bfb`. This branch merges into
  `153f8187` without conflict, and that merge is not tested.

## Item

`two-to-six-scale-spectrum-offset-vs-madevent`:

| `closes_when` | met |
|---|---|
| attributed with a per-event measurement on MadEvent's own events | yes |
| fixed and gated, **or** MadEvent-side with the columns at info and the measurement in the cell note | yes, the second |

After this branch only sprint records link to the item.

## Errors in the brief and the item

- The draw weight on this row is `CC_c`, not `AMP2_c`: its card has `sde_strategy = 2`.
  vibegraph already follows that.
- The row has 10 000 events, not 20 000, so the bank's 163 stale events are 1.6 %.
- The item says the clustering "reproduces all" events, which was read as clearing the
  scale. It reproduces MadEvent's scale for the momenta MadEvent clustered, and those
  are not the record's on half the events.

## Found

1. **`bbx_to_ccx_emmm_qcd0` is probably exposed too.** Same final state, and its bank
   has 81 stale-flag events. Its columns gate, and pass. Unmeasured, as the brief
   limits the dump to one row. Closes when its dump is scored the same way.
2. **No census covers the record.** The first-call census asked which rows' σ moves.
   Other clustered `ickkw = 0` rows with folded channels could print another point's
   scale. Closes when each is compared on its banked events.
3. **The comment on `SCALE_INFO_ROWS`** (`validate_samples.rs`, S2's file) can name the
   cause: MadEvent's printed scale is not a function of its event on 4 % of them.
4. **The dump writer formats every field at every phase-space point.** Deferring that to
   the event write took channel G17 from 78.9 s to 4.7 s with a byte-identical dump. The
   change is to `validation/madgraph/wrappers/ktdump.f`, outside my files, and is not
   committed.
5. **The stale flag and the first call are both one-line fixes in MadGraph.** Together
   they make this row's record agree. `isbw` is not in
   `validation/madgraph-defects.md`, and whether to report it upstream is the owner's
   choice. Closes when it is listed there.

## After the merge

Four follow-ups the orchestrator asked for, after S1 was merged as `08bf1e6c`.

- **`SCALE_INFO_ROWS`** (`validate_samples.rs`): the comment gives the cause and the
  current numbers. Comment only.
- **`wrappers/ktdump.f`**: a record keeps its reals raw and formats them when it is
  written. Byte comparison, old file against new:

  | input | lines | result |
  |---|---|---|
  | every writer routine, on zeros, denormals, infinities, NaN, reals whose bytes are blanks or the markers, extreme integers, and 80 000 random bit patterns | 228 678 | identical, sha256 `5e03e808…38acc5` |
  | channel G17 of this row, after the `SHARD` line, which holds a path and a pid | 88 419 | identical, sha256 `361a3afd…45a76a` |

  G17 went from 78.9 s to 4.7 s. **Nothing depends on the file's hash:** the dump
  manifests hash the dumps, whose bytes do not change, no gate reads those hashes, and
  the dumps are outside the reference bundle. One limit moved: a record over the
  buffer's length is dropped and counted, and raw reals are shorter, so a record that
  was dropped before can now fit. No matched (`ickkw = 1`) replay was run.
- **The stale flags** are in `madgraph-defects.md`, and the first-call entry covers the
  event record. The draft is `research/upstream/madgraph-checkbw-stale-on-shell-flags/`,
  with a MadGraph-only reproducer that was run on 3.7.1: same σ, and `SCALUP` differs on
  27 of 4563 shared events, against 0 in three comparisons of stock runs. The latest
  LTS and release are not checked. Filing is the owner's.
- **The policy row** proposes a registered deviation. α_s(μR)² on the 86 events moves by
  0.84–1.34, +26 % on average and +0.22 % over the sample. That is this row's kinematics
  reweighted; no cross section that reads the scale was measured.

| gate | result |
|---|---|
| `cargo fmt --all --check`; clippy plain; clippy with both features | rc 0 each |
| `validate_samples`, its five quick tests | 5 passed, 0 failed |
| `madevents_printed_scales_miss_the_draw_its_channels_follow` | passed, −0.24σ and −26.99σ |
| `scripts/test-madevent-checks.sh`; `pixi run test-kt-replay-check` | all cases passed; OK |
| `pixi run kb-lint` | 0 errors |

The three banked and long samples tests were not rerun: only a comment changed in
their file.
