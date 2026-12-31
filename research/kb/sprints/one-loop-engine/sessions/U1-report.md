---
type: Session Report
title: "U1 report: the loop UFO's counterterm content"
description: "LoopModel reads loop_sm's R2 and UV vertices as Laurent-valued couplings keyed by loop content, in the oneloop module's normalisation; all 184 values agree with the executed UFO."
status: draft
tags: [nlo, one-loop, ufo, report, sprint-one-loop-engine]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: code, resource: "https://github.com/nsmith-/vibegraph/commit/c9f8efa", title: "feat(ufo): read the counterterm content of loop UFO models"}
  - {id: r2, resource: "https://arxiv.org/abs/0903.0356", title: "Draggiotis, Garzelli, Papadopoulos, Pittau: Feynman rules for the rational part of the QCD 1-loop amplitudes"}
  - {id: madloop, resource: "https://arxiv.org/abs/1103.0621", title: "Hirschi et al.: Automation of one-loop QCD corrections"}
---
Brief: [U1](U1.md). Code: `vibegraph-lib/src/ufo/loop_model/` (`mod.rs`, the
types, selection and evaluation; `parse.rs`, the files; `laurent_expr.rs`,
series-valued expressions; `tests.rs`), with additive edits in `ufo/expr.rs`,
`ufo/functions.rs`, `ufo/color.rs` and one `pub mod` line in `ufo/mod.rs`.

## Public signatures

```rust
// vibegraph::ufo::loop_model
LoopModel::load(path: &Path, restrict_card: Option<&Path>) -> Result<LoopModel, LoopModelError>
LoopModel::over(model: Arc<UFOModel>, path: &Path) -> Result<LoopModel, LoopModelError>
LoopModel { pub vertices: IndexMap<String, CtVertex>, pub couplings: IndexMap<String, CtCoupling>,
            pub perturbative_expansion: BTreeMap<String, u32>, .. }
LoopModel::model(&self) -> &Arc<UFOModel>
LoopModel::coupling(&self, CtCouplingId) -> (&str, &CtCoupling)
LoopModel::select(&self, &LoopParticles) -> impl Iterator<Item = (&str, &CtVertex, CtTerm)>
LoopModel::wavefunction(&self, ParticleId) -> &[WavefunctionCt]
LoopModel::evaluate(&self, &EvaluatedModel, LoopInputs) -> Result<EvaluatedLoopModel<'_>, LoopEvaluationError>

LoopParticles::only(pdg codes) ; LoopParticles::all_but(&UFOModel, pdg codes) ; .admits(&LoopContent) -> bool
CtVertex { pub kind: CtKind, pub particles, pub(crate) color: Vec<ColorExpr>, pub lorentz: Vec<LorentzId>,
           pub loop_groups: Vec<Vec<LoopContent>>, pub couplings: BTreeMap<(usize, usize, usize), Vec<CtCouplingId>> }
CtVertex::terms(&self, &LoopParticles) -> impl Iterator<Item = CtTerm>
CtTerm { color, lorentz, group: usize, coupling: CtCouplingId, multiplicity: u32 }
CtKind { R2, Uv, UvMass, UvLoop, UvTree, Other(String) }
LoopInputs { mu_r: f64, scheme: RegularisationScheme }   // THooftVeltman | FourDimensionalHelicity

EvaluatedLoopModel::coupling(CtCouplingId) -> Laurent    // one loop content
EvaluatedLoopModel::term(&CtTerm) -> Laurent             // times the multiplicity
EvaluatedLoopModel::parameter(&str) -> Option<Laurent>   // a CT_parameters.py value
EvaluatedLoopModel::half_delta_z(ParticleId, order: &str, &LoopParticles) -> Laurent
```

`Laurent` is `oneloop::laurent::Laurent`, used and not edited.

## Normalisation

