---
type: Session Report
title: "T1 report: cards whose cuts give no lower bound on ŝ"
description: "mmnl bounds ŝ; a card with no floor is integrated where its diagrams show σ finite, and refused with the real reason where not; a phase space whose cuts no point can pass leaves the sum; MadEvent's smin is the scale of a map and removes no phase space."
status: draft
tags: [sprint-p, report, cuts, shat, tau, refusal, mlm]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Brief: [T1](T1.md). Branch `sprint-p/T1` from `27a5600`, with the integration branch merged in.

## What changed

| Commit | Change |
|---|---|
| `e4c6a48` | `mmnl²` enters the ŝ floor |
| `a9bd37e` | A card with no floor integrates where its diagrams show σ finite without one; the others are refused, each with what is known of it |
| `ec89606` | A phase space whose cuts no point can pass, and which has no floor, leaves the sum with a warning |
| `c103359` | The comments and messages that called MadEvent's `smin` a limit |
| `f2eba5d` | Concepts |
| and two more | the test of `unmet_minimum`, and the `--map-tau` help text |

**The rule for a card with no floor** (`proton/low_shat.rs`, new). Each diagram has the power `e` of
`σ̂ ∝ (√ŝ)^e` far below its propagators' masses, `e = F + 2P + 2n − 6`: `F` external fermions, `P`
momenta in its vertices, `n` outgoing legs. The card is integrated if every diagram has only
massive propagators and `e ≥ 2`, after two powers off for each power of α_s. Anything else stays refused:
"diverges" is said only where a massless particle carries all of ŝ, and "not shown finite" otherwise.

**Where the draw starts.** At `√ŝ₀ = 10⁻⁴ · min(lightest propagator mass, √s, lowest upper cut)`; for
`p p > vl vl~`, 9.1 MeV. The omitted part is at most of order 10⁻⁴ of σ by the count, and was measured on
`znunu_nocut` by integrating it (`dsqrt_shatmax`): 2.18 fb of 8.59 nb, 2.5 × 10⁻⁷. The run says where it
starts and that the rest is left out. I chose a floor over a Breit–Wigner map from τ = 0
because such a map would read the PDFs at any `x` down to 0.

**A PDF below its lowest Q or x.** `x` below the grid takes LHAPDF's continuation, a power of `x`. For a grid
from 10⁻⁹ that is `√ŝ` below 0.4 GeV; below 0.9 GeV lies 1.3 × 10⁻⁴ of σ. At a fixed scale Q stays on the grid. At
`dynamical_scale_choice = −1` a point under `μ_F = 2 GeV` has no weight, as in MadEvent: 449 507 of 480 000 kept
points carried weight, σ = 8.5442(84) nb, no fault. At choice 3 a Q below the grid takes LHAPDF's
continuation: σ = 6.8378(62) nb, no fault. Neither was compared with MadGraph.

**Public library interface.**
- `cuts::UnmetRankMinimum` → `UnmetMinimum`; `Cuts::unmet_rank_minimum` → `unmet_minimum`, which now covers
  `htjmin` and `ihtmin`; `process_lines::CutCause::Rank` → `Minimum`.
- `multiplicity::MultiplicityGroups::left_out`; `DecompositionError { CutsRejectAll, Refused }` is the error of
  `multiplicity_groups*`, where it was a `String`; `part_name`.
- `process_lines::{part_unmet_minimum, SetLines::slots_of}`; `hadronic_totals` takes `left_out`.
- `proton::ProtonError::ZeroTauFloor { process, legs, why, remedy }`.

No artifact format and no ldjson key changed.

## Deviations from the brief

- **A removed phase space leaves the sum only where it has no floor.** Elsewhere it is sampled at zero as
  today, so that no card that integrates today moves. Dropping it everywhere would save its points (Found).
- **`vibegraph enumerate` with a run card whose cuts remove every line is refused** (`error_kind: support`), as
  `integrate` refuses it; it did not read the cuts for this before.
