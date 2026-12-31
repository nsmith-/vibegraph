---
type: Session Report
title: "V1 report: the one-loop engine as the virtual of vibegraph integrate"
description: "loop_sm with its counterterms is compiled in, 44 loop tests run in the hermetic job, --virtual loops selects the engine, lost points are counted, and a massless b on a Z is refused."
status: draft
tags: [nlo, one-loop, cli, ufo, bundling, hermetic-layer]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: brief, resource: "V1.md", title: "V1 brief"}
  - {id: work, resource: "https://github.com/nsmith-/vibegraph/commit/9d8fd4b", title: "feat(nlo): the one-loop engine as the virtual of integrate, over a built-in loop_sm"}
  - {id: h1, resource: "../../one-loop-engine/sessions/H1-report.md", title: "one-loop-engine H1 report, the hermetic baseline"}
  - {id: merge, resource: "https://github.com/nsmith-/vibegraph/commit/da83a27", title: "Merge the fxfx-drell-yan sprint branch: jets, five-point loops, FKS pieces"}
---

Branch `claude/fxfx-V1`, forked at `fc1ddeb`. Brief: [V1](V1.md). Paths are under
`vibegraph-lib/src/` unless they say otherwise.

# What there is now

| Deliverable | State |
|---|---|
| loop content compiled in | `ufo/loop_sm.rs`, `ufo/loop_sm_assets/`: a 10 kB blob and nine cards |
| 44 tests in the hermetic job | yes, one of them (the census) by a counterpart; `nlo_loop_provider` too |
| `--virtual analytic\|loops` | with record, counts and refusals |
| massless `b` in a loop on a `Z` | refused by name: `LoopAmplitudeRefusal::AxialAnomaly` |

**Licence.** `loop_sm`'s files state no licence or copyright, and neither do `sm`'s, so both fall
under the `LICENSE` at the root of mg5amcnlo. It is what the tree model's is; `THIRD-PARTY-NOTICES`
has a section on it.

## Public signatures

```rust
// ufo::loop_sm
pub const NAME: &str;                                              // "loop_sm"
pub fn loop_sm(restrict: SMRestrict) -> Option<LoopModel>;         // built afresh on each call
pub fn restrict_card_text(restrict: SMRestrict) -> Option<&'static str>;
pub fn parsed_model() -> &'static ParsedModel;
pub fn parsed_content() -> &'static ParsedLoopContent;
pub fn regenerate(dir: &Path, out_dir: &Path) -> Result<(), LoopModelError>;

// ufo::loop_model
pub struct ParsedLoopContent;                                      // the CT files, names unresolved
impl ParsedLoopContent { pub fn parse(path: &Path) -> Result<Self, LoopModelError>; }
impl LoopModel {
    pub fn over(model: Arc<UFOModel>, content: &ParsedLoopContent) -> Result<Self, LoopModelError>;
}

// ufo::loaded
impl LoadedModel { pub fn interned_loop_sm(SMRestrict, ParticleNaming) -> Option<Self>; }

// config
impl GlobalConfig {
    pub fn load_loop_model(&self, spec: &Option<ModelImport>)
        -> Result<(LoadedModel, LoopModel), LoopModelError>;
}

// nlo::integrand
pub struct VirtualPoints { pub evaluated: u64, pub without_value: u64 }   // process::VirtualPoints
impl VirtualPoints { pub fn lost(&self) -> f64; }
impl BoundProcess<'_> { pub fn virtual_points(&self) -> VirtualPoints; }
pub struct NloCrossSection { /* … */ pub virtual_points: VirtualPoints }
```

`nlo.json` and the result object have a new field; `record_version` stays 1, since nothing moved:

```json
"virtual": { "provider": "loops", "points": 13120, "points_without_value": 0 }
```

# Decisions, and where they leave the brief

- **What is serialised is the parsed content, not `LoopModel`** as the backlog item has it. Names are
  unresolved in it, so one blob serves every restriction and there is one path from content to model.
- **A second tree model.** The blob holds `loop_sm`'s own tree-level part (the item's second option).
  The interned `sm` and its digests do not move: `sm_assets/` is byte-identical after `gen_sm_blob`.
