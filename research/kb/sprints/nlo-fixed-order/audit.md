---
type: Audit
title: "nlo-fixed-order audit: the seams NLO attaches to"
description: "Snapshot at 6a2d868 of the amplitude, colour, integration, cut, run-card, CLI and validation surfaces an NLO extension reads or must change, from two read-only surveys."
status: draft
tags: [nlo, audit, sprint-nlo-fixed-order]
generated: {by: claude-code/claude-fable-5-2, at: 2026-12-30}
sources:
  - {id: head, resource: "https://github.com/nsmith-/vibegraph/tree/6a2d868", title: "main at 6a2d868"}
---
Two read-only survey agents mapped the code at `6a2d868`; nothing was compiled
or run for this audit. Line numbers are theirs and approximate: treat each as
"near here" and correct it in your report if it has moved. Paths are under
`vibegraph-lib/src/` unless they start with a crate name.

## Amplitudes

The call chain from a process string to `|M|²`, as `tests/common/mod.rs` and
`tests/gluon_parke_taylor.rs` use it:

```rust
let model = ufo::sm::sm_model(SMRestrict::Default);              // ufo/sm.rs:188
let card = diagrams::parse_proc_card("generate u u~ > e+ e- g QCD==1 QED==2", &ParsingOptions::default())?;
let sets = diagrams::generate_from_proc_card(&card, &model)?;    // Vec<DiagramSet>, diagrams/mod.rs:382
let evaluated = EvaluatedModel::from_model(model.clone());       // or from_model_card(model, &param_card)
let eval = AmplitudeEvaluator::compile(&sets[0], &model)?;       // helas/eval/compile.rs:147
let bound = BoundAmplitude::<f64>::bind(&eval, &evaluated);      // helas/eval/run.rs:244
let mut scratch = bound.scratch_space();
let m2 = bound.eval_m2(&momenta, &mut scratch);                  // run.rs:361
```

- `eval_m2` is summed over colour and helicity, **not** averaged, and carries no
  identical-particle factor. `hadronic::initial_spin_color_average` (:972) and
  `hadronic::outgoing_symmetry_factor` (:1416) supply those.
- Momenta are physical, incoming first. A wrong momentum count returns 0.
- Legs may be PDG integers in a process line. `==` is an exact amplitude order;
  `=` and `<=` are upper bounds (`diagrams/selector.rs:82`). A line that yields
  no diagrams is `DiagramError::NoDiagrams`.
- `Diagram::coupling_orders(&self, model)` (`diagrams/diagram.rs:447`) reads a
  diagram's orders.
- `ScaleAwareAmplitude` (`helas/eval/rescale.rs:127`) moves `αs` per event;
  `EvaluatedModel::set_alpha_s` (`ufo/mod.rs:1418`) sets it once.
- There is no helper for the number of massless quark flavours. `F: Real` covers
  `f32`, `f64` and lanes; there is no extended precision for deep-limit tests.

**Per-helicity, per-flow complex amplitudes** exist:

- `BoundAmplitude::run_flows(&self, momenta, helicities: &[i32], scratch) -> Vec<C<F>>`
  (run.rs:875, pub; panics on a single-flow program, where `eval_amplitude`
  (:791) is the counterpart);
- `eval_hel_jamps(&self, momenta, scratch, out: &mut Vec<C<F>>)` (:608,
  `pub(crate)`): every helicity in one pass, `out[combo * n_jamps + jamp]`,
  combos in `helicities()` order. `reweight/engine.rs` already uses it.

**Pruning.** After `prune_zero_helicities`, `eval_m2` and `eval_hel_jamps`
assume partonic centre-of-mass momenta with beams on ±z (checked only in debug
and extended-validation builds), and `helicities()` lists survivors only.
Correlated Borns at a dipole's mapped point need an **unpruned** evaluator.

**Polarisation vectors.** `VectorWf::vxxxxx(p, vmass, nhel, nsv)`
(`helas/wavefn.rs`), HELAS phases; `nsv = +1` (outgoing) is the conjugate of
`nsv = −1`. The only substitution of an external wavefunction is the test-only
`eval_amplitude_ward` (run.rs:928), through `EvalEnv.ward_leg` (:159) and
`build_external_slot` (:1658).

## Colour

`helas/color/` is an exact (`Ratio<i64>`, `Nc = 3`) port of MadGraph's
`color_algebra.py`. `colorize_process(model, &set.diagrams) -> ColorBasis`
(`colorize.rs:632`) gives the flow basis in the same order as the evaluator's
JAMPs; `cf_entry` (:594, private) computes `⟨s1|s2*⟩` by `conj`,
`fix_summed_indices` and `full_simplify`. `ColorTensor::T(adj, i, j)` has `i`
the `3` slot and `j` the `3̄` slot; indices are positive for external legs
(1-based), negative for summed ones; basis keys are in the all-outgoing
crossing. `AmplitudeEvaluator` exposes `n_flows()`, `cf_matrix()`,
`jamp_slots()`, `color_flow_tags()`.

