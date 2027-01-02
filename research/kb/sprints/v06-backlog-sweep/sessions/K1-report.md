---
type: Session Report
title: "K1 report: the missing-ET cut and photon isolation"
description: "misset, missetmax and ptgmin's isolation are applied and agree with every banked decision of cuts.f and with MadEvent's σ; pdgs_as_neutrinos counts further particles; isoEM's off-by-one is reproduced; of the three smin refusals one goes here and two after P23, whose rows compare with MadEvent runs at a capped smin."
status: draft
tags: [sprint-p, report, cuts, misset, isolation, refusal, dark-matter]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Brief: [K1](K1.md). Branch `sprint-p/K1` from `09237f0`, with the integration branch merged in.

## What changed

| Commit | Change |
|---|---|
| `06f8b37` | `misset`, `missetmax`, the run-card entry `pdgs_as_neutrinos`, the warning on a card without a neutrino |
| `4b76344` | Reference rows: decisions with a listed code, σ with a listed code, σ where `smin` exceeds the cuts |
| `a5d9cda` | The refusal of a final state with an unseen particle the cut would leave out (P4) |
| `7fe51e8` | Photon isolation, with the electromagnetic sum as the run card describes it |
| `d49e8da` | That sum as `cuts.f` decides it (P3), and the register entry |
| `70afb28` | The upstream report, not filed |
| `9aeb1cc` | `refuse_misset_floor` removed (P20) |
| `38309fd`, `f311964` | The other two smin refusals removed |
| `0dd49e3`, `a4f29d9` | Both put back: their rows disagree |
| `fa54d83` | Concepts, the README's list of refused cuts |

**Missing ET** (`cuts/missing_et.rs`). The vector sum over PDG 12, 14, 16 and the listed codes, decay products
included. It bounds ŝ: √ŝ ≥ √(misset² + M_ν²) + √(misset² + M_vis²), with the summed masses of the two sides.

**`pdgs_as_neutrinos = 52, 1000022`** is vibegraph's own entry. A listed code counts wherever `is_a_nu` is read:
`misset`, `missetmax`, `mmnl`, `ptllmin`, `ptllmax`. It changes no other cut on the particle. Quarks, charged leptons, the
gluon, the photon, the W, zero, negative and non-integer codes are refused.

**What MadGraph does with the entry** (3.7.1, run on `e+ e- > mu+ mu-`): it logs `Found unexpected entry in run_card`,
writes the value into `run_card.inc` as a variable nothing reads, and gives the same σ and the same events. A list
is written as an array, also unread. So one card serves both programs, and MadGraph's cut still ignores the particle.

**Isolation** (`cuts/isolation.rs`). On at `ptgmin ≠ 0`. `ptgmin > 0` zeroes `pta` and `draj` on the card with MadGraph's
notice; `ptgmin < 0` isolates and keeps both. The collinear-photon refusal accepts isolation only for a partner it covers, at
`R0gamma > 0` and with a limit that vanishes on the photon. Otherwise it still fires and names the remedy.

**What P3 changes for a user who sets `isoEM = T`:** any charged lepton or second photon within `R0gamma` of a photon
rejects the event, however soft, where the run card describes a limit that lets a soft one in.

**Single precision.** `cuts.f` holds ΔR in single precision, which moves it by at most 6 × 10⁻⁸ of its value. A point that
near the cone's edge or its limit can be decided the other way. No banked point is nearer than 2 × 10⁻⁶, so it is not copied.

**Public library interface.**
- `cuts::{missing_et_is_set, missing_et_has_no_leg}`; `CutError::UncountedInvisible { pdg }`.
- `ExternalLeg::with_neutral_colourless(bool)`; `CutError::UncutPhotonSplitting` has a field `regulator`.
- Artifacts record the card's new entry (37 bytes). No format number moved, and an artifact of the starting commit still
  loads and generates.

## Deviations from the brief, and errors in it