- **`import model sm` with `--virtual loops` uses `loop_sm`** under the restriction of the same name,
  as MadGraph does (`validate_model`, `madgraph/interface/loop_interface.py`), and says so. The cards
  differ in their `LOOP` block only, except `no_widths`, whose `loop_sm` card has another `MH`, `ymb`
  and `ymt`; parameters that move are listed in a warning. `ckm_no_b_mass` has no `loop_sm` card and is
  refused.
- **`import model loop_sm`** takes a directory of that name on the search path first, then the built-in
  one. A directory named by `--ufo-dir` or `$VIBEGRAPH_UFO_DIR` must have it.
- **A point without a value** contributes zero and is counted, over every iteration. One lost point is a
  warning, more than 1% of the points a refusal (`MAX_LOST_POINTS`). The 1% is mine. A `NaN` that the
  provider does *not* announce with an infinite bound still propagates, and the run is refused.
- **The anomaly.** In `OneLoopProvider::admit`, over the closed quark loops the subprocess really has:
  per colourless vector attached, the axial couplings of the distinct flavours, read off the Lorentz
  structures, must sum to zero. So a massless `b` is accepted in `e+ e- > u u~`, and `u u~ > z g` with a
  massive `c` (`c_mass`) is refused too, for the same reason.
  `RenormalisedAmplitude::compile` does not check, and is now test code: the comparisons with MadLoop
  at `n_f = 5` need it.
- **Refused as usage errors:** `loops` on a card without `[QCD]`, and with a diagram artifact, whose
  embedded model has no counterterms.
- **More than two outgoing partons at fixed beams are refused** (`FixedBeamError::UnresolvedPartons`). The
  brief does not ask for it. With `loops` the engine covers `e+ e- > j j j`, whose cross section does not
  exist without a jet definition, and only the 1% rule happened to stop it.
- **Files outside the brief's list:** `config.rs`, `nlo/integrand/` (the counts),
  `oneloop/amplitude/` (the refusal), `ufo/lorentz.rs` (the chirality of a chain, factored out of
  `charge_conjugation_parity`), `vibegraph-cli/src/assets.rs`, `docs/`, the validation manifest and
  the `extended-validation` skill. Nothing in `oneloop/scalar/` or `oneloop/tensor/`.

# Gate

At `9d8fd4b`; only this report came after it.

```
$ cargo fmt --all --check
no output, exit 0
$ cargo clippy --workspace --all-targets -- -D warnings
exit 0
$ cargo clippy -p vibegraph-lib -p vibegraph --all-targets \
    --features vibegraph-lib/extended-validation,vibegraph/extended-validation -- -D warnings
exit 0
$ cargo test --workspace --no-fail-fast                      # in the checkout
2921 passed; 0 failed; 40 ignored
$ cargo test --locked --workspace --no-fail-fast             # bare worktree, no submodule
2921 passed; 0 failed; 40 ignored
$ cargo test -p vibegraph-lib --features extended-validation --test sm_interned_blob --lib \
    -- loop_sm interned loop_model anomaly
37 passed; 0 failed (library)   3 passed; 0 failed (sm_interned_blob)
```

The banked line above covers what needs only the submodule. `pixi` is not installed here, so the `pixi`
tasks were not run, and `pixi run validate` was not to be. **Not run for want of a PDF set:**
`cli_nlo_proton`, `validate_nlo_drell_yan` (Found 1).

**The count.** H1 measured 2861 passed, 0 failed, 37 ignored at `461081c`; between it and `fc1ddeb` no
code changed, so I took that as the baseline and did not run it again. The 60 more are 45 library
tests, `loop_accuracy_tests`' 1, `nlo_loop_provider`'s 4, and 10 new. The 3 more ignored are timing and
survey printouts that moved along.

The 45 are what the feature gated for want of the model at `fc1ddeb`: 13 counterterm, 6 colour, 1
diagrams, 8 amplitude, 17 loop model. H1's 44 leaves out one of the colour tests, the ghost loop over
`loop_sm`, whose twin over the built-in model was hermetic already. 40 of them run unchanged over the
interned model. Four that edit a counterterm file now edit text written in the test. The census reads
the submodule's text, so it stays banked, and a hermetic one with the counts written down stands for it.

**Either option, one cross section, through the command.** `e+ e- > j j [QCD]` at 500 GeV, seeds 1 and 2:

