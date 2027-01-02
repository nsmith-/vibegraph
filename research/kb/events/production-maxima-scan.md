---
type: Design
title: "Production maxima scan: scan once at a chosen recipe, store it, read it in every job"
description: "Design, built in v0.6, for vibegraph scan-maxima: the command, the format-31 record, how generate picks its recipe, the two new report numbers, and why no run is refused over its largest weight. With measured copy rates, acceptances and merged-sample shares."
status: draft
tags: [unweighting, maxima, generate, artifact, production, gridpack, signed-weights, design]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: built, resource: "../sprints/v06-backlog-sweep/sessions/M1-report.md", title: "M1 report: what was built, and the small deviations from this design"}
  - {id: unweight, resource: "../../../vibegraph-lib/src/unweight.rs", title: "ScanBudget, MaxRule, scan_channel, Unweighter::from_stored"}
  - {id: gen, resource: "../../../vibegraph-lib/src/generate.rs", title: "scan_maxima, stored_maxima_mismatch, maxima_for"}
  - {id: art, resource: "../../../vibegraph-lib/src/artifact.rs", title: "StoredMaxima, write_to_path"}
  - {id: nlo, resource: "https://github.com/nsmith-/vibegraph/tree/feat-nlo", title: "feat-nlo: maxima over |w|, MatchedArtifact embeds StoredMaxima (read 2027-01-02)"}
  - {id: report, resource: "../sprints/v06-backlog-sweep/sessions/M0-report.md", title: "M0 report: how the numbers were taken"}
measured:
  host: "cloud container, linux-64, 4 cores, 2027-01-01 and 02"
  commit: "f543d963 plus an uncommitted probe"
  command: "see the M0 report, 'How the numbers were taken'"
---
# Production maxima scan

`integrate` stores one scan of the unweighting maxima: `share` points per
channel, truncated at 0.003. Any other recipe is scanned again by every
`generate` job. This design adds a command that scans an existing grid once at a
chosen recipe and stores the result, so that every production job reads it. It
was built by sprint P's M1, in grid format 31. How maxima and
copies work is [unweighting](unweighting.md) and
[LHEF weight strategy](lhef-weight-strategy.md).

## Decisions in short

1. A new subcommand, `vibegraph scan-maxima <ARTIFACT> -o <OUT>`, not an
   option of `integrate`.
2. An artifact holds one stored scan. `generate` takes each setting from its
   flag if one is named, else from the stored scan if somebody chose it, else
   from the strategy's default. It reads the stored maxima when the result
   equals the stored recipe, and scans otherwise.
3. Grid format 31: one more variant of `StoredScanBudget`, and one trailing
   `Option` field. Formats 24 to 30 read it as absent.
4. `generate` reports `largest_weight_over_maximum` and `most_copies`, in its
   result and in the event file's closing comment.
5. No refusal above a threshold.
6. A gridpack needs no pass-through for the truncation or the budget once the
   scan is stored. `--max-scale` stays a flag of `generate`.
7. The scan writes a new file. Rewriting in place is the same path with
   `--force`. Both go through a temporary sibling and an atomic rename.

Unless somebody runs `scan-maxima`, every command line keeps its events.

## What the measurements say

Three grids: `e+ e- > u u~ g g` at 500 GeV (**ee**, 16 channels, fixed beams),
`p p > e+ e-` plus `+ j` at `ptj = 80` (**DY**, 7 channels, two parts), and MLM-matched
`p p > t t~` plus `+ j` (**tt**, 18 channels, two parts). Ten scan seeds each, 10 000 events
per job, `quota`. The M0 report says how they were taken.

**Copy share of the file, and expected acceptance, in per cent:**

