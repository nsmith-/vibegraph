---
type: Session Report
title: "G1 report: CI compiles the gated targets and refuses build output; generators refuse empty results"
description: "ci.yml lints the extended-validation targets and checks tracked files; release.yml sets --latest from the tags; build.sh and the MadEvent generators refuse a run with no positive finite σ or a short event file. Shown on stubs, on real MadGraph runs and on the whole banked bundle."
status: draft
tags: [sprint-p, ci, release, madgraph, generators, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
measured:
  host: "cloud container, 4 vCPU, linux-64, 2027-01-01"
  command: "see each section"
sources:
  - {id: brief, resource: "G1.md", title: "G1 brief"}
---
Starting commit `f543d963`. Gate commit: `f8756a82`, which merges the integration
branch at `a7b34943`; later commits change only this report. No amplitude, sampling or
reference number changes.

## What changed

- **`ci.yml`, job `test`**: a third step,
  `cargo clippy --workspace --all-targets --locked --features
  vibegraph/extended-validation,vibegraph-lib/extended-validation -- -D warnings`.
- **`ci.yml`, new job `scripts`** (in `all-pass`; compiles nothing):
  `scripts/check-tracked-files.sh` and three self-tests.
- **`release.yml`**: `publish` passes `--latest=$(git tag --list | bash
  scripts/release-latest.sh "$TAG")` and checks out with `fetch-depth: 0`.
- **`madevent_seeds.sh`**. What another generator calls:
  - `mes_check_sigma RESULTS`: refuses anything but a positive finite value with
    a finite error; prints `<value> <err>`.
  - `mes_check_events LHE NEVENTS`: refuses a short or unreadable event file;
    prints the count.
  - `mes_card_nevents CARD`: prints the card's `nevents`.
  - `mes_run_seed PROCDIR TAG LOG [NEVENTS]`: applies the σ check always and the
    event check when given `NEVENTS`, before it writes the record.
  - `mes_seed_kept PROCDIR TAG CARD [NEVENTS]`: whether a kept run serves.
  - `mes_check_run` is unchanged for its callers.
- **The generators** use those (table below). **`build.sh`** checks every row it
  launches. It moves a failed row to `output/failed/<row>`, because a
  directory left in place is skipped as "already exists" by the next build.

| generator | σ | event count | why |
|---|---|---|---|
| `build.sh` | yes | yes | the `samples` gates read the events |
| `gen_hadronic_sigma.sh`, `gen_mlm_references.sh`, `gen_decay_chain_events.sh` | yes | yes | events are kept and read |
| `gen_decay_chain_sigma.sh`, `gen_grammar_sigma.sh`, `gen_onshell_veto.sh` | yes | yes | the references state the event count |
| `gen_decay_widths.sh` | yes | first `t_bev` seed only | that sample is binned and banked; the other widths read no event |
| `gen_config_share.sh`, `gen_higgs_window.sh`, `gen_pta_windows.sh` | yes | no | cross sections only; a window may not fill `nevents` |
| `gen_kt_cluster_dumps.sh` | yes | by its `reproduce` step | it compares the count with the banked file |
| `bank_seeded_sigma.sh` | yes | yes | already did |

## The defects, on the starting commit

`mes_run_seed` with a stub `generate_events` that exits 0, first call then second:

| `results.dat` | first call | second call |
|---|---|---|
| empty | rc 0, prints nothing | runs again |
| blank line | rc 0, `0 0 0` | `cached: 0 +- 0` |
| `NaN NaN` | rc 0, `nan nan 0` | `cached: nan +- nan` |
| `0.0 0.0` | rc 0, `0 0 0` | `cached: 0 +- 0` |
| not written, the previous seed's present | rc 0, **the previous seed's `7.5 0.1`** | `cached: 7.5 +- 0.1` |

The last row is not in the items. A seed run in a shared directory that
wrote no result was banked with the value of the seed before it.
`mes_run_seed`, `gen_higgs_window.sh` and `gen_hadronic_sigma.sh` now delete
`results.dat` before the run.

`build.sh` with real MadGraph 3.7.1, one row (`ee_to_mumu`), and
`LDFLAGS=-lvg_missing` to break the link:

| build | result |
|---|---|
| starting commit, broken | rc 0, `✓ Completed: ee_to_mumu.mg5 (10s)`, no `results.dat` |
| G1, broken | rc 1, `ee_to_mumu.mg5 exited 0 without a usable run`, `ld: cannot find -lvg_missing`, row set aside |
| G1, next build, unbroken | rc 0, `✓ Completed: ee_to_mumu.mg5 (12s)` |

## Good runs are not refused

**The banked bundle** (`refdata-15`, fetched with the orchestrator's agreement).
The raw rule was applied to every directory under `output/`, before any exemption:

| | directories |
|---|---|
| passed (105 runs: a row can hold several) | 77 |
| refused | 8 |
| not applicable: `seeded_sigma`, checked per run below | 1 |

The refused directories, by name:
- `ffx_to_xwxw_toy_weighted`, `ffx_to_xwxwvw_toy_weighted`,
  `xwxw_to_xwxw_toy_weighted`, `z_to_uuxddx_decay`: their scripts have no
  `launch`. `build.sh` does not check such a row.
- `bbx_to_h_identity`, `gg_to_h_cpeven`, `gg_to_h_cpodd`: 2 → 1 at fixed beams.
  Their scripts launch, MadEvent has no volume to integrate and stops with an
  error, and the manifest says so in their `uncovered` cells. **`build.sh` names
  them in `NO_RUN_ROWS`** and asks only for the matrix element. The self-test
  derives the same list from the manifest (`n_final = 1`, a launch, `lpp1 0`)
  and fails if the two differ.
- `ee_to_mumu_tata_qcd0_control_20260802`: **4759 events of 10000**. Its σ is
  valid, and it is a control seed of `gen_higgs_window.sh`, which reads σ alone,
  so the reference stands. It shows that a short file does occur on a valid σ.

All 524 runs kept under `seeded_sigma` pass both halves. `ee_to_ttx_np1` and
`ee_to_ttx_np2` have a script and are not in the bundle, so they were not checked.

**Fresh runs.** The changed generators ran on real MadGraph, one to three seeds
per row, 26 rows. Each of the 36 values equals the committed one in every
printed digit. Later seeds in a shared directory are among them, so deleting
`results.dat` changes no later seed:
- widths `t_bev`, `z_ee`, `t_wb` (3 seeds each; the `t_bev` sample has 10000 events);
- grammar: all 7 rows (2 seeds for the four lepton rows);
- on-shell: the six `ee_*` rows, `t_bev_w` and `uu_full`;
- decay chains: `zz_emu`, `zz_emu_cut`, `ttx_wb`, and the event row `zz_ee`
  (10000 events);
- configuration shares `ee_mumu`, channels included;
- matched: `pp_to_llj_mlm`'s samples seed;
- hadronic: `default` and `mmll_60_120`.

Two more generators ran without a committed value to compare:
`gen_kt_cluster_dumps.sh ee_to_mumua` (replay reproduces the banked file) and
`gen_pta_windows.sh --stage control-371` at 1000 events.

Not run on real MadGraph: `gen_higgs_window.sh` (stub only), and the other rows
of the generators above.

## The gated targets in CI

CPU seconds on top of CI's two existing steps, same flags and target directory:

| step | CPU s (user + sys) | workspace crates rebuilt |
|---|---|---|
| clippy, no features (existing) | 196 | all, 304 units with dependencies |
| `cargo test --no-run` (existing) | 1675 | 263 units |
| **clippy, both features** | **75** | 2 units, no dependency |
| `cargo check`, both features | 64 | 3 units, no dependency |

Clippy costs 11 CPU s more than `check` and also lints, so the step is clippy.

Scratch commits on `f543d963`, never pushed:

| commit | old clippy | old `cargo test` | new step |
|---|---|---|---|
| A: `part_results()` without its argument, `validate_hadronic.rs:5832` | rc 0 | builds, rc 0 | rc 101, `E0061 … validate_hadronic.rs:5832:29` |
| B: `particles_in` dropped from a gated literal, `rooting_soundness.rs:465` | rc 0 | builds, rc 0 | rc 101, `E0063 missing field … rooting_soundness.rs:465:27` |

For `cargo test` the scratch commits were built (`--no-run`), not run.

## Tracked files

- Today: 2706 files, none ignored, four over 1 MiB. The limit is **1 MiB**.
- `origin/feat-nlo` adds two over it, `validation/nlo/mcatnlo/pp_to_lljj.json`
  (1156535 bytes) and `validation/nlo/fks/points.json` (1085905). Both are on the
  allow list already, so its merge does not go red. It tracks no ignored file.
- **Every tracked file is judged, not only new ones.** That needs no base
  revision, also runs on pushes, and catches a file that grows.
- A session that adds a table over 1 MiB adds its path to `ALLOWED`.

## Tests

| test | compares | cannot see |
|---|---|---|
| `test-madevent-checks.sh` | each generator's exit and message against the stub's defect, in a tree of its own; a good run as the control | whether MadGraph writes files as the stub does (the real runs cover that); a wrong but positive σ |
| `test-check-tracked-files.sh` | verdict and message on throwaway repositories | whether a path on the allow list deserves it |
| `test-release-latest.sh` | 15 tag lists against the expected flag | what GitHub does with the flag |
| `release_tooling.rs`: `only_the_highest_final_version_is_the_latest_release`, `publishing_sets_the_latest_flag_from_the_tags` | the self-test; the exact lines in `release.yml` | a run of the workflow |

Mutations, each applied to a copy and run against the named test. All fail it:

| mutation | result |
|---|---|
| `mes_run_seed` keeps the old `results.dat` | `accepted a run with none: '1.5 0.02 0'` |
| drop `value > 0` | `accepted a run with zero` |
| `isfinite(value) and value > 0` to `not value <= 0` | `accepted a run with inf` |
| `n < nev` to `n < nev - 1` | `accepted short with an event count` |
| a kept record's σ is not checked | `a zero-valued record was read back: '0 0 12'` (survived the first version of the test, which was then fixed) |
| `build.sh` skips `check_launch` | `accepted a launch with none` |
| `build.sh` leaves the failed row in place | `left a none row where the next build skips it` |
| a row missing from, or added to, `NO_RUN_ROWS` | `NO_RUN_ROWS is not the manifest's list`, both ways |
| `gen_higgs_window.sh` prints without checking | 7 cases fail |
| `gen_decay_widths.sh` passes no event count | the `t_bev` sample cases fail |
| `release-latest.sh` sorts as text | `v0.10.0 -> false` |
| prereleases compete for the highest | `v0.4.0-rc1 -> true` |
| the tag need not be in the list | `v0.3.0 -> false`, expected a refusal |
| ignored files not refused; limit off by one; allow list as a prefix | one case each |
| `release.yml` without the flag line; without `fetch-depth: 0` | `must run flags+=("--latest=$latest")`; `a shallow checkout has no tags to compare` |

The `all-pass` script was run with `SCRIPTS` set to `success`, `failure` and
`skipped`: rc 0, 1, 1.

## Gate

| command | result |
|---|---|
| `cargo fmt --all --check` | rc 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | rc 0 |
| the same with both `extended-validation` features | rc 0 |
| `cargo test --workspace --no-fail-fast`, with the submodule | 2620 passed, 0 failed, 30 ignored, 83 binaries |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule, CI's `RUSTFLAGS` | 2620 passed, 0 failed, 30 ignored, 83 binaries |
| `cargo doc -p vibegraph --no-deps --document-private-items` | rc 0, no warning |
| `bash scripts/check-tracked-files.sh` | 2714 files, none ignored, none over the limit |
| `test-check-tracked-files.sh`, `test-release-latest.sh`, `test-madevent-checks.sh` | `all … cases passed`, each |
| `bash -n` on every `scripts/*.sh` and `validation/madgraph/*.sh` | no error |
| `pixi run kb-lint` | 0 errors, 11 warnings (backlog item lengths, not this branch's) |

Both test builds set `CARGO_INCREMENTAL=0`; the first also set debug information
to 0. The banked `validate` layer was not run: no library code or reference
changed. Two tests were added, both in `release_tooling.rs`.

Each workflow file was parsed with PyYAML's `safe_load`. No workflow has run on
GitHub.

## Items

| item | `closes_when` | met |
|---|---|---|
| `ci-never-compiles-extended-validation-targets` | a CI job compiles the gated targets | yes |
| | a PR that breaks a caller goes red | **locally, not in CI** (commit A) |
| `feature-gated-test-code-not-compiled-in-ci` | CI compiles with both features | yes |
| | a PR that breaks a gated literal fails CI | **locally, not in CI** (commit B) |
| `ci-does-not-refuse-tracked-ignored-files` | a job fails on an ignored or oversized file | yes |
| | a test commit shows it failing | locally, in throwaway repositories |
| | the hygiene-review concept lists it | yes |
| `release-latest-flag-unset-across-lines` | flag from the highest semver tag, a check, documentation | yes, among final versions (see Deviations) |
| `build-sh-reports-success-without-results` | both halves; a run that shows the refusal | yes, stub and real launch; `NO_RUN_ROWS` is exempt |
| `madevent-generators-accept-empty-results` | σ, every generator | yes |
| | event count, event runs | yes, except the σ-only generators in the table |

## Deviations from the brief, and errors in it

- **"Highest semver tag" is read as the highest final version.** Taken literally,
  a `v0.4.0-rc1` tag would leave v0.3.1 without the flag, though GitHub cannot
  mark a candidate "Latest".
- The size check covers every tracked file, not only files new since the base.
- `madevent-generators-accept-empty-results` says an empty `results.dat` is read
  back from the cache. A zero-byte one was not; a blank, zero or NaN line was.
- The brief names no exempt row. Three are needed (`NO_RUN_ROWS`).

Concepts corrected: `workflow/hygiene-review.md`, `tooling/release-binaries.md`,
`tooling/ci-coverage.md`, and `tooling/release-branches.md`, whose open question
on "Latest" this closes.

## Found

1. **`release/v0.2` does not have the Latest rule.** A tag runs the `release.yml`
   of its own commit, so a v0.2.5 tagged there today still lets GitHub choose.
   Closes when `release.yml`, `release-latest.sh` and its test are backported.
2. **A lost `libgammaUPC.a` race is permanent in its process directory.** It hit
   one of this session's fresh directories: the archive stayed at 146 bytes and
   the next run in it failed too (`archive has no index`). The per-seed generators
   reuse the directory, so a rerun cannot recover; deleting it did.
   `bank_seeded_sigma.sh` and `gen_config_share.sh` retry in a fresh one.
   Closes when `mes_generate_dir`'s callers do too.
3. **`gen_pta_windows.sh` cannot run from the fetched bundle.** It compares
   `configs.inc` with the banked row's, which the bundle does not carry, and
   stops with `diff: : No such file or directory`.
4. **`.agents/agents/hygiene-dev.md`** mirrors the hygiene-review checklist and
   lacks the new tracked-files line. The file is outside this brief.
5. `silence_madgraph_ui` is written three times (`gen_hadronic_sigma.sh`,
   `gen_pta_windows.sh`, `gen_kt_cluster_dumps.sh`), beside `mes_configure_dir`.
6. **`hadronic_sigma_reference.json` is stale.** `gen_hadronic_sigma.sh` writes
   three entries and the manifest cites the file for `pp_to_ll_beams_6500_4000`,
   but the committed file has only `default` and `mmll_60_120`. The row's gate
   reads the seed record, so nothing fails. Closes when the file is rewritten
   from the banked run, or the third entry and the citation go.
