---
type: Session Report
title: "J1 report: generalised-kT jets, and ptj and etaj as cuts on jets in a [QCD] run"
description: "Inclusive kT, C/A and anti-kT in tree (agree with FastJet to rounding); a [QCD] run cuts on jets by jetalgo/jetradius; e+ e- > j j with a biting cut runs, and an informal aMC@NLO run agrees."
status: draft
tags: [nlo, jets, cuts, infrared-safety, fxfx, report]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - commit ca2bc5e (the jet module, its FastJet table and generator)
  - commit 0b8aaf0 (the jet cuts of a [QCD] run, the reference row's cards)
  - commit 1e2cad0 (the run-card record's test)
---
Branch `claude/fxfx-J1`, from `fc1ddeb`. Cloud container, 4 cores.

# What there is now

`ptj` and `etaj` of a `[QCD]` run act on jets. `e+ e- > j j [QCD]` with a cut
that bites runs through `integrate`. The manager does **not** need to run the
FastJet generator: `pixi` and the `madgraph` environment (FastJet 3.5.1)
installed here, the table is committed and `--check` reproduces it.

**A crate.** crates.io has two that cluster jets: `jetty` 0.4.1
(GPL-3.0-or-later) and `fastjet-rs` 0.1.0 (GPL-2.0, a port of FastJet). Neither
licence fits a repository under MIT/Apache-2.0, so the module is written in tree
from the definition in arXiv:0802.1189 (`eq:genkt`). No FastJet code was copied.
It is `O(n³)`, which is right for the handful of partons it sees.

# Signatures

`vibegraph::jets`:

```rust
pub enum Algorithm { Kt, CambridgeAachen, AntiKt }
JetDefinition::new(Algorithm, radius: f64) -> Result<JetDefinition, BadRadius>   // Copy
JetDefinition::cluster(&self, &[LorentzVector<f64>]) -> ClusterSequence
ClusterSequence::steps(&self) -> &[Step]           // Step { distance, kind: Merge{first,second,into} | Beam{object} }
ClusterSequence::momentum(&self, object: usize) -> &LorentzVector<f64>
ClusterSequence::distance_to(&self, n) -> f64      // FastJet's exclusive_dmerge(n)
ClusterSequence::max_distance_to(&self, n) -> f64  // exclusive_dmerge_max(n)
ClusterSequence::jets(&self, pt_min) -> Vec<Jet>   // pT-ordered; Jet { momentum, constituents }
ClusterSequence::jet_momenta(&self) -> impl Iterator<Item = &LorentzVector<f64>>
```

`vibegraph::nlo::integrand::observable`:

```rust
pub struct FinalState<'a> { pub colourless: &'a [Momentum], pub partons: &'a [Momentum] }  // laboratory frame
trait Observable { fn accepts(&self, point: &FinalState) -> bool; fn mass_range(&self) -> [f64; 2] }
    // a closure Fn(&[Momentum]) -> bool is still one, over the colourless momenta alone
JetCuts::from_card(&RunCard) -> Result<Option<JetCuts>, JetCardError>    // None: the card cuts on no jet
JetCuts::definition(&self) -> JetDefinition;  JetCuts::count(&self, partons) -> usize
RunCardCuts::compile(&RunCard, &Legs, born_partons: usize, &EvaluatedModel) -> Result<RunCardCuts, ObservableError>
BoundReal::eval_weighted(.., weight: &dyn Fn(&FinalState) -> f64, ..)
RunCard::refuse_jet_definition(&self) -> Result<(), RunCardError>        // for a leading-order run
```

# What the card means

| Field | Default | In a `[QCD]` run |
|---|---|---|
| `jetalgo` | 1 | 1 kT, 0 Cambridge/Aachen, -1 anti-kT; any other value refused |
| `jetradius` | 0.7 | positive |
| `ptj` | 20 (the LO card's) | jets with `pT >= ptj`; at 0 and below there is no jet cut |
| `etaj` | 5 (the LO card's) | jets with <code>&#124;eta&#124; <= etaj</code> (**pseudorapidity**); negative is off |

The names and the defaults of the first two are aMC@NLO's (`banner.py`,
`RunCardNLO`). At least as many jets as the Born has partons must pass; all
outgoing partons of a configuration are clustered, the real ones for `R` and the
mapped ones for each dipole. Read off `cuts.f` (`passcuts_jets`) and
`fastjetfortran_madfks_core.cc`.

- **Still refused**, by name: `drjl` and every other lepton–jet or jet–jet
  separation or mass, `ptjmax`, `etajmin`, `ej`, the ranked and `ht` cuts. The
  lepton–jet ones are not safe as implemented: they are defined on partons.
- **Refused although aMC@NLO takes it**: `etaj >= 0` with `ptj <= 0`. aMC@NLO
  silently applies no jet cut then. Here the user is told; as written, the cut
  would count arbitrarily soft jets.
- **Refused**: a massless quark above `maxjetflavor` while a jet cut is on.
  aMC@NLO leaves such a quark out of the clustering, which is not safe.
- **A Born without a parton** asks for no jet: `p p > e+ e- [QCD]` runs with
  `ptj` at its default and the cut has no effect, as in aMC@NLO.
- **A leading-order run** cuts on partons as before and refuses `jetalgo` or
  `jetradius` off the default, where they would do nothing. The two keys are not
  written to an event file's `<MGRunCard>`, so leading-order files do not move.

# Decisions and deviations

- The default algorithm is kT, aMC@NLO's default, not anti-kT.
- `p p > e+ e- j [QCD]` is still refused for its other reason (no one-loop
  amplitude); `cli_nlo` now pins that.
- An observable that reads partons must be infrared safe by its own
  construction; the trait says so and cannot check it.
- `lhef::write::tests::mg_run_card_carries_what_set_mad_reads` counted the fields
  of `<MGRunCard>` against all parameters. It now leaves the two jet keys out and
  asserts that they are absent.
- Changed outside the brief: the two reference scripts know the new row, and
  `docs/`, `validation/manifest.toml`, the `extended-validation` skill and
  `research/refs/README.md` have the lines that belong to the above.

# The reference row

**`ee500_jj_ptj100_etaj15`**: `e+ e- > j j` at 500 GeV, `muR = M_Z`, anti-kT with
`R = 0.4`, `ptj = 100`, `etaj = 1.5` (all four fields off their defaults). Cards:
`validation/nlo/ee500_jj_ptj100_etaj15_run_card.dat` and
`validation/nlo/amcatnlo/ee500_jj_ptj100_etaj15_run_card.dat`. To bank it:

```
pixi run -e madgraph bash validation/madgraph/gen_nlo_sigma.sh run ee500_jj_ptj100_etaj15   # 10 seeds
pixi run -e madgraph bash validation/madgraph/gen_nlo_sigma.sh extract   # needs the other rows' cached runs
```

then `gate("ee500_jj_ptj100_etaj15", "ee_jj_nlo_proc_card.dat")` in
`validate_nlo_amcatnlo.rs` and a manifest row beside `nlo_ee500_jj`. Neither is
in this branch, because each needs the reference to exist. `extract` over all
rows fails until the new row has been run.

**Informal, not banked**: the same script, less its PDF staging, on this machine
with MadGraph at `b7687064`, seeds 101–103. aMC@NLO LO 1.87709 ± 0.00038 pb,
NLO 1.81293 ± 0.00031 pb, K 0.96582 ± 0.00026 (quoted errors). Here, from
the five-seed test below: LO 1.87795 ± 0.00100 pb, K 0.96552 ± 0.00050. K differs by
-0.5 σ. Three seeds and a small budget here: it does not replace the row.

# Oracles

| Test | Compares against | Cannot see |
|---|---|---|
| `clusterings_are_those_of_fastjet` | FastJet 3.5.1: 94 events × 3 algorithms, jets, constituents, distances | a cut on the jets; ties at exactly equal distances |
| `jets::tests` (7) | momenta written by hand; partition and boost invariance; soft and collinear emission at falling size | many-particle orderings beyond those written |
| `a_card_counts_the_jets_it_describes` | counts known by inspection; rapidity and pseudorapidity told apart | clustering of more than two partons |
| `as_many_jets_are_asked_for…` | two- and three-parton points by hand; a colourless Born | which momenta are clustered |
| `each_dipole_is_clustered_on_its_own_mapped_momenta` | `J R − Σ J_d D_d` with each verdict read by hand, 4000 points, all 7 combinations that occur | the matrix elements (shared) |
| `the_subtraction_stays_finite_under_a_jet_cut` | <code>&#124;R−ΣD&#124;/R → 0</code>: 4.3e-3 and 4.2e-4 at 1e-4 and 1e-6 (first cut), with an unsafe control that stays at 1 | a safe but wrong cut |
| `a_cut_every_born_point_passes_changes_nothing` | the uncut run at the same seed, equal exactly, three algorithms | where a biting cut is placed |
| `a_biting_jet_cut_does_not_depend_on_the_dipoles_parameter` | LO: the integral of `1 + cos²θ`; K at α = 1, 0.5, 0.1, five seeds | a safe cut other than the card's beyond LO: that is the new row's |
| `cli_nlo` (3 tests changed or new) | the binary: refusals, the LO share within the cut | the value of K |

Measured, five seeds at 60000 × 6: LO 1.87795 ± 0.00100 pb (closed form
1.87754); K = 0.96552 ± 0.00050, 0.96480 ± 0.00134, 0.96505 ± 0.00075 at α = 1,
0.5, 0.1 (seed χ²/dof 1.03, 1.28, 0.61). The uncut K is 1.0376, so the cut takes
more than the whole correction out.

# Mutations

One change at a time on a copy; each was seen to fail and the source restored.

| Mutation | Caught by |
|---|---|
| `d_ij` with `max` for `min` | FastJet table; 3 of `jets::tests` |
| recombination averages directions | FastJet table; `soft_and_collinear_emissions…` and 2 more |
| pseudorapidity returns the rapidity | FastJet table; `rapidity_and_pseudorapidity…`; `a_card_counts…` |
| dipoles counted on the real partons | `each_dipole…`; `the_subtraction_stays_finite…`; `a_biting…` (K 1.0384 at α = 1, 1.0291 at 0.1) |
| dipoles not cut | the same three (K −1.9 ± 0.3) |
| as many jets as the real point has partons | `as_many…`; `each_dipole…`; `a_cut_every_born_point_passes…`; `a_biting…` (K 1.097, 0.937) |
| incoming legs clustered | `each_dipole…` |
| unknown `jetalgo` read as kT | `jet_definitions_are_checked…`; `cli_nlo` |
| `maxjetflavor` not checked | `a_massless_quark_outside…` |
| the jet cut always passes | `cli_nlo::a_jet_cut_from_the_committed_card…` |
| a leading-order run ignores `jetalgo` | `cli_nlo::jet_definitions_without_an_effect…` |

`the_subtraction_stays_finite…` does not see the sixth: one observable counts `R`
and its dipoles, and that change rejects them all.

# Gates

All at `1e2cad0`; the commits after it touch this report only.

```
$ cargo fmt --all --check                                   # no output, rc 0
$ cargo clippy --workspace --all-targets -- -D warnings     # rc 0
    Finished `dev` profile [optimized] target(s) in 58.66s
$ cargo test --workspace --no-fail-fast                     # rc 0
    90 test results: 2879 passed, 0 failed, 37 ignored
$ cd ../hermetic   # git worktree at 1e2cad0, submodule not initialised (0 files)
$ cargo test --locked --workspace --no-fail-fast            # rc 0
    90 test results: 2879 passed, 0 failed, 37 ignored
$ pixi run kb-lint
    1664 concepts, 614 backlog items; 0 errors, 11 warnings   # none on this file
```

The builds ran with `CARGO_INCREMENTAL=0` and debug info off
(`CARGO_PROFILE_{DEV,TEST}_DEBUG=0`) at the workspace's `opt-level = 2`: with debug
info the two target directories (36 and 19 GB) filled the disk and the first hermetic
run died of it. The first workspace run also found the `<MGRunCard>` test above.

No new test is behind `extended-validation`. **Not run**: the banked gates,
`validate_nlo_amcatnlo` and `validate_nlo_drell_yan` among them (no PDF sets or
reference bundle here). The run cards of their rows cut on no jet, so they should not
move, but that is an inference.

# For downstream sessions

- `RunCardCuts` compiles per subprocess with the *Born's* number of partons;
  `NloProcess::born_partons(legs)` (crate-private) gives it for either kind.
  Proton beams hand it laboratory momenta for both lists, so `p p > e+ e- j`
  needs a virtual and coloured final states in `ProtonNlo`, not a change here.
- `Observable` is given both lists. A per-point weight for merging goes through
  `eval_weighted`, called once per configuration.
- `distance_to(n)` for kT at `R` is in GeV²; the scale is its square root. In
  the inclusive algorithm a merging with the beam is a step like any other.
- With `ptj = etaj = 0/-1` the integrand's σ is what it was.

# Errors in the brief or the conventions

- The brief says the requirement is "at least as many jets as the Born has
  partons". aMC@NLO tests `njet == nQCD or nQCD − 1`, the same for one
  emission. For `etaj` it uses pseudorapidity, where the leading-order card's
  `etaj` is on rapidity; they differ for a jet of two partons.

# Found

- `drjl` could be read as a cut on jets once a safe definition is chosen (jets
  that pass `ptj` only). Not done: aMC@NLO's fixed-order card has no such field.
- The default run card is still refused by a `[QCD]` run for `drjj`, `draj` and
  `drjl`, fields aMC@NLO's own card does not have.