| truncation | budget | ee copies | ee acc. | DY copies | DY acc. | tt copies | tt acc. |
|---|---|---|---|---|---|---|---|
| 0.01 | `share` | 1.44 | 3.83 | 0.98 | 14.6 | 1.04 | 7.16 |
| 0.01 | `share*4` | 1.05 | 3.36 | 0.97 | 12.4 | 1.03 | 8.34 |
| 0.01 | `share*16` | 1.00 | 3.62 | 1.00 | 11.2 | 1.04 | 9.03 |
| **0.003** | **`share`** | **0.75** | **2.50** | **0.35** | **8.01** | **0.43** | **4.33** |
| 0.003 | `share*4` | 0.36 | 1.69 | 0.30 | 7.27 | 0.32 | 3.90 |
| 0.003 | `share*16` | 0.31 | 1.22 | 0.29 | 6.38 | 0.32 | 4.02 |
| 0.001 | `share` | 0.64 | 2.34 | 0.19 | 6.15 | 0.25 | 3.62 |
| 0.001 | `share*4` | 0.22 | 1.36 | 0.15 | 5.66 | 0.15 | 2.73 |
| 0.001 | `share*16` | 0.15 | 0.77 | 0.12 | 4.97 | 0.13 | 1.93 |
| 0 | `share` | 0.59 | 2.32 | 0.12 | 2.99 | 0.20 | 3.38 |
| 0 | `share*4` | 0.24 | 1.30 | 0.041 | 2.17 | 0.076 | 2.16 |
| **0** | **`share*16`** | **0.098** | **0.67** | **0.018** | **1.92** | **0.032** | **1.28** |

Bold: today's default, and the default proposed for `scan-maxima`. Between them, copies
fall by 8 (ee), 20 (DY) and 14 (tt) for 3.8, 4.2 and 3.4 times the trials. `unit` gives the
same shares within their spread over seeds (ee has one part, where the two strategies are
one). A larger budget buys nothing at 0.01, where the maximum converges to a quantile. It buys
most at 0, where the maximum keeps growing.

**Largest weight over its maximum** (median and largest of ten jobs, `quota`):

| truncation, budget | ee | DY | tt |
|---|---|---|---|
| 0.01, `share` | 7.8, 22 | 6.5, 9.5 | 6.4, 16 |
| 0.003, `share` | 5.9, 16 | 4.7, 8.2 | 4.5, 12 |
| 0.001, `share` | 5.8, 13 | 4.7, 7.4 | 4.8, 11 |
| 0, `share` | 6.1, 12 | 4.7, 7.4 | 4.5, 11 |
| 0, `share*4` | 4.0, 12 | 3.1, 7.6 | 2.5, 9.4 |
| 0, `share*16` | 3.4, 8.6 | 1.7, 6.8 | 2.3, 5.9 |

The most copies of one event is this number rounded up or down, in every job. So no scan
that was tried ends copies: the largest weight of a tail this heavy is not found by a finite scan. "Plain
unweighting against the largest weight" means few copies, not none.

**Expected against realised acceptance.** Realised over expected is 0.98 to 1.01 in the
mean of ten seeds for every row at 10 000 events. Where copies are many it is below 1 by
about their share, since a trial accepts at most one event. The expected acceptance itself
moves from one scan seed to the next by 9% (DY), 22% (ee) and 24% (tt) at the
default recipe.

**Merging.** The backlog item expects that jobs which each scan for themselves under-count
rare large weights once merged. They do not. Shares of the cross section, in per cent, with a raw
weight above 1, 2 and 4 times a fixed reference (the 1% maxima of a long scan):

| | jobs x events | maxima | above 1 | above 2 | above 4 |
|---|---|---|---|---|---|
| **DY**, independent weighted pools | | | 3.671 ± 0.007 | 0.934 ± 0.008 | 0.089 ± 0.003 |
| truncation 0, `share` | 800 x 1000 | each job its own | 3.645 ± 0.017 | 0.929 ± 0.011 | 0.094 ± 0.007 |
| | | one for 40 jobs | 3.655 ± 0.020 | 0.943 ± 0.012 | 0.092 ± 0.006 |
| truncation 0.003, `share` | 800 x 1000 | each job its own | 3.673 ± 0.023 | 0.929 ± 0.017 | 0.094 ± 0.007 |
| | | one for 40 jobs | 3.685 ± 0.025 | 0.937 ± 0.016 | 0.093 ± 0.006 |
| same, **each event counted once** | 800 x 1000 | each job its own | 3.359 ± 0.020 | 0.630 ± 0.010 | 0.031 ± 0.002 |
| | | one for 40 jobs | 3.370 ± 0.019 | 0.639 ± 0.015 | 0.031 ± 0.002 |
| **tt**, pools | | | 3.534 ± 0.014 | 0.736 ± 0.008 | 0.130 ± 0.007 |
| truncation 0, `share` | 400 x 2000 | each job its own | 3.510 ± 0.020 | 0.724 ± 0.016 | 0.142 ± 0.011 |
| | | one for 20 jobs | 3.515 ± 0.018 | 0.734 ± 0.015 | 0.151 ± 0.010 |
| **ee**, pools | | | 2.619 ± 0.030 | 0.938 ± 0.025 | 0.341 ± 0.019 |
| truncation 0, `share` | 400 x 2000 | each job its own | 2.593 ± 0.024 | 0.930 ± 0.019 | 0.332 ± 0.019 |
| | | one for 20 jobs | 2.580 ± 0.024 | 0.933 ± 0.020 | 0.335 ± 0.016 |