- **Two of the three P20 refusals stay.** See [the smin rows](#the-smin-rows).
- **Files outside my list:** `vibegraph-cli/src/integrate.rs` (the warning), `vibegraph-lib/src/hadronic.rs` (marks the
  neutral colourless legs), `runcard/classes.rs`, `runcard/report.rs`, `cli_run_card.rs`, `cli_hard_errors.rs`, three concepts
  beside the register, and the README.
- **R2's report says the frame cannot matter for the isolation. It can.** Pseudorapidity differences are not boost
  invariant for a massive partner, a b at `maxjetflavor = 5` or a τ. `cuts.f` uses partonic momenta and `Cuts::pass`
  gets laboratory ones, so the isolation boosts back.
- **A maximum at or above half the beams' energy** cannot bind. It triggers neither the refusal nor the warning.

## The defects on the starting commit

Binary of `09237f0`:

    wj_met          activates cut 'misset' (= 40 …
    ajj_iso         activates cut 'ptgmin' (= 20 …
    ee_misset_neg   misset = -40 is refused: setcuts.f:675 …
    wj_rank_mixed   ptj1min = 100 is refused: this subprocess ranks 1 cut and 2 uncut jets …
    hbb_pdg_three   pt_min_pdg and mxx_only_part_antipart … lists 3 codes and the outgoing PDG 25 …

## Decisions, point by point

`cut_decisions_reference.json`, 240 points a case. All 26 enforced cases agree on every point. At commit
`7fe51e8`, with the documented electromagnetic sum, `iso_a_ll_j` differed on 103 points and `iso_aa_j_epsgamma4` on 20, the
numbers the table itself predicts for that formula, and no other case on any.

New family `met_listed`: `u u~ > n1 n1 g` on `MSSM_SLHA2` with one line added to `setcuts.f`, cutting on `misset`, and on
`missetmax`, `mmnl`, `ptllmin` and `ptllmax`.

## Cross sections

Five seeds a side, unweighted mean.

| Row | here | χ²/dof | MadEvent 3.7.1 | pull |
|---|---|---|---|---|
| `wj_met40` | 664.28(1.1) pb | 2.83 | 665.19(89) | −0.7 |
| `wj_met0` | 1624.8(1.7) pb | 1.23 | 1624.4(2.5) | +0.2 |
| `n1n1j_met100`, 1000022 listed | 0.23930(13) pb | 0.59 | 0.23941(17) | −0.5 |
| `n1n1j_met0` | 0.26368(15) pb | 0.77 | 0.26385(17) | −0.8 |
| `n1n1j_met100`, 52 listed instead | refused, naming 1000022 | | | |
| `ajj_iso` | 24964(43) pb | 0.53 | 24899(35) | +1.2 |

The χ²/dof of `wj_met40` is scatter: eleven other seeds (101–111) give 664.84(41) pb at 1.28.

### The smin rows

One card for each refusal, with MadEvent's `smin` above the cuts' bound. Beam energies are low because at 13 TeV MadEvent
draws the interval below `smin` with a probability of 10⁻⁵ to 10⁻³: the first card at 13 TeV surveyed 2774(583) pb and
ended with 230 of 20 000 events.

| Row | here | MadEvent | pull | MadEvent, `smin` capped below the cuts' bound | pull |
|---|---|---|---|---|---|
| `ee_misset_neg`, 200 GeV | 4.8869(24) pb | 4.8809(26) | +1.7 | not run | |
| `wj_rank_mixed`, 1 TeV | 0.23345(20) pb | 0.23198(36) | **+3.6** | 0.23331(29) | +0.4 |
| `hbb_pdg_three`, 500 GeV | 4.836(5) ab | 4.777(18), χ²/dof ≈ 8 | **+3.1** | 4.836(8) | 0.0 |

The capped runs are the same card and seeds with one line in `setcuts.f`, `smin = min(smin, 200² or 100²)`. They are not
banked. **They say P20's reading of the source is right and the two numbers here are right: stock MadEvent reads low because
it samples the interval thinly.** But the brief's rule is that a refusal stays if its row disagrees, and both do. So both are
back, each removal is one revert away, and the choice is under [Decisions](#decisions).

### The private cards

Read from a clone outside the checkout, with set 325300 fetched once and read by both programs.

**Missing ET.** All seven gridpacks (154, 155, 870–874) ship their own `setcuts.f`, which counts PDG 52 as a neutrino. That
answers P4's question: CMS patches MadGraph, so its σ do contain the cut. Each card runs here with the line
`52 = pdgs_as_neutrinos` and is refused without it (shown on 154).

Card 154, five seeds a side, here over MadGraph 3.7.1 with the added line: **0.9989(18)**, pull −0.6; χ²/dof 1.07 here, 0.68
there. Each card over its own record (2.9.18), one seed here except 154:

| 154 | 155 | 870 | 871 | 872 | 873 | 874 |
|---|---|---|---|---|---|---|
| 0.999(11) | 1.018(10) | 0.997(7) | 0.996(7) | 1.005(7) | 1.005(8) | 1.006(5) |

**aajj.** Cards 425 and 427 differ in nothing the integral reads.

Their cards hold the same lines in another order. They generate an interference, `QCD^2==2`, whose σ is signed.
**P3 cannot make a difference there:** there is no charged lepton, and `draa = 0.2` already keeps the two photons
outside each other's cone of 0.1. Binaries before and after P3 write byte-identical grid artifacts for it at a fixed seed.

**The card runs, but its σ is not tested to any useful accuracy.** MadGraph 3.7.1 is steady, and its five seeds are 0.988(8) of
the record. Five seeds here at 80 iterations of 250 000 points give, over MadGraph's mean, 1.12(4), 1.05(7), 1.01(8), 1.12(16)
and 0.4(8). The unweighted mean is 0.95(13); four of the five read high, and weighting by the errors would give 1.09(3). The runs
warn that they miss their target and that 2.6 % of the points were zeroed as degenerate.

**Isolation is not the cause:** the same card with `ptgmin = 0` and `draj = 0.1` converges as badly (one seed: error 7 % of σ
against 7 %, χ²/dof 3.1 against 2.0, 2.4 % of the points zeroed against 3.2 %). Binary of `a4f29d9`, which has I1's work.

## Evidence

### An unchanged card keeps its numbers

Binaries of `09237f0` and `d49e8da`, one seed, `--fixed-budget`, on `p p > e+ e-`, `p p > a j j`, `p p > e+ ve j` and
`p p > j j`. The unpacked grid artifacts are byte-identical but for the card's new entry and the count of entries, 196 → 197. The
1000 events generated from each have the same SHA-256 from `<init>` on.

### Lanes, `generate` and the reweighter

- A lane pack decides as its points do, one by one, on every enforced case.
- `generate` compiles the cuts from the card the artifact records. 3000 events each of `p p > e+ ve j` with `misset = 40`,
  an isolated `p p > a j j` and an isolated `p p > a e+ e-`, checked by a separate script on the written momenta: no
  violation, smallest missing ET 40.01, smallest photon pT 20.0006.
- The reweighter compiles no cuts and reads none.

### Tests, what each cannot see, and the mutation that fails it

Each mutation was applied alone, in a worktree of its own.

| Test | Compares | Cannot see | Mutation → output |
|---|---|---|---|
| `decisions_match_cuts_f_in_every_enforced_family` | accept or reject with `cuts.f`, point by point | a defect `cuts.f` has too; a laboratory-frame error | scalar sum for missing ET → 2 families differ; the electromagnetic sum against its own distance → `iso_a_ll_j` differs; the full sum only → `iso_a_bb_j_five_flavours` differs; each parton alone → differs |
| `a_lane_pack_decides_as_its_points_do` | the pack with the scalar | an error in both | listed codes ignored → fails |
| `isolation_is_decided_in_the_partonic_frame` | a boosted point with the unboosted one | the cut itself | laboratory momenta → `[iso_a_bb_j_five_flavours] 5 y=-2` |
| `photon_isolation_replaces_draj_and_pta`, `a_positive_ptgmin_drops_pta_and_draj` | the card read, and its decisions | – | `draj` kept → both fail |
| `isolation_regulates_only_the_partners_it_covers` | which partner is still refused | whether the integral is finite | every partner covered → `the collinear photon is open` |
| `partons_at_one_distance_add_up`, `the_limit_follows_the_exponent` | the sum and the limit by hand | the constants' origin | the full sum only → both fail |
| `the_neutrinos_momenta_add_as_vectors` | the vector sum | which codes count | scalar sum → `assertion failed: cuts.pass(&met(50.0))` |
| `a_listed_code_counts_wherever_the_flag_is_read` | each of the five cuts with a listed code | – | codes ignored → `misset` |
| `an_unseen_particle_that_does_not_count_is_refused` | the refusal and its code | which model particles are marked | no refusal → `unwrap_err()` on an `Ok` |
| `the_shat_floor_is_reached_and_never_passed` | the floor with the lowest ŝ of passing points | – | masses left out → `assertion failed: (cuts.shat_min() / shat - 1.0).abs() < 1e-12` |
| `met_and_isolation_rows`, `smin_above_cuts_rows` | σ with MadEvent's | errors that compensate | the starting commit: refused |

Two more: a negative `ptgmin` that drops `draj` fails `photon_isolation_replaces_draj_and_pta` and the decisions; decay products
exempted from isolation fail `a_photon_from_a_decay_is_isolated_and_held_above_ptgmin`. All twelve mutations were caught.

### Gates, on `e17d260`

| Command | Result |
|---|---|
| `cargo fmt --all --check` | rc 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | rc 0 |
| the same with `--features vibegraph/extended-validation,vibegraph-lib/extended-validation` | rc 0 |
| `cargo test --workspace --no-fail-fast` | rc 0; 98 binaries, 2898 passed, 0 failed, 33 ignored |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | rc 0; 98 binaries, 2898 passed, 0 failed, 33 ignored |
| `cargo test -p vibegraph --profile release-debug --features extended-validation --test cli_refused_card_sigma_proton` | rc 0; 4 passed; largest pull 1.68 |
| `pixi run --skip-deps validate-sigma` | rc 0; 8 passed, 33 ignored; 35 processes asserted |
| `cargo test -p vibegraph-lib --profile release-debug --features extended-validation --test validate_hadronic` | rc 0; 22 passed, 26 ignored |
| `bash scripts/check-tracked-files.sh`, `python3 scripts/kb.py lint` | rc 0 each; 0 errors |

On `aa09c37`, before the last merge: `cargo test -p vibegraph --test cli_refused_card_sigma`, 2 passed, and `scales_run_cards`, 5
passed, both also part of the workspace suite; `pixi run --skip-deps -e madgraph dump-runcard-defaults`, no change to the tables.
There a first run of the hermetic, `scales_run_cards` and two σ gates stopped on a full disk while compiling, and was repeated.
`scripts/check-tracked-files.sh` is not executable in the checkout, so it needs `bash`.

**Not run:** the whole banked layer (`validation/validate.sh`) and the ignored long-tier rows. The seven cards had one seed each
except 154. σ of the capped-`smin` runs is not banked.

## Items

**`misset-cut-unimplemented`**
- "misset is implemented as cuts.f's missing-ET cut": met, neutrinos and listed codes. MadGraph has no notion of a model's
  invisible particles; an unlisted one is refused.
- "with σ on a bbDM card against MadGraph by the multi-seed criterion": met, 154.
- "the 7 cards integrate": met, **each with the line `52 = pdgs_as_neutrinos` added to its run card**.

**`photon-isolation-ptgmin-unimplemented`**
- "ptgmin ≠ 0 compiles to MadGraph's isolation … draj dropped": met.
- "a per-event cut-decision comparison": met, 15 cases.
- "Cards 425 and 427 run through gpdb with a 5-seed σ against MG": **not met as I read it.** The card runs here, not through gpdb, and five
  seeds agree only within 13 %. The isolation itself is confirmed by `ajj_iso` at 0.3 % and by the decisions. Either the
  clause is read as met by those, or it waits for the sampling of this interference (Found).

## Concepts corrected

- `run-card/madgraph-cut-conventions`: missing ET, isolation, and what `smin` does.
- `validation/madgraph-defects`: the `isoEM` entry; the `smin` entry no longer says phase space is removed, which H-C1 concluded
  from a σ 0.67 % low. Thin sampling explains that number.
- `validation/madgraph-defect-policy`, `validation/madgraph-upstream-report-drafts`, `pipeline/release-scope`.

## Decisions

Wanted:
1. **The ranked-class and the per-PDG refusal.** (a) Remove both, with the rows' reference taken from MadEvent with `smin` capped.
   **Recommended:** the capped runs agree, so the refusal denies a card whose σ is right. (b) Keep both, as now.
2. **The entry's name, `pdgs_as_neutrinos`.** It is user-visible and mine.
3. **Filing the `isoEM` report** is the owner's; the draft is ready. Reproduced on 3.7.1, on the latest release 3.8.2 and on 3.5.18:
   stock MadGraph leaves 0 events of 20 000 with a lepton in the cone, and with the comparison fixed 208, 200 and 199.

Taken: the entry refuses codes with cuts of their own (quarks, charged leptons, g, γ, W).

## Found

- **Card 425/427 samples badly**, with isolation or without: tails that one seed in five meets, and 2–3 % of points
  zeroed as degenerate. MadEvent reaches 0.7 % of σ with a survey and 10 000 events. Near to `degenerate-point-guard-masks-structural-errors`
  and to I1's signed runs. Not diagnosed.
- **`mlm-ptj-below-xqcut-refused` rests on the same misreading, in my opinion.** The `xqcut` τ minimum is the scale of the same
  map and removes nothing. Expect MadEvent to read low where that scale is far above the cuts, as on two of the three rows here,
  so its reference needs a capped run as well. Read, not run.
- **A MadEvent reference at LHC energy can be far off** where `smin` exceeds the cuts, with an error that does not show it.
- **A visible neutral colourless particle outside the Standard Model**, a heavy Higgs left undecayed, cannot run with `misset`
  unless it is listed, which counts it as missing. The refusal names it; there is no entry that says "visible".
- **`madevent_seeds.sh` records the first column of `results.dat`.** For a signed process that is the integral of |σ|, not σ.
- **`misset-cut-unimplemented` says this cut does not explain the 2.7–454×** unless CMS patches `setcuts.f`. It does patch it.

## After the hand-back: P23 and the seed records

The sections above describe the branch at the hand-back. [P23](../decisions/P23-two-smin-rows-compare-with-madevent-capped.md) then decided
for removing the two refusals.

| Commit | Change |
|---|---|
| `3702d85` | `madevent_seeds.sh` names σ and the modulus, and refuses a run where they differ |
| `0d838a6` | The capped runs banked as the two rows' references, the stock runs kept beside them under `stock` |
| `e8de422` | The per-PDG refusal removed |
| `1248f18` | The ranked-class refusal removed; the deviation registered for both |

| Row | here | MadEvent, `smin` capped | pull | stock MadEvent |
|---|---|---|---|---|
| `wj_rank_mixed` | 0.23345(20) pb | 0.23331(29) | +0.4 | 0.23198(36) |
| `hbb_pdg_three` | 4.8359(49) ab | 4.8358(73) | 0.0 | 4.777(18) |

`gen_refused_card_sigma.sh` makes both sets; the JSON holds the added line as `setcuts_line`. The capped runs were made by it, the stock
runs read from its cache, and they equal the committed ones. `wj_rank_mixed` cut at `dsqrt_shat = 300` comes out 66 % low, so the
row sees a cut at MadEvent's `smin`. `hbb_pdg_three` has no such control.

**Seed records** (`madevent-seeds-records-the-modulus-for-signed-processes`).
- "records σ and the modulus by name": met, `sigma=` and `modulus=` in `vg_seed_result.txt`; the value returned is now σ.
- "refuses or reports a difference": met, refused beyond a quarter of the error. `scripts/test-madevent-checks.sh` has a signed and a
  cancelling run, refused by every generator it covers, and a last-digit difference, accepted. Card 425's file is refused.
- "every committed reference made with it is checked": met. No process line of a committed σ or width table has an exact squared order,
  and the 602 `results.dat` kept in the reference bundle all pass. Nine, all `pp_to_epemjj_qcd0`, differ by one
  unit in the fifth digit. Tables whose `results.dat` were not kept were checked by their process lines only. The two scripts with
  `NP^2==` are used for amplitudes.

Gate on `1248f18`: `cargo fmt --all --check` rc 0; both clippy runs rc 0; `cargo test --workspace --no-fail-fast` rc 0, 98 binaries, 2898 passed,
0 failed, 33 ignored; `cli_refused_card_sigma_proton` rc 0, 4 passed; `bash scripts/test-madevent-checks.sh`, all cases passed;
`bash scripts/check-tracked-files.sh` and `python3 scripts/kb.py lint` rc 0. The hermetic checkout, `validate-sigma` and `validate_hadronic` were not repeated.

Found: `extract_sigma.py` still reads the first column of `results.dat`. `build.sh` now refuses a signed row before it gets there.