A counterterm coupling is a vertex factor like a tree coupling, `i` included. Its
`g²/(16π²)` is written out in the model's expressions, so no loop factor is
applied to it. The series multiplies `(4π)^ε r_Γ = (4π)^ε/Γ(1−ε) + O(ε³)`, with
`μ^{2ε}` set to one at `μ = MU_R`. It adds coefficient by coefficient to a loop
diagram built with the same Feynman rules and the `oneloop` module's integrals at
`mu2 = MU_R²`, whose measure `∫ d^D q/(2π)^D` is `i/(16π²)` times theirs. That is
also the prefactor the `nlo` module factors out; its `α_s/(2π)` is separate.

Where this comes from, since the files do not say:

- `madgraph/iolibs/template_files/loop_optimized/CT_interface.inc`:
  `NORMALIZATION = 1/(16π²)` multiplies the reduction's finite, `1/ε` and `1/ε²`
  numbers at `MU_R**2`; the counterterm amplitudes are added to the same three
  slots unmultiplied, a coupling's `1/ε` part as a separate `<name>_1eps`
  coupling (`models/import_ufo.py`, `add_CTinteraction`).
- OneLOop's normalisation comment (`vendor/oneloop.tar.gz`, `avh_olo_main.f90`)
  strips `π^ε`-type factors down to `r_Γ`.
- arXiv:1103.0621, Appendix A, writes the resulting `V` with prefactor
  `(4π)^ε/Γ(1−ε)`.

This was read from the sources, not measured: no loop amplitude exists yet to
check it with. The first pole cancellation will test it at `1/ε`. A factor
`1 + O(ε²)` between conventions is invisible next to a simple pole, and no
`loop_sm` coupling has a double pole (MadGraph refuses one).

Scheme: massless flavours MS-bar, so a pure pole in `δg`; massive ones decoupled
at zero momentum, with a finite `ln(m²/MU_R²)`. One `ε` for ultraviolet and
infrared poles: an on-shell massive quark's `½ δZ` holds both.

## Which counterterms enter

- `loop_particles` is a list of *groups*, each a list of alternative loop
  contents. A coupling's third key index picks the group, and the coupling counts
  **once per allowed content of the group**: `[[u],[d],[s]]` with one per-flavour
  coupling counts three times. `CtTerm::multiplicity` is that number.
- MadGraph drops a content that intersects the forbidden particles (`/ t b`).
  With every remaining species allowed that is `content ⊆ allowed`, the rule
  here.
- Ghost loops have no entry of their own; they are under `[G]`.
- `[]` means "always present" (one group, one empty content). `[[]]` is a group
  with no contents and never counts.
- Attachment (`madgraph/loop/loop_diagram_generation.py`, `set_LoopCT_vertices`,
  `set_Born_CT`) is not implemented here:
  - `R2` and `UVmass` attach to a loop whose external structures match the
    vertex's legs **and** whose set of species equals the content, once per
    distinct pair however many loop diagrams share it.
  - `UVloop` attaches to any loop with matching legs, regardless of its species.
    `UV`, `loop_sm`'s spelling, is read as `UVloop`, or as `UVmass` for a
    two-point vertex of one self-conjugate particle.
  - `UVtree` is inserted in Born diagrams.
  - Wavefunction constants are added once per external leg and allowed content.
    They are already `½ δZ`, and an antiparticle has its particle's.

## Deviations

- **Two selection types, not one.** `terms` returns the couplings with their
  multiplicity; "inside the set" alone would lose the factor of three above.
- **`lhv` is an internal parameter** of `loop_sm`, so no card can set it. It is a
  `RegularisationScheme` in `LoopInputs`, overriding the model's value. `MU_R` is
  taken from `LoopInputs` as well, not from the card's `LOOP` block. `α_s` is that
  of the `EvaluatedModel` passed in; choosing its scale is the caller's job.
- **Laurent dictionaries in `couplings.py` are still refused** by the tree-level
  loader, with its existing error. `loop_sm` has none, and reading them would
  change a tree-level load.
- **Two tree-level grammars accept more than before**, both for strings that were
  errors: a blank between a function and its arguments (`cmath.sqrt (2)` in
  `R2_ccH`), and a written-out colour trace (`Tr(1,2)` in `V_R2GG`), which maps to
  the atom an octet `Identity` already produced. `cond` and `reglog` stay refused
  in the tree-level files.