- **A `--map-tau inverse-square` asked for by name is kept** on a card with no floor.
- **K1:** three more refusals in `cuts.rs` held the same false claim as `refuse_misset_floor` (see Decisions).

## The defects on the starting commit

Binary of `27a5600`, seed 11; all four end with rc 1 and the same words:

    w_mmnl_ptl0      subprocess u d~ > e+ ve has no lower bound on ŝ: … so τ reaches 0 and the cross section diverges; give them a pT cut
    znunu_nocut      subprocess u u~ > ve ve~ has no lower bound on ŝ: … diverges …
    znunu_0j1j_mlm   subprocess u u~ > ve ve~ has no lower bound on ŝ: … diverges …
    ee_photon_nocut  subprocess u u~ > e+ e- has no lower bound on ŝ: … diverges …

`ee_photon_nocut` now ends: "… the massless a that carries all of ŝ makes the cross section diverge as ŝ → 0: a
number for this card would be set by where the sampling stops; give them a pT cut, or set dsqrt_shat".

## Cross sections

Five seeds a side (here 11, 22, 33, 44, 55), unweighted mean; the rms is the spread of the seeds.

| Card | here | rms | χ²/dof | MadEvent 3.7.1 | pull |
|---|---|---|---|---|---|
| `w_mmnl_ptl0` | 20.4552(100) pb | 0.015 | 0.49 | 20.459(9) | −0.3 |
| `w_mmnl_ptl1`, starting commit | 20.4446(96) pb | 0.027 | 1.60 | 20.459(9) | −1.1 |
| `w_mmnl_ptl1`, branch | 20.4548(100) pb | 0.015 | 0.46 | 20.459(9) | −0.3 |
| `znunu_nocut` | 8592.7(3.9) pb | 9.7 | 1.25 | 8586.5(2.1) | +1.4 |
| `znunu_0j1j_mlm` | 111.615(48) pb | 0.12 | 1.20 | 111.40(15) | +1.4 |
| card 58, cut to 0 and 1 jet (`mmnl`) | 295.91(25) pb | 0.39 | 0.52 | 296.42(22) | −1.5 |
| card 351, cut to 0 and 1 jet, NNPDF2.3 LO (no cut) | 15.647(15) nb | 0.031 | 0.85 | 15.628(13) | +0.9 |

`w_mmnl_ptl1` is the card whose floor existed and is raised by `mmnl`: the two commits differ by +0.05% ± 0.07%.

### The private cards

`integrate --check` at the full multiplicity, up to four jets, each card with its own PDF and param card: **12 of 12
rc 0, `check ok`**. Binary of `c103359`, before the merges. The 12 cards hold three distinct process lists, so each list was
enumerated once (`enumerate --svg none`) and the checks read that diagram artifact.

| Cards | The ŝ floor |
|---|---|
| 57, 58, 328, 329 | `mmnl²` |
| 199, 200, 1006–1010 | the 0-jet phase space leaves the sum, `htjmin` named |
| 351 | none from the cuts; the draw starts at 9.1 MeV, and the run says so |

**No σ was measured at the full multiplicity.** The σ rows above are private copies of cards 58 and 351 that keep the 0- and
1-jet lines, the same card on both sides, `hard_survey = 2` and 10 000 events for MadGraph. They cannot be compared with
the σ on record. Card 351's read NNPDF2.3 LO, card 58's its own PDF.

Their PDF, set 325300 (`NNPDF31_nnlo_as_0118_mc_hessian_pdfas`), was downloaded once with
`validation/pdf/fetch.sh` and read by both programs, from outside the checkout. `NumMembers: 103`, and 103 member
files are there. **The archive's sha256 and size were asked for and are not known:** the script deletes the archive
after unpacking, and I did not download it again. The unpacked files are 128 769 877 bytes by `du -sb`, and
`sha256sum * | sha256sum` in the set's folder gives `e649d12ffea67d81877ffd1d973c4eaa24367f06fe0cca0b8c7e1b41b0e1e766`.