The reason is the copies. Whatever a job's maximum is, an event of weight `w` is
drawn with probability `min(1, w/w_max)` and written `max(1, w/w_max)` times in the mean, which is
`w/w_max` in either case. So each job is a fair sample by itself, and a merge of fair samples is
fair. Errors are those of 20 productions. A first pass on ee and tt with
an eighth of these events read up to 2 sigma low above 4, which more events removed: the
region is a few hundred events in 800 000, and its errors are not Gaussian at small counts.

The shares do fall when a downstream step drops repeated events: on DY a third of the
region above 4 is left at today's default. Sharing one scan does not mend that, as the
last two DY rows show. Fewer copies do, which is what a stricter scan gives.

**So the command is worth building for three reasons, and the merging bias is not one:** few
copies, hence fewer repeated detector simulations; one scan instead of one per job;
and a cost in trials known before the production starts.

## 1. The command

```text
Scan a saved grid's unweighting maxima once and store them in the artifact

Every `generate` job then reads the same maxima instead of scanning. Integrates
nothing: the cross section and the grids are copied unchanged.

Usage: vibegraph scan-maxima [OPTIONS] --output <FILE> <ARTIFACT>

Arguments:
  <ARTIFACT>  The artifact `vibegraph integrate` wrote

Options:
  -o, --output <FILE>
          The artifact to write: ARTIFACT with its stored maxima replaced. May
          be ARTIFACT itself, with --force
      --max-truncation <SHARE>
          Share of each channel's scanned cross section its maximum may leave
          above itself. 0 takes the largest weight the scan saw [default: 0]
      --scan-points <N|share|share*K>
          Points the scan spends on each channel: N on every one, `share` for
          the integration's own per-channel budget, `share*K` for K times that
          [default: share*16]
      --seed <SEED>
          Seed of the scan; defaults to the one `integrate` scans on
      --force
          Overwrite FILE if it exists
  -j, --threads <THREADS>
```

plus the global options.

**Why a subcommand.** `integrate` takes a proc card or a diagram artifact and
produces a grid. Here the grid exists, and no option of `integrate` but the
thread count applies. An `integrate --scan-only GRID` would have to refuse its
thirty-odd other options one by one. The precedent is `inspect`, a command of
its own that takes a grid.
`integrate --max-truncation/--scan-points`, to choose the recipe at the first
scan, is a convenience that can be added later through the same record. It is
not needed to close the item, and it would not serve the grids that exist.

**Cost in the documentation.** Registering a subcommand without pinned
`display_order` moved 111 lines of other commands' help
(`new-subcommand-reorders-global-options`). With `display_order = 900` and up on
every global argument, the same registration added one line to the top-level
list and nothing else outside its own section. M1 pins the order in a first
commit, which moves 130 lines once, and adds the command in the next. That meets
the backlog item too. The two lists that name every command,
`vibegraph-cli/tests/cli_reference_docs.rs` (`COMMANDS`) and
`scripts/gen-cli-docs.sh` (`commands=(...)`), each gain `scan-maxima`.

**Defaults 0 and `share*16`.** A bare `scan-maxima` must not reproduce what
`integrate` stored already. The defaults are the strict end of the table above,
which is what the item's user asked for. The command prints the expected
acceptance, so a user who finds it too dear runs it again with a larger share.

**The seed** defaults to `artifact.seed ^ MAXIMA_SCAN_SEED_OFFSET`, the one
`integrate` scans on. Two checks follow from that. `--max-truncation 0.003
--scan-points share` reproduces `integrate`'s stored maxima bit for bit. And each
channel's scan is one sequential stream, so `share*K` extends `share*(K-1)`:
at truncation 0 no maximum falls when K grows.

**Memory.** At truncation 0 a scan holds no weights. Under a truncation it holds
each non-zero weight (8 bytes) until its channel is done, for the channels in
flight.

**Flow.** Read with `IntegrateArtifact::read_hashed`; rebuild the card, model and
PDF assets exactly as `generate::run` does (the shared part moves to a function
both call, with `generate`'s checks of process, model, collider energy and banked
amplitudes); call `vibegraph::generate::scan_maxima`; set `stored_maxima`,
`maxima_scan` and `format_version`; write. `is_watchable` is true for it.

