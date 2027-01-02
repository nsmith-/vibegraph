---
name: extended-validation
description: The map from a change to the validation gates it must clear. Invoke after touching amplitudes, colour, couplings, diagram enumeration, phase space, sampling/integration, PDFs, scales, or the LHEF writer — and before claiming any of those validated. Covers the three dependency layers, which pixi task runs which gate, when a committed reference must be regenerated, and what `--skip-deps` does.
---

# Extended validation

`cargo test` is not the gate for physics changes. It is the *hermetic* layer —
complete and skip-free, but it can only see what a bare clone can compute. Every
comparison against MadGraph lives in a heavier layer that this skill maps.

`validation/manifest.toml` is the authority: one row per validated process, a
cell per category (`diagrams`, `amplitudes`, `integrals`, `samples`), and each
cell's tier and mode. When this file and the manifest disagree, the manifest is
right and this file is stale — fix it.

## The three layers

A check declares its layer by **where it is registered**, never by deciding at
runtime whether it has inputs.

| Layer | May assume | Driven by |
| --- | --- | --- |
| `hermetic` | nothing — bare clone, no submodule, no network, no pixi | `cargo test --workspace` |
| `banked` | `mg5amcnlo` submodule, fetched PDF sets, frozen MadGraph runs. May **not** run MadGraph | `pixi run validate` |
| `oracle` | `mg5_aMC`, LHAPDF, f2py — all reference generation, plus runs too heavy for the banked budget | `pixi run -e madgraph generate-references`, `pixi run validate-deep` |

Banked membership is spelled `required-features = ["extended-validation"]` on the
test target in its crate's `Cargo.toml`, so the test is *absent* from a default
build rather than silently inert in it. The `--lib` target has no per-test
registration, so the few library unit tests needing banked inputs use
`#[cfg(feature = "extended-validation")]` instead; integration tests never do.
`pixi run validate` tests the whole workspace with the feature, so it runs them.

The banked layer takes no runtime skips. Its inputs arrive through `pixi run
validate`'s dependency tasks, each of which fails when it cannot acquire what it
names; a gate that still finds an input missing calls
`vibegraph::validation::require` and fails naming it.

## The two commands you will use most

```bash
cargo test --workspace          # hermetic; the floor for every change
pixi run validate               # the banked layer end to end + the report collator
```

`pixi run validate` fetches (submodule, both PDF sets, the refdata bundle), runs
every banked gate under `--profile release-debug`, then collates
`target/validation-report/report.md` and fails if the rendered cells are not the
ones `validation/manifest.toml` declares. It is the merge gate CI runs.

Once those inputs are on disk, skip the re-fetch:

```bash
pixi run --skip-deps validate
```

## `--skip-deps`

Most validation tasks chain `depends-on` steps that *regenerate reference data* —
building MadGraph process directories, compiling Fortran through f2py, relinking
`alfas_functions.f`. That regeneration dominates the wall time and is what turns a
minutes-long gate into an hours-long one.

`pixi run --skip-deps <task>` runs the final step alone. Use it when the generated
inputs are known fresh — you changed only Rust, or you are rerunning the same task
against the same reference. Do **not** use it after bumping the submodule,
editing a run card, changing the process list, or touching anything under
`validation/madgraph/`: those are exactly the cases where the dependency step has
work to do, and skipping it compares against a stale reference that will agree
with the wrong thing.

What triggers the regeneration: `validation/madgraph/build.sh` regenerates every
missing `validation/madgraph/output/<proc>/` directory and skips the present
ones. A task that depends on `build-diagrams` therefore starts a MadGraph build
in any work area that lacks the reference bundle (a fresh worktree, a clean
checkout), whereas `pixi run validate` only fetches the bundle. Without
`--skip-deps`, check that `validation/madgraph/output` is populated before
running such a task.

## Change → gate map

Run the hermetic suite for everything. On top of it:

| You touched | Run |
| --- | --- |
| `helas/` representations, kernels, amplitude evaluation | `pixi run -e helas-validation validate-helas`, then `pixi run -e madgraph validate-amplitudes` |
| diagram enumeration, subprocess classification | `pixi run -e madgraph validate-diagrams` |
| `helas/color/`, the flow root, anything reordering the colour basis | `pixi run -e madgraph validate-color-cf` **and** `validate-color-flow-tags` **and** `validate-amplitudes` |
| `coupling/` — αs RGE, μR/μF | `pixi run -e madgraph validate-alphas`, `validate-scales`, `validate-scale-couplings` |
| `ufo/` parameter or coupling evaluation, a vendored model, a restrict card | `pixi run -e madgraph validate-couplings` |
| `nlo/` (dipoles, insertion operators, virtuals, the NLO integrands), the correlated Borns in `helas/`, a `[QCD]` run in the CLI | the hermetic `madloop_poles` and `cli_nlo` tests; the banked `validate_nlo_drell_yan` (`-p vibegraph-lib`), `validate_nlo_amcatnlo` and `cli_nlo_proton` (`-p vibegraph`), with `--features extended-validation` or as part of `pixi run validate` |
| `jets.rs`, the jet cuts of a `[QCD]` run (`nlo/integrand/observable.rs`) | the hermetic `jet_fastjet_reference` and the library's `jets::` and `nlo::integrand::jet_tests` |
| `oneloop/` (integrals, loop diagrams, numerators, colour, counterterms, the assembled amplitude), `ufo/loop_model/` | the hermetic library tests `oneloop::`, `ufo::loop_model::` and `nlo::integrand::` (the counterterms of the interned `loop_sm`, the renormalised amplitude against MadLoop, the engine inside the NLO integrand), `oneloop_scalar_reference`, `oneloop_tensor_reference`, `nlo_loop_provider` and `cli_nlo`; the banked `validate_nlo_drell_yan` and `cli_nlo_proton`; after a change to what is parsed of a loop UFO, also `pixi run check-sm-blob-fresh` |
| `loop_induced/`, a `[noborn=QCD]` run in the CLI | the hermetic library tests `loop_induced::` and `oneloop::amplitude::induced::`, and `cli_loop_induced`; for a cross section at protons the long-tier `pixi run validate-loop-induced` |
| kT clustering, `coupling/cluster/` | the three above, plus the oracle-layer `pixi run -e madgraph validate-kt-cluster` |
| MLM matching: `rewgt`, `setclscales` under `ickkw = 1`, `multiplicity.rs`, the matched record (`<scales>`, status-2 lines, `<MGRunCard>`) | the kT row above, plus the oracle-layer `pixi run -e madgraph validate-mlm-dumps`, `validate-mlm-sigma`, `validate-mlm-samples`, and `pixi run -e pythia validate-mlm-pythia` |
| phase space, channel maps, VEGAS, multichannel budgets | `pixi run -e madgraph validate-sigma`, `validate-hadronic` |
| unweighting, event selection | `pixi run -e madgraph validate-unweighting`, `validate-generate-proton` |
| the LHEF writer/reader, colour selection in output | `pixi run -e madgraph validate-lhef`, plus `pixi run -e pythia validate-pythia` |
| PDF grids, interpolation, the subgrid walk | `pixi run -e madgraph validate-pdf-grid`; for the interpolator's arithmetic or storage, also the long-tier `pixi run validate-cms-pdfs` (every reading of CMS's 880 members and NNPDF23 bit-identical to the coefficient-table oracle) |
| systematics weights (`systematics/`, `generate --systematics`) | the banked `validate_systematics`; for anything a large `--pdf` list reaches (member loading, the writer over many sets), also `pixi run validate-cms-pdfs` |
| the UFO loader, the `sm` or `loop_sm` model source, the submodule pin | `pixi run check-sm-blob-fresh` |
| run-card parsing or defaults | `pixi run -e madgraph dump-runcard-defaults`, then the hermetic `scales_run_cards` test |
| reweighting (`reweight/`, `generate --reweight-card`), and `EvaluatedModel::recompute` | `pixi run validate-reweight` (the hermetic MadGraph-reweight comparison, informational, and the banked `cli_reweight_proton` audit); after an amplitude, model or reweight-card change, `pixi run -e madgraph generate-reweight-oracle`, whose printed full-file comparison against MadGraph's reweight module is the end-to-end check |
| fermion-line or vertex sign conventions (`diagrams/diagram.rs` `fermion_line_sign`, `helas/eval/root_*`) | the hermetic `standalone_jamps` and `amplitude_oracle` tests; a new vertex or line topology needs its own `gen_standalone_jamps.py` row before a sign rule is claimed for it |

