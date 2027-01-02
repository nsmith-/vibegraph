---
type: Session Report
title: "U1 report: UFO gaps refused by name, and a switch for the CVMFS PDF tier"
description: "An antiparticle named only by antiname gets an entry; dict propagators without key 0, parameters outside the read statements and running.py are refused; VIBEGRAPH_CVMFS_SETS replaces or switches off the CVMFS tier, and the CLI suite passes on a host with /cvmfs. The unreadable-file clause was already met on main."
status: draft
tags: [ufo, pdf, cvmfs, hygiene, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Branch `sprint-p/U1`, from `f543d96`. Brief: [U1](U1.md). Cargo runs carry
`CARGO_INCREMENTAL=0` and debug info off.

## What changed

| item | change |
|---|---|
| antiname | `particles.rs` `add_undeclared_antiparticles` appends the missing entry at parse, after the file's own particles. An `antiname` held by an entry with any but the opposite PDG code is `ParticleError::AntinameTaken`; ghosts and Goldstones are exempt, as MadGraph skips them |
| dict propagator | `propagator_ref` refuses a non-empty dict without key 0 (`FieldError`, naming the particle). An empty dict stays "no propagator", as `add_particle` treats it |
| `Parameter` placement | `ast_util::unread_constructor_calls` walks the statements left after the `if`s are evaluated; `ParameterError::UnreadDefinition` names each parameter and its line |
| `running.py` | `UfoError::RunningParameters`, in its own commit |
| old artifacts | `loaded::build_restricted` refuses an embedded model with a particle whose antiparticle has no entry (`UfoError::NoAntiparticle`) |
| CVMFS | `cache::lhapdf::CVMFS_SETS_VAR` = `VIBEGRAPH_CVMFS_SETS`: a directory replaces the tier's root, empty switches the tier off, unset is unchanged. `tests/common::vibegraph()` sets it empty |

New public items: `CVMFS_SETS_VAR` and the error variants above.

**Outside the brief's files:** `vibegraph-lib/Cargo.toml` and `Cargo.lock` name
`rustpython-ast` (already in the tree through `rustpython-parser`) with its
`visitor` feature, rather than a hand-written AST walk; `docs/src/cli/overview.md`
documents the variable beside the resolution order.

## The defects on the starting commit

- The new tests on `f543d96`: 21 passed, 5 failed (both antiname tests, the dict
  propagator, `Parameter` placement, `running.py`).
- **The optional-file clause was already fixed on `main`**:
  `a_directory_in_place_of_an_optional_file_is_refused_naming_it` passes there.
  It is kept because it drives the clause as root with a second error kind.
- A toy with `T`/`T~` and no `.anti()` line: `S S > T~ S` was refused with
  `no particle 'T~'`. Worse than the item says, `T S > S S` **panicked** in
  `diagrams/diagram.rs:1032`. Both now integrate.
- With a real NNPDF23 set at `/cvmfs/sft.cern.ch/lcg/external/lhapdfsets/current`,
  the whole CLI suite on `f543d96`: 319 passed, **10 failed**, 1 ignored: three in
  `cli_first_run`, six in `cli_pdf_cache`, and
  `cli_output_ldjson::refusals_carry_the_kind_of_what_failed`, which neither item names.

## What MadGraph 3.7.1 does

- **Antiname.** `ParticleList.find_name` matches `name` or `antiname`. Run on the toy, it
  resolves `T~`. It does not check for a collision: its lookup returns whichever
  particle comes first. Refusing is stricter than MadGraph, by choice.
- **`running.py`.** `import_ufo.py` collects `all_running_elements`, and the LO
  exporter then needs the separately installed RunningCoupling library, or raises.
- **Who ships one.** None of the ten public SMEFTsim 3 models, no model in the
  submodule's `models/`, none of our toys. In this tree only MadGraph's own test input
  `SMEFTatNLO_running` does. So a flat refusal takes away no card known to run here.
  **Not checked:** the public SMEFTatNLO 1.0.3 archive, whose download failed.

The toy's `T S S` vertex has no Hermitian conjugate, so MadGraph (vertices read
all-outgoing) and this crate (all-incoming, documented at
`UFOModel`'s vertex binding) give it to opposite crossings. A Hermitian model has
both vertices. The toy's cross sections are therefore not compared with MadGraph's.

## Unchanged models

- `MODEL_READER_VERSION` stays 1: its known-answer digests pass with unedited pins.
  The reader's output moves only for a model that lacks an `.anti()` line, and no
  UFO in this tree does.
- The orchestrator asked what an old artifact could hold. On the toy, the starting
  commit enumerates only `S S > S S`, with the same cross section now (3.8828 ± 0.0083 pb);
  `T S > S S` panicked and every process naming `T~` was refused. That is one toy, not
  a proof, so the stricter branch is taken: an artifact with such a model is refused by
  name, the constant's doc states the exception, and a toy with an undeclared antiparticle
  is pinned in `model_reader_output_matches_the_pinned_version`. Removing the entry at
  parse fails that test.
- `Cargo.lock` gains one edge and no crate. `THIRD-PARTY-NOTICES` lists no Rust crate,
  so it is unaffected.
- Fixed seed 7, before and after: SM `e+ e- > mu+ mu-` 104.43 ± 0.41 fb, digest
  `75b82433…`; SMEFTsim `SMlimit_massless` 104.74 ± 0.41 fb, digest `d2699795…`.
- The Standard Model, `loop_sm`, MSSM, SMEFTsim (14 tests) and every toy model load.
- **A limit.** An old artifact written from a model whose loop `Parameter`, dict
  propagator or `running.py` was passed over cannot be recognised from its bytes and
  still runs. Only the antiparticle case can be told.

## Tests, oracles and mutations

Each mutation was applied alone and failed the test named.

| test | oracle, and what it cannot see | mutation that fails it |
|---|---|---|
| `an_antiparticle_named_only_by_antiname_is_the_declared_one` | the same toy with the `.anti()` line: every particle field and the diagram count. Blind to an error in `.anti()` itself | no entry appended |
| `an_antiname_that_is_another_particles_name_is_refused` | message names both particles | the collision check removed |
| `a_dict_propagator_without_key_0_is_refused_by_name` | message | key 0 missing read as no propagator |
| `a_parameter_outside_the_read_statements_is_refused_by_name_and_line` | each Python form, name and line | the check removed; line off by one; each of `visit_arguments`, `visit_keyword`, `visit_comprehension`, `visit_withitem`, `visit_match_case` emptied |
| `a_parameter_python_does_not_run_or_a_loop_without_one_loads` | no false refusal | the check run before the `if`s are evaluated |
| `a_directory_in_place_of_an_optional_file_is_refused_naming_it` | message | any read error taken as absent |
| `a_model_shipping_running_py_is_refused_naming_it` | message | the file ignored |
| `a_recorded_model_without_an_antiparticle_is_refused_by_name` | the interned SM less `e+`. Blind to the artifact's own decoding | the check removed |
| `the_cvmfs_tier_follows_its_override` | the value → directory map. Where nothing is mounted it cannot see a changed default path | override ignored; empty read as the default |
| `the_cvmfs_directory_can_be_replaced_and_the_shared_command_switches_it_off` | the binary's own "loaded from" line | variable not read; `tests/common` not setting it |

Three existing unit tests in `particles.rs` compare whole particle lists of fragments
that name antiparticles without `.anti()`. Their exact expectations now include the
new entries; nothing was loosened.

## Gate

Run on `bfe9e53` (the last commit that changes source or tests of this session), and the
lints and the workspace suite again on `546c5d1`, its merge with the integration branch.

| command | result |
|---|---|
| `cargo fmt --all --check` | clean, both commits |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | clean, both commits |
| the same with `--features vibegraph/extended-validation,vibegraph-lib/extended-validation` | clean, both commits |
| `cargo test --workspace --no-fail-fast --locked`, stand-in set at `/cvmfs` | `bfe9e53`: 2628 passed, 0 failed, 30 ignored; `546c5d1`: 2630 passed, 0 failed, 30 ignored (two more tests, from G1) |
| the same in a checkout without the submodule, no `/cvmfs` | 2628 passed, 0 failed, 30 ignored |
| `cli_generate_proton` (`release-debug`, `extended-validation`), stand-in at `/cvmfs` | 13 passed, 0 failed, 2 ignored |
| `cli_pdf_cache_fetched`, likewise | 3 passed |
| `pixi run --skip-deps check-sm-blob-fresh` | 2 passed |
| `pixi run -e madgraph --skip-deps validate-couplings` | 50 passed |
| `pixi run kb-lint` | 0 errors |
| `cargo doc` for both packages, private items | no warning in a file this session touched |

A later commit changes only the doc comment and the test in `reader_version.rs`. On it
the lints are clean again and `cargo test -p vibegraph-lib --lib ufo::` gives 220 passed;
the workspace suite was not run again.

`validate-couplings` ran against the committed tables without regenerating them
(`--skip-deps`): only Rust changed, and the tables come from MadGraph's own reader.
`generate_locates_the_recorded_pdf_set_by_name`, which an item names, fails on
`f543d96` with the stand-in (`a set the data path lacks was found`) and passes here.

## Items

| item | `closes_when` |
|---|---|
| `ufo-antiname-without-anti-entry-unresolvable` | met: created at parse, tested on a toy without the line |
| `ufo-dict-propagator-without-key-0-ignored` | met |
| `ufo-parameter-under-loop-or-try-ignored` | met |
| `ufo-optional-files-and-running-py-unchecked` | met: read errors by `main` already, now with a second test; `running.py` refused and pinned |
| `cli-pdf-tests-resolve-cvmfs-sets` | met, shown with a stand-in directory, not a real CVMFS mount |
| `pdf-refusal-tests-find-sets-on-cvmfs-hosts` | met, likewise |

## Concepts corrected

- [asset resolution](../../../tooling/asset-resolution.md): the CVMFS step, its override, and how tests isolate it.
- [param-card classification](../../../model/param-card-classification.md): the `Q=` row.
- [UFO parsing](../../../model/ufo-parsing.md): `running.py`, undeclared antiparticles, `Parameter` placement.
- [artifact versioning](../../../pipeline/artifact-format-versioning.md): the artifacts refused for a missing antiparticle.

## Decisions

- The reader version stays at 1 and the affected artifacts alone are refused, per the
  orchestrator's ruling in the [log](../log.md).
- `running.py` is refused flatly on its presence, even if it lists nothing.

## Merge with `feat-nlo`

`git merge-tree` against `origin/feat-nlo` (`9d89602`): the starting commit has no
conflict. This head has one, the backlog file
`hygiene/feature-gated-test-code-not-compiled-in-ci.md`, which the integration branch
brings in with G1. This session's own change adds none.

## Found

1. **Other constructors outside the read statements are still passed over silently**:
   `Particle`, `Vertex`, `Coupling`, `Lorentz`, `CouplingOrder` and `Propagator` under
   `for`, `while`, `with`, `try` or a function. `refuse_conditional_definitions` walks only `if`.
   `unread_constructor_calls` takes the constructor's name and would serve them.
2. **Other unread `propagator` forms still read as none**: `{0: 'U'}`, or a list whose first
   entry is not `Prop.X`.
3. A particle declared only with a negative PDG code, whose positive partner no line
   declares, is accepted here; MadGraph drops it.
4. `asset-resolution.md` names functions that no longer exist (`cache::resolve::locate_pdf_set`).
5. SMEFTatNLO 1.0.3 should be checked for `running.py` from a host that can download it.