**Output**, in text mode (the DY grid above, rounded):

```text
maxima:   16 times each channel's share of the integration budget, the largest weight seen, scan seed 1554455157
          summed maximum 3.568e1 nb, expected acceptance 1.92% (52 trials per event; 4.2 times the trials of the maxima it replaces)
saved:    grid-strict.bin.zst
```

The ratio to the replaced maxima is left out where there were none.

**Errors**, each with its existing `ErrorKind`:

| Case | Kind | Message |
|---|---|---|
| OUT exists, no `--force` | as `integrate` | `<OUT> already exists (pass --force to overwrite)`, before anything is read |
| signed interference card | `run` | `GenerateError::SignedMatrixElement`'s text, as `generate` prints it |
| the artifact is not this build's (process, amplitudes, energy) | `artifact` | `generate::cli_error`'s, shared |
| PDF set missing | `pdf` | as `generate` |
| stop requested | `run` | `the maxima scan was stopped; <OUT> was not written` |
| no channel found a weight | `run` | `GenerateError::NoUsableWeight`'s text and `(--scan-points)`, as `generate` |
| some channels found none | warning only | `channel J: none of N scan points carries weight; generate will draw no event there` |
| bad `--max-truncation`, `--scan-points` | `usage` | `generate`'s parsers, shared |

No new kind is needed.

## 2. One stored scan, and how `generate` picks

**Options.** (a) One scan. (b) A list, with `generate` taking the matching one.
(c) One per strategy. A list needs a rule for which entry a bare `generate`
reads, which is the "chosen" flag of (a) again, and it lets two jobs of one
production read different maxima because one of them named a flag. A second
recipe is a second file: an artifact is small beside a sample, and its name tells
the jobs apart. (c) fails on `buffer` and `quota` sharing maxima legitimately.
**Recommended: (a).**

**The recipe of a run** is set per setting, for `max_truncation` and `scan_points`
separately:

1. the flag, if the command line names it;
2. else the stored scan's value, if `maxima_scan.origin` is `Command`;
3. else today's default (`share`; 0.003 for `quota` and `unit`, 0.01 for
   `buffer`).

Step 2 is limited to `Command` so that `--strategy buffer` on a plain
`integrate` artifact still scans at 0.01, as it does now. After a `scan-maxima`,
`buffer` reads the chosen scan too: the user chose it for this artifact.

The stored maxima are read when `--rescan` is not given, the run's recipe equals
the stored one and the channel counts agree. Otherwise the run scans under its
own recipe, on a seed derived from its own, as now.

The full table, for `generate`. "Flags" are `--max-truncation` and `--scan-points`; "agree"
means that each one named equals the stored value. No row refuses. R1 to S6 name the log
lines below it.

| Stored scan | Strategy | Flags | `--rescan` | Result | Log |
|---|---|---|---|---|---|
| `integrate`'s (0.003, `share`) | `quota`, `unit` | none | no | read, as now | info R1 |
| `integrate`'s | `quota`, `unit` | agree | no | read, as now | info R1 |
| `integrate`'s | `quota`, `unit` | one or both differ | no | scan; the unnamed setting is the strategy's default, as now | info S1 |
| `integrate`'s | `buffer` | none, or `--scan-points` alone | no | scan at 0.01, as now | info S2 |
| `integrate`'s | `buffer` | `--max-truncation 0.003`, budget unnamed or `share` | no | read, as now | info R1 |
| `integrate`'s | `buffer` | `--max-truncation` other than 0.003, or a budget other than `share` | no | scan, as now | info S1 |
| chosen | `quota`, `unit` | none, or agree | no | **read** | info R2 |
| chosen | `buffer` | none, or agree | no | **read** | info R2, and R3 if truncated at other than 0.01 |
| chosen | any | one or both differ | no | scan; the unnamed setting is the **stored** one | **warn** S3 |
| `integrate`'s | any | any | yes | scan under the flags, else the strategy's default, as now | info S4 |
| chosen | any | any | yes | scan under the flags, else the **stored** recipe | info S4 |
| none | any | any | either | scan under the flags, else the strategy's default, as now | info S5 |
| any, with another channel count | any | any | no | scan under the same recipe | info S6 (chosen: warn) |

A flag cannot conflict with another flag: `--rescan` with a named recipe scans under that
recipe. `stochastic-rounding` is refused before any of this, as now.