```
$ vibegraph integrate p.dat --virtual <v> --fixed-budget --neval 8192 --niter 3 --seed <n> \
    --run-card validation/nlo/ee500_jj_run_card.dat
analytic, 1: σ_NLO = 2.245 ± 0.015 pb   V + I = 108.61 ± 0.73 fb   0.27 s
loops,    1: σ_NLO = 2.245 ± 0.015 pb   V + I = 108.61 ± 0.73 fb   1.49 s
analytic, 2: σ_NLO = 2.255 ± 0.015 pb   V + I = 108.81 ± 0.75 fb   0.27 s
loops,    2: σ_NLO = 2.255 ± 0.015 pb   V + I = 108.81 ± 0.75 fb   1.61 s
```

`cli_nlo` holds each part to 1e-9 at 91 and 500 GeV over `sm` and `loop_sm`, and for Drell–Yan at
proton beams over a synthetic density set.

# Oracles

| Test | Compares with | Cannot see |
|---|---|---|
| `sm_interned_blob::interned_loop_sm_matches_submodule_exactly` (banked) | a fresh parse of the submodule, field by field; the nine cards byte for byte; identity and digest under each | an error of the parser, which both sides share |
| `the_census_of_loop_sm_matches_its_text` (banked) | the files' text, without the parser | a wrong field inside an object |
| `the_census_of_loop_sm` | the counts of that test, written down | the same |
| `points_without_a_virtual_are_counted_and_contribute_nothing` | the same integrand with every value there, point by point | whether a provider announces the right points |
| `the_axial_couplings_are_those_of_the_weak_isospin` | the closed form, `e/(4 s_w c_w)` with the sign of `T₃`; zero for the photon | a common sign |
| `half_a_doublet_in_a_loop_on_the_z_is_refused` | the doublets of three restrictions | the size of the anomaly |
| `sm_with_loops_is_loop_sm_under_the_same_restriction`, `models_without_loops_are_refused_by_name` | identity labels, pointer equality | numbers |
| `cli_nlo::the_cross_section_is_the_same_with_either_virtual` | the analytic provider, same seed, 91 and 500 GeV, both models, 1e-9 per part | what the integrand gives both wrongly; any loop but one vertex correction |
| `cli_nlo::drell_yan_is_the_same_with_either_virtual` | the same at proton beams | the same; the densities are a stand-in |
| `cli_nlo::loops_are_refused_where_there_are_none` | the wording | |
| `a_run_that_lost_too_many_points_is_refused`, `loop_sm_is_only_missed_where_it_was_asked_for` | the rule | |

# Mutations

The mutants were built into one binary in a scratch worktree, each switched on by an environment
variable; without one, all 47 tests of the set pass. Each mutant was run against the tests named.

| Mutant | Killed by |
|---|---|
| `g_L + g_R` read as the axial coupling | both tests of `anomaly.rs` |
| everything counts as not cancelled | `half_a_doublet_…` |
| `admit` skips the anomaly check | `loops_are_refused_where_there_are_none` |
| the engine's `μ_R²` 1% off | both `…_with_either_virtual` |
| `--virtual loops` ignored | both `…_with_either_virtual`, by the recorded provider |
| a lost point not counted; its `NaN` returned | `points_without_a_virtual_…` |
| the counts of an earlier run carried over | the same, after a fix: it computed its expectation with the function under test, and the mutant survived |
| 10% of lost points allowed | `a_run_that_lost_too_many_points_is_refused` |
| the restriction lost between `sm` and `loop_sm` | `sm_with_loops_is_loop_sm_…` |
| one counterterm vertex missing in the blob | `interned_loop_sm_matches_…`, both censuses |
| the card of `no_widths` swapped for the default | `interned_loop_sm_matches_…` |
| a counterterm tied to no species never selected | `a_counterterm_tied_to_no_species_…` |
| an unknown counterterm type read as `R2` | `an_unknown_vertex_type_is_kept_by_name` |
| no fall-back to the built-in `loop_sm` | `loop_sm_is_only_missed_…`, `the_cross_section_…` |
| `loops` accepted at leading order | `loops_are_refused_where_there_are_none` |
| the notice's heading without `models/loop_sm` | `long_version_carries_every_required_notice` |

No mutant was built for the refusal of more than two outgoing partons; before the check was there,
`e+ e- > j j j [QCD]` passed `--check`, which `loops_are_refused_where_there_are_none` now forbids.

# For downstream sessions

