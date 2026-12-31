---
type: Audit
title: "one-loop-engine audit: what a loop engine can reuse and where the tree code resists it"
description: "Snapshot at 6960765 of the seams a one-loop provider meets: enumeration, UFO counterterm files, the evaluator's kernels, colour, the provider trait, and the loop libraries present for references."
status: draft
tags: [nlo, one-loop, virtual, audit, sprint-one-loop-engine]
generated: {by: claude-code/claude-fable-5-2, at: 2026-12-31}
sources:
  - {id: sprint, resource: "sprint.md", title: "one-loop-engine sprint"}
---
From a read-only survey by an Explore agent at `6960765` (source read, nothing
built or run); the manager has not re-verified the line numbers. "Inferred"
marks a conclusion nothing has exercised. Paths are under `vibegraph-lib/src/`.

## Enumeration

- `Diagram {legs, props, vertices, sign, symmetry_factor, n_in, provenance}`
  (`diagrams/diagram.rs:189`); a `Prop`'s `momentum: Vec<i8>` combines external
  legs only. `Diagram::from_view` (:350) is the one feyngraph boundary.
- The loop count is a literal `0` in two places: `generate_topologies`
  (`diagrams/mod.rs:1296`) and `Walk::assign` (:1361).
- **feyngraph enumerates loops**: `DiagramGenerator::new(in, out, n_loops, model, selector)`,
  momenta over external legs plus a loop basis, filters for one-particle
  irreducibility, self-loops and tadpoles, symmetry factors and a sign.
- Tree-only code: `fermion_lines` (:570, starts at external legs, so never sees
  a closed loop), `fermion_line_sign`, `fermion_pairing_sign`, `tree_momentum`,
  `canonical_numbering` (asserts `#props = #vertices − 1`).
- A process with two extra legs (`u u~ > e+ e- g g`) enumerates today; choosing
  one cut per loop does not exist. `chain::glue` (`diagrams/chain.rs:610`) joins
  two graphs, not two legs of one.
- `[QCD]` is `LoopSpec {option, orders}` (`diagrams/parse.rs:315`), refused at
  `diagrams/check.rs:704`; `resolve.rs` `loop_mode` (:658) returns
  `NotALoopModel` because no loaded model declares perturbations.

## UFO loop content

Parsing is static (`rustpython-parser`), never executed. Not read today:
`CT_vertices.py`, `CT_couplings.py`, `CT_parameters.py`; `counterterm` and
`loop_particles` attributes (skipped silently); `perturbative_expansion`;
Laurent-dictionary coupling values (`{-1: …, 0: …}`; a value must be a string);
three-index coupling keys; a vertex `type`; and the functions `cond` and
`reglog` (refused by the expression parser, used by `CT_parameters.py`).

`loop_sm` (in the pinned MadGraph tree) loads as a tree model. Its
`CT_vertices.py` has 103 vertices: 74 `R2`, 26 `UV`, 3 `UVmass`; 163 CT
couplings, 26 of them Laurent dictionaries. Wavefunction counterterms are
particle attributes. `MU_R` is an external parameter (block `LOOP`). Two-point
counterterm vertices use Lorentz structures `R2_GG_*`, `R2_QQ_*`; the evaluator
has no two-point vertex path. `R2_3Gg` contains `lhv`, the scheme switch.

Ghosts and Goldstones stay in `UFOModel` but `build_feyngraph_model`
(`ufo/topo.rs:117`) drops them and their vertices from the topology model.

## Evaluator

- Pipeline `root_diagram`/`root_lorentz` → `lower` → `fold` → `analysis` →
  `layout` → `run`; Lorentz structures are pattern-matched into a fixed
  primitive set and interpreted.
- Born colour-flow amplitudes for every helicity: `BoundAmplitude::eval_hel_jamps`
  (`helas/eval/run.rs:616`, `pub(crate)`), `out[combo·n_jamps + jamp]`.
- **A current polynomial in `q` is feasible at kernel level, not as the scalar
  type.** The `*_bare` kernels (`helas/eval/kernel.rs`: `propagate_fin_bare`,
  `propagate_fout_bare`, `propagate_vector_bare`, `propagate_scalar_bare`,
  `pmom_bare`, `gamma_vout_bare`) take momentum-stripped values with the routed
  momentum as an argument; vertex kernels are multilinear in the currents. Rank
  rises only at `P(μ, i)` insertions and propagator numerators.
- `P(μ, i)` resolves through `MomTable` (`analysis.rs:115`), rows over external
  legs: there is no column for a loop momentum.
- Propagators fuse numerator and denominator. Massless vectors are in Feynman
  gauge; massive vectors in unitary gauge (harmless while they stay out of the
  loop).
- Leaves are on-shell external wavefunctions only; no open-current result (a
  tree always closes into a scalar); `walk_vertex` skips visited vertices, so a
  cyclic graph would lose an edge silently (inferred).
- Signs (`Diagram::sign`, `convention_sign` and its four factors in
  `root_diagram.rs`) are derived for trees, some measured against MadGraph. A
  closed fermion or ghost loop's `−1` and trace have no home.

## Colour

`colorize_process` and `ColorFactor::full_simplify` (`helas/color/`) cover
`f`, `d`, generator chains, traces and Fierz identities exactly. One summed
index per propagator whatever the topology, so a cyclic diagram should reduce
(inferred, untested). A loop's colour can leave the Born basis (double traces);
`cf_entry(s1, s2)` (`colorize.rs`, `pub(super)`) contracts any two structures
over the same legs, which is what a rectangular loop-times-Born matrix needs.

## Provider trait

`VirtualProvider::amplitude(&DiagramSet, &EvaluatedModel)` then
`VirtualAmplitude::interference(momenta, born, mu_r2) -> LaurentCoefficients`
(`nlo/virtuals/mod.rs`). For a general engine: `&self` with no scratch; only
the scalar Born is passed; `αs` is frozen when the amplitude is opened; the
refusal type is specific to the quark-line provider.

Oracles already in tree: `BornPoint::i_operator` (poles, any massless process),
`QuarkLineProvider` (finite part, single quark line).

## Libraries and references

- No dilogarithm, no extended precision, no foreign linkage anywhere in the
  workspace; static musl binaries are shipped.
- In the `madgraph` pixi environment: COLLIER 1.2.10, OneLOop 3.7.2, Ninja
  1.1.0, QCDLoop (through IREGI), CutTools 1.9.3, gfortran 14.4.
- MadGraph's own implementation to read: `madgraph/loop/{loop_diagram_generation,loop_color_amp,loop_helas_objects}.py`
  and `madgraph/iolibs/template_files/loop_optimized/` in the pinned tree.
- `validation/madgraph/gen_standalone_jamps.py` (per-helicity colour-flow
  amplitudes from `output standalone`) is the template for a MadLoop dump.
- `pipeline/beyond-leading-order.md` is partly stale (it says correlated Borns
  do not exist).

## Where the tree code resists most

1. Cyclic graphs against `Diagram`: a separate loop-diagram type (ordered loop
   propagators with attached trees) is safer than generalising.
2. Ghosts are absent from the topology model.
3. No open-current mode in the evaluator.
4. No loop-momentum column in the momentum table.
5. Signs: closed loops, the Dirac trace, two fermionic cut legs. The likeliest
   source of silent errors.
6. The UFO counterterm layer, whole.
7. Two-point counterterm insertions.
8. The provider trait's shape.
