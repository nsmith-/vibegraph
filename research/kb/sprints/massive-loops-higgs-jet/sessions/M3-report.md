---
type: Session Report
title: "M3 report: every quark loop by default, and five flavours with the top"
description: "A [QCD] run has all quark loops of its model; / b t or / t gives the decoupled theory; a five-flavour card set runs as shipped; the five-flavour cross section waits for its reference."
status: draft
tags: [nlo, one-loop, massive-quarks, massive-loops, five-flavour, madloop, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources: [b0dded02, 594b776b, 18f20581, d3bd9e06, 5c79d95b, 65c0c780]
---
Answers the brief [M3](M3.md). Branch `claude/mlh-M3`, started at `15c6d036`, `feat-nlo`
merged at `18252427`. `b0dded02` is the comparison with MadLoop and the restriction,
`594b776b` the default. [M2](M2-report.md)'s later commits (`64794ed9`) are merged in `d3bd9e06`.

**Steps 1 to 4 are done. Step 5 is open**: RB's five-flavour cross section was not on
`origin/claude/fxfx-R6` (tip `c2e7ba0d`) at the end, and the density set was not downloaded
(see [Step 5](#step-5-the-cross-section-is-open)).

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

## Step 5: the cross section is open

Not done: there was no reference to compare with, and no density set. The brief and the
assignment pass on the owner's consent to download `PDF4LHC15_nnlo_mc`. I did not set
`VIBEGRAPH_FETCH_CONSENT` on a relayed statement; the owner can confirm it in my session.

Ready for it: `dy13_5f_j_nlo_proc_card.dat`, RB's run card `dy13_5f_jets_ptj30_run_card.dat` and
RB's pin of the set, both taken from `fcfb48a0` unchanged. The pair runs: 48 channels, five
massless flavours reported, loops at 168 points, 9 s for 61710 points with made-up densities.

- **RB's `/ t` row has no counterpart here.** The manager agrees that the refusal stays, and
  `docs/src/cli/overview.md` says why. The brief asks for the cross section without the
  top, and also that dropping the top reproduces the refusal. Both cannot hold: aMC@NLO computes
  the anomalous amplitude, this library refuses it.
- **What the comparison will resolve.** The gate of the four-flavour row accepts an error of
  0.15 %. By the table above the triangle is a few per mille of the Born at the jets that
  dominate, with opposite signs for up- and down-type quarks, so agreement of the totals will
  not test it. It will test the five-flavour subtraction (`b` in the protons, `g > b b~`).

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

None sees the real emission and the subtraction with a `b` against another program: that is
step 5.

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
- RB's pin of the density set and its run card came over without the rest of RB's branch.

## Gate

All on `65c0c780`, pushed, `feat-nlo` at `8d82cb75` merged. Only this report was committed after it.
`CARGO_INCREMENTAL=0` and no debug information.

| command | result |
|---|---|
| `cargo fmt --all --check` | clean |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| the same with `--features vibegraph/extended-validation,vibegraph-lib/extended-validation` | clean |
| `cargo test --workspace --no-fail-fast` | 3251 passed, 0 failed, 67 ignored |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | 3251 passed, 0 failed, 67 ignored |
| `cargo test -p vibegraph-lib --features vibegraph-lib/extended-validation --test sm_interned_blob --test sm_ckm_no_b_mass` | 13 passed, 0 failed |
| `python3 scripts/kb.py lint` (`pixi` is absent) | 0 errors, 12 warnings, none on this report |

Not run: every gate that reads the NNPDF sets or the reference bundle, among them
`validate_nlo_amcatnlo` and `validate_fxfx_sigma`. The second was changed here and is compiled by
the clippy line only.

Failures on the way: `cache::pinned::tests::the_validation_manifest_pins_the_same_archives` at
`d3bd9e06`, as I had RB's pin without its line in the manifest (`5c79d95b`). And
`cli_batch_stop::a_second_signal_takes_the_default_action` once at `18f20581`, with other builds
running beside it: the
[known test that depends on timing](../../../backlog/hygiene/cli-batch-stop-second-signal-test-depends-on-timing.md).
It passed in both runs above.

## For downstream sessions

- **Step 5 / I1.** Fetch the set, take RB's row into `amcatnlo_sigma_reference.json`, and add
  `gate_with("dy13_5f_j_ptj30", "dy13_5f_j_nlo_proc_card.dat", ONE_JET)` to
  `validate_nlo_amcatnlo.rs`, whose `judge` reads five seeds as the other rows.
- **A card for the decoupled theory says so.** `OneLoopProvider::new` in library tests is still
  decoupled; a comparison with `/ b t` made through the command needs it on the card.
- The manifest's rows `dy13_4f_j_ptj30` and `dy13_4f_jj_ptj30` now say `/ b t` too.
- `validate_fxfx_sigma.rs` asserts that its card is the decoupled one. I did not run it: it needs
  the NNPDF set.

## Errors in the brief

- The `/ t` comparison of step 5 contradicts the refusal of step 1, as said above.
- "RB found it accepts" `/ t`: for aMC@NLO yes.

## Found

- **The header of RB's `dy13_5f_jets_ptj30_run_card.dat` describes the four-flavour rows** and its
  density comment names the four-flavour set. I left it as it is, to merge without a conflict.
- **The anomaly check with a CKM matrix.** With `loop_sm-ckm_no_b_mass` now there, `/ t` on a
  process with two `W` on a closed loop is the case of
  [anomaly-check-ignores-flavour-changing-vertices](../../../backlog/validation/anomaly-check-ignores-flavour-changing-vertices.md):
  by the code it would not be refused. With every quark there is nothing to refuse. Not tried.
- MadLoop's offset in the scale dependence of `g g > g g` that M2 found (5e-9) is 1e-10 in the
  new bank, where the `b` is massless.
- `import model sm-no_b_mass` with `e+ e- > j j j [QCD]` asks for `maxjetflavor = 5` before
  anything else; aMC@NLO sets it from the process when it writes the card.