- **`reglog` follows MadGraph's Fortran**, not the Python one-liner, at a negative
  real argument with imaginary part `−0`: it returns `+iπ`. The two agree
  everywhere else.
- A `function_library.py` that defines `cond` or `reglog` differently is refused
  by name.
- `kb-lint` was not run: `pixi` is not installed in this container.

## Gate

Run on the tree of `c9f8efa`, workspace profile.

```
$ cargo fmt --all --check                                       # rc=0
$ cargo clippy --workspace --all-targets -- -D warnings         # rc=0
$ cargo test --workspace --no-fail-fast                         # rc=0
  sum of the "test result" lines: 85 suites, 2729 passed, 0 failed, 31 ignored
```

The feature-gated MadGraph gates were not run: no tree-level amplitude changes,
and the reference bundle is not in this container.

## Oracles

| test (`ufo::loop_model::tests::` unless noted) | compared with | cannot see |
|---|---|---|
| `the_census_of_loop_sm_matches_its_text` | line counts of constructors, `type` and dict fields in the source text, and the pinned numbers | a wrong field inside an object |
| `quark_vector_r2_is_that_of_the_paper` | 0903.0356 Figs. 2, 3, as a ratio to the tree coupling, both `λ_HV` | an error common to the tree and counterterm vertex |
| `three_gluon_r2_is_that_of_the_paper_by_loop_content` | Fig. 2, gluon and quark loops selected apart | the same |
| `gluon_two_point_r2_is_that_of_the_paper` | Fig. 2 as a tensor at one momentum, contracted from the parsed structures | an error in the test's own contraction that the vertex shares |
| `quark_two_point_r2_is_that_of_the_paper` | Fig. 2, kinetic and mass terms | the sign convention of `p` (matched to the slot order by hand) |
| `the_strong_coupling_counterterm_is_the_beta_function` | `−β₀/2`, the heavy logarithm, gluon `½ δZ` = minus the heavy part | the overall normalisation of the `ε` prefactor |
| `the_four_gluon_counterterm_is_twice_the_couplings` | `2 δg/g` on all three structures | as above |
| `massive_quark_constants_run_with_the_renormalisation_scale` | on-shell `½ δZ` and `δm` at two `MU_R` | a finite constant common to file and formula |
| `leaving_out_the_heavy_quarks_removes_their_terms_only` | MadGraph's rule stated as "content disjoint from the excluded", plus hand-written multiplicities | whether a content in the file is the right one |
| `the_four_gluon_r2_ignores_the_scheme` | pins a limitation of the model file | the values |
| `counterterm_structures_fit_their_legs` | spins of the legs | a swap between structures of equal spins |
| `laurent_expr::tests::*`, `ufo::expr::tests::{cond_…, reglog_…}`, `ufo::color::tests::a_written_trace_…` | hand-worked values | — |

Tolerance 1e-13 relative. The largest difference measured is 1.2e-14, where
`4 − 3 ln(m²/μ²)` cancels.

**Outside the test suite** (scratch scripts, not committed):

- The UFO's own Python was executed and its strings evaluated over a small series
  class. All 184 values (163 couplings, 21 parameters) agree in both schemes at
  `MU_R = 317`: to 7e-15 with `restrict_default.dat`, and to 6e-16 with a card in
  which every mass, Yukawa and CKM parameter is non-zero and distinct. All 255
  `(vertex, key, coupling, type, contents, particles)` entries are identical.
- `V_R2RGA`, contracted numerically with SU(3) matrices, equals the four-gluon
  vertex of 0903.0356 Fig. 2 as a full colour ⊗ Lorentz tensor to 6e-16, for the
  quark part and for the gluon part at `λ_HV = 1`. At `λ_HV = 0` the gluon part
  is off by 39%.
- `loop_MSSM` (951 vertices, 5713 couplings) and `loop_smgrav` from MadGraph's
  `tests/input_files` load.

## Mutations

One source change at a time, `cargo test -p vibegraph-lib --lib ufo::` after each.
All 21 were caught.