- **`loop_sm(SMRestrict)` needs no submodule.** Tests of the engine belong in the hermetic layer.
- **The provider answers only for the `Arc<UFOModel>` its `LoopModel` was made over.** Take both from one
  `GlobalConfig::load_loop_model` call; loading the model a second time gets every process refused.
- **Five flavours (`no_b_mass`) refuse a `Z` with a jet.** `u u~ > z g` and `e+ e- > u u~ g` need the
  default, four-flavour restriction until the `t` loop exists. With a photon alone there is no refusal.
- **`FixedBeamNlo::new` refuses a Born of more than two outgoing partons.** An observable that
  resolves jets goes through `FixedBeamNlo::with_observables`, which does not.
- **`BoundBorn::one_loop` returns `Option<f64>`**, `None` at a lost point. Whoever calls it decides what
  that is worth; the two integrands take zero, and the count is kept either way.
- A run near singular three-parton configurations lost 1.4 to 1.6% of its points (`e+ e- > j j j`, no
  resolution at all, 4096 points, three seeds, before the refusal above was there). With a jet
  definition it should be far less; that was not measured.

# Errors in the brief

- "A serialisable loop model": it is the parsed content that is serialised, see above.
- "The provider's constructor" needed no change. The refusal belongs where the diagrams are known,
  in `admit`, since it depends on the process and not on the model.
- "Refused by name unless the process has no `b`": every quark process has the `b` in some loop at five
  flavours. The test is on the closed loops with a vector attached, which keeps `e+ e- > j j` and
  Drell–Yan at `n_f = 5`.

# Found

1. **`p p` rows with the engine were not run on a real parton density set.** `validation/pdf/` is empty
   here, and `validation/fetch_common.sh` wants consent to download, which neither the brief nor the
   dispatch notes give. `cli_nlo_proton` and `validate_nlo_drell_yan` are therefore **not run**. The
   Drell–Yan comparison runs on a synthetic set.
2. The bundle describes the old state: `tooling/licensing.md` names `models/sm` only, and
   `tooling/ci-coverage.md` says the amplitude and the provider have no hermetic test. Not mine to edit.
3. This closes, by their own conditions, `loop-model-not-bundled` and `cli-cannot-use-the-loop-engine`,
   and as far as I can judge `virtual-trait-has-no-accuracy-channel` (lost points are counted) and
   `one-loop-massless-b-axial-anomaly-undetected` (refused, with a test). The files are untouched.