The amplitude gate (`amplitude_oracle`) is itself hermetic — it reads committed
tables — so `cargo test` runs it. `pixi run -e madgraph validate-amplitudes`
exists to run it against *freshly regenerated* tables, which is the stronger
check and the one that matters after an amplitude change.

`validate-pythia` needs Pythia 8 and so sits outside `pixi run validate`; run it
under its own environment. The collator says so when its verdict predates the
current run's cells.

## Regenerating references

One entry point over every generator, staged
`deps → madgraph → seeds → mlm → refs → bundle`:

```bash
pixi run -e madgraph generate-references              # all six stages
pixi run -e madgraph generate-references refs bundle  # re-extract and re-archive
```

The MadGraph work area is the cache — an existing process directory is never
rebuilt — while the extractions are cheap pure functions of it and always rerun,
so a reference that moved shows up as a diff. The `seeds` stage banks the
MadEvent references committed as one run per seed (the decay, decay-chain, `$`,
`>`/`$$` and polarized cross sections and event summaries); its runs live in
`validation/madgraph/work/`, and a finished seed is read back rather than re-run
(`validation/madgraph/madevent_seeds.sh`). The `mlm` stage
(`gen_mlm_references.sh`) does the same for the five MLM rows, banks their
samples-grade runs and `pp_to_ll_0j2j_mlm`'s twenty independent directories
under `output/`, and replays each samples-grade run instrumented into the
per-event dumps `validate-mlm-dumps` reads (outside the bundle, pinned in
`mlm_dump_manifest.json`). `pixi run -e madgraph bank-seeded-sigma` (with
`ROWS=` rows or `@groups`) re-banks σ rows as independent fresh-directory
seeds at the banked budget and at 4×, writing
`output/seeded_sigma/<row>/seed_record.json`; the σ gates read a row's record
where the bundle carries one and its single run otherwise
(`vibegraph-lib/tests/common/seed_record.rs`). Committed references
(`validation/madgraph/*_reference.json`, `validation/madgraph/diagrams.json`,
`validation/madgraph/configs.json`,
`validation/alphas/reference.csv`, `validation/madgraph/reweight_mg_reference.json`)
are regenerated only when the banked phase-space
points, the process list, or the pinned MadGraph version change — never to make a
failing gate pass. A reference that moves is a finding; diagnose it before
rebanking it.

## The long tier

Cells too expensive for the banked budget, each with a task rather than only a
note:

```bash
pixi run validate-sigma-2to6      # the 2 -> 6 sigma rows (info, not enforced)
pixi run validation-report        # collate after, so the report carries them
pixi run ladder-2to6              # budget ladders, five seeds a rung
pixi run ladder-bb
pixi run ladder-recarded
pixi run -e madgraph validate-kt-cluster
pixi run validate-cms-pdfs        # fetches CMS's 880 PDF members first
pixi run validate-deep            # prints what the long tier consists of
```

Run `validate-sigma-2to6` *between* `validate` and `validation-report`:
`validate` clears the per-category cells first, which is what stops a stale
long-tier measurement being served as this run's.

## Running discipline

These are long jobs. A foreground command silent for ~600 s kills an agent
session, and a killed run leaves zombie `cargo` processes needing `kill -9`.
Background anything heavier than the hermetic suite and poll its output; never
wrap one in a foreground `sleep` loop.

Before reporting a gate green: the command and its output are the evidence, not
the exit status you remember. A cell in `report.md` is only evidence if this run
wrote it.

### A private build without debug info

Several sessions sharing one container each build into their own
`CARGO_TARGET_DIR`, and dropping debug info keeps such a target near 1–2 GB.
`CARGO_PROFILE_DEV_DEBUG=0` works, but the `release-debug` profile — the one
every heavy gate runs under — **cannot be set from the environment**: cargo
reads `CARGO_PROFILE_RELEASE_DEBUG_DEBUG` as a key under `profile.release` and
fails with `could not load config key profile.release ... invalid type: Option
value`, whatever the value. Pass `--config 'profile.release-debug.debug=0'` on
a cargo command line instead. `validation/validate.sh` and the pixi tasks take
no cargo flags, so for those put the same setting in an untracked
`.cargo/config.toml` at the worktree root (`[profile.release-debug]` /
`debug = 0`) and delete it afterwards; it changes debug info only, never the
code a gate measures.