## Evidence

### An unchanged card keeps its numbers

Binaries of `27a5600` and `c103359` (the last code change but a help text), one seed, `--fixed-budget`; the grid artifact (unpacked) and the events of
`p p > e+ e-`, a `W + 0,1 j` MLM card, `p p > t t~` and `p p > vl vl~ j` with `htjmin = 100`: SHA-256 equal on all four.

### Tests, what each cannot see, and the mutation that fails it

Each mutation was applied alone, in a worktree of its own.

| Test | Compares | Cannot see | Mutation → output |
|---|---|---|---|
| `no_accepted_configuration_sits_below_the_mmnl_shat_floor` | the ŝ of sampled points that pass with the floor, over pairs, several leptons and `cut_decays` | a floor too low | floor doubled → `left == right` fails |
| `the_count_is_the_exponent_of_the_matrix_element` | the power count with `∣M∣²` evaluated at two energies | the phase-space part, which is arithmetic | momenta not counted → `g g > b b~ left: -2 right: 0` |
| `the_diagrams_decide_what_is_finite_at_low_shat` | the verdict on a list of processes | a class of diagram not listed | α_s power ×10 → `Unproven … Finite { lightest: 91.1876 }` |
| `a_finite_cross_section_is_drawn_from_a_share_of_its_lowest_scale` | where the draw starts, per card | whether the share is small enough | no upper cut → `[20 = dsqrt_shatmax] 0.0000831… 0.000004` |
| `what_lies_below_the_floor_is_negligible` | the integral below the floor with the whole | densities steeper than the toy one | share 10⁻² → `730245.06 of 101169504924.8` |
| `an_open_range_takes_the_log_map` | the map chosen | how well it samples | → `left: (true, InverseSquare) right: (true, Log)` |
| `a_refusal_says_what_is_known_of_the_low_end` | the three messages | – | massless propagator ignored → the card is accepted, `unwrap_err()` fails |
| `a_group_its_cuts_remove_sets_no_floor` | the floor of a mixed card with the live group's | – | the group not skipped → `assertion failed: (tau_min … − 1.0).abs() < 1e-12` |
| `an_unmet_minimum_is_named_and_rejects_every_point` | the minimum named with what `pass` does | a minimum no case lists | `htjmin` never unmet → `left: None`; `ihtmin` blind to b quarks → `left: Some("ihtmin")` |
| `a_line_htjmin_removes_is_left_out_of_the_sum` | σ, the record and the warning of a two-line card | – | the part not recorded as left out → `left: Null right: "htjmin"` |
| `a_phase_space_ihtmin_removes_is_named_within_its_line` | the one warning for a part of a passing line | – | warning off → `left: 0 right: 1`; never dropped → the same |
| `a_card_whose_every_line_htjmin_removes_is_refused` | the refusal, its kind and its cut | – | kind `process` → `left: String("process") right: "support"`; never dropped → refused only after 20 760 000 points |
| `shat_floor_rows` | the σ above with MadEvent's | errors that compensate | the starting commit: refused |

### Gates, on `60b4de9`

| Command | Result |
|---|---|
| `cargo fmt --all --check` | rc 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | rc 0 |
| the same with `--features vibegraph/extended-validation,vibegraph-lib/extended-validation` | rc 0 |
| `cargo test --workspace --no-fail-fast` | rc 0; 92 binaries, 2755 passed, 0 failed, 32 ignored |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | rc 0; 92 binaries, 2755 passed, 0 failed, 32 ignored |
| `cargo test -p vibegraph --profile release-debug --features extended-validation --test cli_refused_card_sigma_proton` | rc 0; 3 passed; largest pull 1.35 |
| `pixi run --skip-deps validate-sigma` | rc 0; 8 passed, 33 ignored; 35 processes asserted |
| `cargo test -p vibegraph-lib --profile release-debug --features extended-validation --test validate_hadronic` | rc 0; 22 passed, 26 ignored |
| `scripts/check-tracked-files.sh`, `python3 scripts/kb.py lint` | rc 0 each; 0 errors |