4. The engine evaluates the Born flows again at each point (H1's Found). The command shows the price:
   `e+ e- > j j` at 24576 points takes 1.5 s with `loops` and 0.27 s with `analytic`.
5. The refusals name the process twice ("no one-loop amplitude for 'u u~ > Z G': 'u u~ > Z G' has …").
6. Flavour-changing attachments (a `W` on a closed loop) are not looked at by the anomaly check.

# Addendum, 2026-12-31: merged with the sprint branch

`da83a27` merges `772b3f2`. Where it contradicts the text above, this section holds.

**The merge.** Five files conflicted (the four named, and `vibegraph-lib/Cargo.toml`), each by both sides'
additions. R5's five-point comparisons with MadLoop were gated for want of the model; over the interned
one they are hermetic, and `ENFORCE_FIVE_POINT_PROCESSES` stays on.

## Three partons and a jet definition

`FixedBeamNlo::new` refuses a Born of more than two outgoing partons **only under a card without a cut
on jets** (`JetCuts::from_card` is `None`: `ptj` at zero). With one, J1's `RunCardCuts` asks for as many
jets as the Born has partons, on the real point and on each dipole's mapped one, so no parton can be
soft or collinear. `e+ e- > j j j [QCD] --virtual loops` with `ptj > 0` runs. Two outgoing partons need no
cut, as before.

Measured at 500 GeV, `μR = M_Z`, three anti-kT jets, `R = 0.4`, `ptj = 50`:

| | value |
|---|---|
| Born of the `[QCD]` run, 3 seeds | 567.7 ± 4.0 fb |
| leading-order `integrate`, one flavour at a time, `ptj = 50`, `drjj = 0.4`, 5 seeds each | 567.75 ± 0.19 fb |
| K, dipoles unrestricted (`α = 1`), 5 seeds, error from their spread | 0.8766 ± 0.0121 |
| K, `α = 0.1` | 0.8774 ± 0.0055 |
| points without a value | 0 of 27 700 to 28 900 per seed |

Between the two `α`, `V + I` goes from +0.098 to −0.10 pb and `R − ΣD` compensates. That sees a dipole or
an insertion operator missing; it cannot see a finite error of the virtual, which MadLoop's points
for its crossing `u u~ > e+ e- g` cover. **No aMC@NLO cross section for three jets was compared.**

**Drell–Yan with a jet is not reached by this.** At proton beams the dipole integrand takes no
coloured final state, with or without a jet cut; my refusal is in the fixed-beam integrand and does
not touch it. `p p > e+ e- j [QCD] --virtual loops` stops even earlier, with a misleading message (Found 7).

## Four flavours: what a user writes

**`import model loop_sm`, or `sm`, or no model line, with `--virtual loops`, and no `/ b t`.** All three
resolve to `loop_sm-default`, where `b` and `t` are massive, and massive quarks are in no loop here. That is
`nf4` of `gen_madloop_poles.py` (`loop_sm` with ` / b t`). Evidence: the renormalised amplitude is compared
with MadLoop's `nf4` points, the lepton pair with one and two partons among them, over
`loop_sm(SMRestrict::Default)`; `sm_with_loops_is_loop_sm_under_the_same_restriction` pins that the
three spellings give this model, with four massless quarks; `e+ e- > j j j` passes the anomaly check
through the command, the crossing of `u u~ > e+ e- g`.

- A `[QCD]` line that has `/ b t` is refused ("selects among the Born diagrams … remove it"), so a
  card of the reference runs needs that taken off. I left the rule: it would be right to accept
  exclusions that touch nothing but massive-quark loops, but that is the card reader's and not this
  session's. The overview page says what to write.
- Fact 2 of my hand-back stands and does not reach the reference setup: only a **massless** `b`
  (`no_b_mass`) is refused.
- The run card still needs `maxjetflavor = 4` or more, and the proton must have no `b`: the default `p` and `j`
  have none.

## Tests and mutants

New: `three_jets_need_the_engine_and_a_jet_cut` (`cli_nlo`; the leading order against leading-order runs) and
`the_three_jet_rate_does_not_depend_on_the_dipoles_cut` (`nlo_loop_provider`, ignored, 10 min in a release
build, passed). Changed: `loops_are_refused_where_there_are_none`, `sm_with_loops_…`.

| Mutant | Killed by |
|---|---|
| refused whatever the card's jets | both `cli_nlo` tests |
| never refused | `loops_are_refused_where_there_are_none` |
| two jets asked for where the Born has three partons | `three_jets_need_the_engine_and_a_jet_cut` |
| the default card of `loop_sm` with a massless `b` | `sm_with_loops_is_loop_sm_…` |

Without a mutant all three pass.

## Gate on `da83a27`

```
$ cargo fmt --all --check                                    # exit 0
$ cargo clippy --workspace --all-targets -- -D warnings      # exit 0
$ cargo clippy -p vibegraph-lib -p vibegraph --all-targets \
    --features vibegraph-lib/extended-validation,vibegraph/extended-validation -- -D warnings   # exit 0
$ cargo test --workspace --no-fail-fast                      # in the checkout
3044 passed; 0 failed; 42 ignored
$ cargo test --locked --workspace --no-fail-fast             # bare worktree, no submodule
3044 passed; 0 failed; 42 ignored                            # the same tests
$ cargo test -p vibegraph-lib --features extended-validation --test sm_interned_blob --lib \
    -- loop_sm interned loop_model anomaly
37 passed; 0 failed (library)   3 passed; 0 failed (sm_interned_blob)
```

Built with `CARGO_INCREMENTAL=0` and debug info off; the feature-gated tests at `opt-level = 1`. The other
banked gates, `cli_nlo_proton` and `validate_nlo_drell_yan` among them, were not run here.

## Found, continued

7. `p p > e+ e- j [QCD] --virtual loops` is refused with "'21 2 > …' radiates from the Born subprocess
   '-2 2 > -11 11 21', which the process does not contain". It does: it is stored as `u u~`, standing for
   both beam orders, and `NloProcess::new` compares the order of the incoming legs as written. The
   refusal is right for another reason (a coloured final state at proton beams), the words are not. Whoever
   takes this process through `NloProcess` meets it first.
8. The real part of three jets has a heavy tail: at `α = 1` one seed of five quotes 0.052 on K where the
   others quote 0.009 to 0.018. `α = 0.1` is steadier. A sampling matter, not looked into.