Nothing computes `⟨M|T_i·T_k|M⟩`. The survey's suggestion, **unverified**: a
sibling of `cf_entry` that inserts a generator on leg `i` and on leg `k` with a
shared summed adjoint index before simplifying — `+t^c` on a slot-`i` leg, `−t^c`
transposed on a slot-`j` leg, `i f` on an octet leg.

## Integration

- `unweight::ChannelIntegrand` (unweight.rs:244, pub) needs `channel_count`,
  `channel_grid_ndim(channel)` and `value_in_channel(channel, u) -> f64` (GeV⁻²,
  exactly `0.0` where cut). `budget::integrate_channels` (budget.rs:1066,
  `pub(crate)`) drives any implementor, with a different dimension per channel.
- **Signed integrands are supported** in integration (vegas.rs:321;
  `ConvergenceReport.sigma_abs`; cancelling-integrand tests at budget.rs:3866,
  :4415).
- `FixedBeamIntegrand` (hadronic.rs:2290, `new` :2691) and `ProtonIntegrand`
  (proton.rs, `new` :2732) hold one final state, one `Cuts` and evaluate one
  `Σ|M|²`. `MultiplicitySum` (multiplicity.rs:512) sums parts of different
  multiplicity but is typed to `ProtonIntegrand`.
- Phase space: `phasespace::rambo(sqrt_s, masses, u)` (rambo.rs:50, 4n uniforms,
  weight without 2π factors), `rambo_massless`, the `Channel` trait
  (channel.rs:84), `DiagramChannel::from_diagram` (diagram_channel.rs:438),
  `GEV2_TO_PB`.
- The template for a hermetic σ test is
  `fixed_beam_integrand_matches_the_closed_form_2to2` (hadronic.rs:4732).
- PDFs: `PdfSet::load(dir, name)`, `member(id)`, `PdfMember::xfx_q2(pdg, x, q2)`
  (returns `x·f`, takes `Q²`), `try_xfx_q2`, `PdfMember::from_subgrids` for an
  in-memory set; `FlavorGroup::luminosity(pdf, x1, x2, mu_f)` (proton.rs:672).
  The `(τ, y)` map is `outer_point` (proton.rs:1908).
- `αs`: `AlphaSSource::from_run_card(card, param_card_as, grid)`
  (coupling/alphas.rs:443), `eval(q)`.

## Cuts, run card, CLI

- `Cuts::compile(rc, legs)` (cuts.rs:1823) and `pass(momenta)` (:2405) act on
  lab-frame momenta, incoming first, with leg identities fixed at compile time.
  `compile_with` (:1848) adds the uncut-singularity refusals the CLI uses. Every
  jet cut is per parton, and the default card has `ptj = 20`, `drjj = 0.4`.
- `RunCard` (runcard.rs:361) knows the LO card's names only; an unknown name is
  `RunCardError::UnknownParam`. New fields go in `PARAM_DEFAULTS` and
  `runcard/classes.rs`.
- `vibegraph-cli/src/integrate.rs`: `run` (:1167) → dispatch on `beam_mode()`
  (:1279) → `integrate_proton` / `integrate_fixed_energy` → `check_support`
  (:1368) → printed σ (:1492) → `IntegrateArtifact` (:1501).
- `generate` keeps only positive weights (`unweight.rs:~676`), and
  `support::check_support` refuses fewer than 20 effective points.
- The `[QCD]` refusal: `diagrams/check.rs:704`, `Unsupported::LoopSpec`;
  `parse::LoopSpec { option, orders }` (parse.rs:315). Pinned by
  `vibegraph-cli/tests/cli_hard_errors.rs:~115` and described in
  `docs/src/guide/03-diagrams.md`.

## Validation and toolchain

- `sigma_reference.json` rows are integrated at LO by
  `validate_sigma::sigma_gate_matches_madgraph`; an NLO row there would be read
  as LO. `grammar_sigma_reference.json` is the precedent for a separate file
  with its own test.
- `validation/madgraph/build.sh` picks up every `scripts/*.mg5` without a
  `# built-by:` line; `mg5_pinned.sh` runs the pinned MadGraph 3.7.1 from a
  temporary directory.
- **Measured in this container (2026-12-30):** `pixi install -e madgraph
  --locked` succeeds; the pinned MadGraph generates `e+ e- > j j [QCD]` (4
  subprocesses, 16 real, 8 Born and 8 virtual diagrams) and installs Ninja and
  COLLIER on first use — into the wrapper's temporary directory, so they are
  reinstalled on every invocation. The first fixed-order launch failed at link
  time because the `fastjet` option resolved to
  `research/refs/mg5amcnlo/fastjet-config`; it must be set to the environment's
  `fastjet-config` by absolute path. With that set, the whole run (generation,
  tool installs, compilation, integration to 0.3%) took under six minutes and
  printed `7.148e+02 +- 2.1e+00 pb` at √s = 100 GeV on the default card, which
  carries a jet cut.
- The refdata bundle and the PDF sets are not present in a fresh cloud
  container; fetching them has the known cloud failure
  ([refdata-fetch-fails-on-cloud-hosts](../../backlog/hygiene/refdata-fetch-fails-on-cloud-hosts.md)).