| change | failing tests |
|---|---|
| groups of `loop_particles` in reverse order | `gluon_two_point…`, `three_gluon…`, `the_strong_coupling…`, `the_four_gluon_counterterm…`, `the_four_gluon_r2…` |
| a group counted once, not per content | `three_gluon…`, `the_strong_coupling…`, `leaving_out…` |
| selection ignores the content | `three_gluon…`, `leaving_out…` and four more |
| content admitted when it only overlaps | `leaving_out…`, `a_counterterm_tied_to_no_species…` |
| `lhv` not set | `quark_vector…`, `three_gluon…`, `gluon_two_point…`, `quark_two_point…`, `the_four_gluon_r2…` |
| `MU_R` not set | `massive_quark_constants…`, `the_strong_coupling…` |
| `1/ε` and finite entries exchanged | `counterterms_follow…`, `the_four_gluon_counterterm…`, the census and three more |
| `cond` on a non-zero condition | `cond_selects…`, `massive_quark_constants…` and three more |
| `reglog` a plain logarithm; `reglog` keeping `−0` | `reglog_is…` (both) |
| sign lost on a lone subtrahend | `laurent_expr::tests::a_linear_value_expands…` |
| `Tr` read as the octet delta | `a_written_trace…` |
| Lorentz references off by one | `counterterm_structures_fit…` and six more |
| missing `CT_vertices.py` reported as an I/O error | `a_tree_level_model_is_refused…` |
| parameters of another model accepted | `evaluation_refuses…` |
| unknown `type` read as `R2` | `an_unknown_vertex_type…` |
| empty `loop_particles` never counted | `a_counterterm_tied_to_no_species…` |
| first vertex dropped | the census and four more |
| `cond`/`reglog` definitions unchecked | `functions::tests::a_loop_function_defined_otherwise…` |
| `½ δZ` of the other order | `massive_quark_constants…`, `the_strong_coupling…`, `leaving_out…` |
| index range off by one | `content_without_a_reading…` |

## For downstream sessions

- **Use `loop_sm`'s own tree-level model for a loop calculation**, i.e.
  `LoopModel::load` and its `model()`. `LoopModel::over` on the interned `sm` does
  not work: the counterterm vertices name structures (`R2_GG_1`, …) that only
  `loop_sm/lorentz.py` has. `evaluate` checks that the parameters come from the
  same `Arc<UFOModel>`.
- **FDH is incomplete in `loop_sm`.** The four-gluon `R2` vertex `V_R2RGA` does not
  contain `lhv` and is the 't Hooft–Veltman one, so an amplitude with four gluons
  attached to a loop is right in that scheme only. The `UV` counterterms do not
  depend on the scheme, and no finite `α_s` conversion is applied.
- The file's own comments doubt `V_R2RGA` when a leg is off shell. The tensor
  comparison above finds no such defect: it is a contact term equal to the
  paper's.
- `load(path, None)` applies the directory's `restrict_default.dat`, as the
  tree-level loader does: `c` is massless, `b` and `t` massive. Whether a flavour
  is light is decided by its mass, not by its group; `c` has a group of its own.
- A massless quark's and the gluon's light-flavour `δZ` are absent or zero.
- The mass counterterm is the two-point vertex `V_UV{c,b,t}Mass`, `−i δm` on
  `Identity(1,2)`. The commented-out `Param.MB.counterterm` lines are not read,
  and MadGraph does not read such lines either.
- `CtVertex::color` is `pub(crate)`, as the tree vertex's is.

## Errors in the brief or conventions

- "26 Laurent dictionaries" is right as a count, but every one is `{0: …}`. All
  poles enter through `CT_parameters.py`, referenced by name in string-valued
  couplings. The census (103 = 74 + 26 + 3; 163; 26) is confirmed by text count
  and by executing the files.
- The brief lists `lhv` as a parameter a card could set; see Deviations.

## Found

- `DM_pion` (MadGraph's test inputs) defines `reglog` as `cmath.log(z.real)` and
  is refused by the check above. For a real argument the two are equal, so the
  spelling could be admitted once such a model is wanted.
- `LoopSMTest` and `LoopSMEWTest` define an object twice and are refused;
  `SMEFTatNLO_running` is refused by the tree-level loader for conditional
  definitions in `couplings.py`.
- Relates to `loop-level-ufo-models-unsupported` and does not close it.
