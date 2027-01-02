---
type: Session Report
title: "V1 report: `$` lists per process line, and vetoed pairing weights"
description: "Each subprocess is vetoed by its own line's `$` list, and a vetoed card's pairings are weighted by their vetoed amplitudes: dy_two_lists 481.93(24) against MadEvent's 481.89(34) pb. `$` on a decay waits for D1."
status: draft
tags: [sprint-p, onshell-veto, decay-chains, identical-particles, cuts, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
measured:
  host: "cloud container, 4 vCPU, linux-64, 2027-01-02"
  command: "see each section"
sources:
  - {id: brief, resource: "V1.md", title: "V1 brief"}
  - {id: r1, resource: "R1-report.md", title: "R1 report, the amplitudes"}
  - {id: r2, resource: "R2-report.md", title: "R2 report, the cross sections"}
---
Starting commit `7ac997b5`. Item 1 is `528f71a2`, item 2 is `712cae98`. **Item 3, a
veto on a decay, is not started**: it needs D1 merged.

## What changed

- **Item 1.** Each subprocess takes the `$` list of its own process line, found by the
  process number its diagrams record (`OnShellLists`). Subprocesses marked differently
  get flavour groups of their own. A group's members still share the representative's
  marking, and that is still checked.
- **Item 2.** Each pairing amplitude has a veto of its own, inside its subprocess's, so
  the weight of pairing `p` is `|M'_p|² / Σ_q |M'_q|²`. The refusal is gone at fixed and
  at proton beams.

**The defects on the starting commit**, both through the binary:

```text
u u~ > e+ e- $ z  +  d d~ > e+ e- $ h
  ERROR 'u u~ > e+ e- $ z' and 'd d~ > e+ e- $ h' forbid different on-shell s-channels ('$');
  a card whose process lines differ in their '$' list is not supported
u d~ > z e+ ve $ w+, z > e+ e-   (cut_decays = F)
  ERROR 'u d~ > e+ e- e+ ve' carries a '$' veto, and its cut_decays = F exemption varies
  across pairings or subprocesses, ... that combination is not implemented.
```

Both cards integrate now.

## A subprocess that two lines generate

**Neither line wins in MadGraph.** Run on the pinned 3.7.1: both copies are generated,
kept and summed, each with its own marks.

| card | what MadGraph writes |
|---|---|
| `e+ e- > mu+ mu- $ z` + the same with `$ h`, unnumbered | `P1` with the vetoed `Z`, `P2` without |
| the same two lines, both `@1`, MadEvent | `matrix1` vetoed and `matrix2` plain, in one directory |
| the same, `output standalone` | one directory, which the last line overwrites |

`Process.__eq__` compares the id and the legs alone (`base_objects.py:3787`); a
duplicate raises only if the diagrams are equal as well (`madgraph_interface.py:3374`).
This crate keeps refusing the card (`DuplicateSubprocess`), with or without a `$`.

## Where every vetoed amplitude vanishes

The diagrams partition into the pairings, so `M' = Σ_p M'_p`. Where every `M'_p` is zero,
`M'` is too: the integrand is zero whatever the weights are, and they read zero. So the
definition is consistent everywhere. It is also forced, given the unvetoed card's
weights: shares of the unvetoed `|M_p|²` would give part of `|M'|²` to a pairing whose
diagrams are all zeroed.

## Cross sections

Five seeds a side, unweighted means, pb.

| row | MadEvent | here | pull | χ²/dof | check |
|---|---|---|---|---|---|
| `dy_two_lists` | 481.89(34) | 481.93(24) | +0.10 | 0.65 | agrees |
| `dy_uu_noz` | 176.00(15) | 176.18(9) | +1.06 | 1.00 | agrees |
| `dy_dd_noh` | 305.72(22) | 305.79(16) | +0.24 | 0.07 | agrees |
| `dy_dd_noz` | 43.780(35) | 43.805(32) | +0.53 | 2.44 | agrees |
| `zev_veto`, `single` | 1.4214(12)e-4 | 1.4206(22)e-4 | −0.32 | 1.09 | agrees |
| `zev_veto`, default | 1.4214(12)e-4 | 1.4310(16)e-4 | +4.78 | 1.75 | **deviates, +0.67 %** |
| `zev`, default | 5.1775(33)e-3 | 5.2198(75)e-3 | +5.14 | 0.90 | deviates, +0.82 % |

`zev_veto` in the default mode is `Today::Deviates`, as the brief asks: MadGraph keeps
one pairing.

## The closure of item 2

- **The weights.** 2000 points at √s = 500 and 105 GeV. Wherever a pairing survives, the
  two weights sum to one within 1e-14. Each equals the share of diagram subsets chosen by
  hand, with no difference. 1262 points moved from the unvetoed weight, 447 had one
  pairing gone, 63 had both.
- **`cut_decays = T`.** 124.46 ab, the mean of five seeds (124.16 to 124.76, each ± 0.61
  to 0.69), against R2's 124.4. The grids are byte-identical to the starting commit's,
  which integrated this card already. Point by point, `F` equals `T` wherever `T` accepts.
- **The window going to zero**, on one set of points and one map:

| window, widths | 15 | 0.4 | 0.2 | 0.1 | 0.05 |
|---|---|---|---|---|---|
| 1 − σ/σ(no veto) | 0.960 | 0.421 | 0.242 | 0.121 | 0.065 |

The window here is the veto's alone, because a card's `bwcutoff` also sets the decay's own
window. The last four steps follow the Breit–Wigner's `atan(2c)` within 6 %.

## An unchanged card

The starting commit's release binary against `712cae98`'s: 96 cards enumerated (both
censuses and six `$` cards), the SHA-256 of `diagrams.bin.zst` and of `diagrams.json`
equal on all 96, 13 of them refused alike. Eight fixed-seed integrations, four with a
`$`, give equal `grid.bin.zst`.

## What the tests see

| test | compares | cannot see |
|---|---|---|
| `chains_and_vetoes_against_madgraph_per_diagram` | `ee_to_llz_vetoes_per_line` per diagram with MadGraph | flavour grouping; the integrand |
| `lines_with_different_lists_are_marked_apart` | markings and groups of a two-list card | an amplitude |
| `lines_sharing_a_process_number_must_share_the_list` | the refusal | — |
| `a_vetoed_card_s_weights_are_those_of_the_vetoed_pairing_amplitudes` | weights with hand-picked diagram subsets | whether an integrand uses them |
| `a_vetoed_pairing_weighted_share_is_the_vetoed_pairing_amplitudes` | the fixed-beam value and the event record | which lines are marked |
| `each_ordering_s_pairing_weight_is_the_vetoed_amplitudes` | both proton beam orderings | which lines are marked |
| `a_vetoed_pairing_weighted_value_is_a_share_of_the_unweighted_one` | `F` with `T` and with no cuts, per point | a wrong weight between 0 and 1 |
| `a_vetoed_pairing_weighted_cross_section_tends_to_the_unvetoed_one` | σ against the window | a wrong weight |
| `a_vetoed_pairing_weighted_matrix_element_is_the_scalar_value_lane_by_lane` | lanes with scalar | an error both share |
| the σ rows | the binary with MadEvent | compensating errors; below about 0.3 % |

Mutations, run with env-switched mutants on item 2's tree:

| mutation | tests that fail |
|---|---|
| every set takes the first line's list | the amplitude row, `lines_with_different_lists…` |
| every set takes the union of the lists | the same two |
| groups not split by marking | `lines_with_different_lists…` |
| the same-number check dropped | `lines_sharing_a_process_number…` |
| weights from the unvetoed amplitudes | the hand-picked, fixed-beam and proton weight tests |
| the two pairings' vetoes swapped | the same three |
| veto not installed on the proton pairings | `each_ordering_s_pairing_weight…` |
| veto not installed on the fixed-beam pairings | **none at first**; the fixed-beam share test was added for it and fails |

**Tests replaced or removed**, because they pinned the refusal:
`onshell::a_veto_on_a_pairing_weighted_group_is_refused` became
`a_pairing_weighted_group_has_a_veto_per_pairing`; the `cli_hard_errors` test now checks
that such a card integrates, on `u d~ > z e+ ve $ w+, z > e+ e-`;
`decay_pairing::the_onshell_veto_refusal_lifts_in_single_mode` is deleted, and the
`single` row of `zev_veto` covers that mode.

## Signatures changed

`diagrams/check.rs` is untouched so far.

- Removed: `diagrams::forbidden_onshell_ids`, `onshell::refuse_vetoed_pairing_weights`,
  `OnShellVetoError::PairingWeighted`.
- New: `diagrams::OnShellLists`;
  `diagrams::forbidden_onshell_lists(&SupportedCard, &UFOModel) -> Result<OnShellLists, DiagramError>`;
  `onshell::with_pairing_vetoes(vetoes, sets, splits, cuts, lists, evaluated)`, which a
  fixed-beam caller has to call on a pairing-weighted card, or `use_onshell_veto` panics;
  `OnShellVetoError::UnknownLine`; `ProtonError::OnShellVeto`.
- `&OnShellLists` in place of `&[i64]`: `onshell::subprocess_vetoes`,
  `onshell::group_vetoes`, `proton::derive_flavor_groups_with`,
  `multiplicity::multiplicity_groups_of`, `multiplicity_groups_of_with`.
- `DiagramError::MixedOnShellVeto` now means two lines that share a process number.

Files outside the brief's list: `hadronic.rs`, `proton.rs`, `multiplicity.rs`,
`generate.rs`, `config_share.rs`, `hadronic/lanes/tests.rs`, `reweight/engine.rs`,
`diagrams/decay_pairing.rs`, and the CLI's `integrate.rs`, `generate.rs` and
`enumerate.rs`. No artifact or event-record format number moves.

## MadGraph's fermion `P1D`

Not reached. This crate never evaluates that propagator form: it drops the diagrams that
carry a zeroed line, for a pairing's veto as for a subprocess's. Vetoed fermions are
handled as before, and `w+ b w- b~ $ t t~` stays informational.

## Gate

On `a20c8143`, items 1 and 2 with the integration branch merged in. The commits after
it change only this report.

| command | result |
|---|---|
| `cargo fmt --all --check` | ok |
| `cargo clippy --workspace --all-targets -- -D warnings` | ok |
| the same with both `extended-validation` features | ok |
| `cargo test --workspace --no-fail-fast` | 2698 passed, 0 failed, 32 ignored |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | 2698 passed, 0 failed, 32 ignored |
| `pixi run --skip-deps validate-diagrams` | 63 passed, 0 failed |
| `pixi run --skip-deps validate-amplitudes` | 51 passed, 0 failed |
| `pixi run --skip-deps validate-sigma` | 8 passed, 0 failed, 33 ignored (probes and the long tier) |
| the vetoed σ rows through the binary: `cli_onshell_veto`, `cli_refused_card_sigma`, `cli_refused_card_sigma_proton` | 4, 1 and 3 passed |
| `cli_decay_chain_events`, `a_forbidden_onshell_line_on_a_chain_core_matches_madevent` | 1 passed, pull +0.59 |
| `scripts/check-tracked-files.sh` | ok |
| `python3 scripts/kb.py lint` | 0 errors |

`validate-sigma` has no `$` row; those are in the three `cli_*` binaries, run with
`cargo test -p vibegraph --profile release-debug --features extended-validation --test <name>`.

Not run: `pixi run validate`, `validate-hadronic`, the long tiers.

## The items

| item | clause | state |
|---|---|---|
| `onshell-veto-lists-differing-per-line-refused` | a card with a list per line runs, each subprocess vetoing its own | met |
| | σ check against MadEvent on one such card | met, `dy_two_lists` |
| `onshell-veto-with-pairing-weighted-cut-refused` | weights formed from the vetoed amplitudes | met |
| | the two Wto2Q-3Jets HT cards integrate, or stay refused with the reason recorded | **open**, the cards are private |
| `onshell-veto-on-decay-refused` | both | open, item 3 |

For the two private cards, HT-400to800 and HT-800to1500:

```text
vibegraph integrate <card>_proc_card.dat --run-card <card>_run_card.dat --out out --check
```

It should get past the message "carries a '$' veto, and its cut_decays = F exemption
varies". They timed out before that refusal existed, so `--check` first.

## Found

- **Two lines with the same `@N` and different `$` lists are refused here and accepted by
  MadGraph.** A diagram records only the number of its line. The message says to use
  different numbers, which unnumbered lines get by themselves. No card in this
  checkout does it: 145 files hold process lines, 2 of them a `$` list, one of those
  over several lines. CMS's cards are not in the checkout and were not counted.
- **A card that generates one subprocess twice is refused here and summed by MadGraph.**
  This is not new and not about `$`.

## Concepts corrected

- [s-channel restrictions](../../../process/s-channel-restrictions.md): a list per line,
  two lines with one subprocess or one number, the vetoed pairing weights, the `zev_veto` row.
- [supported-card check](../../../process/supported-card-check.md): what
  `MixedOnShellVeto` means.
- [identical particles across decays](../../../process/identical-particles-across-decays.md):
  the `$` interaction.
