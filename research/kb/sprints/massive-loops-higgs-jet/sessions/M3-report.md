---
type: Session Report
title: "M3 report: every quark loop by default, and five flavours with the top"
description: "A [QCD] run has all quark loops of its model; / b t or / t gives the decoupled theory; a five-flavour card set runs as shipped; the five-flavour cross section agrees with aMC@NLO, both errors together 0.2 %."
status: draft
tags: [nlo, one-loop, massive-quarks, massive-loops, five-flavour, madloop, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources: [b0dded02, 594b776b, 18f20581, d3bd9e06, 5c79d95b, 65c0c780, 3b9a23bf, bfa1f640]
---
Answers the brief [M3](M3.md). Branch `claude/mlh-M3`, started at `15c6d036`, `feat-nlo`
merged at `18252427`. `b0dded02` is the comparison with MadLoop and the restriction,
`594b776b` the default. [M2](M2-report.md)'s later commits (`64794ed9`) are merged in `d3bd9e06`.

**All five steps are done.** Five-flavour `p p > e+ e- j` at next-to-leading order is
338.54 ± 0.27 pb against aMC@NLO's 338.52 ± 0.49 pb. The comparison without the top has no
counterpart ([Step 5](#step-5-the-cross-section)).

## Public signatures

```rust
// nlo/virtuals/quark_loops.rs (new)
pub fn massive_quarks(model: &EvaluatedModel) -> Vec<String>;
pub fn quark_loops(card: &SupportedCard, borns: &[DiagramSet], model: &EvaluatedModel)
    -> Result<QuarkLoops, ExclusionRefusal>;
// nlo/events/artifact.rs: was Loops(ParsedLoopContent); format version 5 -> 6
Virtuals::Loops { content: ParsedLoopContent, quarks: QuarkLoops }
```

What a run leaves out is read from its amplitudes, by M2's `left_out::Recorded`.
`OneLoopProvider::new` is still the decoupled theory and `with_quark_loops` names the choice;
`QuarkLoops` can be serialised.

## Step 1: the virtuals at points

Both suites below ran on the tree committed as `b0dded02` plus the uncommitted step 2.

- **RA's bank, run again on this tree**: 7 processes, 20 points, 3 variants. Worst 1.0e-10 of
  the whole Born of a point, 1.6e-8 of a row's own Born.
- **What that bank cannot see** is now in `validation/oneloop/madloop_top_loops.json`, written by
  `validation/madgraph/gen_madloop_top_loops.py`: `loop_sm-no_b_mass` with the top in the loops,
  four kinematic points a process at `μR` = 91.188 and 350 GeV, per helicity. Largest difference of a row,
  relative to its own coefficients:

  | `u u~ > d d~` | `g g > g g` | `b b~ > e+ e-` | `b b~ > e+ e- g` | `g b > e+ e- b` |
  |---|---|---|---|---|
  | 1.9e-12 | 2.9e-10 | 1.3e-12 | 6.0e-12 | 2.1e-11 |

- **The scheme**: `αs` is MS-bar with five running flavours, the top subtracted at zero
  momentum. At fixed `αs` the finite part over the Born moves between two scales by
  `L (c₁ + n (11/2 − n_l/3)) + L²/2 c₂`. With `n_l = 5` the shift is met to 1e-13 in
  `u u~ > d d~`, `g g > g g` and `g b > e+ e- b`; a sixth flavour would add `n L/3`, which is
  0.9 per power of `αs`. An `αs` taken from a five-flavour density set needs no conversion.

- **The size of the axial top-bottom triangle.** In `q q~ > Z g` the only closed loop is the
  triangle and only the axial coupling survives, so the full amplitude less that of `u d s c`
  is the triangle. From RA's numbers, `αs/2π ΔV` over the Born, massless `b`:

  | `√s`, `pT` [GeV] | `u u~ > z g` | `d d~ > z g` | `u u~ > z g`, top alone |
  |---|---|---|---|
  | 200, 50 | +0.23 % | -0.18 % | +0.04 % |
  | 350, 100 | +0.77 % | -0.60 % | +0.48 % |
  | 400, 150 | +0.98 % | -0.77 % | +0.40 % |
  | 1000, 400 | -0.08 % | +0.06 % | -0.82 % |
  | 3000, 1200 | -0.06 % | +0.05 % | -0.82 % |

  The last column is what a five-flavour theory without the top lacks. It does not fall with the
  energy, while the whole triangle does: that is the anomaly.

- **Dropping the top gives the refusal back**: `QuarkLoops::MasslessOnly` refuses `u u~ > z g`
  with a massless `b` as `AxialAnomaly` (`the_provider_has_the_quark_loops_it_is_asked_for`),
  and so does the command for `e+ e- > u u~ g / t [QCD]` under `sm-no_b_mass`.

## Step 2: the default

A `[QCD]` run has every quark of the model in the closed loops. `/ X` on the line is how
MadGraph spells the decoupled theory (there it removes the loops with `X` and their
counterterms), and it is accepted if `X` is all the massive quarks of the model: `/ b t`, or
`/ t` where the `b` is massless. Refused, with what to write instead: one of two massive quarks,
a massless quark, a boson, lines of one card that differ, and a quark the trees need.
A run without the massive quarks warns and lists them in `quarks_left_out`; otherwise the list
is empty. The artifact of a matched run records the choice, and one of format 5 is refused with
"integrate again".

**No reference row moves.** The binary of `15c6d036` with its cards against the binary of this
branch with its cards, one seed, two iterations (read again with the binary of `65c0c780`). The three four-flavour cards now say `/ b t`,
as aMC@NLO's scripts of the same rows do.

| row | `--neval` | before [pb] | after [pb] | points with a loop amplitude |
|---|---|---|---|---|
| `ee91_jj` | 20000 | 34207.8653484 | the same | closed form |
| `ee500_jj` | 20000 | 2.25190440351 | the same | closed form |
| `ee500_jj`, `--virtual loops` | 20000 | 2.25190440351 | the same | 7048 |
| `ee500_jj_ptj100_etaj15` | 20000 | 1.82205651884 | the same | closed form |
| `dy13_m60_120_mu_mz` | 20000 | 486.137409430 | the same | closed form |
| `dy13_m60_120_mu_mz`, `--virtual loops` | 20000 | 486.137409430 | the same | 4548 |
| `dy13_m200_400_mu_mz` | 20000 | 1.16155710011 | the same | closed form |
| `wp13_mlnu50` | 20000 | 2527.18017735 | the same | closed form |
| `dy13_4f_j_ptj30` | 20000 | 88.7205888684 | the same | 161 |
| `dy13_4f_jj_ptj30` | 200 | 35.4170420344 | the same | 1012 |
| `dy4f_fxfx01` | 500 | 801.281462491 | the same | 5094 |

"The same" is all twelve digits printed. **The densities were made up** (the grid of the CLI
tests, under the sets' names), as the two NNPDF sets are not in this container, so these are not
the values of the reference rows: the table shows that the same code path gives the same numbers,
and not that it agrees with aMC@NLO. Those gates were not run. As a control, the card of
`dy13_4f_j_ptj30` without `/ b t` gives 89.95 at the same seed and an empty `quarks_left_out`,
so the comparison does see the exclusion.

## Step 3: `loop_sm-ckm_no_b_mass`

Small, and done. MadGraph has no such card for `loop_sm`. The one here is CMS's tree-level
`sm-ckm_no_b_mass` with the `loop` block that MadGraph's own `loop_sm` cards add to their
tree-level counterparts. **It is composed, not a copy of a CMS file.** With it `V/B` of `W + jet`
is that of a unit matrix per helicity for `u d~`, `u s~`, `c d~` and `c b~`, and the Born goes as
`|V_ij|²` to 1e-10.

## Step 4: a card set as shipped

`validation/nlo/dy13_5f_fxfx01_proc_card.dat` (`import model loop_sm-no_b_mass`,
`p p > ell+ ell- [QCD] @0`, `p p > ell+ ell- j [QCD] @1`, five flavours and three leptons as
multiparticles, the `output` line) and `dy13_5f_fxfx01_run_card.dat` (aMC@NLO's own run card
with FxFx and Pythia 8). **They are written to the format and not taken from a gridpack.**

`vibegraph integrate proc --run-card run` takes both as they are. I ran the whole, with the
made-up densities and a small fixed budget as the only option that changes the run
(`--fixed-budget --neval 2000 --niter 2`): merged by FxFx for Pythia 8, 312 channels, 44 s of
integration, an artifact, and events from it. The test checks the unedited cards with `--check`,
under both restrictions, and integrates the part with a `b` in the protons and one lepton.

Two limits, neither new: the run card has to say `5 = maxjetflavor` (aMC@NLO's default for a card
without the line is 4 too), and weights for other scales and densities, which CMS's cards ask for,
are warned about and not written. **Jets up to one**; the line with two was not run.

## Step 5: the cross section

`p p > e+ e- j [QCD]`, `loop_sm-no_b_mass`, `PDF4LHC15_nnlo_mc`, `μR = μF = M_Z`, seeds 11 to 15
at 2000000 x 8 points, the budget and the limits of the four-flavour row. Unweighted mean; the
error is the larger of the quoted one and the spread. The reference is RB's row, read by points.

| | here [pb] | quoted / spread | χ²/dof | aMC@NLO [pb] | χ²/dof | pull | rel |
|---|---|---|---|---|---|---|---|
| LO | 245.243 ± 0.064 | 0.064 / 0.060 | 0.89 | 245.234 ± 0.077 | 1.81 | +0.09 | +4e-5 |
| NLO | 338.54 ± 0.27 | 0.27 / 0.22 | 0.64 | 338.52 ± 0.49 | 0.69 | +0.04 | +6e-5 |
| K | 1.3804 ± 0.0011 | 0.0011 / 0.0010 | 0.93 | 1.3804 ± 0.0020 | | +0.02 | +3e-5 |

Per seed, NLO: 338.30, 338.04, 339.26, 338.26, 338.84, each ± 0.5 to 0.7. `quarks_left_out` is
empty, and no point lacked a loop amplitude (about 46000 a seed). Agreement this close is luck:
the two errors together are 0.56 pb, or 0.17 %. One budget was run, so there is no ladder.

Command: `cargo test -p vibegraph --features extended-validation --test validate_nlo_amcatnlo --
--ignored --nocapture --test-threads 1 a_lepton_pair_with_a_jet_and_five_flavours`, 731 s on
four cores, on the working tree later committed as `3b9a23bf`. It is a row of `validate-nlo-jets`
(long tier), which now depends on `fetch-pdf-5f` too.

The owner allowed the download of the set in my session, when I asked; only that set was fetched.

- **Known-wrong variants**, one seed (11) each at the same budget, against 338.30 ± 0.54 there:

  | variant | LO | NLO |
  |---|---|---|
  | four flavours instead of five in the integrated subtraction (scratch build) | 245.20 ± 0.14 | 340.58 ± 0.69, +0.7 %: beyond the gate's 0.3 % |
  | `b` in `p` but not in `j` (card) | 231.7 ± 1.3 | 1180 ± 220 |

  The second is also [a finding](#found).
- **It does not test the top.** From the table of step 1 the triangle adds about +0.2 % to
  up-type and -0.2 % to down-type quarks at the jets that dominate, which nearly cancels in the
  sum. That is an estimate; I did not run the sum without it. The evidence for the top is step 1.
- **Without the top there is nothing to compare.** RB only generated `/ t`. Besides, the brief
  asks for that cross section and also that dropping the top reproduces the refusal: aMC@NLO
  computes the anomalous amplitude, this library refuses it. The manager agrees that the refusal
  stays, and `docs/src/cli/overview.md` says why.

## Oracles

| test | compares against | cannot see |
|---|---|---|
| `with_five_flavours_and_the_top_every_helicity_is_madloops` | MadLoop, per helicity, two `μR` | an imaginary part; configurations without a Born |
| `the_coupling_runs_with_five_flavours_beside_the_top` | the poles and `β₀`, `n_l = 5` | what does not depend on the scale |
| `a_ckm_matrix_is_a_factor_of_the_born` | `loop_sm-no_b_mass` and `abs(V_ij)²` | the values of the matrix; MadGraph's own restriction |
| `quark_loops::tests` (two) | the choice written in the test | whether the amplitudes obey |
| `an_artifact_gives_back_an_integrand_with_loops` | the integrand with the other quarks | an error in both |
| `cli_matched::a_surveys_command_line…` | `/ b t`: the list, one warning | the numbers |
| `cli_matched::a_five_flavour_card_set_runs_as_it_is` | runs, empty list, no warning | the numbers |
| the table of rows | the previous binary, to 12 digits | agreement with aMC@NLO |
| `a_lepton_pair_with_a_jet_and_five_flavours` | aMC@NLO's LO, NLO and K, five seeds a side | the top's loops; anything below 0.17 % |

### Mutations

Each switched on alone by an environment variable in one scratch build of `18f20581` (never
committed), on the tests above and M2's per-helicity test on RA's bank. All pass unmutated.

| mutation | tests that fail |
|---|---|
| the top's and the gluon's counterterms at a fixed `μR` | the new MadLoop test, the five-flavour running; **not** RA's bank |
| the matrix of `ckm_no_b_mass` taken out (the card of `no_b_mass`) | the CKM test |
| nothing excluded gives the massless loops (the old default) | both of `quark_loops`, the five-flavour card set, two in `cli_nlo` |
| `/ b t` accepted and ignored | both of `quark_loops`, the survey's card set, two in `cli_nlo` |
| the artifact's choice not used | the artifact test, the five-flavour card set |

The table of rows has no mutation; its control is the card without `/ b t`.

## Deviations from the brief

- A new, small MadLoop bank, as RA's has no process in which the top's counterterms stay in the
  sum and none with a `b` outside. `gfortran` was installed in the container for it.
- `loop_induced.rs` was not touched, as agreed. `[noborn=QCD]` keeps its own reading of `/ t`.
- The artifact's format version goes up, so matched artifacts made before must be made again.
- RB's run card had the header of the four-flavour rows; I corrected its comments.

## Gate

All on `bfa1f640`, pushed, `feat-nlo` at `636cb7c3` merged. Only this report was committed after it
(it was being edited while the gate ran). `CARGO_INCREMENTAL=0` and no debug information.

| command | result |
|---|---|
| `cargo fmt --all --check` | clean |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| the same with `--features vibegraph/extended-validation,vibegraph-lib/extended-validation` | clean |
| `cargo test --workspace --no-fail-fast` | 3262 passed, 0 failed, 68 ignored |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | 3262 passed, 0 failed, 68 ignored |
| `cargo test --features … -p vibegraph-lib -p vibegraph --test sm_interned_blob --test sm_ckm_no_b_mass` | 13 passed, 0 failed |
| the five-flavour row (step 5), on the tree of `3b9a23bf` | 1 passed |
| `python3 scripts/kb.py lint` (`pixi` is absent) | 0 errors, 12 warnings, none on this report |

Not run: every other gate that reads a density set or the reference bundle, among them
`validate_fxfx_sigma`, which was changed here and is compiled by the clippy line only, and the
four-flavour rows of `validate_nlo_amcatnlo`.

Failures on the way: `cache::pinned::tests::the_validation_manifest_pins_the_same_archives` at
`d3bd9e06`, as I had RB's pin without its line in the manifest (`5c79d95b`). And
`cli_batch_stop::a_second_signal_takes_the_default_action` once at `18f20581`, with other builds
running beside it: the
[known test that depends on timing](../../../backlog/hygiene/cli-batch-stop-second-signal-test-depends-on-timing.md).
It passed in both runs above.

## For downstream sessions

- **I1**: the five-flavour row is in `validate-nlo-jets` and in the manifest as `nlo_dy13_5f_j_ptj30`.
- **A card for the decoupled theory says so.** `OneLoopProvider::new` in library tests is still
  decoupled; a comparison with `/ b t` made through the command needs it on the card.
- The manifest's rows `dy13_4f_j_ptj30` and `dy13_4f_jj_ptj30` now say `/ b t` too.
- `validate_fxfx_sigma.rs` asserts that its card is the decoupled one. I did not run it: it needs
  the NNPDF set.

## Errors in the brief

- The `/ t` comparison of step 5 contradicts the refusal of step 1, as said above.
- "RB found it accepts" `/ t`: for aMC@NLO yes.

## Found

- **A massless quark in the protons that is not a jet gives a wrong number without a word.** With
  `b` in `p` and not in `j`, `p p > e+ e- j [QCD]` runs to the end and prints 1180 ± 220 pb, all
  of it from `R - C`. Such a line is not infrared safe; I take the uncancelled `g > b b~` to be the
  cause and did not trace it, nor look at what aMC@NLO does. A refusal or a warning is missing.
- **The anomaly check with a CKM matrix.** With `loop_sm-ckm_no_b_mass` now there, `/ t` on a
  process with two `W` on a closed loop is the case of
  [anomaly-check-ignores-flavour-changing-vertices](../../../backlog/validation/anomaly-check-ignores-flavour-changing-vertices.md):
  by the code it would not be refused. With every quark there is nothing to refuse. Not tried.
- MadLoop's offset in the scale dependence of `g g > g g` that M2 found (5e-9) is 1e-10 in the
  new bank, where the `b` is massless.
- `import model sm-no_b_mass` with `e+ e- > j j j [QCD]` asks for `maxjetflavor = 5` before
  anything else; aMC@NLO sets it from the process when it writes the card.
