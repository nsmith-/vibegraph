---
type: Session Report
title: "H1 report: all three memory limits already hold; a CI test keeps the first from returning"
description: "On f543d96, g g > 5g peaks at 1.06 GB, p p > 5j with every set held at 3.67 GiB, and card 986 at 9.0 GB through VEGAS and bank (9.5 GB in the campaign's musl build). No production code changed; a six-gluon heap test fails at 6.3x when the filters go back to the full expansion."
status: draft
tags: [memory, helicity, evaluator, multijet, sprint-p, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
measured:
  - commit: f543d96
    host: "cloud container, 4 cores, 15 GB; peak RSS only, no timing claim"
    command: "/usr/bin/time -v vibegraph --no-network --output-ldjson integrate <card> -j 4 --seed 1 (section 1)"
---
Brief: [H1](H1.md). Item:
[`helicity-expansion-exceeds-memory-on-seven-gluon-sets`](../../../backlog/performance/helicity-expansion-exceeds-memory-on-seven-gluon-sets.md).

**Outcome.** #306 (helicity filters one combination at a time) and #324, #341 to
#343 (VEGAS sums) already met the item. Every limit holds on the starting commit
f543d96, so no production code changed. The session adds one test,
`vibegraph-lib/tests/helicity_expansion_bytes.rs`, and no public signature.

## 1. Measurements

Peak is `/usr/bin/time -v`'s maximum resident set size. The phase columns are
RSS sampled every 0.5 s against the phase records, in GiB, so a short spike can
fall between samples.

| | limit | peak RSS | enumerate | probe | compile | channels | vegas | configurations | bank |
|---|---|---|---|---|---|---|---|---|---|
| `g g > 5g`, `--check` | 2 GB | **1 037 736 kB** (1 052 212 on a repeat) | 0.04 | 0.87 | 0.87 | 0.79 | | | |
| `p p > 5j`, `--check` | none | **3 851 428 kB** | 0.45 | 3.51 | 3.51 | 3.34 | | | |
| card 986, to the end | 12 GB | **8 803 460 kB** | 1.68 | 6.62 | 7.18 | 7.35 | 7.42 | 7.57 | 8.40 |
| `g g > 5g`, musl | 2 GB | **1 164 764 kB** | 0.03 | 1.11 | 0.83 | 0.83 | | | |
| card 986, musl | 12 GB | **9 264 056 kB** | 1.44 | 7.93 | 8.51 | 7.02 | 6.90 | 6.76 | 8.70 |

The musl rows are the build the campaign runs (`x86_64-unknown-linux-musl`,
`target-cpu=x86-64-v3`, which links mimalloc), at 1a963d64: f543d96 plus the test
and bundle files. The others are the plain glibc release build of f543d96.

- **`g g > g g g g g`**: `integrate gg5g.dat --check` (`sm-no_b_mass`, default run
  card). 2485 diagrams, 112 of 128 helicities kept, 945 channels. RSS is flat at
  about 65 MB until the compile ends. The defect was 5 003 788 kB (L-T2).
- **`p p > j j j j j`**: the same, with `--parallel-diagrams`. 139 015 diagrams,
  636 subprocesses; the compile phase reports 21 878 compiled diagrams in 91
  flavour groups. This number was asked for and is not a limit.
- **Card 986**: inputs from `vibegraph-valdb`, `steering/card-986-inputs`
  (checksums match, apart from `SHA256SUMS`'s entry for itself), with its own PDF
  set, NNPDF31_nnlo_hessian_pdfas (306000), fetched with
  `validation/pdf/fetch.sh`. The brief's fallback set was not needed. The
  campaign argv, with `--min-iters 3 --max-iters 3`: a pilot and a result stage,
  46.0 M evaluations over the run's 6 iterations, then `configurations` and
  `bank` with the maxima scan. 2235 subprocesses, 4274 channels. The run
  completed with rc=0 under a 13 GB watchdog.

With glibc, card 986's RSS rises by 0.05 GiB over the whole VEGAS phase, where v0.3.0
reached 24 GB and sprint O's fd414a11 reached 17.05 GiB. The last iteration is
close to the largest size the run allows (8.76 M evaluations of at most 8.92 M), so a longer run draws more
iterations and not larger ones. Growth beyond six iterations was not measured.

**Not comparable with sprint O's table.** The M3 run of #324 read 4.21 GiB in
`amplitude_probe` and 10.99 GiB in `bank`; this host reads 6.62 and 8.40. The
host, OS and allocator all differ and commits lie between. A comparison would need
the same commit, target, allocator and `-j`, and the same definition of RSS (macOS
leaves compressed pages out of it). The cause of the
higher probe reading was not attributed. The peak is in `bank` on both. In the musl run the probe and compile phases come
within 0.2 GiB of it.

## 2. The test

`the_helicity_filters_never_hold_the_full_expansion` installs an allocator that
records the peak of the live bytes, and runs `prune_zero_helicities` on
`g g > g g g g` in a one-thread pool. It is hermetic and takes 1.6 s.

- **Compares** the peak heap while filtering with the heap the pruned evaluator
  keeps: 21.7 MB over 18.3 MB, 1.19 times. Limits: 1.5 times, and 24 MB kept.
- **Mutation.** In `prune_zero_amplitudes`, the cuts are also decided on
  `expand_helicities` of all survivors through `zero_operand_survivors`, as
  before #306. Output: `the helicity filters peak at 114761236 B for an evaluator
  that keeps 18277074 B, over 1.5 times` (6.3 times), FAILED.
- **Cannot see:** resident memory above the live heap; many sets held at once;
  the filters' memory per extra thread; VEGAS memory. Building the full expansion
  and dropping it without evaluating it reads 1.26 times and passes: the values,
  not the arena, were the 5 GB.

## 3. The item, clause by clause

| clause | verdict | evidence |
|---|---|---|
| `integrate --check` on `g g > 5g` below 2 GB | met | 1.06 GB with glibc, 1.19 GB with musl, section 1 |
| \|M\|² bit for bit or within 1e-12 on the amplitude oracle | met | `amplitude_oracle` passes in both suites below; #306 records bitwise equality |
| σ unchanged on the banked layer | met by #306's record, not re-run here | its PR: 0 differing per-cell values in the full `validate` report and byte-identical grids. This session changes no evaluation |
| compile phase of `p p > 5j` measured | met | 3.51 GiB sampled in the phase, 3.67 GiB peak of the run |
| card 986 through the probe and into VEGAS under 12 GB | met | 9.01 GB with glibc, 9.49 GB with the campaign's musl build, section 1 |

`bank-phase-sets-card-986-memory-peak` is not closed: `bank` still sets the peak.

## 4. Gate

On 146454b8, which merges the integration branch at 5d8988e0 (pushed):
- `cargo fmt --all --check`: clean.
- `cargo clippy --workspace --all-targets -- -D warnings`: `Finished`; again with
  `--features vibegraph/extended-validation,vibegraph-lib/extended-validation`:
  `Finished`.
- `cargo test --workspace --no-fail-fast`: rc=0, 2619 passed, 0 failed, 30 ignored.
- `cargo test --locked --workspace --no-fail-fast` in a worktree without the
  submodule: rc=0, 2619 passed, 0 failed, 30 ignored.

Not run: `validate-sigma`, `validate-helas` and the oracle-layer amplitude gate,
since no evaluator code changed.

## 5. The brief

Its guess was right. Instruction counts were not taken: nothing was redesigned.

## Found

1. **The channels phase on five jets** (for P1): 616 s of the 805 s `--check` run on
   `p p > 5j`, for 945 channels, and 313 s on card 986 for 4274. It adds no
   memory on 5j (3.34 GiB throughout) and 0.2 GiB on 986. Wall times on a shared
   host.
2. **`research/kb/performance/helicity-expansion.md` was stale since #306**; corrected
   on the orchestrator's request. `research/kb/amplitudes/helicity-sum-and-pruning.md`
   still says, in step 1 of its filter, "Probe the full expansion". The probe runs
   the unexpanded program once per combination.