```text
R1 maxima:   stored by integrate: <budget>, <rule>, scan seed N; not scanned
R2 maxima:   stored by scan-maxima: <budget>, <rule>, scan seed N; not scanned
R3 maxima:   --strategy buffer truncates at 0.01 by default; this run reads maxima truncated at 0 (the largest weight seen), as scan-maxima stored them. Name --max-truncation 0.01 to scan at the default
S1 scan:     not reading stored maxima: --max-truncation asks for X, the stored maxima were truncated at 0.003
S2 scan:     not reading stored maxima: buffer strategy truncates at 0.01
S3 the warning below
S4 scan:     not reading stored maxima: --rescan asks for a scan
S5 scan:     not reading stored maxima: the artifact stores no maxima (format version N)
S6 scan:     not reading stored maxima: the stored maxima cover A channels, the artifact has B
```

R1 and S1 to S6 but S3 are today's texts. S1 has today's second form for `--scan-points`.

**A mismatch against a chosen scan warns** instead of refusing. The flags are
explicit, and the sample is still correct. What is lost is the one thing the
chosen scan was for, and a line at info level (today's) is easily missed in a
batch log (at `warn`):

```text
S3 maxima:   not reading the maxima stored by scan-maxima: --max-truncation asks for 0.003, they were scanned at 0. This job scans its own; to give every job the same ones, store them with `vibegraph scan-maxima`.
```

A mismatch against `integrate`'s own scan keeps its info line.

**In the library**, `GenerateOptions::scan_points` and `max_rule` become
`Option<ScanBudget>` and `Option<MaxRule>`, `None` meaning "not named", and
`max_rule_named` goes. One function resolves them:

```rust
/// The budget and rule a run scans or reads its maxima under.
fn recipe(options: &GenerateOptions<'_>, stored: Option<(&StoredMaxima, &MaximaScanRecord)>)
    -> (ScanBudget, MaxRule)
```

Everything downstream takes its result and no longer reads the options. In the CLI
`--scan-points` loses its clap default, since a default cannot be told from a
named value; its help says "defaults to `share`, or to what `scan-maxima`
stored".

## 3. The record

`StoredMaxima` and `StoredChannelMaximum` keep their shape. `feat-nlo`'s
`MatchedArtifact` embeds `StoredMaxima` under a format number of its own, so a
field added there would break its files.

```rust
pub enum StoredScanBudget {
    PerChannel(u64),
    IntegrationShare,
    /// `share*K`: K times the points the integration spent on the channel per
    /// iteration.
    ScaledShare(u64),                       // appended: bincode tag 2
}

/// Who chose the recipe the stored maxima were scanned under, and what they cost.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaximaScanRecord {
    pub origin: ScanOrigin,
    /// The vibegraph version that ran the scan, which for a `scan-maxima` need
    /// not be the one that ran the integration.
    pub writer_version: String,
    /// Accepted events per trial the maxima predict: the integrated |sigma| over
    /// the summed maximum, before any `--max-scale`.
    pub expected_acceptance: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ScanOrigin {
    /// `integrate`'s own scan, under its default recipe. A generation reads it
    /// only where its own recipe is the same.
    Integration,
    /// `vibegraph scan-maxima`: a generation that names no recipe takes this one.
    Command {
        /// SHA-256 of the artifact file the scan read.
        scanned_sha256: String,
    },
}

pub struct IntegrateArtifact {
    // ... unchanged, ending in `sigma_abs_pb`
    /// How `stored_maxima` came to be; `None` exactly where there are none, or
    /// where the file is older than format 31 and holds `integrate`'s own.
    pub maxima_scan: Option<MaximaScanRecord>,
}
```

- **What it covers.** One entry per channel in artifact order, as now, so every
  part. The budget, truncation and seed are in `StoredMaxima`. The PDF set, the
  parameters, the cuts and the grids are the artifact's own.
- **The summed maximum is derived** (`sum of channels[j].w_max`), not stored: two
  copies of a number can disagree. The acceptance is stored because its numerator
  depends on the kind of artifact.
- **Files of format 24 to 30** decode with the missing `Option` tags appended, as the
  earlier trailing fields do. `maxima_scan` is then `None`, treated as
  `Integration`. The report derives the acceptance for them.
- **Older builds** refuse a format-31 file by its number.
- **`scan-maxima` on a file of format 24 to 30** writes format 31. Other fields keep what
  the reader gave, and `IntegrateArtifact::writer_version` stays `integrate`'s. No code
  branches on `format_version` after reading, only the log and `inspect` print it
  (checked at f543d963), so the new number claims nothing false.
- **Tests that build an artifact by hand** gain one `maxima_scan: None` each.

**Signed weights.** On `feat-nlo` the maxima are over |w|, `r` is `|w|/w_max`, and the
acceptance is `sigma_abs / sum w_max`. Each field here is defined so that it
holds unchanged: `w_max` is the largest |w|, `expected_acceptance` uses
`sigma_abs_pb`, and `largest_weight_over_maximum` is a ratio of moduli. Signs need no
field: they belong to events, not to maxima. So `feat-nlo` merges with grid format
31 as it is. Three things change there:

- `generate/matched.rs` calls `stored_maxima_mismatch(stored, channels, options)` and
  reads `options.scan_points` and `options.max_rule`. It calls `recipe` instead, with
  no record (`None`), which is today's behaviour.
- `sample_options()` in the CLI drops `max_rule_named`.
- `scan-maxima` on a matched artifact is refused by its magic number, naming the
  kind: `matched artifacts keep the maxima their integration scanned`. Accepting one
  needs a `maxima_scan` field in `MatchedArtifact` and a step of *its* format number
  (5 on that branch). That is `feat-nlo`'s decision, and the grid format does not
  move.

## 4. What is reported

**`generate`'s result** (`--output-ldjson`) gains five keys, all additions:

| Key | Meaning |
|---|---|
| `largest_weight_over_maximum` | the largest `r = \|w\|/w_max` over the run's trials, after `--max-scale`; below 1 where nothing was overweight |
| `most_copies` | the largest number of records of one event, the `m` of `#vibegraph copy k of m`; 1 where nothing was repeated, and under `buffer` |
| `acceptance` | accepted events over trials, over all parts, with `--max-scale` in it |
| `max_scale` | the `--max-scale` of the run; 1 by default |
| `maxima_scan` | the scan the maxima came from, whether read or run here |

`maxima_scan` is one object, the same everywhere it appears:

```json
{"scan_points": "share*16", "max_truncation": 0.0, "seed": 1554455157,
 "origin": "scan-maxima", "summed_maximum": 3.568e4, "expected_acceptance": 0.0192}
```

`scan_points` is spelled as the flag takes it, `origin` names the command whose
scan it is, `integrate`, `scan-maxima` or `generate` (this run scanned), and `summed_maximum` is in the result's `unit`. `integrate`'s
and `inspect`'s results carry it too, `null` where no maxima are stored.
`scan-maxima`'s own result is `{artifact, output, unit, maxima_scan, replaced,
channels, empty_channels, draws}`, where `replaced` is the former `maxima_scan` or
`null`. `maxima` (`stored` or `scanned`) stays.

**`acceptance` against `expected_acceptance`.** The expected one is a property of the stored
scan, so it is *before* `--max-scale`, in the artifact and in every result. A run with
`--max-scale S` expects `expected_acceptance / S`. `acceptance` is what the run did, with the
factor in it. So compare `acceptance` with `expected_acceptance / S`. It reads lower by the
share of the cross section above the maxima, since a trial accepts at most one event however
large its weight: 2% on ee at 0.01, under 1% on most rows above. What is left is
statistical, and includes the integration's own error on sigma. The result carries `max_scale`
too, so that the comparison needs no command line. `scan-maxima` has no `--max-scale`.

**The text log** adds to the closing summary
`maxima:   largest weight 3.41 times its maximum; at most 4 copies of one event`.

**In the event file.** The header gains one line,
`maxima share*16 truncation 0 scan seed 1554455157`, after `seed`. It does not say
whether the maxima were read or scanned, so a run that reads them and a
`--rescan` on the same seed stay byte-identical, which
`cli_stored_maxima` checks. The closing comment's count line becomes

```text
drawn 9999 written 10000 duplicates 1 most_copies 2 largest_weight 1.87
```

They belong there because shards are merged as files, and the largest ratio of a
merged sample is the maximum over its shards' records. `sample_records_in`
looks words up by key, so an older reader passes over the two new pairs. A new
line with an unknown first word would end its parse, so nothing is added as one.
These are comments: no event record changes.

**Plumbing.** `UnweightStats::ratio_max` exists. `EventSource` gains
`fn largest_ratio(&self) -> f64 { 0.0 }`, which the two sampling sources
override (the maximum over parts under `quota`). The copy count is taken where
`COPY_MARKER` is written. `EmitSummary` carries both.

## 5. No refusal above a threshold

**Options.** (a) Never refuse, report the two numbers. (b) Refuse when the largest weight
over its maximum passes a default. (c) An option `--max-overweight R`, off by default.
**Recommended: (a).**

Jobs that a threshold would have refused, DY grid, budget `share`, in per cent (1000 events: 800 `quota`
jobs, each on its own scan; 10 000: 20 jobs, both strategies; 100 000: 30 jobs, both strategies):

| largest weight above | 0.003, 1000 | 0.003, 10 000 | 0.003, 100 000 | 0, 1000 | 0, 10 000 | 0, 100 000 |
|---|---|---|---|---|---|---|
| 2 | 43 | 100 | 100 | 21 | 95 | 100 |
| 3 | 19 | 95 | 100 | 9 | 85 | 100 |
| 5 | 5 | 45 | 93 | 3 | 45 | 83 |
| 10 | 1 | 5 | 47 | 1 | 5 | 57 |

1. **It measures the size of the job.** The largest weight is an extremum and grows with the
   number of events. The same grid passes at 1000 events a job and fails at 100 000. No
   constant is right for both. The copy share, which is what costs
   simulation time, does not grow: 0.35% and 0.36% at 0.003 for 10 000 and 100 000 events. One
   100 000-event job held an event 124 times above its maximum.
2. **It biases what is left.** A refused job is one that met a rare large weight. Leaving those
   jobs out takes that weight out of the merge. On DY at today's default, refusing above 3 loses 19%
   of the 1000-event jobs and halves the region above 4 (0.046 ± 0.004 against 0.094 ± 0.007%).
   Refusing above 2 empties it (0.005 ± 0.001%). Without the refusal the sample shows no
   bias. On tt at truncation 0, 2000 events a job, refusing above 3 loses a quarter of the jobs and
   takes the region from 0.142 ± 0.011 to 0.082 ± 0.007%.
3. **It comes at the end.** The weight is known when it is drawn, so a job is lost after the
   work is done, and running it again with another seed is the selection of point 2.
4. **The precedent does not refuse.** MadGraph logs `trunc_cross`, cuts the weight and goes on
   ([unweighting](unweighting.md)).

(c) carries points 1 to 3 to whoever sets it, under a name that reads like a safety. What a
production needs is the decision before it starts, which is `scan-maxima`'s expected
acceptance, and a number to look at afterwards. A production tool that wants a limit has both numbers in
the result record, and should act on `duplicate_share`, which does not grow with the job, by choosing
a stricter scan for *every* job.

## 6. Gridpacks

`runcmsgrid.sh` calls `generate <artifact> --seed $2 --nevents $1`. With the scan
stored by `scan-maxima`, that line already reads the chosen truncation and budget,
so neither is passed through, and two jobs of one gridpack cannot differ. The
person who builds the gridpack runs, once:

```bash
vibegraph scan-maxima grid.bin.zst -o grid-strict.bin.zst
```

and packs the second file. `--max-scale` is a property of the run and multiplies
whatever maxima it reads. A gridpack that wants one writes it into the script as a
constant. Storing it in the artifact would give one factor two homes, and the product of
both is what nobody would expect. When `cms-gridpack-export-command` is built, it takes
the artifact as it is, and `--max-scale S` as an option that goes into the script.

## 7. Writing the file

**Options.** (a) Always in place. (b) Always a new file. (c) A new file, with in
place allowed by naming the same path and `--force`. In place by default means that
an interrupted or regretted scan has touched the product of a long integration.
`integrate` and `generate` both take an output path and `--force`.
**Recommended: (c).**

**Atomicity.** `write_to_path` calls `std::fs::write` today, which truncates the
target first. A reader at that moment sees a short file, and a full disk leaves one.
It changes to what event files do: a hidden sibling,
`.{name}.{pid}.partial`, opened with `create_new`, flushed, then renamed.
`integrate` gains the same safety.

**Two jobs at once.**

- A `generate` that opened the old file goes on with the old maxima: the file is read
  whole at the start, and a rename leaves an open file as it was.
- Two `scan-maxima` to one path: each renames a complete file, and the last one
  stands. Both read the same grids, so either file is valid. Two hosts sharing a
  directory and a process id collide on `create_new`, and the second fails with the
  file's name.
- A production during which the artifact is replaced has jobs on two sets of maxima.
  The samples stay correct, and the event files say which: their header
  carries the artifact's SHA-256, and now the recipe and scan seed.

**Provenance.** `scanned_sha256` ties the new file to the one it was made from. σ,
grids, model, diagrams, cards and amplitude probes are copied, and a test compares
them.

## What a v0.5.0 user notices

- A new command, `vibegraph scan-maxima`.
- `generate` on an artifact nobody ran it on writes the same events. The file differs
  in two comment lines, and the result has five more keys.
- New artifacts are format 31, which v0.5.0 refuses by number. Old ones are read.
- Options appear in a different order in `--help`, once.

## Tests for M1

Each with the mutation that must fail it.

| # | Test | Mutation |
|---|---|---|
| 1 | `scan-maxima --max-truncation 0.003 --scan-points share` on `integrate`'s artifact gives `integrate`'s `StoredMaxima`, bit for bit | another default seed |
| 2 | a bare `generate` after a chosen scan at (0, `share*4`) reports `maxima: stored` and that recipe | step 2 of the recipe rule dropped |
| 3 | the same artifact under `--strategy buffer` reads the chosen scan and logs R3, and a plain `integrate` artifact under `buffer` still scans at 0.01 | step 2 applied to `Integration` too |
| 4 | a chosen scan at (0, `share*4`) read, and the same recipe with `--rescan` on the matching seed, write byte-identical files | header line taken from the source of the maxima |
| 5 | `--max-truncation 0.003` against a chosen scan at 0 scans at (0.003, the chosen budget) and logs at `warn`; against `integrate`'s scan it logs at `info` | level fixed at `info`; the unnamed setting taken from the default |
| 6 | at truncation 0, each channel's maximum at `share*4` is at least that at `share`, and one is larger | the scan seed mixed with K |
| 7 | a format-30 file (the committed fixture, or bytes cut by the trailing tag) reads with `maxima_scan: None`, and `generate` on it writes the events it wrote before | the 30 arm of the reader removed |
| 8 | `StoredScanBudget::ScaledShare(7)` round-trips, and the tags of the two older variants are 0 and 1 | the variant inserted first |
| 9 | σ, grids, probes, cards, `writer_version` of `integrate` are equal before and after `scan-maxima`; `scanned_sha256` is the input file's digest | the output's digest recorded |
| 10 | `-o` on an existing path without `--force` fails before the scan and leaves the file's bytes; in place with `--force` succeeds | the check dropped |
| 11 | a write that fails (the target's directory made unwritable, or the temporary name taken) leaves the old file and no partial one | `std::fs::write` restored |
| 12 | `largest_weight_over_maximum` and `most_copies` agree with the file: the largest `m` over its `copy k of m` lines, and `most_copies` is the floor or the ceiling of a ratio no larger than the reported one | part 0's ratio reported for all parts |
| 13 | under `buffer`, `most_copies` is 1 and the largest `XWGTUP` over the mode is `largest_weight_over_maximum`, in a run that has an overweight | ratio taken before `--max-scale` (run with `--max-scale 2`) |
| 14 | `expected_acceptance` agrees with `acceptance` within 5 standard errors and the share above the maxima, on a two-part card, and agrees after division by 2 under `--max-scale 2`; and equals σ over the sum of the file's `w_max` | the scale of `observable.per_natural_unit` dropped |
| 15 | the closing comment with the two new pairs is read by `sample_records_in`, as is one without them | the pairs written as a line of their own |
| 16 | a signed interference card is refused with `generate`'s message, and a stop request writes nothing | the stop check after the scan dropped |
| 17 | the reference test covers `scan-maxima`, and adding a command moves no other command's help: every global argument has an explicit `display_order` | one global argument without it |
| 18 | the ldjson schema test pins the keys above on `generate`, `integrate`, `inspect` and `scan-maxima` | a key renamed |

What they cannot see: a scan that misses a region of phase space. All of them pass
on such a grid, as `expected_acceptance` does, since both sides are blind to
the same points. A wrong tail shows only in a comparison of weights with another
sampler.

## Concepts M1 changes

[Unweighting](unweighting.md) ("Stored maxima": also says 1% where the code stores at
0.003), [LHEF weight strategy](lhef-weight-strategy.md), [generate](generate.md),
[artifact versioning](../pipeline/artifact-format-versioning.md), and
`docs/src/cli/overview.md` ("Event weights": the recipe rule, the new command, and
"`--scan-points share*K` barely moves the copy share", which holds under a
truncation and fails at 0).