The test runs had `CARGO_INCREMENTAL=0`, at the workspace profile. An earlier run on `9a68fb1` had stopped while
compiling, on a full disk, before any test.

**Not run:** the whole banked layer (`validation/validate.sh`), and the ignored long-tier rows, `validate-mlm-sigma`
among them. Commits after `60b4de9` change this report only.

## Items

**`shat-floor-ignores-mmnl`**
- "mmnl² enters the cut-implied ŝ floor": met.
- "`p p > e+ ve` with mmnl = 120, mmnlmax = 200 and ptl = 0 integrates": met, `w_mmnl_ptl0`.
- "a test pins the floor": met.
- "cards 57, 58, 328 and 329 integrate": shown by `--check` on all four, and by
  σ on card 58 cut to 0 and 1 jet. None was integrated with its 2- to 4-jet lines.

**`zero-tau-floor-refuses-finite-cross-sections`**
- "`p p > vl vl~` with no cuts … agree[s] with MadGraph": met, `znunu_nocut`.
- "an MLM Z → νν̄ card whose htjmin removes the 0-jet line … agree[s]": met, `znunu_0j1j_mlm`.
- "cards 199, 200, 1006–1010 and 351 are re-read": met: none is refused, by `--check` on
  all eight. σ agrees on card 351 cut to 0 and 1 jet.

## Concepts corrected

- `phase-space/hadronic-tau-y-sampling`: `mmnl` and HT in the floor; the new section on a card with no floor; `smin`
  is a scale of the map.
- `phase-space/cut-implied-timelike-floors`, `run-card/matching-parameters`, `run-card/madgraph-cut-conventions`:
  the τ minimum does not cut.
- `phase-space/map-choices`, `hadronic/proton-integrand`, `validation/madgraph-defects` (the `ZeroTauFloor` row).

## Decisions

Wanted, for K1: **is `refuse_misset_floor` still justified? Not by the cross section.** A negative `misset` is off as a
cut, and σ is that of the other cuts. MadEvent's `smin` then exceeds the cuts' bound by up to 1 GeV², and
the interval between is integrated with few points, not removed (`genps.f:1659`, `myamp.f:568-582`,
`transpole.f:99-101`). I corrected the text and left the refusal.
1. Remove it, with one MadGraph row at `misset = −1` and low lepton cuts beside it. **Recommended.**
2. Keep it, as a card on which MadEvent's own sample is thin.

The same reading holds for the ranked-class and per-PDG refusals, whose comments and messages I corrected
too. `cutuse = 1` stays justified: its rule is not implemented.

Taken: a floor at 10⁻⁴ of the lightest scale, and not a map from τ = 0; a card that is not *shown* finite is refused.

## Found

- **A phase space that no point can pass is still sampled where it has a floor**, at zero. Dropping it, as done here for one
  without a floor, would save its points and move the numbers of such cards.
- **Backlog `mlm-ptj-below-xqcut-refused` calls MadEvent's `xqcut` τ minimum a cut.** It is the same scale of the same map,
  so the refusal has the same weak ground as `refuse_misset_floor`.
- **A MadGraph checkout of 3.7.1 has no `restrict_ckm_no_b_mass.dat`**: the CMS cards need the one vibegraph ships
  (`ufo/sm_assets`), copied into a private copy of the tree.
- **`validation/pdf/fetch.sh <other set>` leaves the set untracked and not ignored** in the checkout.
- **`phase-space/map-choices` does not list the Breit–Wigner τ map or the `htjmax` rule** that `auto` has.
